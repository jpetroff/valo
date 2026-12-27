<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { ListItemProps } from '../index.ts'
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import Root from './list-item-root.svelte'
  import Leading from './list-item-leading.svelte'
  import Checkbox from './list-item-checkbox.svelte'
  import Content from './list-item-content.svelte'
  import Label from './list-item-label.svelte'
  import Description from './list-item-description.svelte'
  import Shortcut from './list-item-shortcut.svelte'
  import Trailing from './list-item-trailing.svelte'

  let {
    variant,
    label,
    description,
    icon,
    endIcon,
    shortcut,
    checkbox = false,
    checked,
    indicator,
    actions,
    parts = {},
    class: className,
    ...props
  }: ListItemProps = $props()
  const hasLabel = $derived(label != null && label !== '')
  const hasDescription = $derived(description != null && description !== '')
  const hasShortcut = $derived(shortcut != null && shortcut !== '')
</script>

<Root
  data-variant={variant}
  data-has-actions={actions ? '' : undefined}
  {...props}
  {...parts.root}
  class={cn(className, parts.root?.class)}
>
  {#if checkbox || icon}
    <Leading {...parts.leading}>
      {#if checkbox}<Checkbox {...parts.checkbox} {checked} />{/if}
      {#if icon}<span data-slot="icon" aria-hidden="true">{@render icon()}</span>{/if}
    </Leading>
  {/if}
  {#if hasLabel || hasDescription}
    <Content multiline={hasDescription} {...parts.content}>
      <Label {...parts.label}>{#if typeof label === 'function'}{@render label()}{:else}{label}{/if}</Label>
      {#if hasDescription}
        <Description {...parts.description}>{#if typeof description === 'function'}{@render description()}{:else}{description}{/if}</Description>
      {/if}
    </Content>
  {/if}
  {#if hasShortcut || endIcon || indicator || actions}
    <Trailing {...parts.trailing}>
      {#if hasShortcut}<Shortcut {...parts.shortcut}>{shortcut}</Shortcut>{/if}
      {#if endIcon}<span data-slot="icon" aria-hidden="true">{@render endIcon()}</span>{/if}
      {@render indicator?.()}
      {@render actions?.()}
    </Trailing>
  {/if}
</Root>
