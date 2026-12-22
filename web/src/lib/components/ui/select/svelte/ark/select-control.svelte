<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface SelectControlBaseProps extends PolymorphicProps<'div'>, RefAttribute {}
  export interface SelectControlProps extends Assign<HTMLProps<'div'>, SelectControlBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useSelectContext } from "./use-select-context.ts";

  let { ref = $bindable(null), ...props }: SelectControlProps = $props()
  const select = useSelectContext()
  const mergedProps = $derived(mergeProps(select().getControlProps(), props))
</script>

<Ark as="div" bind:ref {...mergedProps} />
