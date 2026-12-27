import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import type { HTMLAttributes } from 'svelte/elements'
import type { ListItemChecked } from './common/anatomy.ts'
import ListItemDivider from './svelte/list-item-divider.svelte'
import ListItemGroups from './svelte/list-item-groups.svelte'
import ListItemRoot from './svelte/list-item-root.svelte'
import ListItemLeading from './svelte/list-item-leading.svelte'
import ListItemCheckbox from './svelte/list-item-checkbox.svelte'
import ListItemContent from './svelte/list-item-content.svelte'
import ListItemLabel from './svelte/list-item-label.svelte'
import ListItemDescription from './svelte/list-item-description.svelte'
import ListItemShortcut from './svelte/list-item-shortcut.svelte'
import ListItemTrailing from './svelte/list-item-trailing.svelte'
import AssembledComponent from './svelte/list-item-composition.svelte'
export type { ListItemChecked, ListItemSection } from './common/anatomy.ts'
export type { ListItemDividerProps } from './svelte/list-item-divider.svelte'
export type { ListItemCheckboxProps } from './svelte/list-item-checkbox.svelte'
export type { ListItemContentProps } from './svelte/list-item-content.svelte'

/** Optional row content for list data. Spread it into your item data next to `value` and `label`. */
export interface ListItemData {
  /** Second line under the label, clipped with an ellipsis. */
  description?: string
  /** Leading icon, rendered in the shared icon slot. */
  icon?: Snippet
  /** Trailing icon, rendered in the shared icon slot. */
  endIcon?: Snippet
  /** Keyboard shortcut shown as a chip, such as "⌘K". */
  shortcut?: string
}

/** Editable assembled ListItem. Subcomponents remain available as ListItem.Root, etc. */
export interface ListItemProps extends Omit<HTMLAttributes<HTMLSpanElement>, 'children'> {
  /** A compact section label with the same inline alignment and slots as a regular row. */
  variant?: 'default' | 'header'
  /** First line: text, or a snippet that renders the host's text part, such as Select.ItemText. */
  label?: string | Snippet
  /** Second line, clipped with an ellipsis. Its row grows by one line and keeps its padding. */
  description?: string | Snippet
  /** Leading icon, rendered in the shared icon slot. */
  icon?: Snippet
  /** Trailing icon, rendered in the shared icon slot. */
  endIcon?: Snippet
  /** Keyboard shortcut chip. */
  shortcut?: string
  /** Show a checkbox mark before the icon. */
  checkbox?: boolean
  /** Static checkbox state. Leave it out to follow the host row's data-state. */
  checked?: ListItemChecked
  /** Host-owned trailing marker, such as Select.ItemIndicator or Select.Indicator. */
  indicator?: Snippet
  /**
   * Trailing controls for a standalone row, such as an inline Button or Menu trigger.
   * Keep focusable controls outside menu items and listbox options.
   */
  actions?: Snippet
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** Row container; applied after the props passed to ListItem itself, classes combined. */
    root?: Omit<ComponentProps<typeof ListItemRoot>, 'children'>
    /** Leading column around the checkbox and icon. */
    leading?: Omit<ComponentProps<typeof ListItemLeading>, 'children'>
    /** Checkbox mark. */
    checkbox?: Omit<ComponentProps<typeof ListItemCheckbox>, 'checked'>
    /** Text column. */
    content?: Omit<ComponentProps<typeof ListItemContent>, 'children'>
    /** First line. */
    label?: Omit<ComponentProps<typeof ListItemLabel>, 'children'>
    /** Second line. */
    description?: Omit<ComponentProps<typeof ListItemDescription>, 'children'>
    /** Shortcut chip. */
    shortcut?: Omit<ComponentProps<typeof ListItemShortcut>, 'children'>
    /** Trailing column around the shortcut, end icon, indicator and actions. */
    trailing?: Omit<ComponentProps<typeof ListItemTrailing>, 'children'>
  }
}

/**
 * Row layout: [checkbox] [icon] label / description [shortcut] [end icon] [indicator] [actions],
 * drawn with the theme's `data-combo` row layout (block, leading, mid, trailing). It has no
 * behavior of its own. Spacing comes from the theme density tokens, so a ListItem lines up with
 * Menu, Select and Button rows.
 * Editable markup lives in ./svelte/list-item-composition.svelte.
 * @example
 * <ListItem label="Open" shortcut="⌘O">{#snippet icon()}<FileIcon />{/snippet}</ListItem>
 */
export const ListItem = Object.assign(AssembledComponent, {
  Root: ListItemRoot,
  Divider: ListItemDivider,
  Groups: ListItemGroups,
  Leading: ListItemLeading,
  Checkbox: ListItemCheckbox,
  Content: ListItemContent,
  Label: ListItemLabel,
  Description: ListItemDescription,
  Shortcut: ListItemShortcut,
  Trailing: ListItemTrailing,
})
