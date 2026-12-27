<!-- One page of the versioned docs: loads the page's Svelte component and frames
     it with breadcrumbs, title, table of contents and previous/next links. -->
<script lang="ts">
  import type { Component } from 'svelte'
  import IconArrowLeft from '@tabler/icons-svelte-runes/icons/arrow-left'
  import IconArrowRight from '@tabler/icons-svelte-runes/icons/arrow-right'
  import IconChevronRight from '@tabler/icons-svelte-runes/icons/chevron-right'
  import IconInfoCircle from '@tabler/icons-svelte-runes/icons/info-circle'
  import IconPencil from '@tabler/icons-svelte-runes/icons/pencil'
  import { Toc } from '$lib/components/ui/toc'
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
  // while widgets render late or the page changes on the dev server. Toc tracks
  // which heading is current.
  let article: HTMLElement | undefined = $state()
  let toc = $state<{ value: string; label: string; depth: number }[]>([])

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
      found.push({ value: id, label: text, depth: h.tagName === 'H3' ? 3 : 2 })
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

  const pager = 'rounded-spark-control border border-spark-divider transition-colors hover:border-spark-border-3 hover:bg-spark-secondary'

  $effect(() => {
    document.title = `${node.title} · valo ${version.label}${collection && collection.id !== 'docs' ? ' ' + collection.title.toLowerCase() : ''}`
  })
</script>

<div data-layout="row start" class="gap-10">
  <!-- A reading measure of about 70 characters, centred in the space beside the contents. -->
  <article bind:this={article} data-layout="grow" class="mx-auto max-w-[46rem] pb-24">
    {#if latest && latest.id !== node.version}
      <div data-layout="wide row start" class="mb-6 gap-spark-stack rounded-spark-control border border-spark-warning-border bg-spark-warning-surface text-spark-body text-spark-warning-text">
        <IconInfoCircle aria-hidden="true" class="mt-0.5 size-4 shrink-0" />
        <p>
          These pages are for valo <strong>{version.label}</strong>{version.status === 'next' ? ', which is not released yet' : ''}.
          The current version is <a class="underline" href={docHref(sameInLatest?.page ? sameInLatest : latest.root)}>{latest.label}</a>.
        </p>
      </div>
    {/if}

    <nav aria-label="Breadcrumbs" data-layout="row wrap" class="mb-3 gap-spark-list text-spark-body text-spark-text-muted">
      <a href={docHref(version.root)} class="transition-colors hover:text-spark-text">{version.root.nav}</a>
      {#each crumbs as c (c.id)}
        <IconChevronRight aria-hidden="true" class="size-3.5" />
        {#if c.page}<a href={docHref(c)} class="transition-colors hover:text-spark-text">{c.nav}</a>{:else}<span>{c.nav}</span>{/if}
      {/each}
    </nav>

    <div class="doc">
      <h1 class="!mb-3" data-no-toc>{node.title}</h1>
      {#if node.description}<p class="!mt-0 text-spark-h5 text-spark-text-muted">{node.description}</p>{/if}

      {#if failed}
        <p class="text-spark-error-text">This page could not be loaded: {failed}</p>
      {:else if Page}
        {#key node.id}<Page />{/key}
      {:else}
        <p class="text-spark-text-muted">Loading…</p>
      {/if}
    </div>

    <nav aria-label="Previous and next page" class="mt-14 grid grid-cols-2 gap-spark-stack border-t border-spark-divider pt-6 text-spark-body">
      {#if prev}
        <a href={docHref(prev)} data-layout="outer" class="{pager} group">
          <span data-layout="row" class="gap-spark-list text-spark-caption text-spark-text-muted"
            ><IconArrowLeft aria-hidden="true" class="size-3.5 transition-transform group-hover:-translate-x-0.5" /> Previous</span
          >
          <span class="mt-1 block font-spark-label">{prev.nav}</span>
        </a>
      {:else}<span></span>{/if}
      {#if next}
        <a href={docHref(next)} data-layout="outer" class="{pager} group text-right">
          <span data-layout="row" class="justify-end gap-spark-list text-spark-caption text-spark-text-muted"
            >Next <IconArrowRight aria-hidden="true" class="size-3.5 transition-transform group-hover:translate-x-0.5" /></span
          >
          <span class="mt-1 block font-spark-label">{next.nav}</span>
        </a>
      {/if}
    </nav>
  </article>

  <aside class="sticky top-20 hidden max-h-[calc(100vh-6rem)] w-52 shrink-0 overflow-y-auto text-spark-caption [scrollbar-width:thin] xl:block">
    {#if toc.length > 1}
      <!-- One current heading, measured below the sticky header. Caption-sized, like the sidebar. -->
      <Toc
        items={toc}
        parts={{
          root: { multiple: false, rootMargin: '-80px 0px -70% 0px' },
          nav: { class: 'w-full gap-spark-list' },
          title: { class: 'mb-1 text-spark-caption font-spark-title tracking-[0] text-spark-text normal-case' },
          link: { class: 'py-1 text-spark-caption transition-colors [&_[data-combo=mid]>*]:whitespace-normal' },
        }}
      />
    {/if}
    {#if node.file}
      <div class="text-spark-caption text-spark-text-muted {toc.length > 1 ? 'mt-5 border-t border-spark-divider pt-4' : ''}">
        <a data-layout="row" class="gap-spark-list transition-colors hover:text-spark-text" href="{REPO_URL}/blob/main/web/{node.file}" target="_blank" rel="noreferrer">
          <IconPencil aria-hidden="true" class="size-3" /> Edit this page
        </a>
      </div>
    {/if}
  </aside>
</div>
