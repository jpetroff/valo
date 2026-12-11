// The page being shown, for widgets that link or list relative to it
// (DocLink, Card, ChildPages). Set by VersionedDocPage.
import { getContext, setContext } from 'svelte'
import type { DocNode } from './types'

const KEY = Symbol('valo-doc-page')

export const provideCurrentPage = (get: () => DocNode) => setContext(KEY, get)

export function currentPage(): DocNode {
  const get = getContext<(() => DocNode) | undefined>(KEY)
  if (!get) throw new Error('docs widget used outside a versioned docs page')
  return get()
}
