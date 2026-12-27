<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ButtonLabelProps = HTMLAttributes<HTMLSpanElement> & { ref?: HTMLSpanElement | null }
</script>

<!-- Label text: one line, clipped with an ellipsis when the button is narrower than its content. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/variants.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ButtonLabelProps = $props()
</script>

<span {...props} bind:this={ref} data-combo="mid oneline" class={cn(classes.label, className)}>{@render children?.()}</span>
