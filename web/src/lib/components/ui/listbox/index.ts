import './styles.css'

import type { ListItemSection } from '../list-item/index.ts'
import type { ComponentProps, Snippet } from 'svelte'
import { Listbox as ComponentParts } from './svelte/ark/index.ts'
import type { HTMLAttributes } from 'svelte/elements'
import AssembledComponent from './svelte/listbox-composition.svelte'
export * from './svelte/ark/index.ts'

/** Optional row content of an option, next to `value`, `label` and `disabled`. */
export interface ListboxItemData extends ListItemSection {
  /** Second line under the label, clipped with an ellipsis. */
  description?: string
  /** Leading icon, rendered in the shared icon slot. */
  icon?: Snippet
  /** Trailing icon, before the selected marker. */
  endIcon?: Snippet
  /** Keyboard shortcut shown as a chip, such as "⌘K". */
  shortcut?: string
}

type SpanProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'>

/** Editable assembled Listbox. Subcomponents remain available as Listbox.Root, etc. */
export interface ListboxProps {
  /**
   * Options; this wrapper builds the list collection. Each option is a `data-combo` row with
   * optional `icon`, `description`, `endIcon` and `shortcut`.
   * Set `group` on adjacent items for a section header or `dividerBefore` for a rule.
   */
  items: ({ value: string; label: string; disabled?: boolean } & ListboxItemData)[]
  /** Selected option marker. Defaults to the Tabler `check` icon. */
  itemIndicator?: Snippet
  /**
   * How options show that they are selected: the trailing `itemIndicator` (default), or a leading
   * checkbox mark, which suits multiple selection.
   */
  itemControl?: 'indicator' | 'checkbox'
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** value/defaultValue, selectionMode, onValueChange, orientation, loopFocus and disabled. */
    root?: Omit<ComponentProps<typeof ComponentParts.Root>, 'children' | 'collection'>
    /** Listbox props. */
    content?: Omit<ComponentProps<typeof ComponentParts.Content>, 'children'>
    /** Shared option row props (a `data-combo="block"`); item data comes from items. */
    item?: Omit<ComponentProps<typeof ComponentParts.Item>, 'children' | 'item'>
    /** Leading slot of every option: checkbox mark and icon. */
    leading?: SpanProps
    /** Text column of every option: ItemText and the description line. */
    mid?: SpanProps
    /** Trailing slot of every option: shortcut, end icon and selected marker. */
    trailing?: SpanProps
    /** Option text props. */
    itemText?: Omit<ComponentProps<typeof ComponentParts.ItemText>, 'children'>
    /** Selected option marker props. */
    itemIndicator?: Omit<ComponentProps<typeof ComponentParts.ItemIndicator>, 'children'>
  }
}

/**
 * Editable markup lives in ./svelte/listbox-composition.svelte.
 * Content props are snippets; pass primitive state and callbacks through parts.root.
 * Use the compound API for bind:ref and individual primitive bindings.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/listbox
 * @example
 * <Field>{#snippet label()}Plan{/snippet}<Listbox items={[{ value: "free", label: "Free" }]} /></Field>
 */
export const Listbox = Object.assign(AssembledComponent, ComponentParts)
