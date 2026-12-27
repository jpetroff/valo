<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ListItemShortcutProps = HTMLAttributes<HTMLElement> & { ref?: HTMLElement | null }
</script>

<!-- Keyboard shortcut chip. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ListItemShortcutProps = $props()
</script>

<kbd {...props} bind:this={ref} class={cn(classes.shortcut, className)}>{@render children?.()}</kbd>
