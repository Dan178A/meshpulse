<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useMeshStudio } from '~/composables/useMeshStudio'
import {
  formatFileSize,
  formatInteger,
  formatMeshStats,
  reductionPercentLabel,
  targetTriangleCount,
  type ViewMode
} from '~/utils/meshTools'

const {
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
  cycleViewMode
} = useMeshStudio()

const viewModes: Array<{ id: ViewMode; label: string }> = [
  { id: 'solid', label: 'Sólido' },
  { id: 'wireframe', label: 'Wireframe' },
  { id: 'normals', label: 'Normales' }
]

const fileInput = ref<HTMLInputElement | null>(null)
const dragging = ref(false)
let dragDepth = 0

const tolerance = ref(0.0001)
const smoothIterations = ref(2)
const smoothLambda = ref(0.5)
const preserveBoundary = ref(true)
const decimateReduction = ref(0.5)
const reductions = [0.25, 0.5, 0.75, 0.9]

const statsRows = computed(() => formatMeshStats(stats.value))
const sourceLabel = computed(() => fileName.value ?? 'Sin archivo')
const sourceSize = computed(() => (fileSize.value > 0 ? formatFileSize(fileSize.value) : '—'))
const decimateTarget = computed(() =>
  stats.value ? targetTriangleCount(stats.value.triangles, decimateReduction.value) : 0
)

function setViewMode(mode: ViewMode): void {
  viewMode.value = mode
}

function openFileDialog(): void {
  fileInput.value?.click()
}

async function onFileChange(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (file) {
    await loadFile(file)
  }
}

function onDragEnter(): void {
  dragDepth += 1
  dragging.value = true
}

function onDragLeave(): void {
  dragDepth = Math.max(0, dragDepth - 1)
  if (dragDepth === 0) {
    dragging.value = false
  }
}

async function onDrop(event: DragEvent): Promise<void> {
  dragDepth = 0
  dragging.value = false
  const file = event.dataTransfer?.files?.[0]
  if (file) {
    await loadFile(file)
  }
}

async function onDemo(): Promise<void> {
  await loadDemo()
  setViewMode('solid')
}

onMounted(() => {
  void onDemo()
})
</script>

<template>
  <div
    class="app-shell"
    @dragenter.prevent="onDragEnter"
    @dragover.prevent
    @dragleave.prevent="onDragLeave"
    @drop.prevent="onDrop"
  >
    <div v-if="dragging" class="drop-overlay">
      <div class="drop-card">
        <span class="drop-icon">⌁</span>
        <strong>Suelta tu malla aquí</strong>
        <span>STL, OBJ, PLY o GLB</span>
      </div>
    </div>

    <header class="topbar">
      <div class="brand">
        <span class="brand-mark" aria-hidden="true">
          <svg viewBox="0 0 32 32" role="img">
            <path d="M16 3 28 10v12L16 29 4 22V10Z" fill="none" stroke="currentColor" stroke-width="1.6" />
            <path d="M16 3v13m0 13V16m12-6L16 16 4 10" fill="none" stroke="currentColor" stroke-width="1.2" opacity=".6" />
          </svg>
        </span>
        <div>
          <h1>MeshPulse</h1>
          <p>Estudio de mallas 3D en el navegador</p>
        </div>
      </div>
      <div class="topbar-badges">
        <span>Rust + WASM</span>
        <span>Three.js</span>
        <span>Nuxt 4</span>
      </div>
    </header>

    <main class="studio">
      <section class="viewport-panel" :class="{ 'is-empty': !hasMesh }">
        <MeshViewport
          v-if="hasMesh"
          :positions="positions"
          :indices="indices"
          :normals="normals"
          :view-mode="viewMode"
          :revision="revision"
        />

        <div v-else class="empty-viewport">
          <div class="empty-content">
            <span class="empty-glyph" aria-hidden="true">◈</span>
            <h2>Arrastra una malla 3D</h2>
            <p>STL binario/ASCII, OBJ, PLY o GLB. El procesado ocurre en Rust/WASM, sin subir tu archivo.</p>
            <div class="empty-actions">
              <button type="button" class="button primary" @click="openFileDialog">
                Elegir archivo
              </button>
              <button type="button" class="button ghost" @click="onDemo">Cubo de ejemplo</button>
            </div>
          </div>
        </div>

        <div class="viewport-toolbar">
          <div class="file-chip" :title="sourceLabel">
            <span class="chip-dot" aria-hidden="true" />
            <span class="chip-name">{{ sourceLabel }}</span>
            <span class="chip-size">{{ sourceSize }}</span>
          </div>
          <div class="mode-switch" role="group" aria-label="Modo de visualización">
            <button
              v-for="mode in viewModes"
              :key="mode.id"
              type="button"
              class="mode-button"
              :class="{ active: viewMode === mode.id }"
              :aria-pressed="viewMode === mode.id"
              @click="setViewMode(mode.id)"
            >
              {{ mode.label }}
            </button>
          </div>
          <button
            type="button"
            class="button tiny ghost"
            title="Cambiar modo de visualización"
            @click="cycleViewMode"
          >
            Ciclo →
          </button>
        </div>

        <div v-if="busy" class="busy-overlay">
          <span class="spinner" aria-hidden="true" />
          Procesando geometría…
        </div>
      </section>

      <aside class="sidebar">
        <section class="panel">
          <div class="panel-heading">
            <h2>Archivo</h2>
            <span class="panel-kicker">Entrada</span>
          </div>
          <p class="file-name">{{ sourceLabel }}</p>
          <p class="muted">{{ sourceSize }}</p>
          <div class="button-row">
            <button type="button" class="button primary" @click="openFileDialog">Importar</button>
            <button type="button" class="button ghost" @click="onDemo">Cubo demo</button>
          </div>
          <button
            v-if="hasMesh"
            type="button"
            class="button subtle full"
            :disabled="busy"
            @click="clearMesh"
          >
            Vaciar escena
          </button>
          <input
            ref="fileInput"
            class="visually-hidden"
            type="file"
            accept=".stl,.obj,.ply,.glb"
            @change="onFileChange"
          >
        </section>

        <section class="panel">
          <div class="panel-heading">
            <h2>Inspector</h2>
            <span class="panel-kicker">Estadísticas</span>
          </div>
          <dl class="stats-grid">
            <template v-for="row in statsRows" :key="row.label">
              <dt>{{ row.label }}</dt>
              <dd :class="{ warning: row.label === 'Degenerados' && stats && stats.degenerate > 0 }">
                {{ row.value }}
              </dd>
            </template>
          </dl>
        </section>

        <section class="panel">
          <div class="panel-heading">
            <h2>Limpieza</h2>
            <span class="panel-kicker">Weld + normales</span>
          </div>
          <label class="field">
            <span>Tolerancia de soldadura</span>
            <input v-model.number="tolerance" type="number" min="0" step="0.0001" >
          </label>
          <button type="button" class="button primary full" :disabled="busy || !hasMesh" @click="cleanup(tolerance)">
            Soldar y limpiar
          </button>
          <div class="button-row">
            <button type="button" class="button ghost" :disabled="busy || !hasMesh" @click="removeDegenerate">
              Quitar degenerados
            </button>
            <button type="button" class="button ghost" :disabled="busy || !hasMesh" @click="repairNormals">
              Reparar normales
            </button>
          </div>
        </section>

        <section class="panel">
          <div class="panel-heading">
            <h2>Suavizado</h2>
            <span class="panel-kicker">Laplaciano</span>
          </div>
          <div class="field-pair">
            <label class="field">
              <span>Iteraciones</span>
              <input v-model.number="smoothIterations" type="number" min="1" max="20" step="1" >
            </label>
            <label class="field">
              <span>Lambda λ</span>
              <input v-model.number="smoothLambda" type="number" min="0.05" max="1" step="0.05" >
            </label>
          </div>
          <label class="checkbox">
            <input v-model="preserveBoundary" type="checkbox" >
            <span>Preservar frontera</span>
          </label>
          <button
            type="button"
            class="button primary full"
            :disabled="busy || !hasMesh"
            @click="smoothMesh(smoothIterations, smoothLambda, preserveBoundary)"
          >
            Aplicar suavizado
          </button>
        </section>

        <section class="panel">
          <div class="panel-heading">
            <h2>Decimación</h2>
            <span class="panel-kicker">Rejilla</span>
          </div>
          <div class="reduction-grid">
            <button
              v-for="reduction in reductions"
              :key="reduction"
              type="button"
              class="button tiny"
              :class="decimateReduction === reduction ? 'primary' : 'ghost'"
              :disabled="busy || !hasMesh"
              @click="decimateReduction = reduction"
            >
              −{{ reductionPercentLabel(reduction) }}
            </button>
          </div>
          <p class="muted">
            Objetivo: {{ formatInteger(decimateTarget) }} triángulos
            ({{ stats ? formatInteger(stats.triangles) : '0' }} actuales)
          </p>
          <button
            type="button"
            class="button primary full"
            :disabled="busy || !hasMesh"
            @click="decimateMesh(decimateReduction)"
          >
            Reducir malla
          </button>
        </section>

        <section class="panel">
          <div class="panel-heading">
            <h2>Exportar</h2>
            <span class="panel-kicker">Salida</span>
          </div>
          <div class="button-row">
            <button type="button" class="button primary" :disabled="busy || !hasMesh" @click="exportMesh('stl')">
              Descargar STL
            </button>
            <button type="button" class="button ghost" :disabled="busy || !hasMesh" @click="exportMesh('obj')">
              Descargar OBJ
            </button>
          </div>
        </section>

        <p v-if="error" class="message error" role="alert">{{ error }}</p>
        <p v-else-if="notice" class="message notice" role="status">{{ notice }}</p>
      </aside>
    </main>

    <footer class="footer">
      <span>Cálculo geométrico en Rust compilado a WebAssembly</span>
      <span>Buffers tipados directos a THREE.BufferGeometry</span>
    </footer>
  </div>
</template>
