import { computed, ref, shallowRef } from 'vue'
import type { WasmMesh } from '../../public/wasm/meshpulse_engine'
import {
  createDemoCube,
  detectMeshFormat,
  downloadFileName,
  nextViewMode,
  targetTriangleCount,
  type BoundsTuple,
  type MeshStatsView,
  type ViewMode
} from '~/utils/meshTools'

type WasmModule = {
  default: (moduleOrPath?: unknown) => Promise<unknown>
  WasmMesh: typeof WasmMesh
}

let wasmModulePromise: Promise<WasmModule> | null = null
const WASM_MODULE_URL = '/wasm/meshpulse_engine.js'

async function loadWasmModule(): Promise<WasmModule> {
  if (!wasmModulePromise) {
    // El paquete de wasm-pack se sirve como recurso estático desde `public/`.
    // La URL absoluta evita que Vite transforme el `.wasm` como módulo.
    wasmModulePromise = import(/* @vite-ignore */ WASM_MODULE_URL).then(
      async (module) => {
        const wasm = module as WasmModule
        await wasm.default()
        return wasm
      }
    )
  }
  return wasmModulePromise
}

function toBoundsTuple(values: Float32Array): BoundsTuple | null {
  if (values.length !== 6) {
    return null
  }
  return {
    min: [values[0] ?? 0, values[1] ?? 0, values[2] ?? 0],
    max: [values[3] ?? 0, values[4] ?? 0, values[5] ?? 0]
  }
}

function errorMessage(cause: unknown): string {
  if (cause instanceof Error) {
    return cause.message
  }
  return String(cause)
}

function triggerDownload(data: Uint8Array | string, fileName: string, mime: string): void {
  const parts: BlobPart[] =
    typeof data === 'string' ? [data] : [new Uint8Array(data).buffer]
  const url = URL.createObjectURL(new Blob(parts, { type: mime }))
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = fileName
  anchor.rel = 'noopener'
  document.body.appendChild(anchor)
  anchor.click()
  anchor.remove()
  window.setTimeout(() => URL.revokeObjectURL(url), 0)
}

/**
 * Estado y acciones del estudio de mallas. Toda la geometría se procesa en el
 * motor Rust/WASM; este composable solo orquesta carga, refresco y descargas.
 */
export function useMeshStudio() {
  const mesh = shallowRef<WasmMesh | null>(null)
  const stats = ref<MeshStatsView | null>(null)
  const positions = shallowRef<Float32Array>(new Float32Array())
  const indices = shallowRef<Uint32Array>(new Uint32Array())
  const normals = shallowRef<Float32Array>(new Float32Array())
  const revision = ref(0)
  const viewMode = ref<ViewMode>('solid')
  const fileName = ref<string | null>(null)
  const fileSize = ref(0)
  const busy = ref(false)
  const error = ref<string | null>(null)
  const notice = ref<string | null>(null)

  const hasMesh = computed(() => mesh.value !== null)

  function refresh(): void {
    const current = mesh.value
    if (!current) {
      stats.value = null
      positions.value = new Float32Array()
      indices.value = new Uint32Array()
      normals.value = new Float32Array()
      return
    }
    stats.value = {
      vertices: current.vertexCount,
      triangles: current.triangleCount,
      degenerate: current.degenerateTriangles,
      bounds: toBoundsTuple(current.bounds)
    }
    positions.value = current.positions
    indices.value = current.indices
    normals.value = current.normals
    revision.value += 1
  }

  function replaceMesh(next: WasmMesh, name: string, size = 0): void {
    mesh.value?.free()
    mesh.value = next
    fileName.value = name
    fileSize.value = size
    refresh()
  }

  function clearNotice(): void {
    error.value = null
    notice.value = null
  }

  async function loadFile(file: File): Promise<void> {
    clearNotice()
    const format = detectMeshFormat(file.name)
    if (!format) {
      error.value = 'Formato no soportado. Usa .stl, .obj, .ply o .glb.'
      return
    }
    if (file.size === 0) {
      error.value = 'El archivo está vacío.'
      return
    }

    busy.value = true
    try {
      const bytes = new Uint8Array(await file.arrayBuffer())
      const module = await loadWasmModule()
      let next: WasmMesh
      switch (format) {
        case 'stl':
          next = module.WasmMesh.fromStl(bytes)
          break
        case 'obj':
          next = module.WasmMesh.fromObj(bytes)
          break
        case 'ply':
          next = module.WasmMesh.fromPly(bytes)
          break
        case 'glb':
          next = module.WasmMesh.fromGlb(bytes)
          break
      }
      replaceMesh(next, file.name, file.size)
      notice.value = `Malla importada: ${next.vertexCount} vértices y ${next.triangleCount} triángulos.`
    } catch (cause) {
      error.value = `No se pudo importar ${file.name}: ${errorMessage(cause)}`
    } finally {
      busy.value = false
    }
  }

  async function loadDemo(): Promise<void> {
    clearNotice()
    busy.value = true
    try {
      const module = await loadWasmModule()
      const demo = createDemoCube()
      const next = module.WasmMesh.fromRaw(demo.positions, demo.indices)
      replaceMesh(next, 'cubo-demo.stl', demo.positions.byteLength + demo.indices.byteLength)
      notice.value =
        'Cubo sintético cargado con 24 vértices duplicados. Aplica limpieza para soldarlos.'
    } catch (cause) {
      error.value = `No se pudo cargar el cubo de ejemplo: ${errorMessage(cause)}`
    } finally {
      busy.value = false
    }
  }

  function runOperation(action: (current: WasmMesh) => string): void {
    const current = mesh.value
    if (!current) {
      error.value = 'Carga una malla antes de operar.'
      return
    }
    clearNotice()
    busy.value = true
    try {
      notice.value = action(current)
      refresh()
    } catch (cause) {
      error.value = `La operación falló: ${errorMessage(cause)}`
    } finally {
      busy.value = false
    }
  }

  function cleanup(tolerance = 0.0001): void {
    runOperation((current) => {
      const removed = current.clean(tolerance, 1e-12)
      return `Limpieza aplicada: ${removed} vértices eliminados (soldadura, degenerados y compactación).`
    })
  }

  function removeDegenerate(): void {
    runOperation((current) => {
      const removed = current.removeDegenerate(1e-12)
      return `Triángulos degenerados eliminados: ${removed}.`
    })
  }

  function repairNormals(): void {
    runOperation((current) => {
      current.repairOrientation()
      return 'Orientación reparada y normales recalculadas por área.'
    })
  }

  function smoothMesh(iterations = 2, lambda = 0.5, preserveBoundary = true): void {
    runOperation((current) => {
      current.smooth(iterations, lambda, preserveBoundary)
      return `Suavizado Laplaciano: ${iterations} iteraciones, λ = ${lambda}${preserveBoundary ? ', frontera preservada' : ''}.`
    })
  }

  function decimateMesh(reduction = 0.5): void {
    runOperation((current) => {
      const target = targetTriangleCount(current.triangleCount, reduction)
      const removed = current.decimate(target)
      return `Decimación aplicada: ${removed} triángulos eliminados (objetivo ${target}).`
    })
  }

  function exportMesh(format: 'stl' | 'obj'): void {
    const current = mesh.value
    if (!current) {
      error.value = 'Carga una malla antes de exportar.'
      return
    }
    clearNotice()
    try {
      const name = downloadFileName(fileName.value, format)
      if (format === 'stl') {
        triggerDownload(current.exportStlBinary(), name, 'model/stl')
      } else {
        triggerDownload(current.exportObj(), name, 'text/plain;charset=utf-8')
      }
      notice.value = `Exportación lista: ${name}`
    } catch (cause) {
      error.value = `No se pudo exportar: ${errorMessage(cause)}`
    }
  }

  function clearMesh(): void {
    mesh.value?.free()
    mesh.value = null
    fileName.value = null
    fileSize.value = 0
    clearNotice()
    refresh()
  }

  function cycleViewMode(): void {
    viewMode.value = nextViewMode(viewMode.value)
  }

  return {
    mesh,
    stats,
    positions,
    indices,
    normals,
    revision,
    viewMode,
    fileName,
    fileSize,
    busy,
    error,
    notice,
    hasMesh,
    loadFile,
    loadDemo,
    cleanup,
    removeDegenerate,
    repairNormals,
    smoothMesh,
    decimateMesh,
    exportMesh,
    clearMesh,
    cycleViewMode,
    refresh
  }
}
