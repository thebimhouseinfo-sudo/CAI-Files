#[cfg(test)]
mod tests {
    use ifc_lite_processing::{process, ProcessingRequest};

    #[test]
    fn authored_duct_extrusion_produces_mesh_with_source_identity() {
        let bytes = include_bytes!("../fixtures/duct.ifc");
        let started = std::time::Instant::now();
        let result = process(bytes, &ProcessingRequest::full_pass(), &mut ());
        let meshes: Vec<_> = result.meshes.iter()
            .filter(|mesh| mesh.express_id == 30)
            .collect();
        assert!(!meshes.is_empty(), "no actual duct mesh: {}", result.meshes.len());
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut triangles = 0;
        for mesh in meshes {
            assert_eq!(mesh.global_id.as_deref(), Some("0000000000000000000002"));
            assert!(!mesh.indices.is_empty());
            assert_eq!(mesh.indices.len() % 3, 0);
            assert_eq!(mesh.positions.len() % 3, 0);
            assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.positions.len() / 3));
            for vertex in mesh.positions.chunks_exact(3) {
                for axis in 0..3 {
                    assert!(vertex[axis].is_finite());
                    min[axis] = min[axis].min(vertex[axis]);
                    max[axis] = max[axis].max(vertex[axis]);
                }
            }
            triangles += mesh.indices.len() / 3;
        }
        let mut dimensions = [max[0]-min[0], max[1]-min[1], max[2]-min[2]];
        dimensions.sort_by(f32::total_cmp);
        for (actual, expected) in dimensions.into_iter().zip([0.5, 1.0, 2.0]) {
            assert!((actual-expected).abs() < 0.01, "mesh dimension {actual} vs {expected}");
        }
        assert!(triangles >= 12);
        println!("duct mesh: triangles={triangles}, dimensions={dimensions:?}, time={:?}", started.elapsed());
    }
}
