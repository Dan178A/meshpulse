//! Puente WebAssembly del motor geométrico.
//!
//! Expone buffers planos tipados (`Float32Array` / `Uint32Array`) sin JSON.

use crate::io;
use crate::mesh::MeshBuffer;
use wasm_bindgen::prelude::*;

/// Malla mutable expuesta a JavaScript.
#[wasm_bindgen]
pub struct WasmMesh {
    inner: MeshBuffer,
}

#[wasm_bindgen]
impl WasmMesh {
    /// Crea una malla vacía.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: MeshBuffer::new(),
        }
    }

    /// Construye una malla desde buffers planos ya validados.
    #[wasm_bindgen(js_name = fromRaw)]
    pub fn from_raw(positions: Vec<f32>, indices: Vec<u32>) -> Result<WasmMesh, JsError> {
        MeshBuffer::from_parts(positions, indices)
            .map(|inner| Self { inner })
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Importa un STL binario o ASCII.
    #[wasm_bindgen(js_name = fromStl)]
    pub fn from_stl(bytes: &[u8]) -> Result<WasmMesh, JsError> {
        io::import_stl(bytes)
            .map(|inner| Self { inner })
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Importa un OBJ de texto.
    #[wasm_bindgen(js_name = fromObj)]
    pub fn from_obj(bytes: &[u8]) -> Result<WasmMesh, JsError> {
        io::import_obj(bytes)
            .map(|inner| Self { inner })
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Importa un PLY ASCII o binario little-endian.
    #[wasm_bindgen(js_name = fromPly)]
    pub fn from_ply(bytes: &[u8]) -> Result<WasmMesh, JsError> {
        io::import_ply(bytes)
            .map(|inner| Self { inner })
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Importa un GLB con buffer binario embebido.
    #[wasm_bindgen(js_name = fromGlb)]
    pub fn from_glb(bytes: &[u8]) -> Result<WasmMesh, JsError> {
        io::import_glb(bytes)
            .map(|inner| Self { inner })
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Posiciones planas (`xyzxyz...`).
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.inner.positions.clone()
    }

    /// Índices planos de triángulos.
    #[wasm_bindgen(getter)]
    pub fn indices(&self) -> Vec<u32> {
        self.inner.indices.clone()
    }

    /// Normales por vértice (`xyzxyz...`).
    #[wasm_bindgen(getter)]
    pub fn normals(&self) -> Vec<f32> {
        self.inner.normals.clone()
    }

    /// Número de vértices.
    #[wasm_bindgen(getter, js_name = vertexCount)]
    pub fn vertex_count(&self) -> u32 {
        self.inner.vertex_count() as u32
    }

    /// Número de triángulos.
    #[wasm_bindgen(getter, js_name = triangleCount)]
    pub fn triangle_count(&self) -> u32 {
        self.inner.triangle_count() as u32
    }

    /// Número de triángulos degenerados.
    #[wasm_bindgen(getter, js_name = degenerateTriangles)]
    pub fn degenerate_triangles(&self) -> u32 {
        self.inner.stats().degenerate_triangles as u32
    }

    /// Caja envolvente como `[minX, minY, minZ, maxX, maxY, maxZ]` o vacía.
    #[wasm_bindgen(getter)]
    pub fn bounds(&self) -> Vec<f32> {
        self.inner
            .bounds()
            .map(|bounds| {
                vec![
                    bounds.min.x,
                    bounds.min.y,
                    bounds.min.z,
                    bounds.max.x,
                    bounds.max.y,
                    bounds.max.z,
                ]
            })
            .unwrap_or_default()
    }

    /// Limpieza completa: weld, eliminación de degenerados, compactación,
    /// reparación de orientación y recálculo de normales.
    ///
    /// Devuelve la cantidad de vértices eliminados.
    pub fn clean(&mut self, tolerance: f32, degenerate_epsilon: f32) -> u32 {
        let before = self.inner.vertex_count();
        self.inner.weld(tolerance);
        self.inner
            .remove_degenerate_triangles(degenerate_epsilon.max(0.0));
        self.inner.compact_vertices();
        self.inner.repair_orientation();
        (before - self.inner.vertex_count()) as u32
    }

    /// Deduplica vértices por tolerancia.
    pub fn weld(&mut self, tolerance: f32) -> u32 {
        self.inner.weld(tolerance) as u32
    }

    /// Elimina triángulos degenerados con el umbral indicado.
    #[wasm_bindgen(js_name = removeDegenerate)]
    pub fn remove_degenerate(&mut self, epsilon: f32) -> u32 {
        let removed = self.inner.remove_degenerate_triangles(epsilon.max(0.0));
        self.inner.compact_vertices();
        self.inner.recompute_normals();
        removed as u32
    }

    /// Recalcula las normales ponderadas por área.
    #[wasm_bindgen(js_name = recomputeNormals)]
    pub fn recompute_normals(&mut self) {
        self.inner.recompute_normals();
    }

    /// Repara la orientación de las caras y recalcula normales.
    #[wasm_bindgen(js_name = repairOrientation)]
    pub fn repair_orientation(&mut self) {
        self.inner.repair_orientation();
    }

    /// Suavizado Laplaciano configurable.
    pub fn smooth(&mut self, iterations: u32, lambda: f32, preserve_boundary: bool) {
        self.inner.smooth(iterations, lambda, preserve_boundary);
    }

    /// Decimación por rejilla hasta el objetivo de triángulos.
    pub fn decimate(&mut self, target_triangles: u32) -> u32 {
        self.inner.decimate(target_triangles) as u32
    }

    /// Exporta a STL binario.
    #[wasm_bindgen(js_name = exportStlBinary)]
    pub fn export_stl_binary(&self) -> Vec<u8> {
        io::export_stl_binary(&self.inner)
    }

    /// Exporta a STL ASCII.
    #[wasm_bindgen(js_name = exportStlAscii)]
    pub fn export_stl_ascii(&self) -> String {
        io::export_stl_ascii(&self.inner)
    }

    /// Exporta a OBJ.
    #[wasm_bindgen(js_name = exportObj)]
    pub fn export_obj(&self) -> String {
        io::export_obj(&self.inner)
    }
}

impl Default for WasmMesh {
    fn default() -> Self {
        Self::new()
    }
}
