<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { ListboxProps } from '../index.ts'
  import { Listbox as ComponentParts } from './ark/index.ts'
  import { createListCollection } from './ark/index.ts'

  let { label, items, itemIndicator, parts = {} }: ListboxProps = $props()
  const collection = $derived(createListCollection({ items }))
</script>

<ComponentParts.Root {...parts.root} {collection}>
  <ComponentParts.Label {...parts.label}>{@render label()}</ComponentParts.Label>
  <ComponentParts.Content {...parts.content}>
    {#each collection.items as item (item.value)}
      <ComponentParts.Item {...parts.item} {item}>
        {#if item.icon}<span data-slot="icon" aria-hidden="true">{@render item.icon()}</span>{/if}
        <ComponentParts.ItemText {...parts.itemText}>{item.label}</ComponentParts.ItemText>
        <ComponentParts.ItemIndicator aria-hidden="true" {...parts.itemIndicator}>{#if itemIndicator}{@render itemIndicator()}{:else}✓{/if}</ComponentParts.ItemIndicator>
      </ComponentParts.Item>
    {/each}
  </ComponentParts.Content>
</ComponentParts.Root>
