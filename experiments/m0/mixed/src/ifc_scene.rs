//! Converts validated IFC triangles into the same native CPU model type as GLB.
use std::{collections::BTreeMap, fs, io::Read, path::Path, sync::Arc};
use three_d_asset::{
    Geometry, Indices, Mat4, Model, PbrMaterial, Positions, Primitive, Srgba, TriMesh, vec3,
};

const MAX_SOURCE: u64 = 64 * 1024 * 1024;

pub(super) struct IfcScene {
    pub model: Model,
    pub parts_by_entity: BTreeMap<u32, Vec<usize>>,
    pub entities: BTreeMap<u32, IfcEntity>,
    pub bounds_by_entity: BTreeMap<u32, Bounds3>,
    pub globals: BTreeMap<u32, String>,
    pub grid_lines: Vec<cai_m0_ifc::IfcGridLine>,
    pub triangles: usize,
    pub center: [f32; 3],
    pub radius: f32,
}

pub(super) struct IfcEntity {
    pub ifc_type: String,
    pub name: Option<String>,
    pub global_id: Option<String>,
    pub properties: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds3 {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds3 {
    fn new(point: [f32; 3]) -> Self {
        Self {
            min: point,
            max: point,
        }
    }

    fn include(&mut self, point: [f32; 3]) {
        for axis in 0..3 {
            self.min[axis] = self.min[axis].min(point[axis]);
            self.max[axis] = self.max[axis].max(point[axis]);
        }
    }

    pub(super) fn corners(self) -> [[f32; 3]; 8] {
        std::array::from_fn(|index| {
            [
                if index & 1 == 0 {
                    self.min[0]
                } else {
                    self.max[0]
                },
                if index & 2 == 0 {
                    self.min[1]
                } else {
                    self.max[1]
                },
                if index & 4 == 0 {
                    self.min[2]
                } else {
                    self.max[2]
                },
            ]
        })
    }
}

pub(super) fn load(path: &Path) -> Result<IfcScene, Box<dyn std::error::Error>> {
    if !path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("ifc"))
        || !fs::symlink_metadata(path)?.is_file()
    {
        return Err("Select a regular IFC file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_SOURCE + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SOURCE {
        return Err("IFC source exceeds the preview limit".into());
    }
    let geometry = cai_m0_ifc::load_geometry(&bytes)?;
    let mut model = Model {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        geometries: Vec::new(),
        materials: Vec::new(),
    };
    let mut globals = BTreeMap::new();
    let mut entities = BTreeMap::new();
    let mut bounds_by_entity = BTreeMap::new();
    let mut materials_by_color = BTreeMap::new();
    let mut triangles = 0;
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for item in geometry.meshes {
        let id = item.express_id;
        if let Some(global) = &item.global_id {
            if globals.get(&id).is_some_and(|saved| saved != global) {
                return Err("Conflicting IFC occurrence identities".into());
            }
            globals.insert(id, global.clone());
        }
        let entity = entities.entry(id).or_insert_with(|| IfcEntity {
            ifc_type: item.ifc_type.clone(),
            name: item.name.clone(),
            global_id: item.global_id.clone(),
            properties: BTreeMap::new(),
        });
        if entity.ifc_type != item.ifc_type {
            return Err("Conflicting IFC occurrence types".into());
        }
        if let Some(global) = &item.global_id {
            entity.global_id = Some(global.clone());
        }
        if let Some(name) = item.name {
            if entity
                .name
                .as_ref()
                .is_some_and(|existing| existing != &name)
            {
                return Err("Conflicting IFC occurrence names".into());
            }
            entity.name = Some(name);
        }
        if let Some(properties) = item.properties {
            for (name, value) in properties {
                if entity
                    .properties
                    .get(&name)
                    .is_some_and(|existing| existing != &value)
                {
                    return Err("Conflicting IFC occurrence properties".into());
                }
                entity.properties.insert(name, value);
            }
        }
        triangles += item.indices.len() / 3;
        for xyz in item.positions.chunks_exact(3) {
            let point = [xyz[0], xyz[1], xyz[2]];
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
            bounds_by_entity
                .entry(id)
                .and_modify(|bounds: &mut Bounds3| bounds.include(point))
                .or_insert_with(|| Bounds3::new(point));
        }
        if item.color.iter().any(|value| !value.is_finite()) {
            return Err("Invalid IFC material color".into());
        }
        let rgba = item
            .color
            .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
        let material_index = if let Some(index) = materials_by_color.get(&rgba) {
            *index
        } else {
            let index = model.materials.len();
            let mut material = PbrMaterial::default();
            material.albedo = Srgba::new(rgba[0], rgba[1], rgba[2], rgba[3]);
            model.materials.push(material);
            materials_by_color.insert(rgba, index);
            index
        };
        let indices = if item.indices.iter().all(|&index| index <= u16::MAX as u32) {
            Indices::U16(item.indices.into_iter().map(|index| index as u16).collect())
        } else {
            Indices::U32(item.indices)
        };
        let mesh = TriMesh {
            positions: Positions::F32(
                item.positions
                    .chunks_exact(3)
                    .map(|p| vec3(p[0], p[1], p[2]))
                    .collect(),
            ),
            indices,
            ..TriMesh::default()
        };
        model.geometries.push(Primitive {
            name: entities
                .get(&id)
                .and_then(|entity| entity.name.as_ref())
                .map_or_else(
                    || format!("{} #{id}", entities[&id].ifc_type),
                    |name| format!("{}: {name} (#{id})", entities[&id].ifc_type),
                ),
            transformation: Mat4::from_scale(1.0),
            animations: Vec::new(),
            geometry: Geometry::Triangles(mesh),
            material_index: Some(material_index),
        });
    }
    let center = std::array::from_fn(|axis| min[axis] * 0.5 + max[axis] * 0.5);
    let max_half_extent = (0..3)
        .map(|axis| max[axis] * 0.5 - min[axis] * 0.5)
        .fold(0.0_f32, f32::max);
    let radius = (max_half_extent * 3_f32.sqrt()).max(0.01);
    if !radius.is_finite() || radius > 1.0e8 || center.iter().any(|v| v.abs() > 1.0e8) {
        return Err("IFC coordinates exceed this viewport envelope".into());
    }
    Ok(IfcScene {
        model,
        parts_by_entity: geometry.mesh_parts_by_entity,
        entities,
        bounds_by_entity,
        globals,
        grid_lines: geometry.grid_lines,
        triangles,
        center,
        radius,
    })
}

#[derive(Clone)]
pub(super) struct Visibility(Arc<Vec<bool>>);
impl Visibility {
    pub fn new(parts: usize) -> Self {
        Self(Arc::new(vec![true; parts]))
    }
    pub fn shown(&self, parts: &[usize]) -> bool {
        parts
            .iter()
            .all(|&i| self.0.get(i).copied().unwrap_or(false))
    }
    pub fn any_shown(&self, parts: &[usize]) -> bool {
        parts
            .iter()
            .any(|&i| self.0.get(i).copied().unwrap_or(false))
    }
    pub fn set(&mut self, parts: &[usize], shown: bool) {
        for &i in parts {
            if let Some(value) = Arc::make_mut(&mut self.0).get_mut(i) {
                *value = shown;
            }
        }
    }
    pub fn show_all(&mut self) {
        Arc::make_mut(&mut self.0).fill(true);
    }
    pub fn snapshot(&self) -> Arc<Vec<bool>> {
        Arc::clone(&self.0)
    }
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
        assert_eq!(scene.entities[&30].ifc_type, "IfcDuctSegment");
        assert_eq!(scene.entities[&30].name.as_deref(), Some("Duct-01"));
        assert_eq!(
            scene.entities[&30].global_id.as_deref(),
            Some("0000000000000000000002")
        );
        assert!(scene.bounds_by_entity[&30].min[0] < scene.bounds_by_entity[&30].max[0]);
        assert!(
            scene
                .model
                .geometries
                .iter()
                .all(|part| part.material_index.is_some())
        );
        let center = |parts: &[usize]| {
            let mut low = [f32::INFINITY; 3];
            let mut high = [f32::NEG_INFINITY; 3];
            for &part in parts {
                let Geometry::Triangles(mesh) = &scene.model.geometries[part].geometry else {
                    panic!("expected triangles");
                };
                let Positions::F32(points) = &mesh.positions else {
                    panic!("expected f32 positions");
                };
                for point in points {
                    for axis in 0..3 {
                        low[axis] = low[axis].min(point[axis]);
                        high[axis] = high[axis].max(point[axis]);
                    }
                }
            }
            std::array::from_fn::<_, 3, _>(|axis| (low[axis] + high[axis]) * 0.5)
        };
        let offset = center(a)
            .into_iter()
            .zip(center(b))
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            .sqrt();
        assert!(
            (offset - 4.0).abs() < 1e-3,
            "expected distinct 4m placements, got {offset}"
        );
        assert_eq!(scene.globals[&30], "0000000000000000000002");
        assert_eq!(scene.globals[&31], "0000000000000000000003");
        let mut view = Visibility::new(scene.model.geometries.len());
        let other = Visibility::new(scene.model.geometries.len());
        view.set(a, false);
        assert!(!view.shown(a));
        assert!(!view.any_shown(a));
        assert!(view.shown(b));
        assert!(view.any_shown(b));
        assert!(other.shown(a) && other.shown(b));
        view.show_all();
        assert!(view.shown(a) && view.shown(b));
        assert_eq!(fs::read(path).unwrap(), before);
    }
}
