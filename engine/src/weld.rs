//! Deduplicación espacial de vértices y limpieza de triángulos.

use crate::math::Vec3;
use std::collections::HashMap;

/// Clave de celda usada por el hash espacial.
type Cell = (i64, i64, i64);

fn cell_coord(value: f32, cell_size: f32) -> i64 {
    let scaled = (value / cell_size).floor();
    if scaled.is_finite() {
        scaled as i64
    } else {
        0
    }
}

/// Deduplica vértices dentro una tolerancia euclídea y remapea los índices.
///
/// Usa un hash espacial con celdas del tamaño de la tolerancia y busca en las
/// 27 celdas vecinas, de modo que dos puntos separados por menos de
/// `tolerance` se fusionan aunque caigan en celdas contiguas distintas.
/// Con `tolerance <= 0` se comparan los bits de los flotantes (igualdad exacta).
pub fn weld_vertices(vertices: &[Vec3], indices: &[u32], tolerance: f32) -> (Vec<Vec3>, Vec<u32>) {
    if vertices.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let mut unique: Vec<Vec3> = Vec::with_capacity(vertices.len());
    let mut remap: Vec<u32> = Vec::with_capacity(vertices.len());

    if tolerance.is_nan() || tolerance <= 0.0 {
        let mut exact: HashMap<(u32, u32, u32), u32> = HashMap::new();
        for vertex in vertices {
            let key = if vertex.is_finite() {
                (
                    canonical_bits(vertex.x),
                    canonical_bits(vertex.y),
                    canonical_bits(vertex.z),
                )
            } else {
                // Los valores no finitos nunca deben fusionarse entre sí.
                let next = unique.len() as u32;
                unique.push(*vertex);
                remap.push(next);
                continue;
            };
            if let Some(&index) = exact.get(&key) {
                remap.push(index);
            } else {
                let index = unique.len() as u32;
                unique.push(*vertex);
                exact.insert(key, index);
                remap.push(index);
            }
        }
        return (unique, remap_indices(indices, &remap));
    }

    let tolerance_squared = tolerance * tolerance;
    let mut cells: HashMap<Cell, Vec<u32>> = HashMap::new();

    for vertex in vertices {
        if !vertex.is_finite() {
            let index = unique.len() as u32;
            unique.push(*vertex);
            remap.push(index);
            continue;
        }

        let base = (
            cell_coord(vertex.x, tolerance),
            cell_coord(vertex.y, tolerance),
            cell_coord(vertex.z, tolerance),
        );

        let mut match_index: Option<u32> = None;
        'search: for dx in -1i64..=1 {
            for dy in -1i64..=1 {
                for dz in -1i64..=1 {
                    let key = (
                        base.0.saturating_add(dx),
                        base.1.saturating_add(dy),
                        base.2.saturating_add(dz),
                    );
                    if let Some(candidates) = cells.get(&key) {
                        for &candidate in candidates {
                            if unique[candidate as usize].distance_squared(*vertex)
                                <= tolerance_squared
                            {
                                match_index = Some(candidate);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }

        match match_index {
            Some(index) => remap.push(index),
            None => {
                let index = unique.len() as u32;
                unique.push(*vertex);
                cells.entry(base).or_default().push(index);
                remap.push(index);
            }
        }
    }

    (unique, remap_indices(indices, &remap))
}

fn canonical_bits(value: f32) -> u32 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    normalized.to_bits()
}

fn remap_indices(indices: &[u32], remap: &[u32]) -> Vec<u32> {
    indices
        .iter()
        .map(|&index| remap.get(index as usize).copied().unwrap_or(index))
        .collect()
}

/// Elimina triángulos con índices repetidos o con producto vectorial menor que
/// `epsilon` (dos veces el área).
pub fn remove_degenerate_triangles(positions: &[f32], indices: &[u32], epsilon: f32) -> Vec<u32> {
    let epsilon_squared = epsilon.max(0.0) * epsilon.max(0.0);
    let mut cleaned = Vec::with_capacity(indices.len());

    for triangle in indices.chunks_exact(3) {
        let (a, b, c) = (triangle[0], triangle[1], triangle[2]);
        if a == b || b == c || a == c {
            continue;
        }
        let (Some(va), Some(vb), Some(vc)) = (
            position_at(positions, a),
            position_at(positions, b),
            position_at(positions, c),
        ) else {
            continue;
        };
        let normal = (vb - va).cross(vc - va);
        if normal.length_squared() > epsilon_squared {
            cleaned.extend_from_slice(triangle);
        }
    }

    cleaned
}

/// Cuenta triángulos degenerados con el mismo criterio que
/// [`remove_degenerate_triangles`].
pub fn count_degenerate_triangles(positions: &[f32], indices: &[u32], epsilon: f32) -> usize {
    let epsilon_squared = epsilon.max(0.0) * epsilon.max(0.0);
    indices
        .chunks_exact(3)
        .filter(|triangle| {
            let (a, b, c) = (triangle[0], triangle[1], triangle[2]);
            if a == b || b == c || a == c {
                return true;
            }
            match (
                position_at(positions, a),
                position_at(positions, b),
                position_at(positions, c),
            ) {
                (Some(va), Some(vb), Some(vc)) => {
                    (vb - va).cross(vc - va).length_squared() <= epsilon_squared
                }
                _ => true,
            }
        })
        .count()
}

/// Reindexa la malla conservando únicamente los vértices referenciados.
pub fn compact_vertices(positions: &[f32], indices: &[u32]) -> (Vec<f32>, Vec<u32>) {
    let vertex_count = positions.len() / 3;
    let mut used = vec![false; vertex_count];
    for &index in indices {
        if let Some(slot) = used.get_mut(index as usize) {
            *slot = true;
        }
    }

    let mut new_index = vec![u32::MAX; vertex_count];
    let mut compacted = Vec::with_capacity(vertex_count * 3);
    let mut next = 0u32;
    for (index, is_used) in used.iter().enumerate() {
        if *is_used {
            new_index[index] = next;
            let offset = index * 3;
            compacted.extend_from_slice(&positions[offset..offset + 3]);
            next += 1;
        }
    }

    let remapped = indices
        .iter()
        .map(|&index| {
            let mapped = new_index.get(index as usize).copied().unwrap_or(u32::MAX);
            if mapped == u32::MAX {
                index
            } else {
                mapped
            }
        })
        .collect();

    (compacted, remapped)
}

fn position_at(positions: &[f32], index: u32) -> Option<Vec3> {
    let offset = (index as usize).checked_mul(3)?;
    let chunk = positions.get(offset..offset + 3)?;
    Some(Vec3::new(chunk[0], chunk[1], chunk[2]))
}

#[cfg(test)]
mod tests {
    use super::{
        compact_vertices, count_degenerate_triangles, remove_degenerate_triangles, weld_vertices,
    };
    use crate::math::Vec3;

    #[test]
    fn welds_duplicate_vertices_and_remaps_indices() {
        let verts = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0001, 0.0, 0.0),
        ];
        let indices = vec![0, 1, 2, 3, 1, 2];
        let (out_v, out_i) = weld_vertices(&verts, &indices, 0.001);
        assert_eq!(out_v.len(), 3);
        assert_eq!(out_i, vec![0, 1, 2, 0, 1, 2]);
    }

    #[test]
    fn welds_points_across_cell_boundaries() {
        // Ambos puntos caen en celdas distintas (floor 0 y floor 1) pero
        // están separados por 0.0002, muy por debajo de la tolerancia.
        let verts = vec![
            Vec3::new(0.000_999_9, 0.0, 0.0),
            Vec3::new(0.001_000_1, 0.0, 0.0),
        ];
        let (out_v, out_i) = weld_vertices(&verts, &[0, 1, 1], 0.001);
        assert_eq!(out_v.len(), 1);
        assert_eq!(out_i, vec![0, 0, 0]);
    }

    #[test]
    fn does_not_weld_points_beyond_tolerance() {
        let verts = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.002, 0.0, 0.0)];
        let (out_v, _) = weld_vertices(&verts, &[0, 1, 0], 0.001);
        assert_eq!(out_v.len(), 2);
    }

    #[test]
    fn exact_weld_handles_signed_zero() {
        let verts = vec![Vec3::new(-0.0, 0.0, 0.0), Vec3::new(0.0, -0.0, 0.0)];
        let (out_v, out_i) = weld_vertices(&verts, &[0, 1, 0], 0.0);
        assert_eq!(out_v.len(), 1);
        assert_eq!(out_i, vec![0, 0, 0]);
    }

    #[test]
    fn removes_collinear_and_repeated_triangles() {
        let positions = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let indices = [0, 1, 2, 0, 1, 3, 0, 0, 1];
        let cleaned = remove_degenerate_triangles(&positions, &indices, 1.0e-9);
        assert_eq!(cleaned, vec![0, 1, 3]);
        assert_eq!(count_degenerate_triangles(&positions, &indices, 1.0e-9), 2);
    }

    #[test]
    fn compaction_drops_unused_vertices() {
        let positions = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 99.0, 99.0, 99.0];
        let (compacted, indices) = compact_vertices(&positions, &[0, 1, 1]);
        assert_eq!(compacted, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(indices, vec![0, 1, 1]);
    }
}
