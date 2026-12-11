// Shapes of the site's content, shared by the Vite plugin that scans
// src/content (plugins/docs-manifest.ts) and the site that shows it.
// No imports here: the plugin runs in Node, this file also in the browser.
//
// src/content/<collection>/<version>/<pages…>
//   collection: a part of the site with its own header link, sidebar and URL
//               (`docs` → /docs, `implementation` → /implementation)
//   version:    one version of that collection (`v0.1`), with its own page tree

/** What a page says about itself: `export const meta = {…} satisfies DocMeta` in its module script. */
export interface DocMeta {
  title: string
  /** Shorter label for the sidebar. */
  nav?: string
  /** One sentence: shown under the title and on cards that link here. */
  description?: string
  /** Position among siblings, lower first. Pages without one come after, by title. */
  order?: number
  /** Routable, but not listed in the navigation. */
  hidden?: boolean
  /** A short tag after the label in the sidebar ("new", "draft"). */
  badge?: string
}

export interface DocNode {
  /** The collection folder: `docs`, `implementation`. */
  collection: string
  /** `<version>/<slug>`, unique within the collection; a version's root page is just `<version>`. */
  id: string
  version: string
  /** Path inside the version: '' for its root, else like 'language/functions'. */
  slug: string
  title: string
  nav: string
  description?: string
  order?: number
  hidden?: boolean
  badge?: string
  /** False for a folder without index.svelte: a group in the navigation only. */
  page: boolean
  /** The source file, relative to web/ (for "edit this page"). */
  file?: string
  children: DocNode[]
}

export interface DocVersion {
  collection: string
  /** The folder name, which is also the URL part: `v0.1`. */
  id: string
  label: string
  /** `current`: released (the newest is the default); `next`: unreleased; `archived`: kept for reference. */
  status: 'current' | 'next' | 'archived'
  released?: string
  root: DocNode
}

export interface DocCollection {
  /** The folder name, which is also the first URL part. */
  id: string
  /** From collection.json; the header link. */
  title: string
  description?: string
  order?: number
  versions: DocVersion[]
  defaultVersion: string
}

export interface DocsManifest {
  collections: DocCollection[]
}

/**
 * A link target as written in a page:
 * - `a/b` or `/a/b`: from the root of the page's version;
 * - `./b`, `../b`: from the folder of the page (a folder's index page is inside its folder);
 * - `implementation:pipeline/lexer`: in another collection, from its root.
 * Returns the collection and the page id (`<version>/<slug>`) without the `#anchor`.
 * For another collection the version is the page's own; the caller falls back to
 * that collection's default version when it has no such version.
 */
export function resolveTarget(
  from: Pick<DocNode, 'collection' | 'version' | 'slug' | 'file'>,
  to: string,
): { collection: string; id: string } {
  const other = to.match(/^([a-z][\w-]*):(.*)$/)
  if (other) {
    const slug = other[2].replace(/^\/+|\/+$/g, '')
    return { collection: other[1], id: slug ? `${from.version}/${slug}` : from.version }
  }
  let slug: string
  if (to.startsWith('./') || to.startsWith('../')) {
    const isIndex = from.file?.endsWith('/index.svelte') ?? false
    const parts = (isIndex ? from.slug : from.slug.split('/').slice(0, -1).join('/')).split('/').filter(Boolean)
    for (const seg of to.split('/')) {
      if (seg === '..') parts.pop()
      else if (seg && seg !== '.') parts.push(seg)
    }
    slug = parts.join('/')
  } else {
    slug = to.replace(/^\/+|\/+$/g, '')
  }
  return { collection: from.collection, id: slug ? `${from.version}/${slug}` : from.version }
}

/** Every node of a tree, depth first, parents before children. */
export function walk(node: DocNode, out: DocNode[] = []): DocNode[] {
  out.push(node)
  for (const c of node.children) walk(c, out)
  return out
}
