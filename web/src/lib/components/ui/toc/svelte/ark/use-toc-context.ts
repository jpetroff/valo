import { createContext } from "../../../_spark/svelte/ark/utils/create-context.ts";
import type { UseTocReturn } from "./use-toc.svelte.ts";

export interface UseTocContext extends UseTocReturn {}
export const [TocProvider, useTocContext, TocContextId] = createContext<UseTocContext>({
  name: 'TocContext',
  hookName: 'useTocContext',
  providerName: '<TocProvider />',
})
