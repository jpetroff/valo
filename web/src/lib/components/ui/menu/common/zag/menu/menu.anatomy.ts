import { createAnatomy } from "../../../../_spark/common/zag/anatomy/create-anatomy.ts";

export const anatomy = createAnatomy("menu").parts(
  "arrow",
  "arrowTip",
  "content",
  "contextTrigger",
  "indicator",
  "item",
  "itemGroup",
  "itemGroupLabel",
  "itemIndicator",
  "itemText",
  "positioner",
  "separator",
  "trigger",
  "triggerItem",
)
export const parts = anatomy.build()
