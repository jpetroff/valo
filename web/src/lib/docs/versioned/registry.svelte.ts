// The site's content as the browser sees it: the manifest that the Vite plugin
// builds from src/content, and lookups over it. The manifest is state, so on
// the dev server the navigation follows edits to a page's `meta` without a
// reload (the plugin sends the new manifest; see plugins/docs-manifest.ts).
import { loaders, manifest as initial } from 'virtual:valo-docs'
import {
  resolveTarget,
  walk,
  type DocCollection,
  type DocNode,
  type DocsManifest,
  type DocVersion,
} from './types'

export type { DocCollection, DocMeta, DocNode, DocVersion } from './types'

export const content = $state<{ manifest: DocsManifest }>({ manifest: initial })

if (import.meta.hot) {
  window.addEventListener('valo-docs:manifest', (e) => {
    content.manifest = (e as CustomEvent<DocsManifest>).detail
  })
}

/** URL part that always means a collection's default version. */
export const LATEST = 'latest'

export const collections = (): DocCollection[] => content.manifest.collections
export const findCollection = (id: string) => content.manifest.collections.find((c) => c.id === id)

export const versions = (collection: string): DocVersion[] => findCollection(collection)?.versions ?? []
export const defaultVersion = (collection: string): string => findCollection(collection)?.defaultVersion ?? ''

export function findVersion(collection: string, id: string): DocVersion | undefined {
  const c = findCollection(collection)
  const want = id === LATEST ? c?.defaultVersion : id
  return c?.versions.find((v) => v.id === want)
}

export function findNode(collection: string, version: string, slug: string): DocNode | undefined {
  const v = findVersion(collection, version)
  return v && walk(v.root).find((n) => n.slug === slug)
}

export function findById(collection: string, id: string): DocNode | undefined {
  const [version, ...rest] = id.split('/')
  return findNode(collection, version, rest.join('/'))
}

/** The page's ancestors, from the version root down to its parent. */
export function ancestors(node: DocNode): DocNode[] {
  const v = findVersion(node.collection, node.version)
  if (!v) return []
  const path: DocNode[] = []
  const search = (n: DocNode): boolean => {
    if (n.id === node.id) return true
    path.push(n)
    for (const c of n.children) if (search(c)) return true
    path.pop()
    return false
  }
  search(v.root)
  return path
}

/** Pages of a version in reading order (the order of the sidebar), for previous/next links. */
export function readingOrder(collection: string, version: string): DocNode[] {
  const v = findVersion(collection, version)
  if (!v) return []
  const out: DocNode[] = []
  const visit = (n: DocNode) => {
    if (n.hidden) return
    if (n.page) out.push(n)
    n.children.forEach(visit)
  }
  visit(v.root)
  return out
}

export const docHref = (node: Pick<DocNode, 'collection' | 'version' | 'slug'>, hash = '') =>
  `/${node.collection}/${node.version}${node.slug ? '/' + node.slug : ''}${hash}`

/** Where `to` (as written in a page, see resolveTarget) leads from `from`, and the page it reaches. */
export function linkFrom(from: DocNode, to: string): { href: string; node: DocNode | undefined } {
  const hashAt = to.indexOf('#')
  const path = hashAt < 0 ? to : to.slice(0, hashAt)
  const hash = hashAt < 0 ? '' : to.slice(hashAt)
  if (!path) return { href: hash, node: from }
  const target = resolveTarget(from, path)
  let node = findById(target.collection, target.id)
  // Another collection may not have this version: use its default one.
  if (!node && target.collection !== from.collection) {
    const slug = target.id.split('/').slice(1).join('/')
    node = findNode(target.collection, defaultVersion(target.collection), slug)
  }
  if (node) return { href: docHref(node, hash), node }
  const [version, ...rest] = target.id.split('/')
  return { href: docHref({ collection: target.collection, version, slug: rest.join('/') }, hash), node: undefined }
}

export const loadPage = (node: DocNode) => loaders[`${node.collection}/${node.id}`]?.()
