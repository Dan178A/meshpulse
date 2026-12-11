//! Estructura de malla indexada con buffers planos listos para GPU.

use crate::math::{Bounds, Vec3};
use std::fmt;

/// Error de validación de una malla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshError {
    PositionsNotMultipleOfThree(usize),
    IndicesNotMultipleOfThree(usize),
    IndexOutOfRange { index: u32, vertex_count: usize },
    EmptyMesh,
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PositionsNotMultipleOfThree(len) => {
                write!(
                    f,
                    "las posiciones deben ser múltiplos de 3 (recibido {len})"
                )
            }
            Self::IndicesNotMultipleOfThree(len) => {
                write!(f, "los índices deben ser múltiplos de 3 (recibido {len})")
            }
            Self::IndexOutOfRange {
                index,
                vertex_count,
            } => write!(
                f,
                "índice {index} fuera de rango para {vertex_count} vértices"
            ),
            Self::EmptyMesh => write!(f, "la malla no contiene triángulos"),
        }
    }
}

impl std::error::Error for MeshError {}

/// Estadísticas descriptivas de una malla.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshStats {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub degenerate_triangles: usize,
    pub bounds: Option<Bounds>,
}

/// Malla indexada con posiciones `f32`, índices `u32` y normales `f32`.
///
/// Todos los buffers son planos (`xyzxyz...`) para inyectarse directamente en
/// `THREE.BufferGeometry` sin transformaciones intermedias.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshBuffer {
    pub positions: Vec<f32>,
    pub indices: Vec<u32>,
    pub normals: Vec<f32>,
}

impl MeshBuffer {
    /// Crea una malla vacía.
    pub fn new() -> Self {
        Self::default()
    }

    /// Valida y construye una malla a partir de posiciones e índices.
    pub fn from_parts(positions: Vec<f32>, indices: Vec<u32>) -> Result<Self, MeshError> {
        if !positions.len().is_multiple_of(3) {
            return Err(MeshError::PositionsNotMultipleOfThree(positions.len()));
        }
        if !indices.len().is_multiple_of(3) {
            return Err(MeshError::IndicesNotMultipleOfThree(indices.len()));
        }

        let vertex_count = positions.len() / 3;
        for &index in &indices {
            if index as usize >= vertex_count {
                return Err(MeshError::IndexOutOfRange {
                    index,
                    vertex_count,
                });
            }
        }

        let mut mesh = Self {
            positions,
            indices,
            normals: Vec::new(),
        };
        mesh.recompute_normals();
        Ok(mesh)
    }

    /// Construye una malla desde una lista de vértices e índices.
    pub fn from_triangles(vertices: &[Vec3], indices: &[u32]) -> Result<Self, MeshError> {
        let mut positions = Vec::with_capacity(vertices.len() * 3);
        for vertex in vertices {
            positions.extend_from_slice(&[vertex.x, vertex.y, vertex.z]);
        }
        Self::from_parts(positions, indices.to_vec())
    }

    /// Número de vértices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len() / 3
    }

    /// Número de triángulos.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Reconstruye las normales ponderadas por área.
    pub fn recompute_normals(&mut self) {
        self.normals = crate::normals::recompute_normals(&self.positions, &self.indices);
    }

    /// Caja envolvente de la malla.
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::from_positions(&self.positions)
    }

    /// Vértice `index` como `Vec3`.
    pub fn vertex(&self, index: u32) -> Option<Vec3> {
        let offset = (index as usize).checked_mul(3)?;
        let chunk = self.positions.get(offset..offset + 3)?;
        Some(Vec3::new(chunk[0], chunk[1], chunk[2]))
    }

    /// Recolecta los vértices en formato `Vec3`.
    pub fn vertices(&self) -> Vec<Vec3> {
        self.positions
            .chunks_exact(3)
            .map(|chunk| Vec3::new(chunk[0], chunk[1], chunk[2]))
            .collect()
    }

    /// Elimina triángulos con índices repetidos o área despreciable.
    ///
    /// `epsilon` se compara contra la longitud del producto vectorial
    /// (dos veces el área del triángulo).
    pub fn remove_degenerate_triangles(&mut self, epsilon: f32) -> usize {
        let before = self.triangle_count();
        self.indices =
            crate::weld::remove_degenerate_triangles(&self.positions, &self.indices, epsilon);
        before - self.triangle_count()
    }

    /// Reindexa para descartar vértices no referenciados.
    pub fn compact_vertices(&mut self) -> usize {
        let before = self.vertex_count();
        let (positions, indices) = crate::weld::compact_vertices(&self.positions, &self.indices);
        self.positions = positions;
        self.indices = indices;
        if self.normals.len() == before * 3 {
            self.recompute_normals();
        } else {
            self.normals.clear();
        }
        before - self.vertex_count()
    }

    /// Deduplica vértices por tolerancia y compacta la malla.
    ///
    /// Devuelve cuántos vértices se eliminaron.
    pub fn weld(&mut self, tolerance: f32) -> usize {
        let before = self.vertex_count();
        let vertices = self.vertices();
        let (unique, indices) = crate::weld::weld_vertices(&vertices, &self.indices, tolerance);
        let mut positions = Vec::with_capacity(unique.len() * 3);
        for vertex in unique {
            positions.extend_from_slice(&[vertex.x, vertex.y, vertex.z]);
        }
        self.positions = positions;
        self.indices = indices;
        self.compact_vertices();
        self.recompute_normals();
        before - self.vertex_count()
    }

    /// Repara la orientación de las caras y recalcula las normales.
    pub fn repair_orientation(&mut self) {
        self.indices = crate::normals::repair_orientation(&self.positions, &self.indices);
        self.recompute_normals();
    }

    /// Suavizado Laplaciano con opción de preservar la frontera.
    pub fn smooth(&mut self, iterations: u32, lambda: f32, preserve_boundary: bool) {
        self.positions = crate::smooth::laplacian_smooth(
            &self.positions,
            &self.indices,
            iterations,
            lambda,
            preserve_boundary,
        );
        self.recompute_normals();
    }

    /// Decima por agrupamiento de rejilla hasta acercarse al objetivo.
    ///
    /// Devuelve cuántos triángulos se eliminaron.
    pub fn decimate(&mut self, target_triangles: u32) -> usize {
        let before = self.triangle_count();
        let (positions, indices) =
            crate::decimate::decimate_to_target(&self.positions, &self.indices, target_triangles);
        self.positions = positions;
        self.indices = indices;
        self.compact_vertices();
        self.recompute_normals();
        before.saturating_sub(self.triangle_count())
    }

    /// Estadísticas actuales de la malla.
    pub fn stats(&self) -> MeshStats {
        MeshStats {
            vertex_count: self.vertex_count(),
            triangle_count: self.triangle_count(),
            degenerate_triangles: crate::weld::count_degenerate_triangles(
                &self.positions,
                &self.indices,
                1.0e-12,
            ),
            bounds: self.bounds(),
        }
    }

    /// Comprueba que todos los buffers son coherentes.
    pub fn is_valid(&self) -> bool {
        self.positions.len().is_multiple_of(3)
            && self.indices.len().is_multiple_of(3)
            && self
                .indices
                .iter()
                .all(|&index| (index as usize) < self.vertex_count())
            && (self.normals.is_empty() || self.normals.len() == self.positions.len())
    }
}

#[cfg(test)]
mod tests {
    use super::{MeshBuffer, MeshError};

    #[test]
    fn from_parts_rejects_out_of_range_indices() {
        let error = MeshBuffer::from_parts(vec![0.0; 9], vec![0, 1, 9]).unwrap_err();
        assert_eq!(
            error,
            MeshError::IndexOutOfRange {
                index: 9,
                vertex_count: 3
            }
        );
    }

    #[test]
    fn stats_report_triangle_and_vertex_counts() {
        let mesh = MeshBuffer::from_parts(
            vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            vec![0, 1, 2],
        )
        .unwrap();
        let stats = mesh.stats();
        assert_eq!(stats.vertex_count, 3);
        assert_eq!(stats.triangle_count, 1);
        assert_eq!(stats.degenerate_triangles, 0);
        let bounds = stats.bounds.expect("debe tener caja");
        assert_eq!(bounds.max.x, 1.0);
    }
}
