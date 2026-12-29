<!-- The sidebar's page tree of one version. Top-level sections are headings;
     deeper pages nest, and a branch opens when it holds the current page. -->
<script lang="ts">
  import IconChevronRight from '@tabler/icons-svelte-runes/icons/chevron-right'
  import NavTree from './NavTree.svelte'
  import { docHref, type DocNode } from './registry.svelte'

  let { nodes, current, depth = 0 }: { nodes: DocNode[]; current: DocNode | undefined; depth?: number } = $props()

  const visible = $derived(nodes.filter((n) => !n.hidden))
  const holds = (n: DocNode): boolean => !!current && (n.id === current.id || current.id.startsWith(n.id + '/'))

  // Branches the reader opened or closed by hand; others follow the current page.
  let toggled = $state<Record<string, boolean>>({})
  const isOpen = (n: DocNode) => toggled[n.id] ?? holds(n)

  // Compact rows: no underline (the theme underlines links inside <li>), muted until
  // hovered, the current page a step brighter and heavier.
  const item = (active: boolean) =>
    `rounded-spark-control px-2 py-1 leading-spark-control no-underline transition-colors ${
      active
        ? 'bg-spark-secondary-active font-spark-label text-spark-text'
        : 'text-spark-text-muted hover:bg-spark-secondary-hover hover:text-spark-text'
    }`

  // A top-level section: a sentence-case title, set off from the one above by a full-width rule.
  const section = 'mb-1 block px-2 py-1 font-spark-title no-underline'
</script>

{#snippet label(n: DocNode)}
  <span data-layout="grow">{n.nav}</span>
  {#if n.badge}
    <span class="rounded-full border border-spark-divider px-1.5 text-[10px] font-spark-label tracking-spark-caps text-spark-text-muted uppercase">{n.badge}</span>
  {/if}
{/snippet}

{#if depth === 0}
  {#each visible as n, i (n.id)}
    {#if n.children.some((c) => !c.hidden)}
      <div class="-mx-spark-minor mt-4 border-t border-spark-divider px-spark-minor pt-4">
        {#if n.page}
          <a
            href={docHref(n)}
            aria-current={current?.id === n.id ? 'page' : undefined}
            class="{section} rounded-spark-control transition-colors
              {current?.id === n.id ? 'bg-spark-secondary-active text-spark-text' : 'text-spark-text hover:bg-spark-secondary-hover'}">{n.nav}</a
          >
        {:else}
          <p class="{section} text-spark-text">{n.nav}</p>
        {/if}
        <NavTree nodes={n.children} {current} depth={1} />
      </div>
    {:else}
      <!-- A page of its own after a section: the rule keeps it from looking like the section's last page. -->
      <div class={visible[i - 1]?.children.some((c) => !c.hidden) ? '-mx-spark-minor mt-4 border-t border-spark-divider px-spark-minor pt-4' : ''}>
        <a href={docHref(n)} aria-current={current?.id === n.id ? 'page' : undefined} data-layout="row" class="mb-1 {item(current?.id === n.id)}"
          >{@render label(n)}</a
        >
      </div>
    {/if}
  {/each}
{:else}
  <ul data-layout="column" class="gap-px {depth > 1 ? 'ml-3 border-l border-spark-divider pl-2' : ''}">
    {#each visible as n (n.id)}
      {const branch = $derived(n.children.some((c) => !c.hidden))}
      {const open = $derived(branch && isOpen(n))}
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
              class="rounded-spark-control p-1 text-spark-text-muted transition-colors hover:bg-spark-secondary-hover hover:text-spark-text"
              aria-label="{open ? 'Collapse' : 'Expand'} {n.nav}"
              aria-expanded={open}
              onclick={() => (toggled[n.id] = !open)}
            >
              <IconChevronRight aria-hidden="true" class="size-3.5 transition-transform {open ? 'rotate-90' : ''}" />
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
