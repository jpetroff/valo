<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'

  export type ButtonShortcutProps = HTMLAttributes<HTMLElement> & { ref?: HTMLElement | null }
</script>

<!-- Keyboard shortcut chip, such as "⌘E". -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/variants.ts'

  let { class: className, ref = $bindable(null), children, ...props }: ButtonShortcutProps = $props()
</script>

<kbd {...props} bind:this={ref} data-combo="trailing" class={cn(classes.shortcut, className)}>{@render children?.()}</kbd>
