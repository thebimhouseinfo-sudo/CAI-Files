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

pub struct IfcGridLine {
    pub tag: String,
    pub start: [f32; 3],
    pub end: [f32; 3],
}

pub struct IfcGeometry {
    pub meshes: Vec<IfcMesh>,
    // An occurrence can own several parts, e.g. styled geometry. Consumers use the
    // owning entity, not a shared triangle-buffer index, for pick/hide operations.
    pub mesh_parts_by_entity: BTreeMap<u32, Vec<usize>>,
    pub grid_lines: Vec<IfcGridLine>,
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
        grid_lines: parse_ifc_grid_lines(source),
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

fn parse_step_entities(text: &str) -> BTreeMap<u32, (String, String)> {
    let mut map = BTreeMap::new();
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i;
            i += 1;
            let id_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i > id_start {
                if let Ok(id) = text[id_start..i].parse::<u32>() {
                    while i < bytes.len() && bytes[i] != b';' {
                        if bytes[i] == b'\'' {
                            i += 1;
                            while i < bytes.len() && bytes[i] != b'\'' {
                                i += 1;
                            }
                        }
                        i += 1;
                    }
                    if i < bytes.len() {
                        let stmt = &text[start..i];
                        if let Some(eq) = stmt.find('=') {
                            let rhs = stmt[eq + 1..].trim();
                            if let Some(paren) = rhs.find('(') {
                                let kind = rhs[..paren].trim().to_ascii_uppercase();
                                let args = rhs[paren + 1..].trim_end_matches(')').trim();
                                map.insert(id, (kind, args.to_owned()));
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    map
}

fn split_step_args(args: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0_i32;
    let mut in_str = false;
    let mut start = 0;
    let bytes = args.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => in_str = !in_str,
            b'(' if !in_str => depth += 1,
            b')' if !in_str => depth -= 1,
            b',' if !in_str && depth == 0 => {
                out.push(args[start..i].trim());
                start = i + 1;
            }
            _ => (),
        }
        i += 1;
    }
    if start < args.len() {
        out.push(args[start..].trim());
    }
    out
}

fn parse_ref(s: &str) -> Option<u32> {
    s.trim().strip_prefix('#')?.parse::<u32>().ok()
}

fn parse_ref_list(s: &str) -> Vec<u32> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    inner.split(',').filter_map(parse_ref).collect()
}

fn parse_point(entities: &BTreeMap<u32, (String, String)>, id: u32) -> Option<[f64; 3]> {
    let (kind, args) = entities.get(&id)?;
    if kind != "IFCCARTESIANPOINT" {
        return None;
    }
    let inner = args.trim().trim_start_matches('(').trim_end_matches(')');
    let mut coords = [0.0_f64; 3];
    for (idx, part) in inner.split(',').take(3).enumerate() {
        coords[idx] = part.trim().parse::<f64>().ok()?;
    }
    Some(coords)
}

fn parse_dir(entities: &BTreeMap<u32, (String, String)>, id: u32) -> Option<[f64; 3]> {
    let (kind, args) = entities.get(&id)?;
    if kind != "IFCDIRECTION" {
        return None;
    }
    let inner = args.trim().trim_start_matches('(').trim_end_matches(')');
    let mut coords = [0.0_f64; 3];
    for (idx, part) in inner.split(',').take(3).enumerate() {
        coords[idx] = part.trim().parse::<f64>().ok()?;
    }
    let len = (coords[0] * coords[0] + coords[1] * coords[1] + coords[2] * coords[2]).sqrt();
    if len > 1e-9 {
        Some([coords[0] / len, coords[1] / len, coords[2] / len])
    } else {
        None
    }
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm3(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-9 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [1.0, 0.0, 0.0]
    }
}

#[derive(Clone, Copy)]
struct Xform3 {
    x_axis: [f64; 3],
    y_axis: [f64; 3],
    z_axis: [f64; 3],
    origin: [f64; 3],
}

impl Xform3 {
    fn identity() -> Self {
        Self {
            x_axis: [1.0, 0.0, 0.0],
            y_axis: [0.0, 1.0, 0.0],
            z_axis: [0.0, 0.0, 1.0],
            origin: [0.0, 0.0, 0.0],
        }
    }

    fn apply(self, p: [f64; 3]) -> [f64; 3] {
        [
            self.origin[0] + self.x_axis[0] * p[0] + self.y_axis[0] * p[1] + self.z_axis[0] * p[2],
            self.origin[1] + self.x_axis[1] * p[0] + self.y_axis[1] * p[1] + self.z_axis[1] * p[2],
            self.origin[2] + self.x_axis[2] * p[0] + self.y_axis[2] * p[1] + self.z_axis[2] * p[2],
        ]
    }

    fn apply_dir(self, d: [f64; 3]) -> [f64; 3] {
        [
            self.x_axis[0] * d[0] + self.y_axis[0] * d[1] + self.z_axis[0] * d[2],
            self.x_axis[1] * d[0] + self.y_axis[1] * d[1] + self.z_axis[1] * d[2],
            self.x_axis[2] * d[0] + self.y_axis[2] * d[1] + self.z_axis[2] * d[2],
        ]
    }

    fn compose(self, child: Self) -> Self {
        Self {
            x_axis: self.apply_dir(child.x_axis),
            y_axis: self.apply_dir(child.y_axis),
            z_axis: self.apply_dir(child.z_axis),
            origin: self.apply(child.origin),
        }
    }
}

fn resolve_placement_transform(
    entities: &BTreeMap<u32, (String, String)>,
    id: u32,
    depth: usize,
) -> Xform3 {
    if depth > 16 {
        return Xform3::identity();
    }
    let Some((kind, args)) = entities.get(&id) else {
        return Xform3::identity();
    };
    if kind != "IFCLOCALPLACEMENT" {
        return Xform3::identity();
    }
    let parts = split_step_args(args);
    let parent = parts
        .first()
        .and_then(|s| parse_ref(s))
        .map(|pid| resolve_placement_transform(entities, pid, depth + 1))
        .unwrap_or_else(Xform3::identity);
    let local = parts
        .get(1)
        .and_then(|s| parse_ref(s))
        .and_then(|aid| entities.get(&aid))
        .map(|(k, a)| {
            let ap = split_step_args(a);
            let origin = ap
                .first()
                .and_then(|p| parse_ref(p))
                .and_then(|pid| parse_point(entities, pid))
                .unwrap_or([0.0; 3]);
            if k == "IFCAXIS2PLACEMENT3D" {
                let z = ap
                    .get(1)
                    .and_then(|p| parse_ref(p))
                    .and_then(|pid| parse_dir(entities, pid))
                    .unwrap_or([0.0, 0.0, 1.0]);
                let ref_dir = ap
                    .get(2)
                    .and_then(|p| parse_ref(p))
                    .and_then(|pid| parse_dir(entities, pid))
                    .unwrap_or([1.0, 0.0, 0.0]);
                let d = dot3(ref_dir, z);
                let x = norm3([
                    ref_dir[0] - d * z[0],
                    ref_dir[1] - d * z[1],
                    ref_dir[2] - d * z[2],
                ]);
                let y = norm3(cross3(z, x));
                Xform3 {
                    x_axis: x,
                    y_axis: y,
                    z_axis: z,
                    origin,
                }
            } else if k == "IFCAXIS2PLACEMENT2D" {
                let x = ap
                    .get(1)
                    .and_then(|p| parse_ref(p))
                    .and_then(|pid| parse_dir(entities, pid))
                    .unwrap_or([1.0, 0.0, 0.0]);
                let y = [-x[1], x[0], 0.0];
                Xform3 {
                    x_axis: x,
                    y_axis: y,
                    z_axis: [0.0, 0.0, 1.0],
                    origin,
                }
            } else {
                Xform3::identity()
            }
        })
        .unwrap_or_else(Xform3::identity);
    parent.compose(local)
}

fn parse_ifc_grid_lines(source: &[u8]) -> Vec<IfcGridLine> {
    let Ok(text) = std::str::from_utf8(source) else {
        return Vec::new();
    };
    let entities = parse_step_entities(text);
    let mut unit_scale = 1.0_f64;
    for (kind, args) in entities.values() {
        if kind == "IFCSIUNIT" && args.contains(".LENGTHUNIT.") && args.contains(".METRE.") {
            if args.contains(".MILLI.") {
                unit_scale = 0.001;
            } else if args.contains(".CENTI.") {
                unit_scale = 0.01;
            }
            break;
        }
    }
    let mut out = Vec::new();
    for (kind, args) in entities.values() {
        if kind != "IFCGRID" {
            continue;
        }
        let parts = split_step_args(args);
        let xf = parts
            .get(5)
            .and_then(|s| parse_ref(s))
            .map(|pid| resolve_placement_transform(&entities, pid, 0))
            .unwrap_or_else(Xform3::identity);
        for axes_idx in [7_usize, 8, 9] {
            let Some(axes_arg) = parts.get(axes_idx) else {
                continue;
            };
            for axis_id in parse_ref_list(axes_arg) {
                let Some((akind, aargs)) = entities.get(&axis_id) else {
                    continue;
                };
                if akind != "IFCGRIDAXIS" {
                    continue;
                }
                let ap = split_step_args(aargs);
                let tag = ap
                    .first()
                    .map(|s| s.trim().trim_matches('\'').to_owned())
                    .unwrap_or_default();
                let Some(curve_id) = ap.get(1).and_then(|s| parse_ref(s)) else {
                    continue;
                };
                let Some((ckind, cargs)) = entities.get(&curve_id) else {
                    continue;
                };
                let mut pts = Vec::new();
                if ckind == "IFCPOLYLINE" {
                    for pid in parse_ref_list(cargs) {
                        if let Some(p) = parse_point(&entities, pid) {
                            pts.push(p);
                        }
                    }
                }
                if pts.len() >= 2 {
                    let a = xf.apply(pts[0]);
                    let b = xf.apply(pts[pts.len() - 1]);
                    out.push(IfcGridLine {
                        tag,
                        start: [
                            (a[0] * unit_scale) as f32,
                            (a[1] * unit_scale) as f32,
                            (a[2] * unit_scale) as f32,
                        ],
                        end: [
                            (b[0] * unit_scale) as f32,
                            (b[1] * unit_scale) as f32,
                            (b[2] * unit_scale) as f32,
                        ],
                    });
                }
            }
        }
    }
    out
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
