<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import { ListItem } from '../../list-item/index.ts'
  import IconCheck from '@tabler/icons-svelte-runes/icons/check'
  import IconChevronDown from '@tabler/icons-svelte-runes/icons/chevron-down'
  import type { SelectProps } from '../index.ts'
  import { Select as ComponentParts } from './ark/index.ts'
  import { createListCollection } from './ark/index.ts'
  import { Skeleton } from '../../skeleton/index.ts'

  let {
    items,
    value,
    onchange,
    placeholder = 'Select an option',
    icon,
    indicator,
    itemIndicator,
    itemControl = 'indicator',
    loading = false,
    loadingCount = 4,
    loadingLabel = 'Loading options',
    parts = {},
  }: SelectProps = $props()
  const collection = $derived(createListCollection({ items }))
  const selected = $derived(typeof value === 'string' ? (value === '' ? [] : [value]) : value)
  const checkbox = $derived(itemControl === 'checkbox')
  /* Placeholder rows take the leading column when real rows have one. */
  const skeletonIcon = $derived(checkbox || !!icon || items.some((item) => !!item.icon))
</script>

<ComponentParts.Root
  {...parts.root}
  {collection}
  value={selected ?? parts.root?.value}
  nativeChange={value !== undefined || !!onchange}
>
  <ComponentParts.Control {...parts.control}>
    <ComponentParts.Trigger data-combo="block" {...parts.trigger}>
      {#if icon}<span data-combo="leading"><span data-slot="icon" aria-hidden="true">{@render icon()}</span></span>{/if}
      <span data-combo="mid">
        <ComponentParts.Context>
          {#snippet render(select)}
            <!-- A value whose option has not loaded yet: hold its place instead of the placeholder. -->
            {#if loading && select().value.length > select().selectedItems.length}
              <span data-value-pending=""><Skeleton.Bar width={60} /><span class="spark-visually-hidden">{loadingLabel}</span></span>
            {:else}
              <ComponentParts.ValueText {...parts.valueText} {placeholder} />
            {/if}
          {/snippet}
        </ComponentParts.Context>
      </span>
      <span data-combo="trailing"><ComponentParts.Indicator aria-hidden="true" {...parts.indicator}>{#if indicator}{@render indicator()}{:else}<IconChevronDown />{/if}</ComponentParts.Indicator></span>
    </ComponentParts.Trigger>
  </ComponentParts.Control>
  <ComponentParts.Positioner {...parts.positioner}>
    <ComponentParts.Content aria-busy={loading || undefined} {...parts.content}>
      <!-- Content is the labelled, focusable listbox; drop zag's label and tab stop on the role-less List (axe aria-required-children). -->
      <ComponentParts.List aria-labelledby={null} tabindex={null} {...parts.list}>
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
        {#if loading}
          {#each { length: loadingCount }, index (index)}
            <Skeleton.Item {index} icon={skeletonIcon} {...parts.skeleton} />
          {/each}
        {/if}
      </ComponentParts.List>
    </ComponentParts.Content>
  </ComponentParts.Positioner>
  <ComponentParts.HiddenSelect
    {...parts.hiddenSelect}
    onchange={(event) => {
      onchange?.(event)
      parts.hiddenSelect?.onchange?.(event)
    }}
  />
</ComponentParts.Root>

<!-- Decorative checkbox mark; drawn by the shared checkmark (base.css), it follows the data-state of its option. -->
{#snippet checkmark()}
  <span data-slot="checkmark" aria-hidden="true"><span data-slot="checkmark-box"><svg viewBox="0 0 16 16" data-mark="check" focusable="false"><path d="M3.5 8.5l3 3 6-7" /></svg><svg viewBox="0 0 16 16" data-mark="indeterminate" focusable="false"><path d="M4 8h8" /></svg></span></span>
{/snippet}
