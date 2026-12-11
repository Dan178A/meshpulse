//! Cálculo de normales ponderadas por área y reparación de orientación.

use crate::math::Vec3;
use std::collections::HashMap;

/// Recalcula normales por vértice acumulando las normales de cara (producto
/// vectorial, proporcional al área). El resultado es un buffer plano.
pub fn recompute_normals(positions: &[f32], indices: &[u32]) -> Vec<f32> {
    let vertex_count = positions.len() / 3;
    let mut accum = vec![Vec3::ZERO; vertex_count];

    for triangle in indices.chunks_exact(3) {
        let (a, b, c) = (triangle[0], triangle[1], triangle[2]);
        let (Some(va), Some(vb), Some(vc)) = (
            position_at(positions, a),
            position_at(positions, b),
            position_at(positions, c),
        ) else {
            continue;
        };
        let face_normal = (vb - va).cross(vc - va);
        if let Some(slot) = accum.get_mut(a as usize) {
            *slot = *slot + face_normal;
        }
        if let Some(slot) = accum.get_mut(b as usize) {
            *slot = *slot + face_normal;
        }
        if let Some(slot) = accum.get_mut(c as usize) {
            *slot = *slot + face_normal;
        }
    }

    let mut normals = Vec::with_capacity(vertex_count * 3);
    for normal in accum {
        let unit = normal.normalize().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        normals.extend_from_slice(&[unit.x, unit.y, unit.z]);
    }
    normals
}

/// Hace coherente la orientación de los triángulos conectados y, en componentes
/// cerradas, la voltea hacia el exterior usando el volumen con signo.
pub fn repair_orientation(positions: &[f32], indices: &[u32]) -> Vec<u32> {
    let triangle_count = indices.len() / 3;
    if triangle_count == 0 {
        return Vec::new();
    }

    // Aristas no dirigidas: (triángulo, sentido) donde +1 significa que la
    // arista va del índice menor al mayor.
    let mut edges: HashMap<(u32, u32), Vec<(usize, i8)>> = HashMap::new();
    for (triangle_index, triangle) in indices.chunks_exact(3).enumerate() {
        let corners = [triangle[0], triangle[1], triangle[2]];
        for i in 0..3 {
            let a = corners[i];
            let b = corners[(i + 1) % 3];
            if a == b {
                continue;
            }
            let (key, direction) = if a < b { ((a, b), 1i8) } else { ((b, a), -1i8) };
            edges
                .entry(key)
                .or_default()
                .push((triangle_index, direction));
        }
    }

    let mut adjacency: Vec<Vec<(usize, bool)>> = vec![Vec::new(); triangle_count];
    let mut closed = vec![true; triangle_count];
    for faces in edges.values() {
        if faces.len() == 2 {
            let (first, first_direction) = faces[0];
            let (second, second_direction) = faces[1];
            let needs_different_flip = first_direction == second_direction;
            adjacency[first].push((second, needs_different_flip));
            adjacency[second].push((first, needs_different_flip));
        } else {
            for &(face, _) in faces {
                closed[face] = false;
            }
        }
    }

    let mut flip = vec![false; triangle_count];
    let mut visited = vec![false; triangle_count];
    let mut components: Vec<Vec<usize>> = Vec::new();

    for start in 0..triangle_count {
        if visited[start] {
            continue;
        }
        let mut component = Vec::new();
        let mut queue = vec![start];
        visited[start] = true;
        while let Some(current) = queue.pop() {
            component.push(current);
            for &(neighbor, needs_different_flip) in &adjacency[current] {
                if !visited[neighbor] {
                    visited[neighbor] = true;
                    flip[neighbor] = flip[current] ^ needs_different_flip;
                    queue.push(neighbor);
                }
            }
        }
        components.push(component);
    }

    for component in &components {
        let is_closed = component.iter().all(|&face| closed[face]);
        if !is_closed {
            continue;
        }
        let volume = signed_volume(positions, indices, component, &flip);
        if volume < 0.0 {
            for &face in component {
                flip[face] = !flip[face];
            }
        }
    }

    let mut oriented = Vec::with_capacity(indices.len());
    for (triangle_index, triangle) in indices.chunks_exact(3).enumerate() {
        if flip[triangle_index] {
            oriented.extend_from_slice(&[triangle[0], triangle[2], triangle[1]]);
        } else {
            oriented.extend_from_slice(triangle);
        }
    }
    oriented
}

fn signed_volume(positions: &[f32], indices: &[u32], component: &[usize], flip: &[bool]) -> f64 {
    let mut volume = 0.0f64;
    for &triangle_index in component {
        let triangle = &indices[triangle_index * 3..triangle_index * 3 + 3];
        let (a, b, c) = if flip[triangle_index] {
            (triangle[0], triangle[2], triangle[1])
        } else {
            (triangle[0], triangle[1], triangle[2])
        };
        let (Some(va), Some(vb), Some(vc)) = (
            position_at(positions, a),
            position_at(positions, b),
            position_at(positions, c),
        ) else {
            continue;
        };
        volume += va.dot(vb.cross(vc)) as f64 / 6.0;
    }
    volume
}

fn position_at(positions: &[f32], index: u32) -> Option<Vec3> {
    let offset = (index as usize).checked_mul(3)?;
    let chunk = positions.get(offset..offset + 3)?;
    Some(Vec3::new(chunk[0], chunk[1], chunk[2]))
}

#[cfg(test)]
mod tests {
    use super::{recompute_normals, repair_orientation};
    use crate::math::Vec3;

    fn cube() -> (Vec<f32>, Vec<u32>) {
        let vertices = [
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ];
        let indices = vec![
            0, 2, 1, 0, 3, 2, // -Z
            4, 5, 6, 4, 6, 7, // +Z
            0, 1, 5, 0, 5, 4, // -Y
            3, 6, 2, 3, 7, 6, // +Y
            0, 4, 7, 0, 7, 3, // -X
            1, 2, 6, 1, 6, 5, // +X
        ];
        let mut positions = Vec::new();
        for vertex in vertices {
            positions.extend_from_slice(&[vertex.x, vertex.y, vertex.z]);
        }
        (positions, indices)
    }

    #[test]
    fn normals_are_unit_length() {
        let (positions, indices) = cube();
        let normals = recompute_normals(&positions, &indices);
        assert_eq!(normals.len(), positions.len());
        for chunk in normals.chunks_exact(3) {
            let length = Vec3::new(chunk[0], chunk[1], chunk[2]).length();
            assert!((length - 1.0).abs() < 1.0e-5, "longitud {length}");
        }
    }

    #[test]
    fn repairs_flipped_triangles_to_outward_orientation() {
        let (positions, mut indices) = cube();
        // Voltea dos caras completas (6 triángulos) para simular un STL roto.
        for triangle_index in [2usize, 3, 8, 9] {
            indices.swap(triangle_index * 3 + 1, triangle_index * 3 + 2);
        }
        let repaired = repair_orientation(&positions, &indices);
        let normals = recompute_normals(&positions, &repaired);
        for triangle in repaired.chunks_exact(3) {
            let a = Vec3::new(
                positions[triangle[0] as usize * 3],
                positions[triangle[0] as usize * 3 + 1],
                positions[triangle[0] as usize * 3 + 2],
            );
            let b = Vec3::new(
                positions[triangle[1] as usize * 3],
                positions[triangle[1] as usize * 3 + 1],
                positions[triangle[1] as usize * 3 + 2],
            );
            let c = Vec3::new(
                positions[triangle[2] as usize * 3],
                positions[triangle[2] as usize * 3 + 1],
                positions[triangle[2] as usize * 3 + 2],
            );
            let face = (b - a).cross(c - a);
            let centroid = (a + b + c).scale(1.0 / 3.0);
            assert!(face.dot(centroid) > 0.0, "cara apuntando hacia dentro");
        }
        // Las normales por vértice también deben apuntar hacia fuera.
        for vertex in 0..8 {
            let normal = Vec3::new(
                normals[vertex * 3],
                normals[vertex * 3 + 1],
                normals[vertex * 3 + 2],
            );
            let position = Vec3::new(
                positions[vertex * 3],
                positions[vertex * 3 + 1],
                positions[vertex * 3 + 2],
            );
            assert!(normal.dot(position) > 0.0);
        }
    }

    #[test]
    fn orientation_repair_is_idempotent_for_outward_cube() {
        let (positions, indices) = cube();
        let repaired = repair_orientation(&positions, &indices);
        assert_eq!(repaired, indices);
    }
}
