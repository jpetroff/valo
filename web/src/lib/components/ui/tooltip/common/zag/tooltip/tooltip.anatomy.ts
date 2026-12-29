import { createAnatomy } from "../../../../_spark/common/zag/anatomy/create-anatomy.ts";

export const anatomy = createAnatomy("tooltip").parts("trigger", "arrow", "arrowTip", "positioner", "content")
export const parts = anatomy.build()
