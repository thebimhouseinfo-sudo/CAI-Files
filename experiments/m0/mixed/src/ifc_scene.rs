//! Converts validated IFC triangles into the same native CPU model type as GLB.
use std::{collections::BTreeMap, fs, io::Read, path::Path};
use three_d_asset::{vec3, Geometry, Indices, Mat4, Model, Positions, Primitive, TriMesh};

const MAX_SOURCE: u64 = 64 * 1024 * 1024;

pub(super) struct IfcScene {
    pub model: Model,
    pub parts_by_entity: BTreeMap<u32, Vec<usize>>,
    pub globals: BTreeMap<u32, String>,
    pub triangles: usize,
    pub center: [f32; 3],
    pub radius: f32,
}

pub(super) fn load(path: &Path) -> Result<IfcScene, Box<dyn std::error::Error>> {
    if !path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("ifc"))
        || !fs::symlink_metadata(path)?.is_file() {
        return Err("Select a regular IFC file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX_SOURCE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SOURCE { return Err("IFC source exceeds the preview limit".into()); }
    let geometry = cai_m0_ifc::load_geometry(&bytes)?;
    let mut model = Model { name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(), geometries: Vec::new(), materials: Vec::new() };
    let mut globals = BTreeMap::new();
    let mut triangles = 0;
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for item in geometry.meshes {
        let id = item.express_id;
        if let Some(global) = item.global_id {
            if globals.get(&id).is_some_and(|saved| saved != &global) { return Err("Conflicting IFC occurrence identities".into()); }
            globals.insert(id, global);
        }
        triangles += item.indices.len() / 3;
        for xyz in item.positions.chunks_exact(3) {
            for axis in 0..3 { min[axis] = min[axis].min(xyz[axis]); max[axis] = max[axis].max(xyz[axis]); }
        }
        let mesh = TriMesh { positions: Positions::F32(item.positions.chunks_exact(3)
                .map(|p| vec3(p[0],p[1],p[2])).collect()),
            indices: Indices::U32(item.indices),
            ..TriMesh::default() };
        model.geometries.push(Primitive {
            name: format!("#{id}"), transformation: Mat4::from_scale(1.0), animations: Vec::new(),
            geometry: Geometry::Triangles(mesh), material_index: None,
        });
    }
    let center = std::array::from_fn(|axis| min[axis] * 0.5 + max[axis] * 0.5);
    let max_half_extent = (0..3).map(|axis| max[axis] * 0.5 - min[axis] * 0.5).fold(0.0_f32, f32::max);
    let radius = (max_half_extent * 3_f32.sqrt()).max(0.01);
    if !radius.is_finite() || radius > 1.0e8 || center.iter().any(|v| v.abs() > 1.0e8) {
        return Err("IFC coordinates exceed this viewport envelope".into());
    }
    Ok(IfcScene { model, parts_by_entity: geometry.mesh_parts_by_entity, globals, triangles, center, radius })
}

#[derive(Clone)]
pub(super) struct Visibility(Vec<bool>);
impl Visibility {
    pub fn new(parts: usize) -> Self { Self(vec![true; parts]) }
    pub fn shown(&self, parts: &[usize]) -> bool {
        parts.iter().all(|&i| self.0.get(i).copied().unwrap_or(false))
    }
    pub fn set(&mut self, parts: &[usize], shown: bool) {
        for &i in parts { if let Some(value) = self.0.get_mut(i) { *value = shown; } }
    }
    pub fn show_all(&mut self) { self.0.fill(true); }
    pub fn snapshot(&self) -> Vec<bool> { self.0.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_occurrences_of_shared_geometry_hide_independently_by_view() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ifc/fixtures/shared-ducts.ifc");
        let before = fs::read(&path).unwrap();
        let scene = load(&path).expect("shared shape, two placements");
        let a = &scene.parts_by_entity[&30];
        let b = &scene.parts_by_entity[&31];
        assert!(!a.is_empty() && !b.is_empty());
        assert!(a.iter().all(|part| !b.contains(part)));
        let center = |parts: &[usize]| {
            let mut low = [f32::INFINITY; 3];
            let mut high = [f32::NEG_INFINITY; 3];
            for &part in parts {
                let Geometry::Triangles(mesh) = &scene.model.geometries[part].geometry else { panic!("expected triangles"); };
                let Positions::F32(points) = &mesh.positions else { panic!("expected f32 positions"); };
                for point in points {
                    for axis in 0..3 { low[axis] = low[axis].min(point[axis]); high[axis] = high[axis].max(point[axis]); }
                }
            }
            std::array::from_fn::<_,3,_>(|axis| (low[axis] + high[axis]) * 0.5)
        };
        let offset = center(a).into_iter().zip(center(b)).map(|(a,b)| (a-b).powi(2)).sum::<f32>().sqrt();
        assert!((offset - 4.0).abs() < 1e-3, "expected distinct 4m placements, got {offset}");
        assert_eq!(scene.globals[&30], "0000000000000000000002");
        assert_eq!(scene.globals[&31], "0000000000000000000003");
        let mut view = Visibility::new(scene.model.geometries.len());
        let other = Visibility::new(scene.model.geometries.len());
        view.set(a, false);
        assert!(!view.shown(a));
        assert!(view.shown(b));
        assert!(other.shown(a) && other.shown(b));
        view.show_all();
        assert!(view.shown(a) && view.shown(b));
        assert_eq!(fs::read(path).unwrap(), before);
    }
}
