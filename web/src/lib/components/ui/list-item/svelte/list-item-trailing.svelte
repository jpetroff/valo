<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemTrailingProps = HTMLAttributes<HTMLSpanElement> & { ref?: HTMLSpanElement | null }
</script>

<!-- Trailing column: shortcut, end icon, indicator and actions, centered on the label line. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ListItemTrailingProps = $props()
</script>

<span data-combo="trailing" {...props} bind:this={ref} class={cn(classes.trailing, className)}>{@render children?.()}</span>
