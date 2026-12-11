// The module that plugins/docs-manifest.ts serves: the versioned docs as scanned
// from src/content/docs.
declare module 'virtual:valo-docs' {
  import type { Component } from 'svelte'
  import type { DocsManifest } from '$lib/docs/versioned/types'

  export const manifest: DocsManifest
  /** One lazy import per page, by page id (`v0.1/language/functions`). */
  export const loaders: Record<string, () => Promise<{ default: Component }>>
}
