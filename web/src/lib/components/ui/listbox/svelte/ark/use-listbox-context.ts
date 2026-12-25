import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import type * as listbox from '../../common/zag/listbox/index.ts'
import type { PropTypes } from '../../../_spark/svelte/zag/index.ts'
import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";
import type { CollectionItem } from "../../../collection/svelte/ark/list-collection.ts";

export interface UseListboxContext<T extends CollectionItem> extends Accessor<listbox.Api<PropTypes, T>> {}

export const [ListboxProvider, useListboxContext] = createContext<UseListboxContext<CollectionItem>>({
  name: 'ListboxContext',
  hookName: 'useListboxContext',
  providerName: '<ListboxProvider />',
})
