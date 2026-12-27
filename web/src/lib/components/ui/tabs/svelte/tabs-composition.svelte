<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { TabsProps } from '../index.ts'
  import { Tabs as ComponentParts } from './ark/index.ts'

  let { label, items, parts = {} }: TabsProps = $props()

</script>

<ComponentParts.Root {...parts.root}>
  <ComponentParts.List {...parts.list} aria-label={label}>
    {#each items as item (item.value)}
      {const iconOnly = $derived(!!item.iconOnly && !!item.icon)}
      <ComponentParts.Trigger
        data-combo={iconOnly ? 'block square' : 'block'}
        {...parts.trigger}
        value={item.value}
        disabled={item.disabled}
        data-icon-only={iconOnly ? '' : undefined}
        title={iconOnly ? item.label : undefined}
      >
        {#if item.icon}<span data-slot="icon" data-combo="leading" aria-hidden="true">{@render item.icon()}</span>{/if}
        {#if iconOnly}<span class="spark-visually-hidden">{item.label}</span>{:else}<span data-combo="mid"><span>{item.label}</span></span>{/if}
      </ComponentParts.Trigger>
    {/each}
  </ComponentParts.List>
  {#each items as item (item.value)}
    <ComponentParts.Content {...parts.content} value={item.value}>{@render item.content()}</ComponentParts.Content>
  {/each}
</ComponentParts.Root>
