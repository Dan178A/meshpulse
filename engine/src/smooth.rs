//! Suavizado Laplaciano sobre mallas indexadas.

use crate::math::Vec3;
use std::collections::{HashMap, HashSet};

/// Aplica suavizado Laplaciano `iterations` veces con factor `lambda`.
///
/// Cuando `preserve_boundary` es verdadero, los vértices pertenecientes a
/// aristas de frontera (usadas por un solo triángulo) permanecen inmóviles.
/// Cada iteración usa actualización de Jacobi para evitar sesgos por orden.
pub fn laplacian_smooth(
    positions: &[f32],
    indices: &[u32],
    iterations: u32,
    lambda: f32,
    preserve_boundary: bool,
) -> Vec<f32> {
    let vertex_count = positions.len() / 3;
    if vertex_count == 0 || iterations == 0 || !lambda.is_finite() || lambda == 0.0 {
        return positions.to_vec();
    }

    let mut neighbors: Vec<HashSet<u32>> = vec![HashSet::new(); vertex_count];
    let mut edge_use: HashMap<(u32, u32), u32> = HashMap::new();

    for triangle in indices.chunks_exact(3) {
        let corners = [triangle[0], triangle[1], triangle[2]];
        for i in 0..3 {
            let a = corners[i];
            let b = corners[(i + 1) % 3];
            if a == b {
                continue;
            }
            if let Some(slot) = neighbors.get_mut(a as usize) {
                slot.insert(b);
            }
            if let Some(slot) = neighbors.get_mut(b as usize) {
                slot.insert(a);
            }
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_use.entry(key).or_insert(0) += 1;
        }
    }

    let mut boundary = vec![false; vertex_count];
    if preserve_boundary {
        for (&(a, b), &uses) in &edge_use {
            if uses == 1 {
                if let Some(slot) = boundary.get_mut(a as usize) {
                    *slot = true;
                }
                if let Some(slot) = boundary.get_mut(b as usize) {
                    *slot = true;
                }
            }
        }
    }

    let mut current = positions.to_vec();
    let mut next = current.clone();

    for _ in 0..iterations {
        for vertex in 0..vertex_count {
            let offset = vertex * 3;
            let point = Vec3::new(current[offset], current[offset + 1], current[offset + 2]);
            let should_keep = boundary[vertex] || neighbors[vertex].is_empty();
            if should_keep {
                next[offset] = point.x;
                next[offset + 1] = point.y;
                next[offset + 2] = point.z;
                continue;
            }

            let mut average = Vec3::ZERO;
            for &neighbor in &neighbors[vertex] {
                let n = neighbor as usize * 3;
                average = average + Vec3::new(current[n], current[n + 1], current[n + 2]);
            }
            average = average.scale(1.0 / neighbors[vertex].len() as f32);
            let smoothed = point + (average - point).scale(lambda);
            next[offset] = smoothed.x;
            next[offset + 1] = smoothed.y;
            next[offset + 2] = smoothed.z;
        }
        std::mem::swap(&mut current, &mut next);
    }

    current
}

/// Energía de la malla: suma de longitudes de arista al cuadrado (sin duplicar).
pub fn edge_energy(positions: &[f32], indices: &[u32]) -> f64 {
    let mut edges: HashSet<(u32, u32)> = HashSet::new();
    for triangle in indices.chunks_exact(3) {
        let corners = [triangle[0], triangle[1], triangle[2]];
        for i in 0..3 {
            let a = corners[i];
            let b = corners[(i + 1) % 3];
            if a != b {
                edges.insert(if a < b { (a, b) } else { (b, a) });
            }
        }
    }

    let mut total = 0.0f64;
    for (a, b) in edges {
        let (a, b) = (a as usize * 3, b as usize * 3);
        let va = Vec3::new(positions[a], positions[a + 1], positions[a + 2]);
        let vb = Vec3::new(positions[b], positions[b + 1], positions[b + 2]);
        total += va.distance_squared(vb) as f64;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::{edge_energy, laplacian_smooth};
    use crate::math::Vec3;

    /// Rejilla plana con perturbaciones en el plano y frontera fija.
    fn perturbed_grid(size: usize) -> (Vec<f32>, Vec<u32>) {
        let mut positions = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let fx = x as f32 / (size - 1) as f32;
                let fy = y as f32 / (size - 1) as f32;
                let is_boundary = x == 0 || y == 0 || x + 1 == size || y + 1 == size;
                let jitter_x = if is_boundary {
                    0.0
                } else {
                    ((x * 13 + y * 7) % 5) as f32 * 0.012 - 0.024
                };
                let jitter_y = if is_boundary {
                    0.0
                } else {
                    ((x * 5 + y * 11) % 7) as f32 * 0.009 - 0.027
                };
                positions.extend_from_slice(&[fx + jitter_x, fy + jitter_y, 0.0]);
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
    fn smoothing_reduces_energy_without_moving_boundary() {
        let (positions, indices) = perturbed_grid(7);
        let smoothed = laplacian_smooth(&positions, &indices, 12, 0.5, true);
        assert_eq!(smoothed.len(), positions.len());

        let before = edge_energy(&positions, &indices);
        let after = edge_energy(&smoothed, &indices);
        assert!(after < before, "energía {after} no menor que {before}");

        let before_bounds = crate::math::Bounds::from_positions(&positions).unwrap();
        let after_bounds = crate::math::Bounds::from_positions(&smoothed).unwrap();
        assert!((before_bounds.min.x - after_bounds.min.x).abs() < 1.0e-6);
        assert!((before_bounds.max.x - after_bounds.max.x).abs() < 1.0e-6);
        assert!((before_bounds.min.y - after_bounds.min.y).abs() < 1.0e-6);
        assert!((before_bounds.max.y - after_bounds.max.y).abs() < 1.0e-6);
        assert!((before_bounds.min.z - after_bounds.min.z).abs() < 1.0e-6);
        assert!((before_bounds.max.z - after_bounds.max.z).abs() < 1.0e-6);
    }

    #[test]
    fn smoothing_moves_interior_vertices() {
        let (positions, indices) = perturbed_grid(7);
        let smoothed = laplacian_smooth(&positions, &indices, 4, 0.5, true);
        let center = (3 * 7 + 3) * 3;
        let moved = Vec3::new(
            smoothed[center] - positions[center],
            smoothed[center + 1] - positions[center + 1],
            smoothed[center + 2] - positions[center + 2],
        )
        .length();
        assert!(moved > 1.0e-4, "el vértice interior no se movió");
    }

    #[test]
    fn zero_iterations_returns_original() {
        let (positions, indices) = perturbed_grid(5);
        let smoothed = laplacian_smooth(&positions, &indices, 0, 0.5, true);
        assert_eq!(smoothed, positions);
    }
}
