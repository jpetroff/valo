// Markdown of a doc page -> HTML pieces and runnable examples.
//
// Every ```valo block becomes an interactive example. Conventions of the
// manual (docs/lang/README.md) are kept:
//   - a ```stdin block right before a program is that program's input;
//   - a plain or ```text block right after a program with no `# →` comments
//     is all that the program prints, so it becomes the expected output;
//   - a program whose first line is a comment naming a file (`# lib/units.vl`)
//     is that file: every example on the page can import it.
import { Marked, type Token, type Tokens } from 'marked'
import { highlight } from '$lib/highlight'
import { resolveLink } from './content'

export type Segment =
  | { kind: 'html'; html: string }
  | {
      kind: 'example'
      code: string
      stdin?: string
      expected?: string
      /** The program's file name: main.vl, or the name its first line gives. */
      name: string
      /** Other files of the page (named blocks), by path. */
      files?: Record<string, string>
      key: string
    }

export interface TocEntry {
  id: string
  text: string
  depth: number
}

export interface Rendered {
  segments: Segment[]
  toc: TocEntry[]
}

/** GitHub-style heading anchors, so links like `05-…md#closures` land. */
function slugger() {
  const seen = new Map<string, number>()
  return (text: string) => {
    const base = text
      .toLowerCase()
      .replace(/<[^>]+>/g, '')
      .replace(/[^\p{L}\p{N}\s_-]/gu, '')
      .trim()
      .replace(/\s/g, '-')
    const n = seen.get(base) ?? 0
    seen.set(base, n + 1)
    return n ? `${base}-${n}` : base
  }
}

const plainText = (tokens: Token[]): string =>
  tokens.map((t) => ('tokens' in t && t.tokens ? plainText(t.tokens) : 'text' in t ? t.text : '')).join('')

export function renderPage(markdown: string, path: string): Rendered {
  const slug = slugger()
  const toc: TocEntry[] = []

  const marked = new Marked({
    gfm: true,
    renderer: {
      heading({ tokens, depth }) {
        const text = plainText(tokens)
        const id = slug(text)
        if (depth === 2 || depth === 3) toc.push({ id, text, depth })
        const inner = this.parser.parseInline(tokens)
        const anchor = depth > 1 ? `<a class="anchor" href="#${id}" aria-hidden="true">#</a>` : ''
        return `<h${depth} id="${id}">${inner}${anchor}</h${depth}>\n`
      },
      link({ href, title, tokens }) {
        const target = resolveLink(path, href)
        const inner = this.parser.parseInline(tokens)
        const t = title ? ` title="${title}"` : ''
        const ext = target.external ? ' target="_blank" rel="noreferrer"' : ''
        return `<a href="${target.href}"${t}${ext}>${inner}</a>`
      },
      code({ text, lang }) {
        return highlight(text, (lang ?? '').trim())
      },
    },
  })

  const tokens = marked.lexer(markdown)

  // Blocks that name their file, such as `# lib/shapes.vl`.
  const fileName = (code: string) => code.match(/^#\s*([\w./-]+\.vl)\s*$/m)?.[1]
  const pageFiles: Record<string, string> = {}
  for (const t of tokens) {
    if (t.type !== 'code' || (t.lang ?? '').trim() !== 'valo') continue
    const first = t.text.split('\n', 1)[0]
    const name = fileName(first)
    if (name && name !== 'main.vl') pageFiles[name] = t.text
  }
  const filesFor = (code: string) => {
    const own = fileName(code.split('\n', 1)[0])
    const entries = Object.entries(pageFiles).filter(([name]) => name !== own)
    return entries.length ? Object.fromEntries(entries) : undefined
  }
  const segments: Segment[] = []
  let pending: Token[] = []

  const flush = () => {
    if (!pending.length) return
    const chunk = Object.assign(pending, { links: tokens.links })
    segments.push({ kind: 'html', html: marked.parser(chunk) })
    pending = []
  }

  const isCode = (t: Token | undefined, lang?: string): t is Tokens.Code =>
    t?.type === 'code' && (lang === undefined || ((t as Tokens.Code).lang ?? '').trim() === lang)
  /** The next token after i that is not blank space. */
  const nextIndex = (i: number) => {
    let j = i + 1
    while (tokens[j]?.type === 'space') j++
    return j
  }

  let n = 0
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i]
    if (isCode(t, 'stdin') && isCode(tokens[nextIndex(i)], 'valo')) {
      // Consumed by the program that follows.
      continue
    }
    if (isCode(t, 'valo')) {
      let stdin: string | undefined
      let k = i - 1
      while (tokens[k]?.type === 'space') k--
      if (isCode(tokens[k], 'stdin')) stdin = (tokens[k] as Tokens.Code).text + '\n'

      let expected: string | undefined
      const j = nextIndex(i)
      if (!t.text.includes('# →') && (isCode(tokens[j], '') || isCode(tokens[j], 'text'))) {
        expected = (tokens[j] as Tokens.Code).text
        i = j
      }
      flush()
      segments.push({
        kind: 'example',
        code: t.text,
        name: fileName(t.text.split('\n', 1)[0]) ?? 'main.vl',
        stdin,
        expected,
        files: filesFor(t.text),
        key: `${path}#${n++}`,
      })
      continue
    }
    pending.push(t)
  }
  flush()
  return { segments, toc }
}
