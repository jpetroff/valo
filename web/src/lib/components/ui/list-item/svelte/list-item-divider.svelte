<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemDividerProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'> & {
    ref?: HTMLSpanElement | null
  }
</script>

<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), ...props }: ListItemDividerProps = $props()
</script>

<span role="separator" data-slot="list-divider" {...props} bind:this={ref} class={cn(classes.divider, className)}></span>
