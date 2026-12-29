// Checks the programs of the site's content (src/content) with the WebAssembly
// build of valo:
//
// - every <Example> runs as it would in the page. Each comment `# → text` must be
//   a line of its output, in this order. An example that ends with an error must
//   say so with a comment `# error[CODE]`, and one with that comment must fail.
// - every <Code lang="valo"> compiles. These are the programs that a browser
//   cannot run (processes, network, tasks, keys).
// - a link to a heading (`<DocLink to="language/records#methods">`) finds it. The
//   build checks links to pages.
//
//   npm run docs:check                 every collection and version
//   npm run docs:check -- docs/v0.1    one version, or any path below src/content
//
// Needs the wasm build (`npm run wasm`). Node runs this TypeScript directly.
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { parse } from 'svelte/compiler'
import { dedent } from '../src/lib/docs/widgets/dedent.ts'
import { check, initSync, run } from '../src/lib/valo/pkg/valo_web.js'

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const content = path.join(web, 'src/content')
const only = process.argv[2]

initSync({ module: fs.readFileSync(path.join(web, 'src/lib/valo/pkg/valo_web_bg.wasm')) })

const files = (fs.readdirSync(content, { recursive: true }) as string[])
  .filter((f) => f.endsWith('.svelte') && !f.split(path.sep).some((p) => p.startsWith('_')))
  .filter((f) => !only || f.startsWith(only))
  .sort()

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Node = any

/** The value of an attribute written as a literal: "text", {`…`}, {String.raw`…`}, {'…'}, {{ 'a': `…` }}. */
function value(attr: Node): unknown {
  if (attr.value === true) return true
  const parts = Array.isArray(attr.value) ? attr.value : [attr.value]
  if (parts.length === 1 && parts[0].type === 'ExpressionTag') return literal(parts[0].expression)
  return parts.map((p: Node) => (p.type === 'Text' ? p.data : '')).join('')
}

function literal(e: Node): unknown {
  switch (e.type) {
    case 'Literal':
      return e.value
    case 'TemplateLiteral':
      if (e.expressions.length) throw new Error('template literal with ${…}')
      return e.quasis.map((q: Node) => q.value.cooked).join('')
    case 'TaggedTemplateExpression':
      if (e.tag.type === 'MemberExpression' && e.tag.object.name === 'String' && e.tag.property.name === 'raw')
        return e.quasi.quasis.map((q: Node) => q.value.raw).join('')
      break
    case 'ObjectExpression':
      return Object.fromEntries(
        e.properties.map((p: Node) => [p.key.type === 'Identifier' ? p.key.name : p.key.value, literal(p.value)]),
      )
  }
  throw new Error(`not a literal: ${e.type}`)
}

function programs(fragment: Node, out: Node[] = []): Node[] {
  for (const n of fragment?.nodes ?? []) {
    if (n.type === 'Component' && (n.name === 'Example' || n.name === 'Code')) out.push(n)
    for (const key of ['fragment', 'consequent', 'alternate', 'body', 'pending', 'then', 'catch'])
      if (n[key]) programs(n[key], out)
  }
  return out
}

const lineOf = (source: string, offset: number) => source.slice(0, offset).split('\n').length

/** What is wrong with a program that runs, or ''. */
function runs(code: string, attrs: Record<string, unknown>): string {
  const files = attrs.files as Record<string, string> | undefined
  let stdout = ''
  let stderr = ''
  const r = run(code, {
    name: (attrs.name as string) ?? 'main.vl',
    stdin: attrs.stdin === undefined ? undefined : dedent(String(attrs.stdin)),
    files: files && Object.fromEntries(Object.entries(files).map(([k, v]) => [k, dedent(v)])),
    env: { LANG: 'C.UTF-8' },
    stdout: (t: string) => (stdout += t),
    stderr: (t: string) => (stderr += t),
  }) as { code: number }

  const expected = code.match(/# error\[(\w+)\]/)?.[1]
  const found = stderr.match(/^error\[(\w+)\]/m)?.[1]
  if (r.code !== 0 && !expected) return `exit ${r.code}, not announced with # error[…]\n${stderr}`
  if (expected && expected !== found) return `expected ${expected}, got ${found ?? 'no error'}`

  // A program with a compile error never prints.
  if (r.code === 2) return ''
  const lines = stdout.split('\n').map((l) => l.trimEnd())
  let at = 0
  for (const [, text] of code.matchAll(/# → (.*)$/gm)) {
    const next = lines.indexOf(text.trimEnd(), at)
    if (next < 0) return `not printed: ${text}\n${stdout}`
    at = next + 1
  }
  return ''
}

/** What is wrong with a program that is only shown, or ''. */
function compiles(code: string, name: string): string {
  const diagnostics = check(code, { name }) as { code: string; message: string }[]
  // E0508: the browser has no processes, network, tasks or keys.
  const wrong = diagnostics.filter((d) => d.code !== 'E0508')
  return wrong.map((d) => `${d.code}: ${d.message}`).join('\n')
}

/** The ids of a page's headings, as VersionedDocPage.svelte makes them. */
function headings(source: string): Set<string> {
  const ids = new Set<string>()
  for (const [, id, html] of source.matchAll(/<h[23](?: id="([^"]*)")?>(.*?)<\/h[23]>/g)) {
    const text = html
      .replace(/<[^>]*>/g, '')
      .replace(/&\w+;|\{'.*?'\}/g, '')
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s-]/gu, '')
      .trim()
    ids.add(id ?? text.replace(/\s+/g, '-'))
  }
  return ids
}

/** The links of a page to headings that do not exist. */
function lostAnchors(file: string, source: string): string[] {
  const [collection, version, ...rest] = file.split(path.sep)
  const root = path.join(content, collection, version)
  const folder = path.dirname(rest.join('/'))
  return [...source.matchAll(/\bto="([^":#]*)#([^"]+)"/g)].flatMap(([, to, anchor]) => {
    const slug = to.startsWith('.') ? path.join(folder, to) : to
    const page = [`${slug}.svelte`, `${slug}/index.svelte`].map((f) => path.join(root, f)).find((f) => fs.existsSync(f))
    const target = to === '' ? source : page && fs.readFileSync(page, 'utf8')
    return target && headings(target).has(anchor) ? [] : [`no heading ${to}#${anchor}`]
  })
}

let ran = 0
let compiled = 0
let failed = 0
for (const file of files) {
  const full = path.join(content, file)
  const source = fs.readFileSync(full, 'utf8')
  for (const lost of lostAnchors(file, source)) {
    failed++
    console.log(`✗ ${path.relative(web, full)}: ${lost}`)
  }
  for (const node of programs(parse(source, { modern: true }).fragment)) {
    let wrong: string
    try {
      const attrs: Record<string, unknown> = {}
      for (const a of node.attributes) if (a.type === 'Attribute') attrs[a.name] = value(a)
      const code = dedent(String(attrs.code ?? ''))
      if (node.name === 'Example') {
        ran++
        wrong = runs(code, attrs)
      } else {
        if (attrs.lang !== 'valo') continue
        compiled++
        wrong = compiles(code, String(attrs.title ?? 'main.vl'))
      }
    } catch (e) {
      wrong = (e as Error).message
    }
    if (!wrong) continue
    failed++
    console.log(`✗ ${path.relative(web, full)}:${lineOf(source, node.start)}: ${wrong.trimEnd()}\n`)
  }
}

console.log(`${files.length} pages: ${ran} examples ran, ${compiled} programs compiled, ${failed} wrong`)
process.exit(failed ? 1 : 0)
