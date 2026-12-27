<script module lang="ts">
  import type { HTMLAttributes } from 'svelte/elements'
  import type { ListItemChecked } from '../common/anatomy.ts'

  export type ListItemCheckboxProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'> & {
    /** Static state. Leave it out to follow the row's data-state (checked, indeterminate). */
    checked?: ListItemChecked
    ref?: HTMLSpanElement | null
  }
</script>

<!-- Display-only checkbox mark; the host row owns the checked state and the interaction. -->
<script lang="ts">
  import { cn } from '../../_spark/utils/spark-utils.ts'
  import { checkboxPaths, checkboxState, classes } from '../common/anatomy.ts'

  let { class: className, checked, ref = $bindable(null), ...props }: ListItemCheckboxProps = $props()
</script>

<span
  data-slot="checkmark"
  aria-hidden="true"
  data-state={checkboxState(checked)}
  {...props}
  bind:this={ref}
  class={cn(classes.checkbox, className)}
>
  <span data-slot="checkmark-box">
    <svg viewBox="0 0 16 16" data-mark="check" focusable="false"><path d={checkboxPaths.check} /></svg>
    <svg viewBox="0 0 16 16" data-mark="indeterminate" focusable="false"><path d={checkboxPaths.dash} /></svg>
  </span>
</span>
