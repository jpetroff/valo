<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import { ListItem } from '../../list-item/index.ts'
  import IconCheck from '@tabler/icons-svelte-runes/icons/check'
  import type { ListboxProps } from '../index.ts'
  import { Listbox as ComponentParts } from './ark/index.ts'
  import { createListCollection } from './ark/index.ts'

  let { items, itemIndicator, itemControl = 'indicator', parts = {} }: ListboxProps = $props()
  const collection = $derived(createListCollection({ items }))
  const checkbox = $derived(itemControl === 'checkbox')
</script>

<ComponentParts.Root {...parts.root} {collection}>
  <ComponentParts.Content {...parts.content}>
    <ListItem.Groups host={ComponentParts} items={collection.items}>
      {#snippet children(item)}
        <ComponentParts.Item data-combo="block" {...parts.item} {item}>
          {#if checkbox || item.icon}
            <span data-combo="leading" {...parts.leading}>
              {#if checkbox}{@render checkmark()}{/if}
              {#if item.icon}<span data-slot="icon" aria-hidden="true">{@render item.icon()}</span>{/if}
            </span>
          {/if}
          <span data-combo={item.description ? 'mid multiline' : 'mid'} {...parts.mid}>
            <ComponentParts.ItemText {...parts.itemText}>{item.label}</ComponentParts.ItemText>
            {#if item.description}<span>{item.description}</span>{/if}
          </span>
          {#if item.shortcut || item.endIcon || !checkbox}
            <span data-combo="trailing" {...parts.trailing}>
              {#if item.shortcut}<kbd>{item.shortcut}</kbd>{/if}
              {#if item.endIcon}<span data-slot="icon" aria-hidden="true">{@render item.endIcon()}</span>{/if}
              {#if !checkbox}<ComponentParts.ItemIndicator aria-hidden="true" {...parts.itemIndicator}>{#if itemIndicator}{@render itemIndicator()}{:else}<IconCheck />{/if}</ComponentParts.ItemIndicator>{/if}
            </span>
          {/if}
        </ComponentParts.Item>
      {/snippet}
    </ListItem.Groups>
  </ComponentParts.Content>
</ComponentParts.Root>

<!-- Decorative checkbox mark; drawn by the shared checkmark (base.css), it follows the data-state of its option. -->
{#snippet checkmark()}
  <span data-slot="checkmark" aria-hidden="true"><span data-slot="checkmark-box"><svg viewBox="0 0 16 16" data-mark="check" focusable="false"><path d="M3.5 8.5l3 3 6-7" /></svg><svg viewBox="0 0 16 16" data-mark="indeterminate" focusable="false"><path d="M4 8h8" /></svg></span></span>
{/snippet}
