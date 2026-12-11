//! Pruebas de integración geométricas del motor.

use meshpulse_engine::cube_triangle_soup;
use meshpulse_engine::decimate::decimate_to_target;
use meshpulse_engine::io::{
    export_obj, export_stl_ascii, export_stl_binary, import_glb, import_obj, import_ply, import_stl,
};
use meshpulse_engine::math::{Bounds, Vec3};
use meshpulse_engine::mesh::MeshBuffer;
use meshpulse_engine::smooth::{edge_energy, laplacian_smooth};
use meshpulse_engine::weld::weld_vertices;

fn assert_unit_normals(mesh: &MeshBuffer) {
    assert_eq!(mesh.normals.len(), mesh.positions.len());
    for normal in mesh.normals.chunks_exact(3) {
        let length = Vec3::new(normal[0], normal[1], normal[2]).length();
        assert!(
            (length - 1.0).abs() < 1.0e-4,
            "normal no unitaria: {length}"
        );
    }
}

fn assert_bounds(mesh: &MeshBuffer, min: [f32; 3], max: [f32; 3], epsilon: f32) {
    let bounds = mesh.bounds().expect("la malla debe tener caja");
    for (actual, expected) in [
        (bounds.min.x, min[0]),
        (bounds.min.y, min[1]),
        (bounds.min.z, min[2]),
        (bounds.max.x, max[0]),
        (bounds.max.y, max[1]),
        (bounds.max.z, max[2]),
    ] {
        assert!(
            (actual - expected).abs() <= epsilon,
            "caja {actual} != {expected}"
        );
    }
}

fn perturbed_grid(size: usize) -> (Vec<f32>, Vec<u32>) {
    let mut positions = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / (size - 1) as f32;
            let fy = y as f32 / (size - 1) as f32;
            let boundary = x == 0 || y == 0 || x + 1 == size || y + 1 == size;
            let jitter_x = if boundary {
                0.0
            } else {
                ((x * 7 + y * 3) % 5) as f32 * 0.01 - 0.02
            };
            let jitter_y = if boundary {
                0.0
            } else {
                ((x * 3 + y * 9) % 7) as f32 * 0.008 - 0.024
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

fn build_binary_ply() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(
        b"ply\nformat binary_little_endian 1.0\n\
          element vertex 4\nproperty float x\nproperty float y\nproperty float z\n\
          element face 2\nproperty list uchar int vertex_indices\nend_header\n",
    );
    let vertices = [
        [0.0f32, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 2.0, 0.0],
        [0.0, 2.0, 0.0],
    ];
    for vertex in vertices {
        for value in vertex {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.push(4);
    for index in [0i32, 1, 2, 3] {
        out.extend_from_slice(&index.to_le_bytes());
    }
    out.push(3);
    for index in [0i32, 2, 3] {
        out.extend_from_slice(&index.to_le_bytes());
    }
    out
}

fn build_glb() -> Vec<u8> {
    let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let indices: [u16; 3] = [0, 1, 2];
    let mut bin = Vec::new();
    for position in positions {
        for value in position {
            bin.extend_from_slice(&value.to_le_bytes());
        }
    }
    for index in indices {
        bin.extend_from_slice(&index.to_le_bytes());
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }

    let json = serde_json::json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 6 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
        ],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 1,
                "mode": 4
            }]
        }]
    });
    let mut json_bytes = serde_json::to_vec(&json).expect("JSON válido");
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }

    let total = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}

#[test]
fn weld_reduces_cube_from_24_to_8_vertices() {
    let mut cube = cube_triangle_soup();
    let removed = cube.weld(1.0e-5);
    assert_eq!(removed, 16);
    assert_eq!(cube.vertex_count(), 8);
    assert_eq!(cube.triangle_count(), 12);
    assert_bounds(&cube, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0], 1.0e-6);
    assert_unit_normals(&cube);
}

#[test]
fn welds_points_across_cell_boundaries() {
    let vertices = vec![
        Vec3::new(0.000_999_9, 0.0, 0.0),
        Vec3::new(0.001_000_1, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
    ];
    let (unique, indices) = weld_vertices(&vertices, &[0, 1, 2], 0.001);
    assert_eq!(unique.len(), 2);
    assert_eq!(indices, vec![0, 0, 1]);
}

#[test]
fn removes_degenerate_triangles_and_updates_stats() {
    let positions = vec![
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, // válido
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, // colineal
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, // repetido
    ];
    let mut mesh = MeshBuffer::from_parts(positions, vec![0, 1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
    assert_eq!(mesh.stats().degenerate_triangles, 2);
    let removed = mesh.remove_degenerate_triangles(1.0e-9);
    assert_eq!(removed, 2);
    assert_eq!(mesh.triangle_count(), 1);
    mesh.compact_vertices();
    assert_eq!(mesh.vertex_count(), 3);
}

#[test]
fn imports_binary_and_ascii_stl() {
    let cube = cube_triangle_soup();
    let binary = export_stl_binary(&cube);
    let imported_binary = import_stl(&binary).expect("STL binario válido");
    assert_eq!(imported_binary.triangle_count(), 12);
    assert_eq!(imported_binary.vertex_count(), 36);
    assert_bounds(
        &imported_binary,
        [-1.0, -1.0, -1.0],
        [1.0, 1.0, 1.0],
        1.0e-5,
    );

    let ascii = export_stl_ascii(&cube);
    let imported_ascii = import_stl(ascii.as_bytes()).expect("STL ASCII válido");
    assert_eq!(imported_ascii.triangle_count(), 12);
    assert_eq!(imported_ascii.vertex_count(), 36);
    assert_bounds(&imported_ascii, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0], 1.0e-5);
}

#[test]
fn imports_obj_with_quads_and_negative_indices() {
    let obj = b"# cuadrado\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf -4 -3 -2 -1\n";
    let mesh = import_obj(obj).expect("OBJ válido");
    assert_eq!(mesh.vertex_count(), 4);
    assert_eq!(mesh.triangle_count(), 2);
    assert_bounds(&mesh, [0.0, 0.0, 0.0], [1.0, 1.0, 0.0], 1.0e-6);
}

#[test]
fn imports_ascii_and_binary_ply() {
    let ascii = b"ply\nformat ascii 1.0\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\nelement face 2\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n2 0 0\n2 2 0\n0 2 0\n4 0 1 2 3\n3 0 2 3\n";
    let from_ascii = import_ply(ascii).expect("PLY ASCII válido");
    assert_eq!(from_ascii.vertex_count(), 4);
    assert_eq!(from_ascii.triangle_count(), 3);
    assert_bounds(&from_ascii, [0.0, 0.0, 0.0], [2.0, 2.0, 0.0], 1.0e-6);

    let binary = build_binary_ply();
    let from_binary = import_ply(&binary).expect("PLY binario válido");
    assert_eq!(from_binary.vertex_count(), 4);
    assert_eq!(from_binary.triangle_count(), 3);
    assert_bounds(&from_binary, [0.0, 0.0, 0.0], [2.0, 2.0, 0.0], 1.0e-6);
}

#[test]
fn imports_embedded_glb() {
    let glb = build_glb();
    let mesh = import_glb(&glb).expect("GLB válido");
    assert_eq!(mesh.vertex_count(), 3);
    assert_eq!(mesh.triangle_count(), 1);
    assert_bounds(&mesh, [0.0, 0.0, 0.0], [1.0, 1.0, 0.0], 1.0e-6);
    assert_unit_normals(&mesh);
}

#[test]
fn export_import_roundtrip_preserves_geometry() {
    let mut cube = cube_triangle_soup();
    cube.weld(1.0e-6);
    assert_eq!(cube.vertex_count(), 8);

    let binary = import_stl(&export_stl_binary(&cube)).expect("ida y vuelta binaria");
    assert_eq!(binary.triangle_count(), 12);
    assert_bounds(&binary, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0], 1.0e-5);

    let ascii = import_stl(export_stl_ascii(&cube).as_bytes()).expect("ida y vuelta ASCII");
    assert_eq!(ascii.triangle_count(), 12);
    assert_bounds(&ascii, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0], 1.0e-5);

    let obj = import_obj(export_obj(&cube).as_bytes()).expect("ida y vuelta OBJ");
    assert_eq!(obj.vertex_count(), 8);
    assert_eq!(obj.triangle_count(), 12);
    assert_bounds(&obj, [-1.0, -1.0, -1.0], [1.0, 1.0, 1.0], 1.0e-5);
}

#[test]
fn smoothing_reduces_energy_without_changing_bounding_box() {
    let (positions, indices) = perturbed_grid(9);
    let smoothed = laplacian_smooth(&positions, &indices, 10, 0.5, true);
    let before_energy = edge_energy(&positions, &indices);
    let after_energy = edge_energy(&smoothed, &indices);
    assert!(
        after_energy < before_energy,
        "energía no reducida: {after_energy} >= {before_energy}"
    );

    let before = Bounds::from_positions(&positions).unwrap();
    let after = Bounds::from_positions(&smoothed).unwrap();
    assert!((before.min.x - after.min.x).abs() < 1.0e-6);
    assert!((before.max.x - after.max.x).abs() < 1.0e-6);
    assert!((before.min.y - after.min.y).abs() < 1.0e-6);
    assert!((before.max.y - after.max.y).abs() < 1.0e-6);
    assert!((before.min.z - after.min.z).abs() < 1.0e-6);
    assert!((before.max.z - after.max.z).abs() < 1.0e-6);
}

#[test]
fn decimation_reduces_triangle_count() {
    let (positions, indices) = perturbed_grid(21);
    let (decimated_positions, decimated_indices) = decimate_to_target(&positions, &indices, 250);
    assert!(decimated_positions.len() / 3 < positions.len() / 3);
    assert!(decimated_indices.len() / 3 < indices.len() / 3);
    assert!(decimated_indices.len() / 3 <= 250);
    let before = Bounds::from_positions(&positions).unwrap();
    let after = Bounds::from_positions(&decimated_positions).unwrap();
    assert!((before.min.x - after.min.x).abs() <= before.size().x / 2.0);
    assert!((before.max.x - after.max.x).abs() <= before.size().x / 2.0);
}

#[test]
fn repairs_normals_after_inverted_faces() {
    let mut cube = cube_triangle_soup();
    cube.weld(1.0e-6);
    // Invierte dos triángulos completos.
    for triangle in [4usize, 7] {
        cube.indices.swap(triangle * 3 + 1, triangle * 3 + 2);
    }
    cube.repair_orientation();
    assert_eq!(cube.triangle_count(), 12);
    assert_unit_normals(&cube);

    let center = cube.bounds().unwrap().center();
    for triangle in cube.indices.chunks_exact(3) {
        let a = cube.vertex(triangle[0]).unwrap();
        let b = cube.vertex(triangle[1]).unwrap();
        let c = cube.vertex(triangle[2]).unwrap();
        let normal = (b - a).cross(c - a);
        let centroid = (a + b + c).scale(1.0 / 3.0);
        assert!(normal.dot(centroid - center) > 0.0);
    }
}

#[test]
fn rejects_truncated_inputs() {
    assert!(import_stl(&[0u8; 40]).is_err());
    assert!(import_obj(b"v 0 0\n").is_err());
    assert!(import_ply(b"no es ply").is_err());
    assert!(import_glb(b"glTF").is_err());
}
