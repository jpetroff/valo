<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemContentProps = HTMLAttributes<HTMLSpanElement> & {
    /** Style every line after the first as a description: smaller and secondary. */
    multiline?: boolean
    ref?: HTMLSpanElement | null
  }
</script>

<!-- Text column; takes the remaining inline space. Each child is one clipped line. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let {
    class: className,
    multiline = false,
    ref = $bindable(null),
    children,
    ...props
  }: ListItemContentProps = $props()
</script>

<span data-combo={multiline ? 'mid multiline' : 'mid'} {...props} bind:this={ref} class={cn(classes.content, className)}>{@render children?.()}</span>
