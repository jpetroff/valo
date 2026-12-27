<!-- Editable composition. See the public component index for its documented prop API and usage. -->
<script lang="ts">
  import type { ButtonProps } from '../index.ts'
  import Button from './button.svelte'
  import Icon from './button-icon.svelte'
  import Label from './button-label.svelte'
  import Shortcut from './button-shortcut.svelte'
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { shimmerFor } from '../common/variants.ts'

  let {
    children,
    icon,
    endIcon,
    shortcut,
    shimmer = 'text',
    parts = {},
    ...props
  }: ButtonProps = $props()
  const hasShortcut = $derived(shortcut != null && shortcut !== '')
  const iconOnly = $derived(!children && !hasShortcut && (!!icon || !!endIcon))
  const loading = $derived(!!(parts.button?.loading ?? props.loading))
  const shimmers = $derived(shimmerFor(shimmer, loading, !!children))
</script>

<!-- Own props first, then parts.button; a trigger's asChild props arrive through props. -->
<Button
  data-icon-only={iconOnly ? '' : undefined}
  {...props}
  {...parts.button}
  class={cn(props.class, parts.button?.class, shimmers.root)}
>
  {#if icon}<Icon {...parts.icon}>{@render icon()}</Icon>{/if}
  {#if children}<Label {...parts.label} class={cn(parts.label?.class, shimmers.label)}>{@render children()}</Label>{/if}
  {#if hasShortcut}<Shortcut {...parts.shortcut}>{shortcut}</Shortcut>{/if}
  {#if endIcon}<Icon trailing {...parts.endIcon}>{@render endIcon()}</Icon>{/if}
</Button>
