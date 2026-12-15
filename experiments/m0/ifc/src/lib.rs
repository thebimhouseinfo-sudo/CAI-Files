//! CPU-only IFC extraction for an eventual native viewport. No app or GPU coupling.
use ifc_lite_processing::{ProcessingRequest, TessellationQuality, process};
use std::{collections::BTreeMap, error::Error, fmt};

const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_VERTICES: usize = 2_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    InputSize,
    GeometrySize,
    InvalidMesh(u32),
    NoGeometry,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputSize => f.write_str("IFC source is empty or exceeds this preview limit"),
            Self::GeometrySize => f.write_str("IFC geometry exceeds this preview limit"),
            Self::InvalidMesh(id) => write!(f, "Invalid triangle geometry for IFC entity #{id}"),
            Self::NoGeometry => f.write_str("No supported triangle geometry in IFC source"),
        }
    }
}
impl Error for LoadError {}

pub struct IfcMesh {
    pub express_id: u32,
    pub ifc_type: String,
    pub global_id: Option<String>,
    pub name: Option<String>,
    pub properties: Option<std::collections::BTreeMap<String, String>>,
    pub color: [f32; 4],
    pub positions: Vec<f32>,
    pub indices: Vec<u32>,
}

pub struct IfcGeometry {
    pub meshes: Vec<IfcMesh>,
    // An occurrence can own several parts, e.g. styled geometry. Consumers use the
    // owning entity, not a shared triangle-buffer index, for pick/hide operations.
    pub mesh_parts_by_entity: BTreeMap<u32, Vec<usize>>,
}

pub fn load_geometry(source: &[u8]) -> Result<IfcGeometry, LoadError> {
    if source.is_empty() || source.len() > MAX_INPUT_BYTES {
        return Err(LoadError::InputSize);
    }
    let request = ProcessingRequest::full_pass().quality(TessellationQuality::Low);
    let result = process(source, &request, &mut ());
    let mut geometry = IfcGeometry {
        meshes: Vec::new(),
        mesh_parts_by_entity: BTreeMap::new(),
    };
    let mut total_vertices = 0_usize;
    for mesh in result.meshes {
        let id = u32::try_from(mesh.express_id).map_err(|_| LoadError::InvalidMesh(0))?;
        let vertices = mesh.positions.len() / 3;
        if vertices == 0
            || mesh.positions.len() % 3 != 0
            || mesh.indices.is_empty()
            || mesh.indices.len() % 3 != 0
            || mesh.positions.iter().any(|v| !v.is_finite())
            || mesh.indices.iter().any(|&n| n as usize >= vertices)
        {
            return Err(LoadError::InvalidMesh(id));
        }
        total_vertices = total_vertices.saturating_add(vertices);
        if total_vertices > MAX_VERTICES {
            return Err(LoadError::GeometrySize);
        }
        let index = geometry.meshes.len();
        geometry
            .mesh_parts_by_entity
            .entry(id)
            .or_default()
            .push(index);
        geometry.meshes.push(IfcMesh {
            express_id: id,
            ifc_type: mesh.ifc_type,
            global_id: mesh.global_id.map(|s| s.to_string()),
            name: mesh.name,
            properties: mesh.properties,
            color: mesh.color,
            positions: mesh.positions.into_iter().map(|x| x as f32).collect(),
            indices: mesh.indices.into_iter().map(|x| x as u32).collect(),
        });
    }
    if geometry.meshes.is_empty() {
        return Err(LoadError::NoGeometry);
    }
    Ok(geometry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_duct_extrusion_produces_mesh_with_source_identity() {
        let bytes = include_bytes!("../fixtures/duct.ifc");
        let started = std::time::Instant::now();
        let result = load_geometry(bytes).expect("valid authored fixture");
        let meshes: Vec<_> = result
            .meshes
            .iter()
            .filter(|mesh| mesh.express_id == 30)
            .collect();
        assert!(
            !meshes.is_empty(),
            "no actual duct mesh: {}",
            result.meshes.len()
        );
        let parts = &result.mesh_parts_by_entity[&30];
        assert_eq!(parts.len(), meshes.len());
        assert!(parts.iter().all(|&i| result.meshes[i].express_id == 30));
        assert!(meshes.iter().all(|mesh| mesh.ifc_type == "IfcDuctSegment"));
        assert!(
            meshes
                .iter()
                .all(|mesh| mesh.name.as_deref() == Some("Duct-01"))
        );
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut triangles = 0;
        for mesh in meshes {
            assert_eq!(mesh.global_id.as_deref(), Some("0000000000000000000002"));
            assert!(!mesh.indices.is_empty());
            assert_eq!(mesh.indices.len() % 3, 0);
            assert_eq!(mesh.positions.len() % 3, 0);
            assert!(
                mesh.indices
                    .iter()
                    .all(|&i| (i as usize) < mesh.positions.len() / 3)
            );
            for vertex in mesh.positions.chunks_exact(3) {
                for axis in 0..3 {
                    assert!(vertex[axis].is_finite());
                    min[axis] = min[axis].min(vertex[axis]);
                    max[axis] = max[axis].max(vertex[axis]);
                }
            }
            triangles += mesh.indices.len() / 3;
        }
        let mut dimensions = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        dimensions.sort_by(f32::total_cmp);
        for (actual, expected) in dimensions.into_iter().zip([0.5, 1.0, 2.0]) {
            assert!(
                (actual - expected).abs() < 0.01,
                "mesh dimension {actual} vs {expected}"
            );
        }
        assert!(triangles >= 12);
        println!(
            "duct mesh: triangles={triangles}, dimensions={dimensions:?}, time={:?}",
            started.elapsed()
        );
    }
    #[test]
    fn empty_input_is_not_an_empty_successful_view() {
        assert!(matches!(load_geometry(b""), Err(LoadError::InputSize)));
    }

    #[test]
    fn preview_tessellation_is_no_heavier_than_medium_quality() {
        for source in [
            include_bytes!("../fixtures/duct.ifc").as_slice(),
            include_bytes!("../fixtures/shared-ducts.ifc").as_slice(),
        ] {
            let triangles = |quality| {
                process(
                    source,
                    &ProcessingRequest::full_pass().quality(quality),
                    &mut (),
                )
                .meshes
                .iter()
                .map(|mesh| mesh.indices.len() / 3)
                .sum::<usize>()
            };
            let preview = triangles(TessellationQuality::Low);
            let standard = triangles(TessellationQuality::Medium);
            assert!(
                preview <= standard,
                "preview produced {preview} triangles vs {standard} at Medium quality"
            );
            println!("IFC preview tessellation: {preview} triangles (Medium: {standard})");
        }

        let rectangular = std::str::from_utf8(include_bytes!("../fixtures/duct.ifc")).unwrap();
        let circular = rectangular.replace(
            "IFCRECTANGLEPROFILEDEF(.AREA.,'Duct profile',#15,1.,0.5)",
            "IFCCIRCLEPROFILEDEF(.AREA.,'Duct profile',#15,0.5)",
        );
        assert_ne!(
            circular, rectangular,
            "the curved-profile test input was not generated"
        );
        let triangles = |quality| {
            process(
                circular.as_bytes(),
                &ProcessingRequest::full_pass().quality(quality),
                &mut (),
            )
            .meshes
            .iter()
            .map(|mesh| mesh.indices.len() / 3)
            .sum::<usize>()
        };
        let preview = triangles(TessellationQuality::Low);
        let standard = triangles(TessellationQuality::Medium);
        assert!(
            preview < standard,
            "curved preview produced {preview} triangles vs {standard} at Medium quality"
        );
        println!("Curved IFC preview tessellation: {preview} triangles (Medium: {standard})");
    }
}
