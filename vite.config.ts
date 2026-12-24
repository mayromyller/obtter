import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // O SDK tem os próprios testes; `example/` é um projeto à parte.
  test: { include: ['src/**/*.test.ts'] },
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**', '**/example/**'] } },
})
