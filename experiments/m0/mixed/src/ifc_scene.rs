//! Converts validated IFC triangles into the same native CPU model type as GLB.
use std::{collections::BTreeMap, fs, io::Read, path::Path};
use three_d_asset::{vec3, Geometry, Indices, Mat4, Model, Positions, Primitive, TriMesh};

const MAX_SOURCE: u64 = 64 * 1024 * 1024;

pub(super) struct IfcScene {
    pub model: Model,
    pub parts_by_entity: BTreeMap<u32, Vec<usize>>,
    pub globals: BTreeMap<u32, String>,
    pub triangles: usize,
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
    for item in geometry.meshes {
        let id = item.express_id;
        if let Some(global) = item.global_id {
            if globals.get(&id).is_some_and(|saved| saved != &global) { return Err("Conflicting IFC occurrence identities".into()); }
            globals.insert(id, global);
        }
        triangles += item.indices.len() / 3;
        let mesh = TriMesh { positions: Positions::F32(item.positions.chunks_exact(3)
                .map(|p| vec3(p[0],p[1],p[2])).collect()),
            indices: Indices::U32(item.indices),
            ..TriMesh::default() };
        model.geometries.push(Primitive {
            name: format!("#{id}"), transformation: Mat4::from_scale(1.0), animations: Vec::new(),
            geometry: Geometry::Triangles(mesh), material_index: None,
        });
    }
    Ok(IfcScene { model, parts_by_entity: geometry.mesh_parts_by_entity, globals, triangles })
}
