<script module lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLAttributes } from 'svelte/elements'

  export type SkeletonRootProps = HTMLAttributes<HTMLDivElement> & {
    /** Announced to assistive technology in place of the hidden placeholders. */
    label?: string | Snippet
    ref?: HTMLDivElement | null
  }
</script>

<!-- Loading region: role="status" with a visually hidden label around every placeholder of a section. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes } from '../common/anatomy.ts'

  let {
    class: className,
    label = 'Loading',
    ref = $bindable(null),
    children,
    ...props
  }: SkeletonRootProps = $props()
</script>

<div role="status" {...props} bind:this={ref} class={cn(classes.root, className)}>
  <span class="spark-visually-hidden">{#if typeof label === 'function'}{@render label()}{:else}{label}{/if}</span>
  {@render children?.()}
</div>
