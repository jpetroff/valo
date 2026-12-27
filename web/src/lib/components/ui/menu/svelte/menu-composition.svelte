<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import { ListItem } from '../../list-item/index.ts'
  import type { MenuItemData, MenuProps } from '../index.ts'
  import { Menu as ComponentParts } from './ark/index.ts'
  import { Button } from '../../button/index.ts'
  import { cn } from '../../_spark/utils/spark-utils.ts'

  let { trigger, items, onCheckedChange, onAction, parts = {} }: MenuProps = $props()

  // Row actions keep the pointer to themselves, so the row is not selected under them.
  const stop = (event: Event) => event.stopPropagation()

  const shortcutKeys = (item: MenuItemData) => {
    const keys = item.actions?.flatMap((action) => (action.key ? [action.key] : [])) ?? []
    return keys.length ? keys.join(' ') : undefined
  }

  // A key named by an action runs it on the highlighted row; zag ignores non-printable keys
  // it does not handle, so this runs after its own navigation.
  function runActionKey(event: KeyboardEvent & { currentTarget: EventTarget & HTMLDivElement }) {
    parts.content?.onkeydown?.(event)
    if (event.defaultPrevented) return
    const highlighted = event.currentTarget.querySelector('[data-highlighted]')
    const item = items.find((entry) => entry.value === highlighted?.getAttribute('data-value'))
    const action = item?.actions?.find((entry) => entry.key === event.key && !entry.disabled)
    if (!item || item.disabled || !action) return
    event.preventDefault()
    onAction?.(item.value, action.value)
  }
</script>

<ComponentParts.Root {...parts.root}>
  <!-- A snippet renders its own element as the trigger; a string is plain text in a native button. -->
  {#if typeof trigger === 'string'}
    <ComponentParts.Trigger {...parts.trigger} class={cn('spark-text-trigger', parts.trigger?.class)}>
      {trigger}
    </ComponentParts.Trigger>
  {:else}
    <ComponentParts.Trigger {...parts.trigger} asChild={trigger} />
  {/if}
  <ComponentParts.Positioner {...parts.positioner}>
    <ComponentParts.Content {...parts.content} onkeydown={runActionKey}>
      <ListItem.Groups host={ComponentParts} {items}>
        {#snippet children(item)}
          {#if item.checked === undefined}
            <ComponentParts.Item
              {...parts.item}
              value={item.value}
              valueText={item.label}
              disabled={item.disabled}
              data-combo="block"
              aria-keyshortcuts={shortcutKeys(item)}
            >
              {@render row(item)}
            </ComponentParts.Item>
          {:else}
            <ComponentParts.CheckboxItem
              {...parts.checkboxItem}
              value={item.value}
              valueText={item.label}
              disabled={item.disabled}
              data-combo="block"
              aria-keyshortcuts={shortcutKeys(item)}
              checked={item.checked}
              onCheckedChange={(checked) => onCheckedChange?.(item.value, checked)}
            >
              {@render row(item)}
            </ComponentParts.CheckboxItem>
          {/if}
        {/snippet}
      </ListItem.Groups>
    </ComponentParts.Content>
  </ComponentParts.Positioner>
</ComponentParts.Root>

{#snippet row(item: MenuItemData)}
  {#if item.checked !== undefined || item.icon}
    <span data-combo="leading" {...parts.leading}>
      {#if item.checked !== undefined}
        <!-- Decorative checkbox mark drawn by the shared checkmark (base.css); it follows the data-state of the row around it. -->
        <span data-slot="checkmark" aria-hidden="true">
          <span data-slot="checkmark-box">
            <svg viewBox="0 0 16 16" data-mark="check" focusable="false"><path d="M3.5 8.5l3 3 6-7" /></svg>
            <svg viewBox="0 0 16 16" data-mark="indeterminate" focusable="false"><path d="M4 8h8" /></svg>
          </span>
        </span>
      {/if}
      {#if item.icon}
        <span data-slot="icon" aria-hidden="true">{@render item.icon()}</span>
      {/if}
    </span>
  {/if}
  <span data-combo={item.description ? 'mid multiline' : 'mid'} {...parts.mid}>
    <ComponentParts.ItemText {...parts.itemText}>{item.label}</ComponentParts.ItemText>
    {#if item.description}<span>{item.description}</span>{/if}
  </span>
  {#if item.shortcut || item.endIcon || item.actions?.length}
    <span data-combo="trailing" {...parts.trailing}>
      {#if item.shortcut}<kbd>{item.shortcut}</kbd>{/if}
      {#if item.endIcon}
        <span data-slot="icon" aria-hidden="true">{@render item.endIcon()}</span>
      {/if}
      <!-- Hidden from assistive technology: the row is one menuitem, and its keyboard path is
           announced through aria-keyshortcuts instead. -->
      {#each item.actions ?? [] as action (action.value)}
        <Button.Root
          variant="inline"
          class="spark-menu-item-action"
          data-icon-only=""
          tabindex={-1}
          aria-hidden="true"
          aria-label={action.label}
          title={action.key ? `${action.label} (${action.key})` : action.label}
          disabled={item.disabled || action.disabled}
          onpointerdown={stop}
          onmousedown={(event) => event.preventDefault()}
          onclick={(event) => {
            stop(event)
            onAction?.(item.value, action.value)
          }}
        >
          <span data-slot="icon" aria-hidden="true">{@render action.icon()}</span>
        </Button.Root>
      {/each}
    </span>
  {/if}
{/snippet}
