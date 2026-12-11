/**
 * Lógica pura del estudio: detección de formato, estadísticas, nombres de
 * descarga y conversión de buffers planos a datos de geometría.
 */

export type MeshFormat = 'stl' | 'obj' | 'ply' | 'glb'
export type ViewMode = 'solid' | 'wireframe' | 'normals'

export interface BoundsTuple {
  min: [number, number, number]
  max: [number, number, number]
}

export interface MeshStatsView {
  vertices: number
  triangles: number
  degenerate: number
  bounds: BoundsTuple | null
}

export interface GeometryData {
  position: Float32Array
  index: Uint32Array
  normal: Float32Array
}

export interface StatItem {
  label: string
  value: string
}

const FORMATS: readonly MeshFormat[] = ['stl', 'obj', 'ply', 'glb']
const integerFormatter = new Intl.NumberFormat('es-ES', { maximumFractionDigits: 0 })
const measureFormatter = new Intl.NumberFormat('es-ES', {
  minimumFractionDigits: 0,
  maximumFractionDigits: 3
})

/** Detecta el formato por la extensión del nombre de archivo. */
export function detectMeshFormat(fileName: string): MeshFormat | null {
  const normalized = fileName.trim().toLowerCase()
  const dot = normalized.lastIndexOf('.')
  if (dot < 0 || dot === normalized.length - 1) {
    return null
  }
  const extension = normalized.slice(dot + 1)
  return FORMATS.find((format) => format === extension) ?? null
}

/** Convierte un nombre de archivo en una base segura para descargas. */
export function sanitizeBaseName(fileName: string): string {
  const withoutExtension = fileName.replace(/\.[^.]+$/, '').trim()
  const ascii = withoutExtension
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-zA-Z0-9._-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 80)
  return ascii || 'meshpulse'
}

/** Nombre de descarga para un formato de salida. */
export function downloadFileName(
  sourceName: string | null,
  extension: 'stl' | 'obj'
): string {
  return `${sanitizeBaseName(sourceName ?? 'meshpulse')}-meshpulse.${extension}`
}

/** Formatea un entero con separadores locales. */
export function formatInteger(value: number): string {
  return integerFormatter.format(value)
}

/** Formatea un tamaño en bytes de forma compacta. */
export function formatFileSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '0 B'
  }
  if (bytes < 1024) {
    return `${measureFormatter.format(bytes)} B`
  }
  if (bytes < 1024 * 1024) {
    return `${measureFormatter.format(bytes / 1024)} KB`
  }
  return `${measureFormatter.format(bytes / (1024 * 1024))} MB`
}

/** Describe la caja envolvente como `min → max`. */
export function formatBounds(bounds: BoundsTuple | null): string {
  if (!bounds) {
    return '—'
  }
  const format = (values: [number, number, number]): string =>
    values.map((value) => measureFormatter.format(value)).join(', ')
  return `${format(bounds.min)} → ${format(bounds.max)}`
}

/** Construye las filas del inspector de estadísticas. */
export function formatMeshStats(stats: MeshStatsView | null): StatItem[] {
  if (!stats) {
    return [
      { label: 'Vértices', value: '—' },
      { label: 'Triángulos', value: '—' },
      { label: 'Degenerados', value: '—' },
      { label: 'Caja envolvente', value: '—' }
    ]
  }
  return [
    { label: 'Vértices', value: formatInteger(stats.vertices) },
    { label: 'Triángulos', value: formatInteger(stats.triangles) },
    { label: 'Degenerados', value: formatInteger(stats.degenerate) },
    { label: 'Caja envolvente', value: formatBounds(stats.bounds) }
  ]
}

/**
 * Valida buffers planos y los devuelve tal cual para que Three.js los use sin
 * copias adicionales. `BufferAttribute` acepta directamente estos typed arrays.
 */
export function toGeometryData(
  position: Float32Array,
  index: Uint32Array,
  normal: Float32Array
): GeometryData {
  if (position.length === 0 || position.length % 3 !== 0) {
    throw new Error('Las posiciones deben contener múltiplos de 3 componentes')
  }
  if (index.length === 0 || index.length % 3 !== 0) {
    throw new Error('Los índices deben contener múltiplos de 3 componentes')
  }
  if (normal.length !== position.length) {
    throw new Error('Cada vértice necesita una normal de tres componentes')
  }
  const vertexCount = position.length / 3
  for (const value of index) {
    if (value >= vertexCount) {
      throw new Error('Los índices de la geometría están fuera de rango')
    }
  }
  return { position, index, normal }
}

/** Ciclo de modos de visualización. */
export function nextViewMode(mode: ViewMode): ViewMode {
  switch (mode) {
    case 'solid':
      return 'wireframe'
    case 'wireframe':
      return 'normals'
    case 'normals':
      return 'solid'
  }
}

/** Calcula el objetivo de triángulos para una reducción porcentual. */
export function targetTriangleCount(currentTriangles: number, reduction: number): number {
  if (!Number.isFinite(currentTriangles) || currentTriangles <= 0) {
    return 0
  }
  const safeReduction = Math.min(Math.max(reduction, 0), 0.99)
  return Math.max(4, Math.round(currentTriangles * (1 - safeReduction)))
}

/** Etiqueta legible de una reducción (0.5 → "50 %"). */
export function reductionPercentLabel(reduction: number): string {
  return `${Math.round(Math.min(Math.max(reduction, 0), 1) * 100)} %`
}

/**
 * Cubo sintético de demostración con 24 vértices duplicados y 12 triángulos.
 * Coincide con el fixture nativo usado por las pruebas del motor.
 */
export function createDemoCube(): { positions: Float32Array; indices: Uint32Array } {
  const corners: Array<[number, number, number]> = [
    [-1, -1, -1],
    [1, -1, -1],
    [1, 1, -1],
    [-1, 1, -1],
    [-1, -1, 1],
    [1, -1, 1],
    [1, 1, 1],
    [-1, 1, 1]
  ]
  const faces: Array<[number, number, number, number]> = [
    [0, 3, 2, 1],
    [4, 5, 6, 7],
    [0, 1, 5, 4],
    [3, 7, 6, 2],
    [0, 4, 7, 3],
    [1, 2, 6, 5]
  ]

  const positions = new Float32Array(faces.length * 4 * 3)
  const indices = new Uint32Array(faces.length * 6)
  let positionOffset = 0
  let indexOffset = 0
  faces.forEach((face, faceIndex) => {
    const base = faceIndex * 4
    face.forEach((corner) => {
      positions.set(corners[corner]!, positionOffset)
      positionOffset += 3
    })
    indices.set([base, base + 1, base + 2, base, base + 2, base + 3], indexOffset)
    indexOffset += 6
  })
  return { positions, indices }
}
