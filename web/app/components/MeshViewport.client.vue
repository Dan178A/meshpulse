<script setup lang="ts">
import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { VertexNormalsHelper } from 'three/examples/jsm/helpers/VertexNormalsHelper.js'
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { toGeometryData, type ViewMode } from '~/utils/meshTools'

const props = defineProps<{
  positions: Float32Array
  indices: Uint32Array
  normals: Float32Array
  viewMode: ViewMode
  revision: number
}>()

const container = ref<HTMLDivElement | null>(null)
const rendererError = ref<string | null>(null)

let renderer: THREE.WebGLRenderer | null = null
let scene: THREE.Scene | null = null
let camera: THREE.PerspectiveCamera | null = null
let controls: OrbitControls | null = null
let material: THREE.MeshStandardMaterial | null = null
let currentMesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial> | null = null
let normalsHelper: VertexNormalsHelper | null = null
let grid: THREE.GridHelper | null = null
let frameHandle = 0
let resizeObserver: ResizeObserver | null = null

function disposeMesh(): void {
  if (normalsHelper) {
    scene?.remove(normalsHelper)
    normalsHelper.dispose()
    normalsHelper = null
  }
  if (currentMesh) {
    scene?.remove(currentMesh)
    currentMesh.geometry.dispose()
    currentMesh = null
  }
}

function fitCamera(box: THREE.Box3): void {
  if (!camera || !controls) {
    return
  }
  const sphere = box.getBoundingSphere(new THREE.Sphere())
  const radius = Math.max(sphere.radius, 0.001)
  const fov = THREE.MathUtils.degToRad(camera.fov)
  const distance = (radius / Math.sin(fov / 2)) * 1.35
  const direction = new THREE.Vector3(0.85, 0.65, 1).normalize()
  camera.position.copy(sphere.center.clone().add(direction.multiplyScalar(distance)))
  camera.near = Math.max(radius / 1000, 0.001)
  camera.far = radius * 100
  camera.updateProjectionMatrix()
  controls.target.copy(sphere.center)
  controls.minDistance = radius * 0.1
  controls.maxDistance = radius * 25
  controls.update()
}

function updateGrid(box: THREE.Box3): void {
  if (!scene) {
    return
  }
  if (!grid) {
    grid = new THREE.GridHelper(10, 20, 0x6d28d9, 0x27272a)
    const materials = Array.isArray(grid.material) ? grid.material : [grid.material]
    materials.forEach((entry) => {
      entry.transparent = true
      entry.opacity = 0.32
    })
    scene.add(grid)
  }
  const size = box.getSize(new THREE.Vector3())
  const center = box.getCenter(new THREE.Vector3())
  const span = Math.max(size.x, size.z, 0.5)
  grid.scale.setScalar(span / 8)
  grid.position.set(center.x, box.min.y - span * 0.01, center.z)
}

function applyViewMode(): void {
  if (!material) {
    return
  }
  material.wireframe = props.viewMode === 'wireframe'
  material.needsUpdate = true

  if (props.viewMode === 'normals') {
    if (!normalsHelper && currentMesh) {
      const box = currentMesh.geometry.boundingBox
      const radius = box ? box.getBoundingSphere(new THREE.Sphere()).radius : 1
      normalsHelper = new VertexNormalsHelper(
        currentMesh,
        Math.max(radius * 0.08, 0.01),
        0x67e8f9
      )
      scene?.add(normalsHelper)
    }
    return
  }

  if (normalsHelper) {
    scene?.remove(normalsHelper)
    normalsHelper.dispose()
    normalsHelper = null
  }
}

function buildGeometry(): void {
  if (!scene || !material) {
    return
  }
  try {
    const data = toGeometryData(props.positions, props.indices, props.normals)
    disposeMesh()

    const geometry = new THREE.BufferGeometry()
    geometry.setAttribute('position', new THREE.BufferAttribute(data.position, 3))
    geometry.setAttribute('normal', new THREE.BufferAttribute(data.normal, 3))
    geometry.setIndex(new THREE.BufferAttribute(data.index, 1))
    geometry.computeBoundingBox()
    geometry.computeBoundingSphere()

    currentMesh = new THREE.Mesh(geometry, material)
    currentMesh.name = 'meshpulse-mesh'
    scene.add(currentMesh)

    if (geometry.boundingBox) {
      fitCamera(geometry.boundingBox)
      updateGrid(geometry.boundingBox)
    }
    rendererError.value = null
    applyViewMode()
  } catch (cause) {
    rendererError.value =
      cause instanceof Error ? cause.message : 'No se pudo construir la geometría.'
  }
}

function resize(): void {
  const element = container.value
  if (!element || !renderer || !camera) {
    return
  }
  const width = element.clientWidth
  const height = element.clientHeight
  if (width === 0 || height === 0) {
    return
  }
  renderer.setSize(width, height, false)
  camera.aspect = width / height
  camera.updateProjectionMatrix()
}

function animate(): void {
  frameHandle = window.requestAnimationFrame(animate)
  controls?.update()
  if (renderer && scene && camera) {
    renderer.render(scene, camera)
  }
}

function init(): void {
  const element = container.value
  if (!element) {
    return
  }

  try {
    renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: 'high-performance'
    })
  } catch {
    rendererError.value = 'Tu navegador no pudo crear un contexto WebGL.'
    return
  }

  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2))
  renderer.setSize(element.clientWidth || 1, element.clientHeight || 1, false)
  renderer.outputColorSpace = THREE.SRGBColorSpace
  renderer.toneMapping = THREE.ACESFilmicToneMapping
  renderer.toneMappingExposure = 1.1
  renderer.domElement.className = 'three-canvas'
  element.appendChild(renderer.domElement)

  scene = new THREE.Scene()
  camera = new THREE.PerspectiveCamera(45, 1, 0.01, 1000)
  camera.position.set(3.2, 2.4, 4.2)

  controls = new OrbitControls(camera, renderer.domElement)
  controls.enableDamping = true
  controls.dampingFactor = 0.08
  controls.enablePan = true
  controls.minDistance = 0.1
  controls.maxDistance = 500

  scene.add(new THREE.HemisphereLight(0xf5f3ff, 0x0a0907, 2.2))
  const keyLight = new THREE.DirectionalLight(0xffffff, 2.8)
  keyLight.position.set(6, 10, 7)
  scene.add(keyLight)
  const rimLight = new THREE.DirectionalLight(0x8b5cf6, 1.8)
  rimLight.position.set(-7, -4, -6)
  scene.add(rimLight)

  material = new THREE.MeshStandardMaterial({
    color: 0xa855f7,
    metalness: 0.22,
    roughness: 0.42,
    side: THREE.DoubleSide
  })

  buildGeometry()
  animate()

  resizeObserver = new ResizeObserver(() => resize())
  resizeObserver.observe(element)
  resize()
}

onMounted(init)

onBeforeUnmount(() => {
  window.cancelAnimationFrame(frameHandle)
  resizeObserver?.disconnect()
  resizeObserver = null
  disposeMesh()
  controls?.dispose()
  controls = null
  if (grid) {
    scene?.remove(grid)
    grid.geometry.dispose()
    const materials = Array.isArray(grid.material) ? grid.material : [grid.material]
    materials.forEach((entry) => entry.dispose())
    grid = null
  }
  material?.dispose()
  material = null
  scene?.clear()
  scene = null
  renderer?.dispose()
  if (renderer?.domElement.parentElement) {
    renderer.domElement.parentElement.removeChild(renderer.domElement)
  }
  renderer = null
  camera = null
})

watch(
  () => props.revision,
  () => buildGeometry()
)

watch(
  () => props.viewMode,
  () => applyViewMode()
)
</script>

<template>
  <div ref="container" class="viewport-canvas">
    <p v-if="rendererError" class="viewport-error">{{ rendererError }}</p>
  </div>
</template>

<style scoped>
.viewport-canvas {
  position: absolute;
  inset: 0;
}

.viewport-canvas :deep(.three-canvas) {
  display: block;
  width: 100%;
  height: 100%;
}

.viewport-error {
  position: absolute;
  inset: 50% auto auto 50%;
  transform: translate(-50%, -50%);
  margin: 0;
  max-width: 22rem;
  padding: 1rem 1.25rem;
  border: 1px solid rgba(248, 113, 113, 0.4);
  border-radius: 0.75rem;
  background: rgba(20, 8, 12, 0.9);
  color: #fecaca;
  font-size: 0.875rem;
  text-align: center;
}
</style>
