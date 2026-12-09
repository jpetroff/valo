// A small history router: the site has three kinds of page (home, docs,
// playground), so a framework router would be more than it needs.
// Same-origin <a href> clicks anywhere on the page are handled here.

export const route = $state({ path: location.pathname, hash: location.hash })

function scrollToHash() {
  const id = decodeURIComponent(location.hash.slice(1))
  // After the new page has rendered.
  requestAnimationFrame(() => {
    const el = id ? document.getElementById(id) : null
    if (el) el.scrollIntoView()
    else window.scrollTo(0, 0)
  })
}

export function navigate(href: string, { replace = false } = {}) {
  const url = new URL(href, location.href)
  const samePage = url.pathname === location.pathname
  if (replace) history.replaceState(null, '', url)
  else history.pushState(null, '', url)
  route.path = url.pathname
  route.hash = url.hash
  if (!samePage || url.hash) scrollToHash()
}

window.addEventListener('popstate', () => {
  route.path = location.pathname
  route.hash = location.hash
})

window.addEventListener('click', (e: MouseEvent) => {
  if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
  const a = (e.target as Element | null)?.closest?.('a')
  if (!a || a.target || a.hasAttribute('download')) return
  const url = new URL(a.href, location.href)
  if (url.origin !== location.origin) return
  // In-page anchors keep the browser's own behaviour.
  if (url.pathname === location.pathname && url.hash && url.search === location.search) return
  e.preventDefault()
  navigate(url.href)
})

if (location.hash) scrollToHash()
