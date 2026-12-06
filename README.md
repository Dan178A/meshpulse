<p align="center">
  <img src="./assets/banner.svg" alt="MeshPulse Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-Numeric_Engine-A855F7?style=flat-square&logo=rust&logoColor=0A0907" alt="Rust" />
  <img src="https://img.shields.io/badge/Nuxt-4_Vue_3-150F1D?style=flat-square&logo=nuxtdotjs&logoColor=A855F7" alt="Nuxt 4" />
  <img src="https://img.shields.io/badge/ECharts-5_Heatmaps-150F1D?style=flat-square&logo=apacheecharts&logoColor=A855F7" alt="ECharts" />
</p>

---

### El problema
Archivos masivos de topografía, LiDAR, telemetría térmica o escaneo 3D suelen venir llenos de huecos (`NaN`) que bloquean hojas de cálculo o scripts lentos acoplados a interfaces de escritorio heredadas.

### Qué resuelve MeshPulse
**MeshPulse** separa el cálculo intensivo en un **motor puro en Rust** (compilable a servidor o **WebAssembly**) que limpia matrices, interpola huecos bajo un límite configurable (`max_gap`) y extrae cortes transversales instantáneos hacia **Nuxt 4 + ECharts**.

---

## Arquitectura

```mermaid
flowchart LR
  CSV[CSV / Parquet Masivo] --> ENG[Rust Engine]
  ENG --> CLEAN[Limpieza e Interpolación de NaN]
  CLEAN --> SLICE[Extractor de Cortes + Downsampling]
  SLICE -->|JSON / WASM| UI[Nuxt 4 + ECharts HeatMap & Profile]
```

### Capacidades clave
- **Cero bloqueo de UI:** El procesamiento numérico corre en Rust nativo o WASM fuera del hilo principal de render.
- **Interpolación controlada:** Repara huecos pequeños sin inventar datos sobre brechas grandes (`max_gap`).
- **Cortes instantáneos:** Consulta perfiles horizontales y verticales sobre mapas de calor interactivos.

---

## Estructura del proyecto

```text
meshpulse/
├─ engine/               # Librería Rust: interpolación de NaN y extracción de cortes
├─ web/                  # Mapas de calor y perfiles en Nuxt 4 + ECharts
└─ assets/               # Identidad visual
```

## Inicio rápido

```bash
# 1. Ejecutar tests unitarios del motor Rust
cd engine && cargo test

# 2. Iniciar Frontend Nuxt 4
cd web && pnpm install && pnpm dev
```
