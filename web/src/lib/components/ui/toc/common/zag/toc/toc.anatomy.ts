import { createAnatomy } from "../../../../_spark/common/zag/anatomy/create-anatomy.ts";

export const anatomy = createAnatomy("toc").parts("root", "nav", "title", "list", "item", "link", "indicator")
export const parts = anatomy.build()
