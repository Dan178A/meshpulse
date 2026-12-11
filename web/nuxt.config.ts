export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: false },
  modules: ['@nuxt/eslint'],
  css: ['~/assets/css/main.css'],
  app: {
    head: {
      title: 'MeshPulse — Estudio de mallas 3D',
      htmlAttrs: { lang: 'es' },
      meta: [
        {
          name: 'description',
          content:
            'Visor y estudio 3D en el navegador: limpia, suaviza, decima y exporta mallas STL, OBJ, PLY y GLB con un motor Rust/WASM.'
        },
        { name: 'theme-color', content: '#0a0907' }
      ]
    }
  },
  typescript: {
    strict: true,
    typeCheck: false
  }
})
