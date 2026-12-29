import type { Scope } from "../../../../_spark/common/zag/core/index.ts";
import { getByOwnerId } from "../../../../_spark/common/zag/dom-query/shared.ts";
import { queryAll } from "../../../../_spark/common/zag/dom-query/index.ts";
import { isFunction } from "../../../../_spark/common/zag/utils/index.ts";

export const getTriggerId = (scope: Scope, value?: string) => {
  const customId = scope.ids?.trigger
  if (customId != null) return isFunction(customId) ? customId(value) : customId
  return value ? `tooltip:${scope.id}:trigger:${value}` : `tooltip:${scope.id}:trigger`
}

export const getContentId = (scope: Scope) => scope.ids?.content ?? `tooltip:${scope.id}:content`

export const getArrowId = (scope: Scope) => scope.ids?.arrow ?? `tooltip:${scope.id}:arrow`

export const getPositionerId = (scope: Scope) => scope.ids?.positioner ?? `tooltip:${scope.id}:popper`

export const getTriggerEl = (scope: Scope) => scope.getById(getTriggerId(scope))

export const getContentEl = (scope: Scope) => scope.getById(getContentId(scope))

export const getPositionerEl = (scope: Scope) => scope.getById(getPositionerId(scope))

export const getArrowEl = (scope: Scope) => scope.getById(getArrowId(scope))

export const getTriggerEls = (scope: Scope): HTMLElement[] =>
  queryAll<HTMLElement>(scope.getRootNode(), `[data-scope="tooltip"][data-part="trigger"]${getByOwnerId(scope.id)}`)

export const getActiveTriggerEl = (scope: Scope, value: string | null): HTMLElement | null => {
  if (value == null) {
    return getTriggerEl(scope) ?? getTriggerEls(scope)[0]
  }
  return scope.getById(getTriggerId(scope, value))
}
