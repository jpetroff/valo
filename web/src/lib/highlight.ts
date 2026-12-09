// Syntax highlighting with Shiki, using the TextMate grammar of the VS Code
// extension (tooling/vscode/syntaxes), so the site and the editor agree.
// The JavaScript regex engine keeps Oniguruma's wasm out of the bundle.
import { createHighlighterCore, type HighlighterCore } from 'shiki/core'
import { createJavaScriptRegexEngine } from 'shiki/engine/javascript'
import valoGrammar from '$valo/tooling/vscode/syntaxes/valo.tmLanguage.json'

export const THEME = 'github-dark-default'

/** Fence names in the docs mapped to a loaded grammar; others render as plain text. */
const ALIASES: Record<string, string> = { valo: 'valo', vl: 'valo', bash: 'bash', sh: 'bash', shell: 'bash' }

let highlighter: HighlighterCore | undefined

export const highlighterReady: Promise<HighlighterCore> = createHighlighterCore({
  themes: [import('shiki/themes/github-dark-default.mjs')],
  langs: [{ ...(valoGrammar as object), name: 'valo' } as never, import('shiki/langs/bash.mjs')],
  engine: createJavaScriptRegexEngine({ forgiving: true }),
}).then((h) => (highlighter = h))

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

/**
 * The code as HTML: a `<pre class="shiki">` with colored spans, or escaped text
 * in a plain `<pre>` before the highlighter has loaded or for unknown languages.
 */
export function highlight(code: string, lang = 'valo'): string {
  const grammar = ALIASES[lang]
  if (highlighter && grammar) {
    try {
      return highlighter.codeToHtml(code, { lang: grammar, theme: THEME })
    } catch {
      // fall through to plain text
    }
  }
  return `<pre class="shiki plain"><code>${escape(code)}</code></pre>`
}
