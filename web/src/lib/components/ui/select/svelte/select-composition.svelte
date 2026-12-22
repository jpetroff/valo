<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { SelectProps } from '../index.ts'
  import { Select as ComponentParts } from './ark/index.ts'
  import { createListCollection } from './ark/index.ts'

  let {
    label,
    items,
    placeholder = 'Select an option',
    icon,
    indicator,
    itemIndicator,
    parts = {},
  }: SelectProps = $props()
  const collection = $derived(createListCollection({ items }))
</script>

<ComponentParts.Root {...parts.root} {collection}>
  <ComponentParts.Label {...parts.label}>{@render label()}</ComponentParts.Label>
  <ComponentParts.Control {...parts.control}>
    <ComponentParts.Trigger {...parts.trigger}>
      {#if icon}<span data-slot="icon" aria-hidden="true">{@render icon()}</span>{/if}
      <ComponentParts.ValueText {...parts.valueText} {placeholder} />
      <ComponentParts.Indicator aria-hidden="true" {...parts.indicator}>{#if indicator}{@render indicator()}{:else}▾{/if}</ComponentParts.Indicator>
    </ComponentParts.Trigger>
  </ComponentParts.Control>
  <ComponentParts.Positioner {...parts.positioner}>
    <ComponentParts.Content {...parts.content}>
      <ComponentParts.List {...parts.list}>
        {#each collection.items as item (item.value)}
          <ComponentParts.Item {...parts.item} {item}>
            {#if item.icon}<span data-slot="icon" aria-hidden="true">{@render item.icon()}</span>{/if}
            <ComponentParts.ItemText {...parts.itemText}>{item.label}</ComponentParts.ItemText>
            <ComponentParts.ItemIndicator aria-hidden="true" {...parts.itemIndicator}>{#if itemIndicator}{@render itemIndicator()}{:else}✓{/if}</ComponentParts.ItemIndicator>
          </ComponentParts.Item>
        {/each}
      </ComponentParts.List>
    </ComponentParts.Content>
  </ComponentParts.Positioner>
  <ComponentParts.HiddenSelect {...parts.hiddenSelect} />
</ComponentParts.Root>
