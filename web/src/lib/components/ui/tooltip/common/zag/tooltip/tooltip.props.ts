import { createProps } from "../../../../_spark/common/zag/types/index.ts";
import { createSplitProps } from "../../../../_spark/common/zag/utils/index.ts";
import type { TooltipProps } from "./tooltip.types.ts";

export const props = createProps<TooltipProps>()([
  "aria-label",
  "closeDelay",
  "closeOnClick",
  "closeOnEscape",
  "closeOnPointerDown",
  "closeOnScroll",
  "defaultOpen",
  "defaultTriggerValue",
  "dir",
  "disabled",
  "getRootNode",
  "id",
  "ids",
  "interactive",
  "onOpenChange",
  "onTriggerValueChange",
  "open",
  "openDelay",
  "positioning",
  "triggerValue",
])

export const splitProps = createSplitProps<Partial<TooltipProps>>(props)
