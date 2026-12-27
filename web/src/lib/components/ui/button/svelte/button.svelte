<script module lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import type { ButtonVariant, ButtonSize } from '../common/variants.ts'

  export type ButtonProps = HTMLButtonAttributes & {
    /**
     * Visual style. `inline` fits inside other components (inputs, tags, list rows, running
     * text): it has no fill, its box is exactly one icon or one text line, and hover and press
     * only change the text or icon color, so it never changes the height of its host.
     */
    variant?: ButtonVariant
    /** Density of the button. `icon` is a square at the default density. Ignored by `inline`. */
    size?: ButtonSize
    /**
     * Icon-only: a square at any size. The inline variant keeps the attribute and becomes a
     * square of the host's icon size.
     */
    'data-icon-only'?: '' | boolean
    /**
     * Inline variant only: paint a hover and press plate behind the button. The plate extends
     * past the button by `--s-button--inline-inset` (default one space unit) without taking layout
     * space, so the host's internal layout is unchanged.
     */
    backdrop?: boolean
    /**
     * Busy: the action is running. The button keeps its look and focus, shows a wait cursor,
     * sets aria-busy and data-loading, and ignores clicks (and the form submission a click
     * would start) until loading ends. Use `disabled` instead when the action is unavailable.
     * Add a shimmer with the `spark-shimmer-text` and `spark-shimmer-bg` classes, or use the
     * assembled Button's `shimmer` prop.
     */
    loading?: boolean
    ref?: HTMLButtonElement | null
  }
</script>

<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { baseClass, variants, comboFor } from '../common/variants.ts'

  let {
    class: className,
    variant = 'default',
    size = 'default',
    backdrop = false,
    loading = false,
    type = 'button',
    ref = $bindable(null),
    'data-icon-only': iconOnly,
    children,
    onclick,
    ...props
  }: ButtonProps = $props()
  const square = $derived(iconOnly != null && iconOnly !== false)

  /** A loading button swallows activation, so a second click cannot repeat the running action. */
  function handleClick(event: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }) {
    if (loading) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    onclick?.(event)
  }
</script>

<button
  data-backdrop={backdrop ? '' : undefined}
  aria-busy={loading || undefined}
  {...props}
  onclick={handleClick}
  data-loading={loading ? '' : undefined}
  {type}
  bind:this={ref}
  data-slot="button"
  data-combo={comboFor(variant, size, square)}
  data-icon-only={variant === 'inline' && square ? '' : undefined}
  class={cn(baseClass, variants[variant], className)}
>
  {@render children?.()}
</button>
