<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'
  import type { SkeletonLength } from '../common/anatomy.ts'

  export type SkeletonBlockProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'> & {
    /** Width: a CSS length, or a number read as a percentage. Default 100%. */
    width?: SkeletonLength
    /** Height: a CSS length, or a number of pixels. Default 4rem. */
    height?: SkeletonLength
    ref?: HTMLSpanElement | null
  }
</script>

<!-- A surface that has not arrived, such as a chart, an image or a paragraph. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes, skeletonStyle } from '../common/anatomy.ts'

  let {
    class: className,
    width,
    height,
    style,
    ref = $bindable(null),
    ...props
  }: SkeletonBlockProps = $props()
</script>

<span
  aria-hidden="true"
  data-skeleton="block"
  {...props}
  bind:this={ref}
  style={skeletonStyle({ width, height }, style)}
  class={cn(classes.block, className)}
></span>
