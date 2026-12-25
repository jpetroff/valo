import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import { Listbox as ComponentParts } from './svelte/ark/index.ts'
import AssembledComponent from './svelte/listbox-composition.svelte'
export * from './svelte/ark/index.ts'

/** Editable assembled Listbox. Subcomponents remain available as Listbox.Root, etc. */
export interface ListboxProps {
  /** Visible label. */
  label: Snippet
  /** Options; this wrapper builds the list collection. An item `icon` renders in the shared icon slot. */
  items: { value: string; label: string; disabled?: boolean; icon?: Snippet }[]
  /** Selected option marker. Defaults to a text check mark. */
  itemIndicator?: Snippet
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** value/defaultValue, selectionMode, onValueChange, orientation, loopFocus and disabled. */
    root?: Omit<ComponentProps<typeof ComponentParts.Root>, 'children' | 'collection'>
    /** Label props. */
    label?: Omit<ComponentProps<typeof ComponentParts.Label>, 'children'>
    /** Listbox props. */
    content?: Omit<ComponentProps<typeof ComponentParts.Content>, 'children'>
    /** Props shared by options; item data comes from items. */
    item?: Omit<ComponentProps<typeof ComponentParts.Item>, 'children' | 'item'>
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
 * <Listbox items={[{ value: "free", label: "Free" }]}>{#snippet label()}Plan{/snippet}</Listbox>
 */
export const Listbox = Object.assign(AssembledComponent, ComponentParts)
