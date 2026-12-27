<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemDescriptionProps = HTMLAttributes<HTMLSpanElement> & { ref?: HTMLSpanElement | null }
</script>

<!-- Optional second line, clipped with an ellipsis; needs a multiline Content. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ListItemDescriptionProps = $props()
</script>

<span {...props} bind:this={ref} class={cn(classes.description, className)}>{@render children?.()}</span>
