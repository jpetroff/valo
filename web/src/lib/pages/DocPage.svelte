<script lang="ts">
  import Example from '$lib/components/Example.svelte'
  import { highlighterReady } from '$lib/highlight'
  import { neighbours, pageHref, REPO_URL, type Page } from '$lib/docs/content'
  import { renderPage } from '$lib/docs/markdown'
  import { route } from '$lib/router.svelte'
  import { ArrowLeft, ArrowRight, Pencil } from '@lucide/svelte'

  let { page }: { page: Page } = $props()

  let ready = $state(false)
  highlighterReady.then(() => (ready = true))

  const rendered = $derived(ready ? renderPage(page.markdown, page.path) : undefined)
  const near = $derived(neighbours(page))
  const examples = $derived(rendered?.segments.filter((s) => s.kind === 'example').length ?? 0)

  // The heading in view, for the table of contents.
  let active = $state('')
  let article: HTMLElement | undefined = $state()
  $effect(() => {
    if (!rendered || !article) return
    const headings = [...article.querySelectorAll<HTMLElement>('h2[id], h3[id]')]
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) active = e.target.id
      },
      { rootMargin: '-80px 0px -70% 0px' },
    )
    headings.forEach((h) => io.observe(h))
    return () => io.disconnect()
  })

  // Land on the anchor once the page has rendered.
  $effect(() => {
    if (!rendered) return
    const id = decodeURIComponent(route.hash.slice(1))
    if (id) requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView())
  })

  $effect(() => {
    document.title = `${page.label.replace(/^\S+ · /, '')} · valo`
  })
</script>

<div class="flex gap-10">
  <article bind:this={article} class="min-w-0 flex-1 pb-24">
    {#if rendered}
      {#key page.path}
        <div class="doc">
          {#each rendered.segments as seg, i (seg.kind === 'example' ? seg.key : i)}
            {#if seg.kind === 'html'}
              {@html seg.html}
            {:else}
              <Example code={seg.code} stdin={seg.stdin} expected={seg.expected} files={seg.files} name={seg.name} />
            {/if}
          {/each}
        </div>
      {/key}

      <nav class="mt-16 grid grid-cols-2 gap-4 border-t border-spark-border pt-6 text-sm">
        {#if near.prev}
          <a href={pageHref(near.prev)} class="group rounded-spark-control border border-spark-border p-4 hover:bg-spark-secondary-hover">
            <span class="flex items-center gap-1 text-spark-text-muted"><ArrowLeft class="size-3.5" /> Previous</span>
            <span class="mt-1 block font-medium">{near.prev.label}</span>
          </a>
        {:else}<span></span>{/if}
        {#if near.next}
          <a href={pageHref(near.next)} class="rounded-spark-control border border-spark-border p-4 text-right hover:bg-spark-secondary-hover">
            <span class="flex items-center justify-end gap-1 text-spark-text-muted">Next <ArrowRight class="size-3.5" /></span>
            <span class="mt-1 block font-medium">{near.next.label}</span>
          </a>
        {/if}
      </nav>
    {:else}
      <p class="text-spark-text-muted">Loading…</p>
    {/if}
  </article>

  {#if rendered && rendered.toc.length > 1}
    <aside class="sticky top-20 hidden max-h-[calc(100vh-6rem)] w-56 shrink-0 self-start overflow-y-auto text-sm xl:block">
      <p class="mb-2 text-xs font-medium tracking-wide text-spark-text-muted uppercase">On this page</p>
      <ul class="space-y-1 border-l border-spark-border">
        {#each rendered.toc as h (h.id)}
          <li>
            <a
              href="#{h.id}"
              class="-ml-px block border-l py-0.5 leading-snug transition-colors
                {h.depth === 3 ? 'pl-6 text-[13px]' : 'pl-3'}
                {active === h.id
                ? 'border-spark-action text-spark-text'
                : 'border-transparent text-spark-text-muted hover:text-spark-text'}">{h.text}</a
            >
          </li>
        {/each}
      </ul>
      <div class="mt-6 space-y-2 border-t border-spark-border pt-4 text-xs text-spark-text-muted">
        {#if examples}<p>{examples} runnable {examples === 1 ? 'example' : 'examples'}. Edit any of them, then press Run or Ctrl+Enter.</p>{/if}
        <a class="flex items-center gap-1 hover:text-spark-text" href="{REPO_URL}/blob/main/{page.path}" target="_blank" rel="noreferrer">
          <Pencil class="size-3" /> View source on GitHub
        </a>
      </div>
    </aside>
  {/if}
</div>
