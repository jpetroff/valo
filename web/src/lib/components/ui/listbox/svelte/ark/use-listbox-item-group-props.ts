import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import type { ItemGroupProps } from '../../common/zag/listbox/index.ts'
import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";

export interface UseListboxItemGroupPropsContext extends Accessor<ItemGroupProps> {}

export const [ListboxItemGroupPropsProvider, useListboxItemGroupPropsContext] =
  createContext<UseListboxItemGroupPropsContext>({
    name: 'ListboxItemGroupPropsContext',
    hookName: 'useListboxItemGroupPropsContext',
    providerName: '<ListboxItemGroupPropsProvider />',
  })
