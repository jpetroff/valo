<script lang="ts">
  import IconArrowRight from '@tabler/icons-svelte-runes/icons/arrow-right'
  import IconBook from '@tabler/icons-svelte-runes/icons/book'
  import IconCpu from '@tabler/icons-svelte-runes/icons/cpu'
  import IconTerminal2 from '@tabler/icons-svelte-runes/icons/terminal-2'
  import Example from '$lib/components/Example.svelte'
  import { collections, docHref, findVersion } from '$lib/docs/versioned/registry.svelte'

  // A short program that shows the language at work; it runs in the page.
  const glance = String.raw`import json

def disk as
  host: str
  used: int
  fn level() -> str
    if self.used > 90: 'crit'
    elif self.used > 80: 'warn'
    else: 'ok'

fn parse_line(line: str) -> disk ! err
  match line:
    '{host} {used: int}%' ~> ok(disk(host=host, used=used))
    _ ~> err('cannot read: {line}')

let disks = 'nas 93%\npi 41%\nmac 85%'->lines() |> map(parse_line) |> map(unwrap)
each(disks, d => print('{d.host:<4} {d.used:>3}% {d->level()}'))
print(json::encode({'worst': max(disks, key=d => d.used).host}))
`
  const expected = 'nas   93% crit\npi    41% ok\nmac   85% warn\n{"worst":"nas"}\n'

  const icons: Record<string, typeof IconBook> = { docs: IconBook, implementation: IconCpu }

  $effect(() => {
    document.title = 'valo · a functional scripting language'
  })
</script>

<div class="mx-auto max-w-[72rem] px-6 pt-16 pb-24 lg:pt-24">
  <div class="grid items-start gap-12 lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
    <div class="lg:pt-6">
      <p class="font-mono text-spark-body text-spark-text-muted">.vl · compiled to bytecode · runs in this page</p>
      <h1 class="mt-3 text-spark-h1 font-spark-title">valo</h1>
      <p class="mt-5 text-spark-h5 text-spark-text-muted">
        A small, functional, indentation-based scripting language. Immutable values, type annotations
        checked as the program runs, errors as values, and a register-based VM written in Rust.
      </p>
      <p class="mt-4 leading-spark-body text-spark-text-muted">
        Every example in these docs runs here, in your browser: the compiler and VM are built to
        WebAssembly. Edit one and run it again.
      </p>
      <div data-layout="row wrap" class="mt-8 gap-spark-stack">
        <a href="/docs" class="spark-button spark-button-default" data-combo="block"><span class="spark-button-label">Read the docs</span> <span data-slot="icon" data-combo="trailing"><IconArrowRight aria-hidden="true" /></span></a>
        <a href="/playground" class="spark-button spark-button-outline" data-combo="block"><span data-slot="icon" data-combo="leading"><IconTerminal2 aria-hidden="true" /></span> <span class="spark-button-label">Open the playground</span></a>
      </div>
    </div>
    <div data-layout="grow">
      <Example code={glance} {expected} />
    </div>
  </div>

  <div data-layout="grid" class="mt-20 gap-spark-section" style="--s-layout--column-min: 22rem">
    {#each collections() as c (c.id)}
      {const Icon = $derived(icons[c.id] ?? IconBook)}
      {const root = $derived(findVersion(c.id, c.defaultVersion)?.root)}
      {#if root}
        <section data-layout="outer" class="rounded-spark-control border border-spark-divider" data-spark-layer="1">
          <a href={docHref(root)} data-layout="row" class="group gap-spark-stack">
            <Icon aria-hidden="true" class="size-5 text-spark-text-muted transition-colors group-hover:text-spark-text" />
            <h2 class="text-spark-h5 font-spark-title underline-offset-4 group-hover:underline">{c.title}</h2>
            <span data-layout="push" class="font-mono text-spark-caption text-spark-text-muted">{findVersion(c.id, c.defaultVersion)?.label}</span>
          </a>
          {#if c.description}<p class="mt-2 text-spark-body text-spark-text-muted">{c.description}</p>{/if}
          <ul data-layout="grid" class="mt-4 gap-x-spark-major gap-y-spark-list text-spark-body" style="--s-layout--column-min: 10rem">
            {#each root.children.filter((n) => !n.hidden) as n (n.id)}
              <li>
                {#if n.page}<a href={docHref(n)} class="text-spark-text-muted no-underline transition-colors hover:text-spark-text">{n.nav}</a>{:else}<span class="text-spark-text-muted">{n.nav}</span>{/if}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/each}
  </div>
</div>
