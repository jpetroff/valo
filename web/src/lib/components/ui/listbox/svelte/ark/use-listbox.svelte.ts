import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import { useFieldContext } from "../../../field/svelte/ark/use-field-context.ts";
import type { Optional } from "../../../_spark/svelte/ark/types.ts";
import * as listbox from '../../common/zag/listbox/index.ts'
import { type PropTypes, normalizeProps, useMachine } from '../../../_spark/svelte/zag/index.ts'
import { type MaybeFunction, runIfFn } from '../../../_spark/common/zag/utils/index.ts'
import { useEnvironmentContext } from "../../../_spark/svelte/ark/providers/index.ts";
import { useLocaleContext } from "../../../_spark/svelte/ark/providers/index.ts";
import type { CollectionItem } from "../../../collection/svelte/ark/list-collection.ts";
import type { ListCollection } from "../../../collection/svelte/ark/list-collection.ts";

export interface UseListboxProps<T extends CollectionItem> extends Optional<
  Omit<listbox.Props<T>, 'dir' | 'getRootNode' | 'collection'>,
  'id'
> {
  /**
   * The collection of items
   */
  collection: ListCollection<T>
}

export interface UseListboxReturn<T extends CollectionItem> extends Accessor<listbox.Api<PropTypes, T>> {}

export const useListbox = <T extends CollectionItem>(props: MaybeFunction<UseListboxProps<T>>): UseListboxReturn<T> => {
  const env = useEnvironmentContext()
  const locale = useLocaleContext()
  const field = useFieldContext()

  const machineProps = $derived.by(() => {
    const resolvedProps = runIfFn(props)
    const fieldApi = field?.()
    return {
      dir: locale().dir,
      getRootNode: env().getRootNode,
      // spark: field binding. A surrounding Field names this control and shares its state.
      ...(fieldApi && {
        ids: { label: fieldApi.ids.label },
        disabled: fieldApi.disabled,
      }),
      ...resolvedProps,
    }
  })

  const service = useMachine(listbox.machine, () => machineProps)
  const api = $derived(listbox.connect(service, normalizeProps))

  return () => api
}
