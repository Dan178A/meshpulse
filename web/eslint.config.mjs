import withNuxt from './.nuxt/eslint.config.mjs'

export default withNuxt([
  {
    ignores: ['public/wasm/**', '.nuxt/**', '.output/**', 'dist/**']
  }
])
