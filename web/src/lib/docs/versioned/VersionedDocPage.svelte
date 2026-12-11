<!-- One page of the versioned docs: loads the page's Svelte component and frames
     it with breadcrumbs, title, table of contents and previous/next links. -->
<script lang="ts">
  import type { Component } from 'svelte'
  import { ArrowLeft, ArrowRight, ChevronRight, Info, Pencil } from '@lucide/svelte'
  import { REPO_URL } from '$lib/site'
  import { route } from '$lib/router.svelte'
  import { provideCurrentPage } from './context'
  import {
    ancestors,
    defaultVersion,
    docHref,
    findCollection,
    findNode,
    findVersion,
    loadPage,
    readingOrder,
    type DocNode,
  } from './registry.svelte'

  let { node }: { node: DocNode } = $props()

  provideCurrentPage(() => node)

  const collection = $derived(findCollection(node.collection))
  const version = $derived(findVersion(node.collection, node.version)!)
  const latest = $derived(findVersion(node.collection, defaultVersion(node.collection)))
  const crumbs = $derived(ancestors(node).slice(1))
  const order = $derived(readingOrder(node.collection, node.version))
  const at = $derived(order.findIndex((n) => n.id === node.id))
  const prev = $derived(at > 0 ? order[at - 1] : undefined)
  const next = $derived(at >= 0 ? order[at + 1] : undefined)
  const sameInLatest = $derived(latest && latest.id !== node.version ? findNode(node.collection, latest.id, node.slug) : undefined)

  // The page component, loaded on demand.
  let Page = $state<Component | undefined>()
  let failed = $state('')
  $effect(() => {
    const id = node.id
    let cancelled = false
    failed = ''
    const loading = loadPage(node)
    if (!loading) failed = `No page component for ${id}.`
    loading?.then(
      (m) => {
        if (!cancelled) Page = m.default
      },
      (e) => {
        if (!cancelled) failed = String(e)
      },
    )
    return () => {
      cancelled = true
      Page = undefined
    }
  })

  // Headings get ids and anchors; the table of contents follows the page, also
  // while widgets render late or the page changes on the dev server.
  let article: HTMLElement | undefined = $state()
  let toc = $state<{ id: string; text: string; depth: number }[]>([])
  let active = $state('')

  const slugify = (s: string) =>
    s
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s-]/gu, '')
      .trim()
      .replace(/\s+/g, '-')

  function scanHeadings() {
    if (!article) return
    const seen = new Set<string>()
    const found: typeof toc = []
    for (const h of article.querySelectorAll<HTMLElement>('.doc h2, .doc h3')) {
      if (h.closest('[data-no-toc]')) continue
      const text = (h.dataset.tocText ?? h.textContent ?? '').replace(/#$/, '').trim()
      if (!h.id) h.id = slugify(text)
      let id = h.id
      for (let n = 2; seen.has(id); n++) id = `${h.id}-${n}`
      h.id = id
      seen.add(id)
      if (!h.querySelector(':scope > a.anchor')) {
        h.dataset.tocText = text
        const a = document.createElement('a')
        a.className = 'anchor'
        a.href = `#${id}`
        a.ariaLabel = `Link to ${text}`
        a.textContent = '#'
        h.append(a)
      }
      found.push({ id, text, depth: h.tagName === 'H3' ? 3 : 2 })
    }
    if (JSON.stringify(found) !== JSON.stringify(toc)) toc = found
  }

  $effect(() => {
    if (!article || !Page) return
    scanHeadings()
    let pending = 0
    const mo = new MutationObserver(() => {
      cancelAnimationFrame(pending)
      pending = requestAnimationFrame(scanHeadings)
    })
    mo.observe(article, { childList: true, subtree: true })
    const id = decodeURIComponent(route.hash.slice(1))
    if (id) requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView())
    return () => {
      mo.disconnect()
      cancelAnimationFrame(pending)
    }
  })

  $effect(() => {
    if (!article || toc.length === 0) return
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) active = e.target.id
      },
      { rootMargin: '-80px 0px -70% 0px' },
    )
    for (const h of toc) {
      const el = document.getElementById(h.id)
      if (el) io.observe(el)
    }
    return () => io.disconnect()
  })

  $effect(() => {
    document.title = `${node.title} · valo ${version.label}${collection && collection.id !== 'docs' ? ' ' + collection.title.toLowerCase() : ''}`
  })
</script>

<div class="flex gap-10">
  <article bind:this={article} class="min-w-0 flex-1 pb-24">
    {#if latest && latest.id !== node.version}
      <div class="mb-6 flex items-start gap-3 rounded-spark-control border border-spark-warning-border bg-spark-warning-surface px-4 py-3 text-sm text-spark-warning-text">
        <Info class="mt-0.5 size-4 shrink-0" />
        <p>
          These pages are for valo <strong>{version.label}</strong>{version.status === 'next' ? ', which is not released yet' : ''}.
          The current version is <a class="underline" href={docHref(sameInLatest?.page ? sameInLatest : latest.root)}>{latest.label}</a>.
        </p>
      </div>
    {/if}

    <nav aria-label="Breadcrumbs" class="mb-3 flex flex-wrap items-center gap-1 text-sm text-spark-text-muted">
      <a href={docHref(version.root)} class="hover:text-spark-text">{version.root.nav}</a>
      {#each crumbs as c (c.id)}
        <ChevronRight class="size-3.5" />
        {#if c.page}<a href={docHref(c)} class="hover:text-spark-text">{c.nav}</a>{:else}<span>{c.nav}</span>{/if}
      {/each}
    </nav>

    <div class="doc">
      <h1 class="!mb-3" data-no-toc>{node.title}</h1>
      {#if node.description}<p class="!mt-0 text-lg leading-relaxed text-spark-text-muted">{node.description}</p>{/if}

      {#if failed}
        <p class="text-spark-error-text">This page could not be loaded: {failed}</p>
      {:else if Page}
        {#key node.id}<Page />{/key}
      {:else}
        <p class="text-spark-text-muted">Loading…</p>
      {/if}
    </div>

    <nav class="mt-16 grid grid-cols-2 gap-4 border-t border-spark-border pt-6 text-sm">
      {#if prev}
        <a href={docHref(prev)} class="rounded-spark-control border border-spark-border p-4 hover:bg-spark-secondary-hover">
          <span class="flex items-center gap-1 text-spark-text-muted"><ArrowLeft class="size-3.5" /> Previous</span>
          <span class="mt-1 block font-medium">{prev.nav}</span>
        </a>
      {:else}<span></span>{/if}
      {#if next}
        <a href={docHref(next)} class="rounded-spark-control border border-spark-border p-4 text-right hover:bg-spark-secondary-hover">
          <span class="flex items-center justify-end gap-1 text-spark-text-muted">Next <ArrowRight class="size-3.5" /></span>
          <span class="mt-1 block font-medium">{next.nav}</span>
        </a>
      {/if}
    </nav>
  </article>

  <aside class="sticky top-20 hidden max-h-[calc(100vh-6rem)] w-56 shrink-0 self-start overflow-y-auto text-sm xl:block">
    {#if toc.length > 1}
      <p class="mb-2 text-xs font-medium tracking-wide text-spark-text-muted uppercase">On this page</p>
      <ul class="space-y-1 border-l border-spark-border">
        {#each toc as h (h.id)}
          <li>
            <a
              href="#{h.id}"
              class="-ml-px block border-l py-0.5 leading-snug transition-colors
                {h.depth === 3 ? 'pl-6 text-[13px]' : 'pl-3'}
                {active === h.id ? 'border-spark-action text-spark-text' : 'border-transparent text-spark-text-muted hover:text-spark-text'}"
              >{h.text}</a
            >
          </li>
        {/each}
      </ul>
    {/if}
    {#if node.file}
      <div class="text-xs text-spark-text-muted {toc.length > 1 ? 'mt-6 border-t border-spark-border pt-4' : ''}">
        <a class="flex items-center gap-1 hover:text-spark-text" href="{REPO_URL}/blob/main/web/{node.file}" target="_blank" rel="noreferrer">
          <Pencil class="size-3" /> Edit this page
        </a>
      </div>
    {/if}
  </aside>
</div>
