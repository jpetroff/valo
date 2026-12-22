<script lang="ts" module>
  import type { Snippet } from 'svelte'

  import type { Assign } from "../../../_spark/svelte/ark/types.ts";
import type { HTMLProps } from "../../../_spark/svelte/ark/types.ts";
import type { PolymorphicProps } from "../../../_spark/svelte/ark/types.ts";
  import type { CollectionItem } from "../../../collection/svelte/ark/list-collection.ts";
  import type { UseListboxProps } from "./use-listbox.svelte.ts";

  export interface ListboxRootBaseProps<T extends CollectionItem> extends UseListboxProps<T>, PolymorphicProps<'div'> {}
  export interface ListboxRootProps<T extends CollectionItem> extends Assign<
    HTMLProps<'div'>,
    ListboxRootBaseProps<T>
  > {}

  export type ListboxRootComponentProps<T extends CollectionItem = CollectionItem, P = {}> = Assign<
    ListboxRootProps<T>,
    P
  >

  export type ListboxRootComponent<P = {}> = <T extends CollectionItem>(
    props: ListboxRootComponentProps<T, P>,
  ) => Snippet
</script>

<script lang="ts" generics="T extends CollectionItem">
  import { mergeProps } from '../../../_spark/svelte/zag/index.ts'
  import { default as Ark } from "../../../_spark/svelte/ark/components/factory/factory.svelte";
  import { ListboxProvider } from "./use-listbox-context.ts";
  import { useListbox } from "./use-listbox.svelte.ts";
  import { createSplitProps } from "../../../_spark/svelte/ark/utils/create-split-props.ts";

  let { highlightedValue = $bindable(), value = $bindable(), ...props }: ListboxRootProps<T> = $props()
  const providedId = $props.id()

  const [listboxProps, localProps] = $derived(
    createSplitProps<UseListboxProps<T>>()(props, [
      'collection',
      'defaultHighlightedValue',
      'defaultValue',
      'deselectable',
      'disabled',
      'disallowSelectAll',
      'highlightedValue',
      'id',
      'ids',
      'loopFocus',
      'onHighlightChange',
      'onSelect',
      'onValueChange',
      'orientation',
      'scrollToIndexFn',
      'selectionMode',
      'selectOnHighlight',
      'typeahead',
      'value',
    ]),
  )

  const resolvedProps = $derived<UseListboxProps<T>>({
    ...listboxProps,
    id: listboxProps.id ?? providedId,
    highlightedValue,
    onHighlightChange(details) {
      listboxProps.onHighlightChange?.(details)
      if (highlightedValue !== undefined) highlightedValue = details.highlightedValue
    },
    value,
    onValueChange(details) {
      listboxProps.onValueChange?.(details)
      if (value !== undefined) value = details.value
    },
  })

  const listbox = useListbox(() => resolvedProps)
  const mergedProps = $derived(mergeProps(listbox().getRootProps(), localProps))

  ListboxProvider(listbox)
</script>

<Ark as="div" {...mergedProps} />
