// Helpers for the site's content in src/content/<collection>/<version>/….
//
//   npm run docs:new -- docs/v0.1/language/strings "Strings"
//       a new page; the dev server adds it to the navigation at once
//   npm run docs:new -- implementation/v0.1/runtime/ "Runtime"
//       a trailing / makes a section: runtime/index.svelte, whose children are
//       the pages you add to runtime/
//   npm run docs:version -- docs v0.2 [--from v0.1]
//       a new version of a collection: a copy of its newest version (or --from),
//       marked unreleased until you set "status": "current" in its version.json
//
// Node runs this TypeScript directly.
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const content = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src/content')
const [command, ...args] = process.argv.slice(2)

function fail(message: string): never {
  console.error(message)
  process.exit(64)
}

function page(title: string) {
  return `<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: ${JSON.stringify(title)},
    description: '',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Example } from '$lib/docs/widgets'
</script>

<p>Write the page here. Plain HTML is styled as prose; <code>&lt;h2&gt;</code> and <code>&lt;h3&gt;</code> make the table of contents.</p>

<Example
  code={\`
    print('hello')
  \`}
  expected="hello"
/>
`
}

if (command === 'new') {
  const [target, title] = args
  if (!target) fail('usage: npm run docs:new -- <collection>/<version>/<path>[/] ["Title"]')
  const section = target.endsWith('/')
  const clean = target.replace(/^\/+|\/+$/g, '').replace(/\.svelte$/, '')
  if (!/^[a-z][a-z0-9-]*\/v\d[^/]*\//.test(clean + '/'))
    fail(`${target}: start with a collection and a version folder, such as docs/v0.1/…`)
  const file = path.join(content, section ? `${clean}/index.svelte` : `${clean}.svelte`)
  if (fs.existsSync(file)) fail(`${path.relative(process.cwd(), file)} exists already`)
  const name = clean.split('/').pop()!
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, page(title ?? name.replace(/[-_]+/g, ' ').replace(/^\w/, (c) => c.toUpperCase())))
  console.log(`created ${path.relative(process.cwd(), file)}`)
  console.log(`it is at /${clean}; set its order in meta to place it among its siblings`)
} else if (command === 'version') {
  const [collection, id, flag, from] = args
  if (!collection || !id || !/^v\d+(\.\d+)*(-[\w.]+)?$/.test(id))
    fail('usage: npm run docs:version -- <collection> v0.2 [--from v0.1]')
  const base = path.join(content, collection)
  if (!fs.existsSync(base)) fail(`no collection ${collection} in src/content`)
  const dest = path.join(base, id)
  if (fs.existsSync(dest)) fail(`${collection}/${id} exists already`)
  const versions = fs
    .readdirSync(base)
    .filter((d) => /^v\d/.test(d))
    .sort((a, b) => b.localeCompare(a, undefined, { numeric: true }))
  const source = flag === '--from' ? from : versions[0]
  if (!source || !fs.existsSync(path.join(base, source))) fail(`no version to copy from (${source ?? 'none'})`)
  fs.cpSync(path.join(base, source), dest, { recursive: true })
  fs.writeFileSync(path.join(dest, 'version.json'), JSON.stringify({ label: id, status: 'next' }, null, 2) + '\n')
  console.log(`created ${collection}/${id} from ${source}, marked "next" (unreleased) in its version.json`)
  console.log(`when it is released, set "status": "current" and "released" there, and "archived" in older versions if you like`)
} else {
  fail('usage: npm run docs:new -- <collection>/<version>/<path>[/] ["Title"]\n       npm run docs:version -- <collection> <version> [--from <version>]')
}
