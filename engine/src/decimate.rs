//! Decimación por agrupamiento en una rejilla regular (vertex clustering).

use crate::math::{Bounds, Vec3};
use crate::weld::compact_vertices;
use std::collections::{HashMap, HashSet};

/// Reduce la malla agrupando vértices en `resolution` celdas por eje.
///
/// Cada celda se representa por el promedio de sus vértices. Los triángulos
/// cuyos vértices caen en la misma celda se descartan y las caras duplicadas se
/// eliminan. `resolution` se limita al rango `1..=64`.
pub fn decimate_grid(positions: &[f32], indices: &[u32], resolution: u32) -> (Vec<f32>, Vec<u32>) {
    if positions.len() < 3 || indices.is_empty() {
        return (positions.to_vec(), indices.to_vec());
    }
    let resolution = resolution.clamp(1, 64);
    let Some(bounds) = Bounds::from_positions(positions) else {
        return (positions.to_vec(), indices.to_vec());
    };
    let size = bounds.size();
    let axis_cells = |extent: f32| -> f32 {
        if extent <= f32::EPSILON {
            1.0
        } else {
            resolution as f32
        }
    };
    let (cells_x, cells_y, cells_z) = (axis_cells(size.x), axis_cells(size.y), axis_cells(size.z));

    let cell_of = |point: Vec3| -> (u32, u32, u32) {
        let axis = |value: f32, min: f32, extent: f32, cells: f32| -> u32 {
            if extent <= f32::EPSILON || cells <= 1.0 {
                0
            } else {
                let normalized = ((value - min) / extent).clamp(0.0, 1.0);
                ((normalized * cells).floor() as u32).min(cells as u32 - 1)
            }
        };
        (
            axis(point.x, bounds.min.x, size.x, cells_x),
            axis(point.y, bounds.min.y, size.y, cells_y),
            axis(point.z, bounds.min.z, size.z, cells_z),
        )
    };

    let mut cell_index: HashMap<(u32, u32, u32), u32> = HashMap::new();
    let mut sums: Vec<Vec3> = Vec::new();
    let mut counts: Vec<u32> = Vec::new();
    let mut vertex_to_cell: Vec<u32> = Vec::with_capacity(positions.len() / 3);

    for chunk in positions.chunks_exact(3) {
        let point = Vec3::new(chunk[0], chunk[1], chunk[2]);
        let key = cell_of(point);
        let index = *cell_index.entry(key).or_insert_with(|| {
            let index = sums.len() as u32;
            sums.push(Vec3::ZERO);
            counts.push(0);
            index
        });
        sums[index as usize] = sums[index as usize] + point;
        counts[index as usize] += 1;
        vertex_to_cell.push(index);
    }

    let mut cluster_positions = Vec::with_capacity(sums.len() * 3);
    for (sum, count) in sums.iter().zip(counts.iter()) {
        let average = sum.scale(1.0 / *count as f32);
        cluster_positions.extend_from_slice(&[average.x, average.y, average.z]);
    }

    let mut seen_faces: HashSet<(u32, u32, u32)> = HashSet::new();
    let mut cluster_indices = Vec::new();
    for triangle in indices.chunks_exact(3) {
        let mapped = [
            vertex_to_cell
                .get(triangle[0] as usize)
                .copied()
                .unwrap_or(triangle[0]),
            vertex_to_cell
                .get(triangle[1] as usize)
                .copied()
                .unwrap_or(triangle[1]),
            vertex_to_cell
                .get(triangle[2] as usize)
                .copied()
                .unwrap_or(triangle[2]),
        ];
        if mapped[0] == mapped[1] || mapped[1] == mapped[2] || mapped[0] == mapped[2] {
            continue;
        }
        let mut sorted = mapped;
        sorted.sort_unstable();
        if seen_faces.insert((sorted[0], sorted[1], sorted[2])) {
            cluster_indices.extend_from_slice(&mapped);
        }
    }

    compact_vertices(&cluster_positions, &cluster_indices)
}

/// Busca una resolución de rejilla cuyo conteo de triángulos no supere
/// `target_triangles` y sea lo más cercano posible al objetivo.
pub fn decimate_to_target(
    positions: &[f32],
    indices: &[u32],
    target_triangles: u32,
) -> (Vec<f32>, Vec<u32>) {
    let current_triangles = indices.len() / 3;
    if current_triangles == 0
        || target_triangles == 0
        || current_triangles as u32 <= target_triangles
    {
        return (positions.to_vec(), indices.to_vec());
    }

    let mut best: Option<(Vec<f32>, Vec<u32>)> = None;
    for resolution in 2..=64u32 {
        let candidate = decimate_grid(positions, indices, resolution);
        let triangles = candidate.1.len() / 3;
        if triangles as u32 <= target_triangles
            && triangles > 0
            && best
                .as_ref()
                .is_none_or(|(_, best_indices)| triangles > best_indices.len() / 3)
        {
            best = Some(candidate);
        }
    }

    // Si ninguna resolución alcanza el objetivo sin vaciar la malla, se
    // conserva la geometría original en lugar de devolver un resultado vacío.
    best.unwrap_or_else(|| (positions.to_vec(), indices.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::{decimate_grid, decimate_to_target};
    use crate::math::Bounds;

    fn grid(size: usize) -> (Vec<f32>, Vec<u32>) {
        let mut positions = Vec::new();
        for y in 0..size {
            for x in 0..size {
                positions.extend_from_slice(&[
                    x as f32 / (size - 1) as f32,
                    y as f32 / (size - 1) as f32,
                    ((x as f32 * 0.7).sin() + (y as f32 * 0.9).cos()) * 0.02,
                ]);
            }
        }
        let mut indices = Vec::new();
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let a = (y * size + x) as u32;
                let b = a + 1;
                let c = a + size as u32;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, d, a, d, c]);
            }
        }
        (positions, indices)
    }

    #[test]
    fn grid_clustering_reduces_geometry() {
        let (positions, indices) = grid(21);
        let (out_positions, out_indices) = decimate_grid(&positions, &indices, 5);
        assert!(out_positions.len() / 3 < positions.len() / 3);
        assert!(out_indices.len() / 3 < indices.len() / 3);
        assert!(out_indices.len().is_multiple_of(3));

        let before = Bounds::from_positions(&positions).unwrap();
        let after = Bounds::from_positions(&out_positions).unwrap();
        let cell = before.size().x / 5.0;
        assert!((before.min.x - after.min.x).abs() <= cell);
        assert!((before.max.x - after.max.x).abs() <= cell);
        assert!((before.min.y - after.min.y).abs() <= cell);
        assert!((before.max.y - after.max.y).abs() <= cell);
    }

    #[test]
    fn target_search_respects_budget() {
        let (positions, indices) = grid(21);
        let target = 200u32;
        let (_, out_indices) = decimate_to_target(&positions, &indices, target);
        let triangles = out_indices.len() / 3;
        assert!(triangles > 0);
        assert!(triangles as u32 <= target);
    }

    #[test]
    fn unreachable_target_preserves_original_geometry() {
        let cube = crate::cube_triangle_soup();
        let (out_positions, out_indices) = decimate_to_target(&cube.positions, &cube.indices, 6);
        assert_eq!(out_positions, cube.positions);
        assert_eq!(out_indices, cube.indices);
    }

    #[test]
    fn leaves_mesh_untouched_when_target_is_larger() {
        let (positions, indices) = grid(5);
        let (_, out_indices) = decimate_to_target(&positions, &indices, 10_000);
        assert_eq!(out_indices, indices);
    }
}
