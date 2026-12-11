<p align="center">
  <img src="./assets/banner.svg" alt="MeshPulse Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Three.js-3D_Viewport-A855F7?style=flat-square&logo=threedotjs&logoColor=0A0907" alt="Three.js" />
  <img src="https://img.shields.io/badge/Rust-WASM_Geometry-150F1D?style=flat-square&logo=rust&logoColor=A855F7" alt="Rust" />
  <img src="https://img.shields.io/badge/Nuxt-4_Vue_3-150F1D?style=flat-square&logo=nuxtdotjs&logoColor=A855F7" alt="Nuxt 4" />
  <a href="https://github.com/Dan178A/meshpulse/actions/workflows/ci.yml"><img src="https://github.com/Dan178A/meshpulse/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
</p>

---

### El problema

Quienes trabajan con **impresión 3D, escaneo 3D o assets WebGL** reciben modelos STL, OBJ, PLY o GLB llenos de vértices duplicados, normales invertidas y exceso de polígonos, y terminan abriendo suites pesadas de escritorio solo para limpiar, simplificar o inspeccionar un objeto.

### Qué resuelve MeshPulse

**MeshPulse** es un **estudio 3D ligero en el navegador**: combina un visor interactivo en **Three.js (Nuxt 4)** con un **motor geométrico en Rust compilado a WebAssembly**. La malla se importa, se inspecciona, se limpia, se suaviza, se decima y se exporta **sin subir el archivo a ningún servidor**.

- **Cálculo geométrico en Rust:** deduplicación de vértices, eliminación de triángulos degenerados, normales ponderadas por área, reparación de orientación, suavizado Laplaciano y decimación por rejilla viven en `engine/`.
- **Buffers directos:** el puente WASM entrega `Float32Array` / `Uint32Array` listos para `THREE.BufferGeometry`, sin serialización JSON.
- **Visor interactivo:** cámara con OrbitControls, arrastrar y soltar, selector de archivo, modos sólido / wireframe / normales, inspector de estadísticas y descarga de la malla procesada.

---

## Operaciones implementadas

| Operación | Detalle |
| --- | --- |
| **Weld / soldadura** | Hash espacial con celdas del tamaño de la tolerancia y búsqueda en las 27 celdas vecinas. Fusiona puntos separados por menos de la tolerancia aunque caigan en celdas contiguas y remapea los índices. |
| **Triángulos degenerados** | Descarta caras con índices repetidos o producto vectorial por debajo del umbral, y compacta los vértices que quedan sin uso. |
| **Normales** | Acumulación por vértice de las normales de cara (producto vectorial, proporcional al área) y normalización unitaria. |
| **Orientación** | Propagación de coherencia por aristas compartidas y volteo hacia el exterior en componentes cerradas mediante volumen con signo. |
| **Suavizado Laplaciano** | Iteraciones, factor `λ` y opción de preservar los vértices de frontera. Actualización de Jacobi y recálculo de normales. |
| **Decimación** | Agrupamiento de vértices en una rejilla regular, representante por promedio de celda, descarte de caras repetidas o degeneradas y búsqueda de resolución para acercarse a un objetivo de triángulos. |
| **Estadísticas** | Vértices, triángulos, degenerados y caja envolvente (`min` / `max`). |

## Formatos

| Formato | Importación | Exportación | Notas |
| --- | --- | --- | --- |
| **STL** | Binario y ASCII | Binario y ASCII | Detecta el contenedor por estructura; el visor descarga STL binario. |
| **OBJ** | Texto | Texto | Lee `v` y `f`, triangula polígonos con abanico y admite índices negativos. Ignora `vt`/`vn`. |
| **PLY** | ASCII y binario little-endian | — | Elementos `vertex` y `face`, posiciones `x/y/z` y listas `vertex_indices`. |
| **GLB** | glTF 2.0 embebido | — | Primitivas triangulares y buffer binario embebido. No aplica transformaciones de nodo, ni soporta buffers externos, accessors sparse o Draco. |

La app acepta `.stl`, `.obj`, `.ply` y `.glb` por arrastrar y soltar o mediante el selector de archivo.

---

## Arquitectura

```mermaid
flowchart LR
  FILE[STL / OBJ / PLY / GLB] --> ENG[Rust Geometry Engine - WASM]
  ENG --> CLEAN[Weld + Degenerados + Normales + Suavizado + Decimación]
  CLEAN -->|Float32Array / Uint32Array| THREE[Three.js Viewport en Nuxt 4]
  THREE -->|Inspector / Export| OUT[STL binario / OBJ]
```

### Estructura del proyecto

```text
meshpulse/
├─ engine/                    # Motor geométrico en Rust
│  ├─ src/
│  │  ├─ math.rs              # Vec3 y caja envolvente
│  │  ├─ mesh.rs              # MeshBuffer, validación y estadísticas
│  │  ├─ weld.rs              # Weld espacial y limpieza de triángulos
│  │  ├─ normals.rs           # Normales y reparación de orientación
│  │  ├─ smooth.rs            # Suavizado Laplaciano y energía de aristas
│  │  ├─ decimate.rs          # Decimación por agrupamiento en rejilla
│  │  ├─ io.rs                # Importadores y exportadores
│  │  ├─ wasm_api.rs          # Puente wasm-bindgen (feature `wasm`)
│  │  └─ lib.rs               # API pública y fixture del cubo
│  └─ tests/geometry.rs       # Pruebas de integración geométricas
├─ web/                       # Visor y estudio en Nuxt 4 + Three.js
│  ├─ app/
│  │  ├─ components/MeshViewport.client.vue
│  │  ├─ composables/useMeshStudio.ts
│  │  └─ utils/meshTools.ts   # Lógica pura testeada con Vitest
│  ├─ tests/                 # Pruebas de lógica y del puente WASM
│  └─ public/wasm/           # Paquete generado (no versionado)
├─ .github/workflows/ci.yml  # Lint, typecheck, tests, WASM y build
└─ assets/                   # Identidad visual
```

---

## Requisitos

- Rust estable (`stable`) con `rustfmt` y `clippy`.
- Target `wasm32-unknown-unknown` y `wasm-pack` 0.15 o superior.
- Node.js 24 y pnpm 9.

```bash
rustup target add wasm32-unknown-unknown --toolchain stable
# Solo si wasm-pack no está instalado:
cargo install wasm-pack --locked
```

## Inicio rápido

### 1. Motor geométrico

```bash
cd engine
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

### 2. Paquete WebAssembly

El paquete generado se sirve como recurso estático y **no se versiona**. Genéralo antes de arrancar o compilar la web:

```bash
cd engine
wasm-pack build \
  --target web \
  --out-dir ../web/public/wasm \
  --out-name meshpulse_engine \
  -- --features wasm
```

El resultado incluye `meshpulse_engine.js`, `meshpulse_engine_bg.wasm` y los tipos `.d.ts` en `web/public/wasm/`.

### 3. Web

```bash
cd web
pnpm install
pnpm dev        # http://localhost:3102
```

### 4. Verificación completa

```bash
cd web
pnpm lint
pnpm typecheck
pnpm test
pnpm build
```

---

## Pruebas

- **Rust:** 34 pruebas entre unitarias e integración. Cubren weld de un cubo de 24 vértices a 8, puntos en fronteras de tolerancia, triángulos degenerados, normales unitarias y orientadas, importación de STL binario/ASCII, OBJ, PLY ASCII/binario y GLB, ida y vuelta de exportación/importación, suavizado que reduce energía sin mover la caja envolvente, decimación y conservación de la malla ante objetivos inalcanzables.
- **Web:** 18 pruebas con Vitest. Cubren detección de formato, formato de estadísticas, nombres de descarga, conversión de buffers a geometría y el **puente WASM real bajo Node** (`initSync` con los bytes del `.wasm`): el cubo soldado en WASM también pasa de 24 a 8 vértices.

## Integración continua

`.github/workflows/ci.yml` ejecuta dos jobs en `ubuntu-latest`:

1. **Motor Rust + WASM:** `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features` y compilación del paquete WASM, publicado como artefacto.
2. **Web Nuxt + Three.js:** descarga el artefacto WASM, instala con `pnpm install --frozen-lockfile`, ejecuta `pnpm lint`, `pnpm typecheck`, `pnpm test` y `pnpm build`.

---

## API del puente WASM

`WasmMesh` expone buffers planos y operaciones sin JSON:

```ts
import init, { WasmMesh } from '/wasm/meshpulse_engine.js'

await init()
const mesh = WasmMesh.fromStl(bytes)

mesh.clean(0.0001, 1e-12) // weld + degenerados + orientación + normales
mesh.smooth(2, 0.5, true) // iteraciones, λ, preservar frontera
mesh.decimate(5_000)      // objetivo de triángulos

const positions: Float32Array = mesh.positions
const indices: Uint32Array = mesh.indices
const normals: Float32Array = mesh.normals
const bounds: Float32Array = mesh.bounds
const stl: Uint8Array = mesh.exportStlBinary()
const obj: string = mesh.exportObj()
```

---

**MeshPulse** procesa la geometría localmente en el navegador: el archivo nunca se envía a un servidor.
