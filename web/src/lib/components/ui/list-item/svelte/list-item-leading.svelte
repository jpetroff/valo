<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemLeadingProps = HTMLAttributes<HTMLSpanElement> & { ref?: HTMLSpanElement | null }
</script>

<!-- Leading column: checkbox mark and icon, centered on the label line. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ListItemLeadingProps = $props()
</script>

<span data-combo="leading" {...props} bind:this={ref} class={cn(classes.leading, className)}>{@render children?.()}</span>
