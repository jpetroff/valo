import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";
import type { UseTooltipReturn } from "./use-tooltip.svelte.ts";

export interface UseTooltipContext extends UseTooltipReturn {}
export const [TooltipProvider, useTooltipContext] = createContext<UseTooltipContext>({
  name: 'TooltipContext',
})
