import { dataAttr } from "../../../../_spark/common/zag/dom-query/shared.ts";
import { getEventTarget } from "../../../../_spark/common/zag/dom-query/index.ts";
import { visuallyHiddenStyle } from "../../../../_spark/common/zag/dom-query/index.ts";
import { isFocusVisible } from "../../../../_spark/common/zag/focus-visible/index.ts";
import type { NormalizeProps } from "../../../../_spark/common/zag/types/index.ts";
import type { PropTypes } from "../../../../_spark/common/zag/types/index.ts";
import type { Service } from "../../../../_spark/common/zag/core/index.ts";
import { parts } from "./checkbox.anatomy.ts";
import * as dom from "./checkbox.dom.ts"
import type { CheckboxApi } from "./checkbox.types.ts";
import type { CheckboxSchema } from "./checkbox.types.ts";

export function connect<T extends PropTypes>(
  service: Service<CheckboxSchema>,
  normalize: NormalizeProps<T>,
): CheckboxApi<T> {
  const { send, context, prop, computed, scope } = service
  const rendered = context.get("rendered")
  const disabled = !!prop("disabled")
  const readOnly = !!prop("readOnly")
  const required = !!prop("required")
  const invalid = !!prop("invalid")

  const focused = !disabled && context.get("focused")
  const focusVisible = !disabled && context.get("focusVisible")

  const checked = computed("checked")
  const indeterminate = computed("indeterminate")
  const checkedState = context.get("checked")

  const dataAttrs = {
    "data-active": dataAttr(context.get("active")),
    "data-focus": dataAttr(focused),
    "data-focus-visible": dataAttr(focusVisible),
    "data-readonly": dataAttr(readOnly),
    "data-hover": dataAttr(context.get("hovered")),
    "data-disabled": dataAttr(disabled),
    "data-state": indeterminate ? "indeterminate" : checked ? "checked" : "unchecked",
    "data-invalid": dataAttr(invalid),
    "data-required": dataAttr(required),
  }

  return {
    checked,
    disabled,
    indeterminate,
    focused,
    checkedState,

    setChecked(checked) {
      send({ type: "CHECKED.SET", checked, isTrusted: false })
    },

    toggleChecked() {
      send({ type: "CHECKED.TOGGLE", checked: checked, isTrusted: false })
    },

    getRootProps() {
      return normalize.label({
        ...parts.root.attrs,
        ...dataAttrs,
        dir: prop("dir"),
        id: dom.getRootId(scope),
        htmlFor: dom.getHiddenInputId(scope),
        onPointerMove() {
          if (disabled) return
          send({ type: "CONTEXT.SET", context: { hovered: true } })
        },
        onPointerLeave() {
          if (disabled) return
          send({ type: "CONTEXT.SET", context: { hovered: false } })
        },
        onClick(event) {
          const target = getEventTarget<Element>(event)
          if (target === dom.getHiddenInputEl(scope)) {
            event.stopPropagation()
          }
        },
      })
    },

    getLabelProps() {
      return normalize.element({
        ...parts.label.attrs,
        ...dataAttrs,
        dir: prop("dir"),
        id: dom.getLabelId(scope),
      })
    },

    getControlProps() {
      return normalize.element({
        ...parts.control.attrs,
        ...dataAttrs,
        dir: prop("dir"),
        id: dom.getControlId(scope),
        "aria-hidden": true,
      })
    },

    getIndicatorProps() {
      return normalize.element({
        ...parts.indicator.attrs,
        ...dataAttrs,
        dir: prop("dir"),
        hidden: !indeterminate && !checked,
      })
    },

    getHiddenInputProps() {
      return normalize.input({
        id: dom.getHiddenInputId(scope),
        type: "checkbox",
        required: prop("required"),
        defaultChecked: checked,
        disabled: disabled,
        "aria-labelledby": rendered.label ? dom.getLabelId(scope) : undefined,
        "aria-invalid": invalid,
        name: prop("name"),
        form: prop("form"),
        value: prop("value"),
        style: visuallyHiddenStyle,
        onFocus() {
          const focusVisible = isFocusVisible()
          send({ type: "CONTEXT.SET", context: { focused: true, focusVisible } })
        },
        onBlur() {
          send({ type: "CONTEXT.SET", context: { focused: false, focusVisible: false } })
        },
        onClick(event) {
          if (readOnly) {
            event.preventDefault()
            return
          }

          const checked = event.currentTarget.checked
          send({ type: "CHECKED.SET", checked, isTrusted: true })
        },
      })
    },
  }
}
