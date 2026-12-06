<p align="center">
  <img src="./assets/banner.svg" alt="MeshPulse Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Three.js-3D_Viewport-A855F7?style=flat-square&logo=threedotjs&logoColor=0A0907" alt="Three.js" />
  <img src="https://img.shields.io/badge/Rust-WASM_Geometry-150F1D?style=flat-square&logo=rust&logoColor=A855F7" alt="Rust" />
  <img src="https://img.shields.io/badge/Nuxt-4_Vue_3-150F1D?style=flat-square&logo=nuxtdotjs&logoColor=A855F7" alt="Nuxt 4" />
</p>

---

### El problema
Quienes trabajan con **impresión 3D, escaneo 3D o assets WebGL** reciben modelos `.stl`, `.obj` o `.glb` llenos de vértices duplicados, normales invertidas y exceso de polígonos, obligándolos a abrir suites pesadas de escritorio solo para limpiar, simplificar o inspeccionar un objeto.

### Qué resuelve MeshPulse
**MeshPulse** es un **estudio 3D ligero en el navegador**: combina un visor interactivo en **Three.js (Nuxt 4)** con un **motor geométrico en Rust/WASM** que deduplica vértices (*weld*), repara normales, aplica suavizado Laplaciano, reduce polígonos y exporta la malla limpia.

---

## Arquitectura

```mermaid
flowchart LR
  OBJ[Modelo .STL / .OBJ / .PLY / .GLB] --> ENG[Rust Geometry Engine - WASM]
  ENG --> CLEAN[Weld Vértices + Normales + Suavizado + Decimación]
  CLEAN -->|Typed Buffers| THREE[Three.js Viewport en Nuxt 4]
  THREE -->|Modelado & Export| OUT[Malla 3D Optimizada]
```

### Capacidades clave
- **Visor 3D en Three.js:** Modos sólido, *wireframe*, inspección de normales y medición de *bounding box*.
- **Limpieza geométrica en Rust:** Deduplicación de vértices por tolerancia (`weld_vertices`) y eliminación de triángulos degenerados.
- **Modelado y optimización:** Suavizado Laplaciano y reducción de polígonos lista para web o impresión 3D.

---

## Estructura del proyecto

```text
meshpulse/
├─ engine/               # Motor geométrico en Rust (weld, smooth, decimate)
├─ web/                  # Visor y herramientas 3D en Nuxt 4 + Three.js
└─ assets/               # Identidad visual
```

## Inicio rápido

```bash
# 1. Ejecutar tests geométricos en Rust
cd engine && cargo test

# 2. Iniciar estudio 3D en Nuxt 4
cd web && pnpm install && pnpm dev
```
