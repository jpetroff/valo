<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'
  import type { SkeletonLength } from '../common/anatomy.ts'

  export type SkeletonIconProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'> & {
    /** A circle, such as an avatar, instead of an icon square. */
    round?: boolean
    /** Side length; a number is pixels. Default: the density's --size-icon. */
    size?: SkeletonLength
    ref?: HTMLSpanElement | null
  }
</script>

<!-- An icon or avatar that has not arrived. Takes the shared icon slot, so columns line up. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { classes, skeletonStyle } from '../common/anatomy.ts'

  let {
    class: className,
    round = false,
    size,
    style,
    ref = $bindable(null),
    ...props
  }: SkeletonIconProps = $props()
</script>

<span
  aria-hidden="true"
  data-slot="icon"
  data-skeleton="icon"
  data-shape={round ? 'circle' : undefined}
  {...props}
  bind:this={ref}
  style={skeletonStyle({ size }, style)}
  class={cn(classes.icon, className)}
></span>
