// The documentation pages: the markdown of docs/lang and docs/impl in the
// repository, read at build time, so the site always shows the docs as they
// are in this checkout.

export interface Section {
  id: string
  title: string
  blurb: string
  pages: Page[]
}

export interface Page {
  section: string
  /** URL part: the file name without .md; '' for the section's README. */
  slug: string
  /** Repository path, such as docs/lang/05-bindings-and-functions.md. */
  path: string
  /** The page's # heading. */
  title: string
  /** Short label for navigation: "5 · Bindings and functions". */
  label: string
  markdown: string
  /** Moved-notice stubs: routable, but not listed. */
  hidden: boolean
}

const sources: Record<string, Record<string, string>> = {
  lang: import.meta.glob('$valo/docs/lang/*.md', { query: '?raw', import: 'default', eager: true }),
  impl: import.meta.glob('$valo/docs/impl/*.md', { query: '?raw', import: 'default', eager: true }),
}

const meta: Record<string, { title: string; blurb: string }> = {
  lang: {
    title: 'Language manual',
    blurb: 'The language as implemented today: syntax, values, functions, errors, records, modules and the standard library.',
  },
  impl: {
    title: 'Implementation',
    blurb: 'A textbook on how the compiler and the virtual machine are built, chapter by chapter, with references to the code.',
  },
}

function titleOf(markdown: string, fallback: string) {
  const m = markdown.match(/^#\s+(.+)$/m)
  return m ? m[1].replace(/`/g, '').trim() : fallback
}

function labelOf(file: string, title: string) {
  if (file === 'README') return 'Overview'
  const num = file.match(/^(\d+)-/)
  const appendix = file.match(/^appendix-([a-z])-/)
  // "5. Bindings and functions" -> "Bindings and functions", "Appendix A. Error codes" -> "Error codes"
  const short = title.replace(/^\d+\.?\s+/, '').replace(/^appendix\s*\w?[.:]\s*/i, '')
  if (num) return `${Number(num[1])} · ${short}`
  if (appendix) return `${appendix[1].toUpperCase()} · ${short}`
  return short
}

export const sections: Section[] = Object.entries(sources).map(([id, files]) => {
  const pages = Object.entries(files)
    .map(([key, markdown]): Page => {
      const file = key.split('/').pop()!.replace(/\.md$/, '')
      const title = titleOf(markdown, file)
      return {
        section: id,
        slug: file === 'README' ? '' : file,
        path: `docs/${id}/${file}.md`,
        title,
        label: labelOf(file, title),
        markdown,
        hidden: /^#\s+Moved\b/m.test(markdown),
      }
    })
    .sort((a, b) => (a.slug === '' ? -1 : b.slug === '' ? 1 : a.slug.localeCompare(b.slug)))
  return { id, ...meta[id], pages }
})

export function findPage(section: string, slug: string): Page | undefined {
  return sections.find((s) => s.id === section)?.pages.find((p) => p.slug === slug)
}

export const pageHref = (p: Pick<Page, 'section' | 'slug'>) => `/docs/${p.section}${p.slug ? '/' + p.slug : ''}`

/** Neighbours in reading order, for the links at the end of a page. */
export function neighbours(page: Page) {
  const list = sections.find((s) => s.id === page.section)!.pages.filter((p) => !p.hidden)
  const i = list.indexOf(page)
  return { prev: list[i - 1], next: list[i + 1] }
}

export const REPO_URL = 'https://github.com/jpetroff/valo'

/**
 * Where a link in a doc page goes: another page of the site, or the file on
 * GitHub for paths outside docs/ (source files, other READMEs).
 */
export function resolveLink(fromPath: string, href: string): { href: string; external: boolean } {
  if (/^[a-z][a-z0-9+.-]*:/i.test(href)) return { href, external: true }
  if (href.startsWith('#')) return { href, external: false }
  const url = new URL(href, `https://repo.invalid/${fromPath}`)
  const path = decodeURIComponent(url.pathname.slice(1))
  const m = path.match(/^docs\/(lang|impl)\/([^/]+)\.md$/)
  if (m) {
    const slug = m[2] === 'README' ? '' : m[2]
    if (findPage(m[1], slug)) return { href: pageHref({ section: m[1], slug }) + url.hash, external: false }
  }
  const kind = path.endsWith('/') || !/\.[a-z0-9]+$/i.test(path) ? 'tree' : 'blob'
  return { href: `${REPO_URL}/${kind}/main/${path}${url.hash}`, external: true }
}
