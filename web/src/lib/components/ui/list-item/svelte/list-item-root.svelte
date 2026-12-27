<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemRootProps = HTMLAttributes<HTMLSpanElement> & { ref?: HTMLSpanElement | null }
</script>

<!-- Row container: a data-combo="block" row. Spreads every prop; a data-combo prop such as "block sm" replaces the default. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ListItemRootProps = $props()
</script>

<span data-combo="block" {...props} bind:this={ref} class={cn(classes.root, className)}>{@render children?.()}</span>
