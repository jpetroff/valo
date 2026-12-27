<script lang="ts">
  import IconMenu2 from '@tabler/icons-svelte-runes/icons/menu-2'
  import IconX from '@tabler/icons-svelte-runes/icons/x'
  import { Button } from '$lib/components/ui/button'
  import {
    collections,
    docHref,
    findCollection,
    findNode,
    findVersion,
  } from '$lib/docs/versioned/registry.svelte'
  import NavTree from '$lib/docs/versioned/NavTree.svelte'
  import VersionedDocPage from '$lib/docs/versioned/VersionedDocPage.svelte'
  import VersionMenu from '$lib/docs/versioned/VersionMenu.svelte'
  import Home from '$lib/pages/Home.svelte'
  import Playground from '$lib/pages/Playground.svelte'
  import { navigate, route } from '$lib/router.svelte'
  import { REPO_URL } from '$lib/site'

  // Routes: /, /playground, and /<collection>[/<version>[/<page path>]] for every
  // folder of src/content (docs, implementation); `latest` is the default version.
  type View =
    | { kind: 'home' }
    | { kind: 'playground' }
    | { kind: 'page'; collection: string; version: string; slug: string }
    | { kind: 'missing'; collection?: string; version?: string }

  const view = $derived.by((): View => {
    const parts = route.path.replace(/\/+$/, '').split('/').filter(Boolean).map(decodeURIComponent)
    if (parts.length === 0) return { kind: 'home' }
    if (parts[0] === 'playground' && parts.length === 1) return { kind: 'playground' }
    const c = findCollection(parts[0])
    if (!c) return { kind: 'missing' }
    const version = parts[1] ?? c.defaultVersion
    const slug = parts.slice(2).join('/')
    if (findNode(c.id, version, slug)?.page) return { kind: 'page', collection: c.id, version, slug }
    return { kind: 'missing', collection: c.id, version: findVersion(c.id, version)?.id }
  })

  const node = $derived(view.kind === 'page' ? findNode(view.collection, view.version, view.slug) : undefined)
  const root = $derived(node ? findVersion(node.collection, node.version)?.root : undefined)

  // `/<collection>` alone opens its default version.
  $effect(() => {
    const parts = route.path.split('/').filter(Boolean)
    const c = parts.length === 1 ? findCollection(parts[0]) : undefined
    if (c?.defaultVersion) navigate(`/${c.id}/${c.defaultVersion}${route.hash}`, { replace: true })
  })

  let menuOpen = $state(false)
  $effect(() => {
    void route.path
    menuOpen = false
  })

  const navLink = (active: boolean) =>
    `rounded-spark-control px-2.5 py-1 text-spark-body transition-colors ${active ? 'bg-spark-secondary-active text-spark-text' : 'text-spark-text-muted hover:bg-spark-secondary-hover hover:text-spark-text'}`
</script>

<header class="sticky max-w-[90rem] mx-auto top-0 z-30 h-14 border-b border-spark-divider bg-spark-surface/85 backdrop-blur-spark-surface" data-spark-layer="0">
  <div data-layout="wide oneline row" class="h-full">
    {#if view.kind === 'page'}
      <span class="lg:hidden">
        <Button.Root variant="ghost" size="icon" aria-label="Pages" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
          <span data-slot="icon">{#if menuOpen}<IconX aria-hidden="true" />{:else}<IconMenu2 aria-hidden="true" />{/if}</span>
        </Button.Root>
      </span>
    {/if}
    <a href="/" data-layout="row baseline" class="mr-2 shrink-0 gap-1.5 font-mono text-spark-h5 font-spark-title tracking-spark-heading sm:mr-4">
      valo<span class="text-spark-caption font-spark-body text-spark-text-muted">docs</span>
    </a>
    <nav data-layout="row" class="-mx-1 min-w-0 gap-spark-list overflow-x-auto px-1 whitespace-nowrap [scrollbar-width:none]">
      {#each collections() as c (c.id)}
        <a href="/{c.id}" class={navLink((view.kind === 'page' || view.kind === 'missing') && view.collection === c.id)}>{c.title}</a>
      {/each}
      <a href="/playground" class={navLink(view.kind === 'playground')}>Playground</a>
    </nav>
    <a href={REPO_URL} target="_blank" rel="noreferrer" data-layout="push" class="hidden text-spark-body text-spark-text-muted transition-colors hover:text-spark-text sm:block">GitHub</a>
  </div>
</header>

{#if view.kind === 'home'}
  <Home />
{:else if view.kind === 'playground'}
  <Playground />
{:else if view.kind === 'page' && node && root}
  <div data-layout="row start" class="mx-auto max-w-[90rem] gap-0">
    <aside
      data-layout="narrow"
      class="fixed inset-y-0 top-14 z-20 w-64 shrink-0 overflow-y-auto border-r border-spark-divider bg-spark-surface text-spark-caption [scrollbar-width:thin]
        lg:sticky lg:block lg:h-[calc(100vh-3.5rem)] lg:bg-transparent {menuOpen ? 'block' : 'hidden'}"
      data-spark-layer="1"
    >
      <div class="mb-3"><VersionMenu collection={node.collection} version={node.version} slug={node.slug} /></div>
      <a
        href={docHref(root)}
        aria-current={node.id === root.id ? 'page' : undefined}
        class="mb-1 block rounded-spark-control px-2 py-1 leading-spark-control transition-colors
          {node.id === root.id ? 'bg-spark-secondary-active font-spark-label text-spark-text' : 'text-spark-text-muted hover:bg-spark-secondary-hover hover:text-spark-text'}"
        >{root.nav}</a
      >
      <NavTree nodes={root.children} current={node} />
    </aside>
    <main data-layout="grow" class="px-6 pt-8 lg:px-10">
      <VersionedDocPage {node} />
    </main>
  </div>
{:else if view.kind === 'missing' && view.collection && view.version}
  {const v = $derived(findVersion(view.collection, view.version)!)}
  {const c = $derived(findCollection(view.collection)!)}
  <main class="mx-auto max-w-[36rem] px-6 py-24 text-center">
    <h1 class="text-spark-h2 font-spark-title">Not in {c.title} {v.label}</h1>
    <p class="mt-3 text-spark-text-muted">There is no page at <code class="font-mono">{route.path}</code>.</p>
    <p class="mt-6"><a class="spark-button spark-button-outline inline-flex" data-combo="block" href={docHref(v.root)}><span class="spark-button-label">Go to {c.title} {v.label}</span></a></p>
  </main>
{:else}
  <main class="mx-auto max-w-[36rem] px-6 py-24 text-center">
    <h1 class="text-spark-h2 font-spark-title">Page not found</h1>
    <p class="mt-3 text-spark-text-muted">There is no page at <code class="font-mono">{route.path}</code>.</p>
    <p class="mt-6"><a class="spark-button spark-button-outline inline-flex" data-combo="block" href="/docs"><span class="spark-button-label">Go to the docs</span></a></p>
  </main>
{/if}
