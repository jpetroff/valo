<script lang="ts" generics="T extends ListItemSection & { value: string }">
  import type { Component, Snippet } from 'svelte'
  import { listSections, type ListItemSection } from '../common/anatomy.ts'
  import Divider from './list-item-divider.svelte'

  type GroupPart = Component<{ children: Snippet }>
  let { items, host, children }: {
    items: T[]
    host: { ItemGroup: GroupPart; ItemGroupLabel: GroupPart; Separator?: Component }
    children: Snippet<[T]>
  } = $props()
</script>

{#snippet divider()}
  {#if host.Separator}<host.Separator />{:else}<Divider aria-hidden="true" />{/if}
{/snippet}

{#snippet rows(items: T[])}
  {#each items as item, i (item.value)}
    {#if i > 0 && item.dividerBefore}{@render divider()}{/if}
    {@render children(item)}
  {/each}
{/snippet}

{#each listSections(items) as section, index}
  {#if index > 0}{@render divider()}{/if}
  {#if section.label}
    <host.ItemGroup>
      <host.ItemGroupLabel>{section.label}</host.ItemGroupLabel>
      {@render rows(section.rows)}
    </host.ItemGroup>
  {:else}
    {@render rows(section.rows)}
  {/if}
{/each}
