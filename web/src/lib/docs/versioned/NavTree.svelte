<!-- The sidebar's page tree of one version. Top-level sections are headings;
     deeper pages nest, and a branch opens when it holds the current page. -->
<script lang="ts">
  import { ChevronRight } from '@lucide/svelte'
  import NavTree from './NavTree.svelte'
  import { docHref, type DocNode } from './registry.svelte'

  let { nodes, current, depth = 0 }: { nodes: DocNode[]; current: DocNode | undefined; depth?: number } = $props()

  const visible = $derived(nodes.filter((n) => !n.hidden))
  const holds = (n: DocNode): boolean => !!current && (n.id === current.id || current.id.startsWith(n.id + '/'))

  // Branches the reader opened or closed by hand; others follow the current page.
  let toggled = $state<Record<string, boolean>>({})
  const isOpen = (n: DocNode) => toggled[n.id] ?? holds(n)

  const item = (active: boolean) =>
    `rounded-spark-control px-2 py-1.5 leading-spark-control transition-colors ${
      active
        ? 'bg-spark-secondary-active text-spark-text'
        : 'text-spark-text-muted hover:bg-spark-secondary-hover hover:text-spark-text'
    }`
</script>

{#snippet label(n: DocNode)}
  <span data-layout="grow">{n.nav}</span>
  {#if n.badge}
    <span class="rounded-full border border-spark-border-4 px-1.5 text-[10px] font-spark-label tracking-spark-caps uppercase">{n.badge}</span>
  {/if}
{/snippet}

{#if depth === 0}
  {#each visible as n (n.id)}
    {#if n.children.some((c) => !c.hidden)}
      <div class="mt-6 first:mt-0">
        {#if n.page}
          <a
            href={docHref(n)}
            aria-current={current?.id === n.id ? 'page' : undefined}
            class="mb-1 block rounded-spark-control px-2 py-1 text-spark-caption font-spark-label tracking-spark-caps uppercase transition-colors
              {current?.id === n.id ? 'text-spark-text' : 'text-spark-text-muted hover:text-spark-text'}">{n.nav}</a
          >
        {:else}
          <p class="mb-1 px-2 py-1 text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">{n.nav}</p>
        {/if}
        <NavTree nodes={n.children} {current} depth={1} />
      </div>
    {:else}
      <a href={docHref(n)} aria-current={current?.id === n.id ? 'page' : undefined} data-layout="row" class="mb-1 {item(current?.id === n.id)}"
        >{@render label(n)}</a
      >
    {/if}
  {/each}
{:else}
  <ul data-layout="column" class="gap-px {depth > 1 ? 'ml-3 border-l border-spark-border-4 pl-2' : ''}">
    {#each visible as n (n.id)}
      {@const branch = n.children.some((c) => !c.hidden)}
      {@const open = branch && isOpen(n)}
      <li>
        <div data-layout="row" class="gap-0.5">
          {#if n.page}
            <a href={docHref(n)} aria-current={current?.id === n.id ? 'page' : undefined} data-layout="row grow" class={item(current?.id === n.id)}
              >{@render label(n)}</a
            >
          {:else}
            <button type="button" data-layout="row grow" class={item(false)} onclick={() => (toggled[n.id] = !open)}>{@render label(n)}</button>
          {/if}
          {#if branch}
            <button
              type="button"
              class="rounded-spark-control p-1 text-spark-text-muted hover:bg-spark-secondary-hover hover:text-spark-text"
              aria-label="{open ? 'Collapse' : 'Expand'} {n.nav}"
              aria-expanded={open}
              onclick={() => (toggled[n.id] = !open)}
            >
              <ChevronRight class="size-3.5 transition-transform {open ? 'rotate-90' : ''}" />
            </button>
          {/if}
        </div>
        {#if open}
          <div class="mt-px"><NavTree nodes={n.children} {current} depth={depth + 1} /></div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}
