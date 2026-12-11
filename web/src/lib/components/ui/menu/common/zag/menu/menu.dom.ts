import type { Scope } from "../../../../_spark/common/zag/core/index.ts";
import { contains } from "../../../../_spark/common/zag/dom-query/index.ts";
import { getByOwnerId } from "../../../../_spark/common/zag/dom-query/shared.ts";
import { getByTypeahead } from "../../../../_spark/common/zag/dom-query/index.ts";
import { getWindow } from "../../../../_spark/common/zag/dom-query/index.ts";
import { isHTMLElement } from "../../../../_spark/common/zag/dom-query/index.ts";
import { queryAll } from "../../../../_spark/common/zag/dom-query/index.ts";
import { type TypeaheadState } from "../../../../_spark/common/zag/dom-query/index.ts";
import { first } from "../../../../_spark/common/zag/utils/index.ts";
import { isFunction } from "../../../../_spark/common/zag/utils/index.ts";
import { last } from "../../../../_spark/common/zag/utils/index.ts";
import { next } from "../../../../_spark/common/zag/utils/index.ts";
import { prev } from "../../../../_spark/common/zag/utils/index.ts";
import type { MenuService } from "./menu.types.ts";

export const getTriggerId = (ctx: Scope, value?: string) => {
  const customId = ctx.ids?.trigger
  if (customId != null) return isFunction(customId) ? customId(value) : customId
  return value ? `menu:${ctx.id}:trigger:${value}` : `menu:${ctx.id}:trigger`
}

export const getContextTriggerId = (ctx: Scope, value?: string) => {
  const customId = ctx.ids?.contextTrigger
  if (customId != null) return isFunction(customId) ? customId(value) : customId
  return value ? `menu:${ctx.id}:ctx-trigger:${value}` : `menu:${ctx.id}:ctx-trigger`
}
export const getContentId = (ctx: Scope) => ctx.ids?.content ?? `menu:${ctx.id}:content`
export const getArrowId = (ctx: Scope) => ctx.ids?.arrow ?? `menu:${ctx.id}:arrow`
export const getPositionerId = (ctx: Scope) => ctx.ids?.positioner ?? `menu:${ctx.id}:popper`
export const getGroupId = (ctx: Scope, id: string) => ctx.ids?.group?.(id) ?? `menu:${ctx.id}:group:${id}`

export const getItemId = (ctx: Scope, id: string) => `${ctx.id}/${id}`
export const getItemValue = (el: HTMLElement | null | undefined) => el?.dataset.value ?? null

export const getGroupLabelId = (ctx: Scope, id: string) =>
  ctx.ids?.groupLabel?.(id) ?? `menu:${ctx.id}:group-label:${id}`

export const getContentEl = (ctx: Scope) => ctx.getById(getContentId(ctx))
export const getPositionerEl = (ctx: Scope) => ctx.getById(getPositionerId(ctx))
export const getTriggerEl = (ctx: Scope) => ctx.getById(getTriggerId(ctx))
export const getItemEl = (ctx: Scope, value: string | null) => (value ? ctx.getById(getItemId(ctx, value)) : null)
export const getArrowEl = (ctx: Scope) => ctx.getById(getArrowId(ctx))
export const getContextTriggerEl = (ctx: Scope) => ctx.getById(getContextTriggerId(ctx))

export const getTriggerEls = (ctx: Scope): HTMLElement[] =>
  queryAll<HTMLElement>(ctx.getRootNode(), `[data-scope="menu"][data-part="trigger"]${getByOwnerId(ctx.id)}`)

export const getContextTriggerEls = (ctx: Scope): HTMLElement[] =>
  queryAll<HTMLElement>(ctx.getRootNode(), `[data-scope="menu"][data-part="context-trigger"]${getByOwnerId(ctx.id)}`)

export const getActiveTriggerEl = (ctx: Scope, value: string | null): HTMLElement | null => {
  // When value is null, use ID-based lookup (works for submenus with trigger-item)
  // Fall back to query-based lookup for multi-trigger cases with no active value
  if (value == null) {
    return getTriggerEl(ctx) ?? getTriggerEls(ctx)[0]
  }
  return ctx.getById(getTriggerId(ctx, value))
}

export const getElements = (ctx: Scope) => {
  const selector = `[role^="menuitem"]${getByOwnerId(getContentId(ctx))}:not([data-disabled])`
  return queryAll(getContentEl(ctx), selector)
}

export const getFirstEl = (ctx: Scope) => first(getElements(ctx))
export const getLastEl = (ctx: Scope) => last(getElements(ctx))

const isMatch = (el: HTMLElement, value: string | null) => {
  if (!value) return false
  return el.id === value || el.dataset.value === value
}

export const getNextEl = (
  ctx: Scope,
  opts: { loop?: boolean | undefined; value: string | null; loopFocus: boolean },
) => {
  const items = getElements(ctx)
  const index = items.findIndex((el) => isMatch(el, opts.value))
  return next(items, index, { loop: opts.loop ?? opts.loopFocus })
}

export const getPrevEl = (
  ctx: Scope,
  opts: { loop?: boolean | undefined; value: string | null; loopFocus: boolean },
) => {
  const items = getElements(ctx)
  const index = items.findIndex((el) => isMatch(el, opts.value))
  return prev(items, index, { loop: opts.loop ?? opts.loopFocus })
}

export const getElemByKey = (
  ctx: Scope,
  opts: { key: string; value: string | null; typeaheadState: TypeaheadState },
) => {
  const items = getElements(ctx)
  const item = items.find((el) => isMatch(el, opts.value))
  return getByTypeahead(items, { state: opts.typeaheadState, key: opts.key, activeId: item?.id ?? null })
}

export const isTargetDisabled = (v: EventTarget | null) => {
  return isHTMLElement(v) && (v.dataset.disabled === "" || v.hasAttribute("disabled"))
}

export const isTriggerItem = (el: HTMLElement | null) => {
  return !!el?.getAttribute("role")?.startsWith("menuitem") && !!el?.hasAttribute("data-controls")
}

export const getOptionFromItemEl = (el: HTMLElement) => {
  return {
    id: el.id,
    name: el.dataset.name,
    value: el.dataset.value,
    valueText: el.dataset.valueText,
    type: el.dataset.type,
  }
}

export const itemSelectEvent = "menu:select"

export function dispatchSelectionEvent(el: HTMLElement | null, value: string) {
  if (!el) return
  const win = getWindow(el)
  const event = new win.CustomEvent(itemSelectEvent, { detail: { value } })
  el.dispatchEvent(event)
}

function getPortaledContentEl(scope: MenuService["scope"]): HTMLElement | null {
  const contentId = getContentId(scope)
  return getContentEl(scope) ?? scope.getDoc().getElementById(contentId)
}

export function isTargetWithinMenuTree(target: EventTarget | null, children: Record<string, MenuService>): boolean {
  if (!isHTMLElement(target)) return false
  for (const id in children) {
    const child = children[id]
    const childContent = getPortaledContentEl(child.scope)
    if (childContent && contains(childContent, target)) return true
    const nested = child.refs.get("children")
    if (Object.keys(nested).length > 0 && isTargetWithinMenuTree(target, nested)) return true
  }
  return false
}

export const getItemCloseOnSelect = (el: HTMLElement) => {
  const value = el.dataset.closeOnSelect
  return value == null ? undefined : value === "true"
}
