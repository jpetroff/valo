import path from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vite'
import { docsManifest } from './plugins/docs-manifest.ts'

export default defineConfig({
  plugins: [tailwindcss(), svelte(), docsManifest()],
  resolve: {
    alias: {
      $lib: path.resolve('./src/lib'),
      // Valo source tree, so docs and examples can be imported with ?raw
      $valo: path.resolve('..'),
      $public: path.resolve('./public')
    },
  },
  server: {
    // Allow importing ../docs and ../examples
    fs: { allow: ['..'] },
    allowedHosts: true,
  },
})
