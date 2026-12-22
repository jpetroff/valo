<script module lang="ts">
  import type { ItemProps } from '../../common/zag/listbox/index.ts'
  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
import type { RefAttribute } from "../../../_spark/svelte/ark/types.ts";

  export interface ListboxItemBaseProps extends ItemProps, PolymorphicProps<'div'>, RefAttribute {}
  export interface ListboxItemProps extends Assign<HTMLProps<'div'>, ListboxItemBaseProps> {}
</script>

<script lang="ts">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { createSplitProps } from "../../../_spark/svelte/ark/utils/create-split-props.ts";
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { useListboxContext } from "./use-listbox-context.ts";
  import { ListboxItemProvider } from "./use-listbox-item-context.ts";
  import { ListboxItemPropsProvider } from "./use-listbox-item-props-context.ts";

  let { ref = $bindable(null), ...props }: ListboxItemProps = $props()

  const [itemProps, localProps] = $derived(createSplitProps<ItemProps>()(props, ['item', 'highlightOnHover']))
  const listbox = useListboxContext()
  const mergedProps = $derived(mergeProps(listbox().getItemProps(itemProps), localProps))
  const itemState = $derived(listbox().getItemState(itemProps))

  ListboxItemPropsProvider(() => itemProps)
  ListboxItemProvider(() => itemState)
</script>

<Ark as="div" bind:ref {...mergedProps} />
