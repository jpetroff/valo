import './styles.css'

import type { ListItemSection } from '../list-item/index.ts'
import type { ComponentProps, Snippet } from 'svelte'
import { Menu as ComponentParts } from './svelte/ark/index.ts'
import type { HTMLAttributes } from 'svelte/elements'
import type { PropsFn } from '../_spark/svelte/ark/types.ts'
import AssembledComponent from './svelte/menu-composition.svelte'
export * from './svelte/ark/index.ts'

/**
 * A secondary action on a menu row, such as Rename or Delete. It renders as an inline icon
 * Button at the end of the row. A menu row is a single menuitem and cannot hold focusable
 * controls, so the button is a pointer target only; give it a `key` to make it reachable from
 * the keyboard while its row is highlighted.
 */
export interface MenuItemAction {
  /** Reported to `onAction` with the row's value. */
  value: string
  /** Accessible name and tooltip. */
  label: string
  /** Icon, rendered in the shared icon slot. */
  icon: Snippet
  /** Non-printable key that runs the action on the highlighted row, such as "Delete". */
  key?: string
  /** Disable this action only. A disabled row disables all of its actions. */
  disabled?: boolean
}

/**
 * One menu row. `icon` sits in the same column as the trigger icon, `description` adds a second
 * line, and `shortcut`, `endIcon` and `actions` go to the end of the row.
 */
export interface MenuItemData extends ListItemSection {
  /** Reported through parts.root.onSelect, or onCheckedChange for a checkbox item. */
  value: string
  /** First line, rendered in Menu.ItemText. */
  label: string
  /** Second line under the label, clipped with an ellipsis. */
  description?: string
  /** Leading icon, rendered in the shared icon slot. */
  icon?: Snippet
  /** Trailing icon, rendered in the shared icon slot. */
  endIcon?: Snippet
  /** Keyboard shortcut shown as a chip, such as "⌘K". */
  shortcut?: string
  disabled?: boolean
  /** Makes the row a checkbox item with a leading checkbox mark. */
  checked?: boolean
  /** Inline action buttons at the end of the row, reported through `onAction`. */
  actions?: MenuItemAction[]
}

/** Props of one row slot (a `data-combo` part); content comes from the item. */
type MenuSlotProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'>

/** Editable assembled Menu. Subcomponents remain available as Menu.Root, etc. */
export interface MenuProps {
  /**
   * What opens the menu. A snippet renders your own element, such as Button, as the trigger and
   * keeps all of its look: spread the props it receives onto one focusable element,
   * {#snippet trigger(props)}<Button {...props()}>Actions</Button>{/snippet}. A string renders
   * as plain text in a native button. Put Menu.Indicator inside your element for a caret that
   * follows the open state.
   */
  trigger: string | Snippet<[PropsFn<'button'>]>
  /**
   * Action values are reported through parts.root.onSelect. Each item is a `data-combo` row: a
   * leading slot (checkbox mark and icon), a mid slot (label and description) and a trailing slot
   * (shortcut, end icon and actions). Give an item `checked` to make it a checkbox item;
   * changes are reported through `onCheckedChange`.
   * Set `group` on adjacent items for a section header or `dividerBefore` for a rule.
   */
  items: MenuItemData[]
  /** Called when a checkbox item (one with `checked`) is toggled. */
  onCheckedChange?: (value: string, checked: boolean) => void
  /**
   * Called when a row action runs, by pointer or by its `key` on the highlighted row. The row
   * itself is not selected and the menu stays open.
   */
  onAction?: (itemValue: string, actionValue: string) => void
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** Open/defaultOpen, onSelect, positioning and dismissal options. */
    root?: Omit<ComponentProps<typeof ComponentParts.Root>, 'children'>
    /** Trigger props, merged into the element the trigger snippet renders. */
    trigger?: Omit<ComponentProps<typeof ComponentParts.Trigger>, 'children' | 'asChild'>
    /** Positioning wrapper props. */
    positioner?: Omit<ComponentProps<typeof ComponentParts.Positioner>, 'children'>
    /** Menu surface props. */
    content?: Omit<ComponentProps<typeof ComponentParts.Content>, 'children'>
    /** Props shared by actions; values and disabled states come from items. */
    item?: Omit<
      ComponentProps<typeof ComponentParts.Item>,
      'children' | 'value' | 'disabled' | 'valueText' | 'asChild'
    >
    /** Props shared by checkbox items; checked state comes from items. */
    checkboxItem?: Omit<
      ComponentProps<typeof ComponentParts.CheckboxItem>,
      'children' | 'value' | 'disabled' | 'valueText' | 'asChild' | 'checked' | 'onCheckedChange'
    >
    /** Leading slot of every row, around the checkbox mark and icon. */
    leading?: MenuSlotProps
    /** Text slot of every row, around Menu.ItemText and the description. */
    mid?: MenuSlotProps
    /** Trailing slot of every row, around the shortcut, end icon and actions. */
    trailing?: MenuSlotProps
    /** Action text props. */
    itemText?: Omit<ComponentProps<typeof ComponentParts.ItemText>, 'children'>
  }
}

/**
 * Editable markup lives in ./svelte/menu-composition.svelte.
 * Content props are snippets; pass primitive state and callbacks through parts.root.
 * Use the compound API for bind:ref and individual primitive bindings.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/menu
 * @example
 * <Menu trigger="Actions" items={[{ value: "edit", label: "Edit" }]} />
 * <Menu items={[{ value: "edit", label: "Edit" }]}>
 *   {#snippet trigger(props)}<Button variant="outline" {...props()}>Actions</Button>{/snippet}
 * </Menu>
 */
export const Menu = Object.assign(AssembledComponent, ComponentParts)
