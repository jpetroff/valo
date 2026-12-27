<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'
  import type { SkeletonLength } from '../common/anatomy.ts'

  export type SkeletonItemProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'> & {
    /** Show an icon placeholder before the text. */
    icon?: boolean
    /** Text width. Default: the width at `index` in the skeleton width cycle. */
    width?: SkeletonLength
    /** Position in a list; picks a varied text width. */
    index?: number
    ref?: HTMLSpanElement | null
  }
</script>

<!-- A list row that has not arrived: a data-combo="block" row with an optional icon and one text bar. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes, skeletonWidth } from '../common/anatomy.ts'
  import SkeletonBar from './skeleton-bar.svelte'
  import SkeletonIcon from './skeleton-icon.svelte'

  let {
    class: className,
    icon = false,
    width,
    index = 0,
    ref = $bindable(null),
    ...props
  }: SkeletonItemProps = $props()
</script>

<span
  aria-hidden="true"
  data-combo="block"
  data-skeleton="item"
  {...props}
  bind:this={ref}
  class={cn(classes.item, className)}
>
  {#if icon}<span data-combo="leading"><SkeletonIcon /></span>{/if}
  <span data-combo="mid"><SkeletonBar width={width ?? skeletonWidth(index)} /></span>
</span>
