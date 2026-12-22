<script module lang="ts">
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface ListboxItemGroupBaseProps extends PolymorphicProps<'div'>, RefAttribute {}
  export interface ListboxItemGroupProps extends Assign<HTMLProps<'div'>, ListboxItemGroupBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useListboxContext } from "./use-listbox-context.ts";
  import { ListboxItemGroupPropsProvider } from "./use-listbox-item-group-props.ts";

  let { ref = $bindable(null), ...props }: ListboxItemGroupProps = $props()
  const providedId = $props.id()

  const listbox = useListboxContext()

  const groupProps = $derived({ id: providedId })
  const mergedProps = $derived(mergeProps(listbox().getItemGroupProps(groupProps), props))

  ListboxItemGroupPropsProvider(() => groupProps)
</script>

<Ark as="div" bind:ref {...mergedProps} />
