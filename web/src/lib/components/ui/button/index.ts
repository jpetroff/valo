import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import ButtonPrimitive from './svelte/button.svelte'
import ButtonIcon from './svelte/button-icon.svelte'
import ButtonLabel from './svelte/button-label.svelte'
import ButtonShortcut from './svelte/button-shortcut.svelte'
import ButtonComponent from './svelte/button-composition.svelte'
import type { ButtonShimmer } from './common/variants.ts'
export type { ButtonProps as ButtonRootProps } from './svelte/button.svelte'
export type { ButtonShimmer } from './common/variants.ts'

/**
 * Compound usage (all primitive props and snippets remain available):
 * <Button.Root variant="outline" disabled={false}>Save</Button.Root>
 *
 * Editable assembled Button component. Customize its markup and props for your application.
 * Button.Root and the other subcomponents remain available for custom compositions.
 * Add application classes through `parts` (className in React, class in Svelte).
 * Tailwind users can put utility strings in those same class props after configuring
 * Tailwind in their application; this component does not require it.
 * For ordinary CSS, target the stable .spark-* selectors or install the Spark theme.
 */
export interface ButtonProps extends Omit<ComponentProps<typeof ButtonPrimitive>, 'children'> {
  /** Button label. Leave it out with `icon` for a square icon-only button. */
  children?: Snippet
  /**
   * Leading icon, rendered in Button.Icon. Icon-only buttons need parts.button['aria-label'].
   * Spacing follows the same density tokens as Menu and Select rows, so a Button beside them
   * lines up at every density.
   */
  icon?: Snippet
  /** Trailing icon, rendered in Button.Icon trailing after the label and shortcut. */
  endIcon?: Snippet
  /** Keyboard shortcut chip after the label, such as "⌘E". */
  shortcut?: string
  /**
   * What a `loading` button shows while it waits: a band sweeping through the label (`text`,
   * default), across the fill (`background`), both in step, or nothing beyond the wait cursor
   * (`none`). An icon-only button has no label, so `text` sweeps its fill instead.
   */
  shimmer?: ButtonShimmer
  /**
   * Props for the nested primitives. Add or remove entries with the markup. Native button props,
   * variant and size can also go on Button itself; they reach Button.Root first and
   * parts.button is applied after them. A trigger's asChild snippet spreads its props here:
   * {#snippet trigger(props)}<Button {...props()}>Open</Button>{/snippet}
   */
  parts?: {
    /** Native button events, ref, disabled, type, variant and size. */
    button?: Omit<ComponentProps<typeof ButtonPrimitive>, 'children'>
    /** Leading icon slot. */
    icon?: Omit<ComponentProps<typeof ButtonIcon>, 'children'>
    /** Label text. */
    label?: Omit<ComponentProps<typeof ButtonLabel>, 'children'>
    /** Shortcut chip. */
    shortcut?: Omit<ComponentProps<typeof ButtonShortcut>, 'children'>
    /** Trailing icon slot. */
    endIcon?: Omit<ComponentProps<typeof ButtonIcon>, 'children'>
  }
}

/**
 * Assembled component with attached subcomponents. Customize it freely.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/button
 * @example
 * <Button variant="outline">Save</Button>
 * <Button loading={saving} onclick={save}>Save</Button>
 * <Button loading shimmer="both">Publishing</Button>
 * <Button.Root variant="outline">
 *   <Button.Icon><DownloadIcon /></Button.Icon>
 *   <Button.Label>Export</Button.Label>
 *   <Button.Shortcut>⌘E</Button.Shortcut>
 * </Button.Root>
 * `parts` forwards controlled values and change callbacks. For bind:ref or
 * bind:value/checked/open on individual primitives, use the compound API directly.
 */
export const Button = Object.assign(ButtonComponent, {
  Root: ButtonPrimitive,
  Icon: ButtonIcon,
  Label: ButtonLabel,
  Shortcut: ButtonShortcut,
})
