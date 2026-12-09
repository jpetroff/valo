<script lang="ts">
  import { route } from '$lib/router.svelte'
  import { findPage, pageHref, REPO_URL, sections } from '$lib/docs/content'
  import DocPage from '$lib/pages/DocPage.svelte'
  import Home from '$lib/pages/Home.svelte'
  import Playground from '$lib/pages/Playground.svelte'
  import { Button } from '$lib/components/ui/button'
  import { Menu, X } from '@lucide/svelte'

  type View = { kind: 'home' } | { kind: 'playground' } | { kind: 'doc'; section: string; slug: string } | { kind: 'missing' }

  const view = $derived.by((): View => {
    const parts = route.path.replace(/\/+$/, '').split('/').filter(Boolean)
    if (parts.length === 0) return { kind: 'home' }
    if (parts[0] === 'playground' && parts.length === 1) return { kind: 'playground' }
    if (parts[0] === 'docs') {
      const section = parts[1] ?? 'lang'
      const slug = parts[2] ?? ''
      if (parts.length <= 3 && findPage(section, slug)) return { kind: 'doc', section, slug }
    }
    return { kind: 'missing' }
  })

  const page = $derived(view.kind === 'doc' ? findPage(view.section, view.slug) : undefined)
  let menuOpen = $state(false)
  $effect(() => {
    void route.path
    menuOpen = false
  })

  const navLink = (active: boolean) =>
    `rounded-spark-control px-3 py-1.5 text-sm transition-colors ${active ? 'bg-spark-secondary text-spark-text' : 'text-spark-text-muted hover:text-spark-text'}`
</script>

<header class="sticky top-0 z-30 h-14 border-b border-spark-border bg-spark-surface/85 backdrop-blur" data-spark-layer="0">
  <div class="flex h-full items-center gap-2 px-4">
    {#if view.kind === 'doc'}
      <span class="lg:hidden">
        <Button.Root variant="ghost" size="icon" aria-label="Chapters" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
          <span data-slot="icon">{#if menuOpen}<X />{:else}<Menu />{/if}</span>
        </Button.Root>
      </span>
    {/if}
    <a href="/" class="mr-2 flex shrink-0 items-baseline sm:mr-4 gap-1.5 font-mono text-lg font-semibold tracking-tight">
      valo<span class="text-xs font-normal text-spark-text-muted">docs</span>
    </a>
    <nav class="-mx-1 flex min-w-0 items-center gap-1 overflow-x-auto px-1 whitespace-nowrap [scrollbar-width:none]">
      <a href="/docs/lang" class={navLink(view.kind === 'doc' && view.section === 'lang')}>Manual</a>
      <a href="/docs/impl" class={navLink(view.kind === 'doc' && view.section === 'impl')}>Implementation</a>
      <a href="/playground" class={navLink(view.kind === 'playground')}>Playground</a>
    </nav>
    <a href={REPO_URL} target="_blank" rel="noreferrer" class="ml-auto hidden text-sm text-spark-text-muted hover:text-spark-text sm:block">GitHub</a>
  </div>
</header>

{#if view.kind === 'home'}
  <Home />
{:else if view.kind === 'playground'}
  <Playground />
{:else if view.kind === 'doc' && page}
  <div class="mx-auto flex max-w-[90rem]">
    <aside
      class="fixed inset-y-0 top-14 z-20 w-72 shrink-0 overflow-y-auto border-r border-spark-border px-4 py-6 text-sm
        lg:sticky lg:block lg:h-[calc(100vh-3.5rem)] {menuOpen ? 'block' : 'hidden'}"
      data-spark-layer="1"
    >
      {#each sections as s (s.id)}
        <p class="mt-6 mb-2 px-2 text-xs font-medium tracking-wide text-spark-text-muted uppercase first:mt-0">{s.title}</p>
        <ul class="space-y-px">
          {#each s.pages.filter((p) => !p.hidden) as p (p.path)}
            {@const current = p === page}
            <li>
              <a
                href={pageHref(p)}
                aria-current={current ? 'page' : undefined}
                class="block rounded-spark-control px-2 py-1.5 leading-snug transition-colors
                  {current ? 'bg-spark-secondary-active text-spark-text' : 'text-spark-text-muted hover:bg-spark-secondary-hover hover:text-spark-text'}"
                >{p.label}</a
              >
            </li>
          {/each}
        </ul>
      {/each}
    </aside>
    <main class="min-w-0 flex-1 px-6 pt-10 lg:px-12">
      <DocPage {page} />
    </main>
  </div>
{:else}
  <main class="mx-auto max-w-xl px-6 py-24 text-center">
    <h1 class="text-2xl font-semibold">Page not found</h1>
    <p class="mt-3 text-spark-text-muted">There is no page at <code class="font-mono">{route.path}</code>.</p>
    <p class="mt-6"><a class="spark-button spark-button-outline" href={pageHref({ section: 'lang', slug: '' })}>Go to the manual</a></p>
  </main>
{/if}
