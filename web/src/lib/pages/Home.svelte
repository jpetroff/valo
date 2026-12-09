<script lang="ts">
  import Example from '$lib/components/Example.svelte'
  import { findPage, pageHref, sections } from '$lib/docs/content'
  import { renderPage } from '$lib/docs/markdown'
  import { highlighterReady } from '$lib/highlight'
  import { ArrowRight, BookOpen, Cpu, SquareTerminal } from '@lucide/svelte'

  // The "At a glance" program of the language manual, so the front page shows
  // the same code the docs do.
  let ready = $state(false)
  highlighterReady.then(() => (ready = true))
  const glance = $derived.by(() => {
    void ready
    const readme = findPage('lang', '')!
    return renderPage(readme.markdown, readme.path).segments.find((s) => s.kind === 'example')
  })

  $effect(() => {
    document.title = 'valo · a functional scripting language'
  })

  const icons = { lang: BookOpen, impl: Cpu }
</script>

<div class="mx-auto max-w-6xl px-6 pt-16 pb-24 lg:pt-24">
  <div class="grid items-start gap-12 lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
    <div class="lg:pt-6">
      <p class="font-mono text-sm text-spark-text-muted">.vl · compiled to bytecode · runs in this page</p>
      <h1 class="mt-3 text-5xl font-bold tracking-tight">valo</h1>
      <p class="mt-5 text-lg leading-relaxed text-spark-text-muted">
        A small, functional, indentation-based scripting language. Immutable values, type annotations
        checked as the program runs, errors as values, and a register-based VM written in Rust.
      </p>
      <p class="mt-4 leading-relaxed text-spark-text-muted">
        Every example in these docs runs here, in your browser: the compiler and VM are built to
        WebAssembly. Edit one and run it again.
      </p>
      <div class="mt-8 flex flex-wrap gap-3">
        <a href="/docs/lang" class="spark-button">Read the manual <span data-slot="icon"><ArrowRight /></span></a>
        <a href="/playground" class="spark-button spark-button-outline"><span data-slot="icon"><SquareTerminal /></span> Open the playground</a>
      </div>
    </div>
    <div class="min-w-0">
      {#if glance?.kind === 'example'}
        <Example code={glance.code} stdin={glance.stdin} expected={glance.expected} />
      {/if}
    </div>
  </div>

  <div class="mt-20 grid gap-6 md:grid-cols-2">
    {#each sections as s (s.id)}
      {@const Icon = icons[s.id as keyof typeof icons]}
      {@const chapters = s.pages.filter((p) => !p.hidden && p.slug)}
      <section class="rounded-spark-control border border-spark-border p-6" data-spark-layer="1">
        <a href={pageHref({ section: s.id, slug: '' })} class="group flex items-center gap-3">
          <Icon class="size-5 text-spark-text-muted" />
          <h2 class="text-lg font-semibold group-hover:underline">{s.title}</h2>
        </a>
        <p class="mt-2 text-sm leading-relaxed text-spark-text-muted">{s.blurb}</p>
        <ul class="mt-4 grid gap-x-4 gap-y-1 text-sm sm:grid-cols-2">
          {#each chapters as p (p.slug)}
            <li><a href={pageHref(p)} class="text-spark-text-muted hover:text-spark-text">{p.label}</a></li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
</div>
