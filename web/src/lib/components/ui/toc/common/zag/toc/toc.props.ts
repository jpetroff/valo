import { createProps } from "../../../../_spark/common/zag/types/index.ts";
import { createSplitProps } from "../../../../_spark/common/zag/utils/index.ts";
import type { ItemProps } from "./toc.types.ts";
import type { TocProps } from "./toc.types.ts";

export const props = createProps<TocProps>()([
  "activeIds",
  "autoScroll",
  "defaultActiveIds",
  "dir",
  "getRootNode",
  "id",
  "ids",
  "items",
  "multiple",
  "onActiveChange",
  "rootMargin",
  "scrollBehavior",
  "scrollEl",
  "threshold",
])

export const splitProps = createSplitProps<Partial<TocProps>>(props)

export const itemProps = createProps<ItemProps>()(["item"])
export const splitItemProps = createSplitProps<ItemProps>(itemProps)
