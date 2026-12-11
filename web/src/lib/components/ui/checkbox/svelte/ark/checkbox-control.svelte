<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface CheckboxControlBaseProps extends PolymorphicProps<'div'>, RefAttribute {}
  export interface CheckboxControlProps extends Assign<HTMLProps<'div'>, CheckboxControlBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useCheckboxContext } from "./use-checkbox-context.ts";

  let { ref = $bindable(null), ...props }: CheckboxControlProps = $props()

  const checkbox = useCheckboxContext()
  const mergedProps = $derived(mergeProps({ class: 'spark-checkbox-control' }, checkbox().getControlProps(), props))
</script>

<Ark as="div" bind:ref {...mergedProps} />
