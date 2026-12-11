<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { MenuProps } from '../index.ts'
  import { Menu as ComponentParts } from './ark/index.ts'

  let { trigger, triggerIcon, items, parts = {} }: MenuProps = $props()
  const iconOnly = $derived(!trigger && !!triggerIcon)

</script>

<ComponentParts.Root {...parts.root}>
  <ComponentParts.Trigger data-icon-only={iconOnly ? '' : undefined} {...parts.trigger}>
    {#if triggerIcon}<span data-slot="icon" aria-hidden="true">{@render triggerIcon()}</span>{/if}
    {@render trigger?.()}
  </ComponentParts.Trigger>
  <ComponentParts.Positioner {...parts.positioner}>
    <ComponentParts.Content {...parts.content}>
      {#each items as item (item.value)}
        <ComponentParts.Item {...parts.item} value={item.value} disabled={item.disabled}>
          {#if item.icon}<span data-slot="icon" aria-hidden="true">{@render item.icon()}</span>{/if}
          <ComponentParts.ItemText {...parts.itemText}>{item.label}</ComponentParts.ItemText>
        </ComponentParts.Item>
      {/each}
    </ComponentParts.Content>
  </ComponentParts.Positioner>
</ComponentParts.Root>
