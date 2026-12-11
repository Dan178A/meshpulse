//! MeshPulse Engine: limpieza, suavizado y decimación de mallas 3D.
//!
//! El motor trabaja con buffers planos de `f32` / `u32` para inyectarse
//! directamente en `THREE.BufferGeometry`. La feature `wasm` activa el puente
//! `wasm-bindgen`; sin ella el crate se usa como biblioteca nativa.

pub mod decimate;
pub mod io;
pub mod math;
pub mod mesh;
pub mod normals;
pub mod smooth;
pub mod weld;

#[cfg(feature = "wasm")]
mod wasm_api;

pub use io::{
    export_obj, export_stl_ascii, export_stl_binary, import_glb, import_obj, import_ply,
    import_stl, ImportError,
};
pub use math::{Bounds, Vec3};
pub use mesh::{MeshBuffer, MeshError, MeshStats};

#[cfg(feature = "wasm")]
pub use wasm_api::WasmMesh;

/// Genera un cubo unitario como triángulos independientes.
///
/// Se usa en pruebas y en verificaciones de humo del puente WASM; cada cara
/// tiene sus propios vértices (24 vértices, 12 triángulos) para simular un STL
/// típico antes de la deduplicación.
pub fn cube_triangle_soup() -> MeshBuffer {
    let corners = [
        [-1.0f32, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    let faces: [[usize; 4]; 6] = [
        [0, 3, 2, 1], // -Z
        [4, 5, 6, 7], // +Z
        [0, 1, 5, 4], // -Y
        [3, 7, 6, 2], // +Y
        [0, 4, 7, 3], // -X
        [1, 2, 6, 5], // +X
    ];

    let mut positions = Vec::with_capacity(24 * 3);
    let mut indices = Vec::with_capacity(12 * 3);
    for (face_index, face) in faces.iter().enumerate() {
        let base = (face_index * 4) as u32;
        for &corner in face {
            positions.extend_from_slice(&corners[corner]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    MeshBuffer::from_parts(positions, indices).expect("el cubo de prueba es válido")
}

#[cfg(test)]
mod tests {
    use super::cube_triangle_soup;

    #[test]
    fn cube_fixture_has_duplicated_vertices() {
        let cube = cube_triangle_soup();
        assert_eq!(cube.vertex_count(), 24);
        assert_eq!(cube.triangle_count(), 12);
        assert!(cube.is_valid());
    }
}
