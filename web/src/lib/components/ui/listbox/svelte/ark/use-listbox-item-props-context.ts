import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import type { ItemProps } from '../../common/zag/listbox/index.ts'
import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";

export interface UseListboxItemPropsContext extends Accessor<ItemProps> {}

export const [ListboxItemPropsProvider, useListboxItemPropsContext] = createContext<UseListboxItemPropsContext>({
  name: 'ListboxItemPropsContext',
  hookName: 'useListboxItemPropsContext',
  providerName: '<ListboxItemPropsProvider />',
})
