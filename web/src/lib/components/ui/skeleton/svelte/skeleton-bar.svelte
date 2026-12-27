<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'
  import type { SkeletonLength } from '../common/anatomy.ts'

  export type SkeletonBarProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'> & {
    /**
   * Width of the bar: a CSS length, or a number read as a percentage. A number also keeps that
   * fraction of 10em as a floor, for containers sized by their content. Default 100%.
   */
    width?: SkeletonLength
    ref?: HTMLSpanElement | null
  }
</script>

<!-- One line of text that has not arrived: as tall as the line, the fill a band through it. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes, skeletonStyle } from '../common/anatomy.ts'

  let { class: className, width, style, ref = $bindable(null), ...props }: SkeletonBarProps = $props()
</script>

<span
  aria-hidden="true"
  data-skeleton="bar"
  {...props}
  bind:this={ref}
  style={skeletonStyle({ width }, style)}
  class={cn(classes.bar, className)}
></span>
