import type { Accessor } from "../../../_spark/svelte/ark/types.ts";
import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";

export interface UseSelectItemGroupPropsContext extends Accessor<{ id: string }> {}

export const [SelectItemGroupPropsProvider, useSelectItemGroupPropsContext] =
  createContext<UseSelectItemGroupPropsContext>({
    name: 'SelectItemGroupPropsContext',
  })
