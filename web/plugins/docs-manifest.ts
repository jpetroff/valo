// Vite plugin: the site's content tree, read from src/content.
//
//   src/content/<collection>/collection.json     {"title": "Docs", "order": 1}
//   src/content/<collection>/<version>/version.json
//   src/content/<collection>/<version>/…pages…   Svelte components
//
// Each page says what it is in its module script:
//
//   <script module lang="ts">
//     export const meta = { title: 'Functions', order: 3 } satisfies DocMeta
//   </script>
//
// The plugin scans the tree on the dev server and at build time and serves it
// as the virtual module `virtual:valo-docs`: every collection with its versions
// and their page trees (titles, order, nesting), and a lazy loader per page.
// The dev server watches the tree: a collection, version, page or folder added
// or removed reloads the site with the new navigation; a change to a page's
// `meta` updates the navigation in place.
//
// Rules of the tree (README.md, "Content"):
// - every folder of src/content is a collection, served at /<folder>;
// - inside it, a folder named like a version (`v0.1`, `v1.2.3`, `v2.0-beta`) is a version;
// - `name.svelte` is the page `name`; `name/index.svelte` is the page `name`, and
//   the other pages of `name/` are its children;
// - a folder without `index.svelte` is a group: children, but no page of its own;
// - files and folders that start with `_` or `.` are not pages (shared widgets).
import fs from 'node:fs'
import path from 'node:path'
import { parse } from 'svelte/compiler'
import type { Logger, Plugin, ViteDevServer } from 'vite'
import {
  resolveTarget,
  walk,
  type DocCollection,
  type DocMeta,
  type DocNode,
  type DocsManifest,
  type DocVersion,
} from '../src/lib/docs/versioned/types.ts'

const VIRTUAL_ID = 'virtual:valo-docs'
const RESOLVED_ID = '\0' + VIRTUAL_ID
const VERSION_DIR = /^v\d+(\.\d+)*(-[\w.]+)?$/
const COLLECTION_DIR = /^[a-z][a-z0-9-]*$/
export const MANIFEST_EVENT = 'valo-docs:manifest'

export function docsManifest(options: { dir?: string } = {}): Plugin {
  let webRoot = process.cwd()
  let contentDir = ''
  let current: DocsManifest = { collections: [] }
  let server: ViteDevServer | undefined
  let logger: Logger | undefined

  /** Scan again; true when the navigation changed. */
  function rescan(): boolean {
    const problems: string[] = []
    const next = buildManifest(contentDir, webRoot, problems)
    problems.push(...brokenLinks(webRoot, next))
    for (const p of problems) logger?.warn(`content: ${p}`, { timestamp: true })
    const changed = JSON.stringify(next) !== JSON.stringify(current)
    current = next
    return changed
  }

  function invalidate() {
    const graph = server?.environments.client.moduleGraph
    const mod = graph?.getModuleById(RESOLVED_ID)
    if (mod) graph!.invalidateModule(mod)
  }

  const inTree = (file: string) => {
    const r = path.relative(contentDir, file)
    return !r.startsWith('..') && !path.isAbsolute(r)
  }
  const relevant = (file: string) =>
    inTree(file) && (file.endsWith('.svelte') || file.endsWith('.json') || !path.extname(file))

  return {
    name: 'valo-docs-manifest',
    configResolved(config) {
      webRoot = config.root
      logger = config.logger
      contentDir = path.resolve(webRoot, options.dir ?? 'src/content')
    },
    buildStart() {
      rescan()
    },
    configureServer(s) {
      server = s
      s.watcher.add(contentDir)
      // Pages and folders added or removed: new loaders, so reload the site.
      // Debounced, as copying a folder (a new version) adds many files at once.
      let timer: ReturnType<typeof setTimeout> | undefined
      let touched = ''
      const onTree = (file: string) => {
        if (!relevant(file)) return
        touched = path.relative(contentDir, file)
        clearTimeout(timer)
        timer = setTimeout(() => {
          if (!rescan()) return
          invalidate()
          logger?.info(`content: ${touched}: navigation rebuilt`, { timestamp: true })
          s.environments.client.hot.send({ type: 'full-reload' })
        }, 150)
      }
      for (const event of ['add', 'unlink', 'addDir', 'unlinkDir'] as const) s.watcher.on(event, onTree)
    },
    resolveId(id) {
      if (id === VIRTUAL_ID) return RESOLVED_ID
    },
    load(id) {
      if (id !== RESOLVED_ID) return
      const loaders = current.collections
        .flatMap((c) => c.versions.flatMap((v) => walk(v.root)))
        .filter((n) => n.file)
        .map((n) => `  ${JSON.stringify(`${n.collection}/${n.id}`)}: () => import(${JSON.stringify('/' + n.file)}),`)
      return [
        `export const manifest = ${JSON.stringify(current)}`,
        `export const loaders = {\n${loaders.join('\n')}\n}`,
        // Forwarded as a DOM event so the module that holds the manifest can stay free of HMR code.
        `if (import.meta.hot) import.meta.hot.on(${JSON.stringify(MANIFEST_EVENT)}, (m) => window.dispatchEvent(new CustomEvent(${JSON.stringify(MANIFEST_EVENT)}, { detail: m })))`,
      ].join('\n')
    },
    // A page or a json file was edited: if the navigation changed, send it. The
    // page itself updates through the Svelte plugin's HMR as usual.
    hotUpdate({ file, type }) {
      if (this.environment.name !== 'client' || type !== 'update' || !relevant(file)) return
      if (!rescan()) return
      invalidate()
      this.environment.hot.send({ type: 'custom', event: MANIFEST_EVENT, data: current })
    },
  }
}

const hidden = (name: string) => name.startsWith('_') || name.startsWith('.')

function buildManifest(contentDir: string, webRoot: string, problems: string[]): DocsManifest {
  const collections: DocCollection[] = []
  if (!fs.existsSync(contentDir)) return { collections }
  for (const entry of fs.readdirSync(contentDir, { withFileTypes: true })) {
    if (!entry.isDirectory() || hidden(entry.name)) continue
    if (!COLLECTION_DIR.test(entry.name)) {
      problems.push(`${entry.name}/: a collection name is lower case letters, digits and -; skipped`)
      continue
    }
    const dir = path.join(contentDir, entry.name)
    const info = readJson(path.join(dir, 'collection.json'), problems)
    const versions = readVersions(dir, entry.name, webRoot, problems)
    const preferred = versions.find((v) => v.status === 'current') ?? versions[0]
    collections.push({
      id: entry.name,
      title: typeof info.title === 'string' ? info.title : titleCase(entry.name),
      description: typeof info.description === 'string' ? info.description : undefined,
      order: typeof info.order === 'number' ? info.order : undefined,
      versions,
      defaultVersion: preferred?.id ?? '',
    })
  }
  collections.sort((a, b) => (a.order ?? Infinity) - (b.order ?? Infinity) || a.title.localeCompare(b.title))
  return { collections }
}

function readVersions(dir: string, collection: string, webRoot: string, problems: string[]): DocVersion[] {
  const versions: DocVersion[] = []
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (!entry.isDirectory() || hidden(entry.name)) continue
    if (!VERSION_DIR.test(entry.name)) {
      problems.push(`${collection}/${entry.name}/ is not a version name (v0.1, v1.2.3, v2.0-beta); skipped`)
      continue
    }
    const vdir = path.join(dir, entry.name)
    const info = readJson(path.join(vdir, 'version.json'), problems)
    versions.push({
      collection,
      id: entry.name,
      label: typeof info.label === 'string' ? info.label : entry.name,
      status: info.status === 'next' || info.status === 'archived' ? info.status : 'current',
      released: typeof info.released === 'string' ? info.released : undefined,
      root: readFolder(vdir, collection, entry.name, '', webRoot, problems),
    })
  }
  return versions.sort((a, b) => compareVersions(b.id, a.id))
}

function readFolder(
  dir: string,
  collection: string,
  version: string,
  slug: string,
  webRoot: string,
  problems: string[],
): DocNode {
  const index = path.join(dir, 'index.svelte')
  const hasIndex = fs.existsSync(index)
  const name = slug.split('/').pop() || version
  const meta = (hasIndex && readMeta(index, problems)) || { title: titleCase(name) }
  const node = makeNode(collection, version, slug, meta, hasIndex ? rel(webRoot, index) : undefined)

  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (hidden(entry.name)) continue
    const base = entry.name.replace(/\.svelte$/, '')
    const childSlug = slug ? `${slug}/${base}` : base
    if (entry.isDirectory()) {
      const child = readFolder(path.join(dir, entry.name), collection, version, childSlug, webRoot, problems)
      if (child.page || child.children.length) node.children.push(child)
    } else if (entry.name.endsWith('.svelte') && entry.name !== 'index.svelte') {
      const file = path.join(dir, entry.name)
      if (fs.existsSync(path.join(dir, base, 'index.svelte'))) {
        problems.push(`${rel(webRoot, file)} and ${base}/index.svelte are the same page; the folder wins`)
        continue
      }
      const meta = readMeta(file, problems) || { title: titleCase(base) }
      node.children.push(makeNode(collection, version, childSlug, meta, rel(webRoot, file)))
    }
  }
  node.children.sort((a, b) => (a.order ?? Infinity) - (b.order ?? Infinity) || a.title.localeCompare(b.title))
  return node
}

function makeNode(collection: string, version: string, slug: string, meta: DocMeta, file: string | undefined): DocNode {
  return {
    collection,
    id: slug ? `${version}/${slug}` : version,
    version,
    slug,
    title: meta.title,
    nav: meta.nav ?? meta.title,
    description: meta.description,
    order: meta.order,
    hidden: meta.hidden || undefined,
    badge: meta.badge,
    page: file !== undefined,
    file,
    children: [],
  }
}

const rel = (webRoot: string, file: string) => path.relative(webRoot, file).split(path.sep).join('/')
const titleCase = (name: string) => name.replace(/[-_]+/g, ' ').replace(/^\w/, (c) => c.toUpperCase())

function readJson(file: string, problems: string[]): Record<string, unknown> {
  if (!fs.existsSync(file)) return {}
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'))
  } catch (e) {
    problems.push(`${file}: ${(e as Error).message}`)
    return {}
  }
}

/** `export const meta = {…}` of a page's module script, as data. Only literals are allowed. */
function readMeta(file: string, problems: string[]): DocMeta | undefined {
  let ast
  try {
    ast = parse(fs.readFileSync(file, 'utf8'), { modern: true })
  } catch {
    return undefined // the dev server shows the syntax error when the page loads
  }
  for (const node of ast.module?.content.body ?? []) {
    if (node.type !== 'ExportNamedDeclaration' || node.declaration?.type !== 'VariableDeclaration') continue
    for (const d of node.declaration.declarations) {
      if (d.id.type !== 'Identifier' || d.id.name !== 'meta' || !d.init) continue
      try {
        const value = literal(d.init) as DocMeta
        if (value && typeof value.title === 'string') return value
        problems.push(`${file}: meta needs a string \`title\``)
      } catch (e) {
        problems.push(`${file}: ${(e as Error).message}`)
      }
      return undefined
    }
  }
  problems.push(`${file}: no \`export const meta\` in <script module>; titled after the file name`)
  return undefined
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function literal(node: any): unknown {
  switch (node.type) {
    case 'TSSatisfiesExpression':
    case 'TSAsExpression':
    case 'TSNonNullExpression':
      return literal(node.expression)
    case 'Literal':
      return node.value
    case 'TemplateLiteral':
      if (node.expressions.length) break
      return node.quasis.map((q: { value: { cooked: string } }) => q.value.cooked).join('')
    case 'UnaryExpression':
      if (node.operator === '-') return -(literal(node.argument) as number)
      break
    case 'ArrayExpression':
      return node.elements.map(literal)
    case 'ObjectExpression': {
      const out: Record<string, unknown> = {}
      for (const p of node.properties) {
        if (p.type !== 'Property' || p.computed) throw new Error('meta: only plain `key: value` properties')
        out[p.key.type === 'Identifier' ? p.key.name : String(p.key.value)] = literal(p.value)
      }
      return out
    }
  }
  throw new Error(`meta: only literal values (strings, numbers, booleans, arrays, objects), not ${node.type}`)
}

function compareVersions(a: string, b: string) {
  const parts = (v: string) => v.replace(/^v/, '').split(/[.-]/).map((x) => (/^\d+$/.test(x) ? Number(x) : x))
  const pa = parts(a)
  const pb = parts(b)
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const x = pa[i] ?? 0
    const y = pb[i] ?? 0
    if (x === y) continue
    if (typeof x === 'number' && typeof y === 'number') return x - y
    // A pre-release (`2.0-beta`) sorts before its release (`2.0`).
    if (typeof x === 'number') return 1
    if (typeof y === 'number') return -1
    return x.localeCompare(y)
  }
  return 0
}

/** `<DocLink to="…">` and `<Card to="…">` targets that are not pages. */
function brokenLinks(webRoot: string, m: DocsManifest): string[] {
  const pages = new Map<string, Set<string>>()
  for (const c of m.collections)
    pages.set(c.id, new Set(c.versions.flatMap((v) => walk(v.root)).filter((n) => n.page).map((n) => n.id)))
  const defaults = new Map(m.collections.map((c) => [c.id, c.defaultVersion]))
  const problems: string[] = []
  for (const c of m.collections) {
    for (const node of c.versions.flatMap((v) => walk(v.root))) {
      if (!node.file) continue
      const source = fs.readFileSync(path.join(webRoot, node.file), 'utf8')
      for (const match of source.matchAll(/<(?:DocLink|Card)\b[^>]*?\bto="([^"#]*)(?:#[^"]*)?"/g)) {
        const { collection, id } = resolveTarget(node, match[1])
        const ids = pages.get(collection)
        // Another collection without this version: its default version, as the site does.
        const fallback = `${defaults.get(collection)}${id.slice(id.indexOf('/') < 0 ? id.length : id.indexOf('/'))}`
        if (!ids || !(ids.has(id) || (collection !== c.id && ids.has(fallback))))
          problems.push(`${node.file}: link to "${match[1]}" (${collection}/${id}) is not a page`)
      }
    }
  }
  return problems
}
