import { describe, expect, it } from 'vitest'
import {
  createDemoCube,
  detectMeshFormat,
  downloadFileName,
  formatBounds,
  formatFileSize,
  formatInteger,
  formatMeshStats,
  nextViewMode,
  reductionPercentLabel,
  sanitizeBaseName,
  targetTriangleCount,
  toGeometryData,
  type MeshStatsView
} from '../app/utils/meshTools'

describe('detección de formato', () => {
  it('reconoce las extensiones soportadas sin distinguir mayúsculas', () => {
    expect(detectMeshFormat('pieza.STL')).toBe('stl')
    expect(detectMeshFormat('modelo.obj')).toBe('obj')
    expect(detectMeshFormat('nube.ply')).toBe('ply')
    expect(detectMeshFormat('escena.GLB')).toBe('glb')
  })

  it('rechaza extensiones no soportadas o ausentes', () => {
    expect(detectMeshFormat('nota.gltf')).toBeNull()
    expect(detectMeshFormat('archivo')).toBeNull()
    expect(detectMeshFormat('termina.en.punto.')).toBeNull()
    expect(detectMeshFormat('  ')).toBeNull()
  })
})

describe('nombres de descarga', () => {
  it('normaliza acentos, espacios y símbolos', () => {
    expect(sanitizeBaseName('Mi Malla (v2).stl')).toBe('Mi-Malla-v2')
    expect(sanitizeBaseName('escaneo_ñandú.obj')).toBe('escaneo_nandu')
    expect(sanitizeBaseName('.glb')).toBe('meshpulse')
  })

  it('genera nombres con extensión de salida', () => {
    expect(downloadFileName('pieza.stl', 'stl')).toBe('pieza-meshpulse.stl')
    expect(downloadFileName('pieza.STL', 'obj')).toBe('pieza-meshpulse.obj')
    expect(downloadFileName(null, 'stl')).toBe('meshpulse-meshpulse.stl')
  })
})

describe('formato de estadísticas', () => {
  const stats: MeshStatsView = {
    vertices: 12345,
    triangles: 4096,
    degenerate: 2,
    bounds: { min: [0, 0, 0], max: [2, 1.5, 0.25] }
  }

  it('usa separadores locales para enteros', () => {
    const expected = (12345).toLocaleString('es-ES', { maximumFractionDigits: 0 })
    expect(formatInteger(12345)).toBe(expected)
  })

  it('describe la caja envolvente y valores vacíos', () => {
    expect(formatBounds(null)).toBe('—')
    const label = formatBounds(stats.bounds)
    expect(label).toContain('→')
    expect(label).toContain('1,5')
  })

  it('construye las cuatro filas del inspector', () => {
    const rows = formatMeshStats(stats)
    expect(rows).toHaveLength(4)
    expect(rows.map((row) => row.label)).toEqual([
      'Vértices',
      'Triángulos',
      'Degenerados',
      'Caja envolvente'
    ])
    expect(rows[0]?.value).toBe(formatInteger(12345))
    expect(rows[2]?.value).toBe(formatInteger(2))
  })

  it('devuelve marcadores cuando no hay malla', () => {
    expect(formatMeshStats(null).every((row) => row.value === '—')).toBe(true)
  })

  it('formatea tamaños de archivo', () => {
    expect(formatFileSize(0)).toBe('0 B')
    expect(formatFileSize(512)).toBe('512 B')
    expect(formatFileSize(2048)).toContain('KB')
    expect(formatFileSize(3 * 1024 * 1024)).toContain('MB')
  })
})

describe('conversión de buffers a geometría', () => {
  it('devuelve los mismos typed arrays sin copiarlos', () => {
    const position = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0])
    const index = new Uint32Array([0, 1, 2])
    const normal = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1])

    const data = toGeometryData(position, index, normal)
    expect(data.position).toBe(position)
    expect(data.index).toBe(index)
    expect(data.normal).toBe(normal)
  })

  it('rechaza buffers incoherentes', () => {
    expect(() => toGeometryData(new Float32Array([0, 0]), new Uint32Array([0, 0, 0]), new Float32Array([0, 0]))).toThrow()
    expect(() =>
      toGeometryData(
        new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]),
        new Uint32Array([0, 1, 7]),
        new Float32Array(9)
      )
    ).toThrow()
    expect(() =>
      toGeometryData(
        new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]),
        new Uint32Array([0, 1, 2]),
        new Float32Array(3)
      )
    ).toThrow()
  })
})

describe('modos de visualización y decimación', () => {
  it('cicla sólido → wireframe → normales', () => {
    expect(nextViewMode('solid')).toBe('wireframe')
    expect(nextViewMode('wireframe')).toBe('normals')
    expect(nextViewMode('normals')).toBe('solid')
  })

  it('calcula el objetivo de triángulos con límites', () => {
    expect(targetTriangleCount(1000, 0.5)).toBe(500)
    expect(targetTriangleCount(1000, 0)).toBe(1000)
    expect(targetTriangleCount(12, 0.99)).toBe(4)
    expect(targetTriangleCount(0, 0.5)).toBe(0)
    expect(targetTriangleCount(1000, 2)).toBe(10)
  })

  it('etiqueta la reducción en porcentaje', () => {
    expect(reductionPercentLabel(0.5)).toBe('50 %')
    expect(reductionPercentLabel(0.9)).toBe('90 %')
    expect(reductionPercentLabel(2)).toBe('100 %')
  })
})

describe('cubo sintético', () => {
  it('contiene 24 vértices duplicados y 12 triángulos', () => {
    const cube = createDemoCube()
    expect(cube.positions).toHaveLength(24 * 3)
    expect(cube.indices).toHaveLength(12 * 3)
    expect(Math.max(...cube.indices)).toBe(23)
    expect(cube.positions.slice(0, 3)).toEqual(new Float32Array([-1, -1, -1]))
    expect(cube.positions.slice(69, 72)).toEqual(new Float32Array([1, -1, 1]))
  })
})
