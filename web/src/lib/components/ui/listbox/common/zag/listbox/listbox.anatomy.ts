import { createAnatomy } from "../../../../_spark/common/zag/anatomy/create-anatomy.ts";

export const anatomy = createAnatomy("listbox").parts(
  "label",
  "input",
  "item",
  "itemText",
  "itemIndicator",
  "itemGroup",
  "itemGroupLabel",
  "content",
  "root",
  "valueText",
)
export const parts = anatomy.build()
