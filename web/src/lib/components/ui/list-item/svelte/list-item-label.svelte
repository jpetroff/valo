<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemLabelProps = HTMLAttributes<HTMLSpanElement> & { ref?: HTMLSpanElement | null }
</script>

<!-- First line, clipped with an ellipsis. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ListItemLabelProps = $props()
</script>

<span {...props} bind:this={ref} class={cn(classes.label, className)}>{@render children?.()}</span>
