<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ButtonIconProps = HTMLAttributes<HTMLSpanElement> & {
    /** After the label: the trailing slot instead of the leading one. */
    trailing?: boolean
    ref?: HTMLSpanElement | null
  }
</script>

<!-- Icon slot: one icon of the density's --size-icon. Decorative; name icon-only buttons with aria-label. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/variants.ts'

  let {
    class: className,
    trailing = false,
    ref = $bindable(null),
    children,
    ...props
  }: ButtonIconProps = $props()
</script>

<span aria-hidden="true" {...props} bind:this={ref} data-slot="icon"
  data-combo={trailing ? 'trailing' : 'leading'}
  class={cn(classes.icon, className)}
  >{@render children?.()}</span
>
