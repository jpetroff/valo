import './styles.css'

import type { ListItemSection } from '../list-item/index.ts'
import type { ComponentProps, Snippet } from 'svelte'
import { Select as ComponentParts } from './svelte/ark/index.ts'
import type { HTMLAttributes, HTMLSelectAttributes } from 'svelte/elements'
import AssembledComponent from './svelte/select-composition.svelte'
import type { Skeleton } from '../skeleton/index.ts'
export * from './svelte/ark/index.ts'

/** Optional row content of an option, next to `value`, `label` and `disabled`. */
export interface SelectItemData extends ListItemSection {
  /** Second line under the label, clipped with an ellipsis. */
  description?: string
  /** Leading icon, in the same column as the trigger `icon`. */
  icon?: Snippet
  /** Trailing icon, before the selected marker. */
  endIcon?: Snippet
  /** Keyboard shortcut shown as a chip, such as "⌘K". */
  shortcut?: string
}

type SpanProps = Omit<HTMLAttributes<HTMLSpanElement>, 'children'>

/** Editable assembled Select. Subcomponents remain available as Select.Root, etc. */
export interface SelectProps {
  /**
   * Unique values and labels; this wrapper builds a list collection for you. Each option is a
   * `data-combo` row: `icon` sits in the same column as the trigger `icon`, `description` adds a
   * second line, and `endIcon` and `shortcut` go to the end of the row.
   * Set `group` on adjacent items for a section header or `dividerBefore` for a rule.
   */
  items: ({ value: string; label: string; disabled?: boolean } & SelectItemData)[]
  /** Controlled selection. Use an empty string to clear, or an array with parts.root.multiple. Overrides parts.root.value. */
  value?: string | string[]
  /** Native select change. Read currentTarget.value or currentTarget.selectedOptions. */
  onchange?: HTMLSelectAttributes['onchange']
  /** Displayed before a value is selected. */
  placeholder?: string
  /** Leading trigger icon, rendered in the shared icon slot. */
  icon?: Snippet
  /** Dropdown caret content. Defaults to the Tabler `chevron-down` icon; pass an icon snippet to replace it. */
  indicator?: Snippet
  /** Selected option marker content. Defaults to the Tabler `check` icon. */
  itemIndicator?: Snippet
  /**
   * How options show that they are selected: the trailing `itemIndicator` (default), or a leading
   * checkbox mark, which suits `parts.root.multiple`.
   */
  itemControl?: 'indicator' | 'checkbox'
  /**
   * Options are on their way. The list shows `loadingCount` placeholder rows after the options it
   * already has, and a selected value whose option has not arrived yet shows a placeholder bar in
   * the trigger instead of the placeholder text. The value is kept: its label appears as soon
   * as its option is in `items`.
   */
  loading?: boolean
  /** Placeholder rows while loading: about as many as the list usually shows. Default 4. */
  loadingCount?: number
  /** Read in place of a selected value whose option has not arrived yet. */
  loadingLabel?: string
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** Value/defaultValue, multiple, onValueChange, disabled, name and positioning. */
    root?: Omit<
      ComponentProps<typeof ComponentParts.Root>,
      'children' | 'collection' | 'nativeChange'
    >
    /** Control layout props. */
    control?: Omit<ComponentProps<typeof ComponentParts.Control>, 'children'>
    /** Select trigger button props. */
    trigger?: Omit<ComponentProps<typeof ComponentParts.Trigger>, 'children'>
    /** Selected value text props. */
    valueText?: Omit<ComponentProps<typeof ComponentParts.ValueText>, 'children' | 'placeholder'>
    /** Dropdown indicator props. */
    indicator?: Omit<ComponentProps<typeof ComponentParts.Indicator>, 'children'>
    /** Positioning wrapper props. */
    positioner?: Omit<ComponentProps<typeof ComponentParts.Positioner>, 'children'>
    /** Popup surface props. */
    content?: Omit<ComponentProps<typeof ComponentParts.Content>, 'children'>
    /** Listbox props. */
    list?: Omit<ComponentProps<typeof ComponentParts.List>, 'children'>
    /** Shared option row props (a `data-combo="block"`); item data is supplied by the wrapper. */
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
    /** Native select for form submission and autofill. */
    hiddenSelect?: Omit<ComponentProps<typeof ComponentParts.HiddenSelect>, 'children'>
    /** Every placeholder row while loading; `index` varies the text width per row. */
    skeleton?: Omit<ComponentProps<typeof Skeleton.Item>, 'index'>
  }
}

/**
 * Editable markup lives in ./svelte/select-composition.svelte.
 * Content props are snippets; pass primitive state and callbacks through parts.root.
 * Use the compound API for bind:ref and individual primitive bindings.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/select
 * @example
 * <Field>{#snippet label()}Framework{/snippet}<Select items={[{ value: "react", label: "React" }]} /></Field>
 * <Select loading={!users} items={users ?? []} parts={{ root: { defaultValue: [ownerId] } }} />
 */
export const Select = Object.assign(AssembledComponent, ComponentParts)
