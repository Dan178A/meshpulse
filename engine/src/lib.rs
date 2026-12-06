use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshStats {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub min_bounds: Vec3,
    pub max_bounds: Vec3,
}

/// Deduplica vértices idénticos dentro de una tolerancia espacial (weld) y remapea índices.
pub fn weld_vertices(vertices: &[Vec3], indices: &[u32], tolerance: f32) -> (Vec<Vec3>, Vec<u32>) {
    let inv_tol = if tolerance > 0.0 { 1.0 / tolerance } else { 1e6 };
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut unique: Vec<Vec3> = Vec::new();
    let mut remap: Vec<u32> = Vec::with_capacity(vertices.len());

    for v in vertices {
        let key = (
            (v.x * inv_tol).round() as i64,
            (v.y * inv_tol).round() as i64,
            (v.z * inv_tol).round() as i64,
        );
        if let Some(&idx) = map.get(&key) {
            remap.push(idx);
        } else {
            let new_idx = unique.len() as u32;
            unique.push(*v);
            map.insert(key, new_idx);
            remap.push(new_idx);
        }
    }

    let new_indices: Vec<u32> = indices.iter().map(|&i| remap[i as usize]).collect();
    (unique, new_indices)
}

#[cfg(test)]
mod tests {
    use super::{weld_vertices, Vec3};

    #[test]
    fn welds_duplicate_vertices_and_remaps_indices() {
        let verts = vec![
            Vec3 { x: 0.0, y: 0.0, z: 0.0 },
            Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            Vec3 { x: 0.0, y: 1.0, z: 0.0 },
            Vec3 { x: 0.0001, y: 0.0, z: 0.0 }, // duplicado dentro de tolerancia
        ];
        let indices = vec![0, 1, 2, 3, 1, 2];
        let (out_v, out_i) = weld_vertices(&verts, &indices, 0.001);
        assert_eq!(out_v.len(), 3);
        assert_eq!(out_i, vec![0, 1, 2, 0, 1, 2]);
    }
}
