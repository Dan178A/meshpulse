import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { beforeAll, describe, expect, it } from 'vitest'
import { initSync, WasmMesh } from '../public/wasm/meshpulse_engine.js'
import { createDemoCube } from '../app/utils/meshTools'

const wasmPath = fileURLToPath(
  new URL('../public/wasm/meshpulse_engine_bg.wasm', import.meta.url)
)

function gridMesh(size: number): { positions: Float32Array; indices: Uint32Array } {
  const positions = new Float32Array(size * size * 3)
  let offset = 0
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      positions[offset] = x / (size - 1)
      positions[offset + 1] = y / (size - 1)
      positions[offset + 2] = Math.sin(x * 0.7) * Math.cos(y * 0.9) * 0.04
      offset += 3
    }
  }
  const indices = new Uint32Array((size - 1) * (size - 1) * 6)
  let cursor = 0
  for (let y = 0; y < size - 1; y += 1) {
    for (let x = 0; x < size - 1; x += 1) {
      const a = y * size + x
      const b = a + 1
      const c = a + size
      const d = c + 1
      indices.set([a, b, d, a, d, c], cursor)
      cursor += 6
    }
  }
  return { positions, indices }
}

beforeAll(() => {
  initSync({ module: readFileSync(wasmPath) })
})

describe('puente WASM', () => {
  it('suelda los 24 vértices del cubo a 8, igual que el motor nativo', () => {
    const demo = createDemoCube()
    const mesh = WasmMesh.fromRaw(demo.positions, demo.indices)
    try {
      expect(mesh.vertexCount).toBe(24)
      expect(mesh.triangleCount).toBe(12)

      const removed = mesh.clean(1e-5, 1e-12)
      expect(removed).toBe(16)
      expect(mesh.vertexCount).toBe(8)
      expect(mesh.triangleCount).toBe(12)

      expect(mesh.positions).toBeInstanceOf(Float32Array)
      expect(mesh.positions).toHaveLength(24)
      expect(mesh.indices).toBeInstanceOf(Uint32Array)
      expect(mesh.indices).toHaveLength(36)
      expect(mesh.normals).toHaveLength(24)
      expect(mesh.bounds).toHaveLength(6)
      expect(Array.from(mesh.bounds)).toEqual([-1, -1, -1, 1, 1, 1])

      const length = Math.hypot(mesh.normals[0]!, mesh.normals[1]!, mesh.normals[2]!)
      expect(length).toBeCloseTo(1, 5)
    } finally {
      mesh.free()
    }
  })

  it('exporta STL y lo reimporta conservando triángulos y caja', () => {
    const demo = createDemoCube()
    const source = WasmMesh.fromRaw(demo.positions, demo.indices)
    const imported = (() => {
      try {
        source.weld(1e-5)
        return WasmMesh.fromStl(source.exportStlBinary())
      } finally {
        source.free()
      }
    })()
    try {
      expect(imported.triangleCount).toBe(12)
      expect(imported.vertexCount).toBe(36)
      const cleaned = imported.clean(1e-5, 1e-12)
      expect(cleaned).toBe(28)
      expect(imported.vertexCount).toBe(8)
      expect(Array.from(imported.bounds)).toEqual([-1, -1, -1, 1, 1, 1])
    } finally {
      imported.free()
    }
  })

  it('aplica decimación y suavizado desde el puente', () => {
    const grid = gridMesh(15)
    const mesh = WasmMesh.fromRaw(grid.positions, grid.indices)
    try {
      const initialTriangles = mesh.triangleCount
      expect(initialTriangles).toBe(14 * 14 * 2)

      const removed = mesh.decimate(Math.floor(initialTriangles * 0.5))
      expect(removed).toBeGreaterThan(0)
      expect(mesh.triangleCount).toBeLessThan(initialTriangles)

      const boundsBefore = Array.from(mesh.bounds)
      mesh.smooth(2, 0.5, true)
      const boundsAfter = Array.from(mesh.bounds)
      // La frontera preservada mantiene los extremos X/Y exactamente.
      expect(boundsAfter[0]).toBe(boundsBefore[0])
      expect(boundsAfter[1]).toBe(boundsBefore[1])
      expect(boundsAfter[3]).toBe(boundsBefore[3])
      expect(boundsAfter[4]).toBe(boundsBefore[4])
      expect(mesh.normals).toHaveLength(mesh.positions.length)
    } finally {
      mesh.free()
    }
  })
})
