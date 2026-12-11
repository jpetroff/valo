// Runs every <Example> of the site's content (src/content) with the
// WebAssembly build of valo, as the page would, and compares the output with
// the example's `expected`. Examples without `expected` are listed with their
// exit code, so an error shown on purpose stays visible.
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
import { initSync, run } from '../src/lib/valo/pkg/valo_web.js'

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

function examples(fragment: Node, out: Node[] = []): Node[] {
  for (const n of fragment?.nodes ?? []) {
    if (n.type === 'Component' && n.name === 'Example') out.push(n)
    for (const key of ['fragment', 'consequent', 'alternate', 'body', 'pending', 'then', 'catch'])
      if (n[key]) examples(n[key], out)
  }
  return out
}

const lineOf = (source: string, offset: number) => source.slice(0, offset).split('\n').length
const norm = (s: string) => s.replace(/[ \t]+$/gm, '').trimEnd()

let total = 0
let failed = 0
let unchecked = 0
for (const file of files) {
  const full = path.join(content, file)
  const source = fs.readFileSync(full, 'utf8')
  for (const ex of examples(parse(source, { modern: true }).fragment)) {
    total++
    const where = `${path.relative(web, full)}:${lineOf(source, ex.start)}`
    const attrs: Record<string, unknown> = {}
    try {
      for (const a of ex.attributes) if (a.type === 'Attribute') attrs[a.name] = value(a)
    } catch (e) {
      failed++
      console.log(`✗ ${where}: ${(e as Error).message}`)
      continue
    }
    const code = dedent(String(attrs.code ?? ''))
    const files = attrs.files as Record<string, string> | undefined
    let printed = ''
    const r = run(code, {
      name: (attrs.name as string) ?? 'main.vl',
      stdin: attrs.stdin === undefined ? undefined : dedent(String(attrs.stdin)),
      files: files && Object.fromEntries(Object.entries(files).map(([k, v]) => [k, dedent(v)])),
      env: { LANG: 'C.UTF-8' },
      stdout: (t: string) => (printed += t),
      stderr: (t: string) => (printed += t),
    }) as { code: number }
    if (attrs.expected === undefined) {
      unchecked++
      const first = printed.split('\n').find((l) => l.startsWith('error')) ?? ''
      console.log(`· ${where}: exit ${r.code}${first ? `  ${first}` : ''}`)
    } else if (norm(printed) !== norm(dedent(String(attrs.expected)))) {
      failed++
      console.log(`✗ ${where}: output differs\n--- expected\n${norm(dedent(String(attrs.expected)))}\n--- printed (exit ${r.code})\n${norm(printed)}\n`)
    }
  }
}

console.log(`\n${total} examples in ${files.length} pages: ${total - failed - unchecked} match, ${unchecked} without expected output, ${failed} failed`)
process.exit(failed ? 1 : 0)
