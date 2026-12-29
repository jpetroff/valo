import { createStore } from "../../../../_spark/common/zag/utils/index.ts";

export const store = createStore<{ id: string | null; prevId: string | null; instant: boolean }>({
  id: null,
  prevId: null,
  instant: false,
})
