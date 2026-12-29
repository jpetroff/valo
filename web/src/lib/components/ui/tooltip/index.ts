import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import { Tooltip as ComponentParts } from './svelte/ark/index.ts'
import type { PropsFn } from '../_spark/svelte/ark/types.ts'
import AssembledComponent from './svelte/tooltip-composition.svelte'
export * from './svelte/ark/index.ts'

/** Editable assembled Tooltip. Subcomponents remain available as Tooltip.Root, etc. */
export interface TooltipProps {
  /** Tooltip text. Keep it short and non-interactive. */
  content: Snippet
  /**
   * The trigger. A snippet renders your own element, such as Button, as the trigger and keeps
   * all of its look: spread the props it receives onto one focusable element,
   * {#snippet trigger(props)}<Button {...props()}>Copy</Button>{/snippet}. A string renders as
   * plain text in a native button.
   */
  trigger: string | Snippet<[PropsFn<'button'>]>
  /** Renders the pointing arrow. */
  showArrow?: boolean
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** open/defaultOpen, onOpenChange, openDelay, closeDelay, positioning, interactive and disabled. */
    root?: Omit<ComponentProps<typeof ComponentParts.Root>, 'children'>
    /** Trigger props, merged into the element the trigger snippet renders. */
    trigger?: Omit<ComponentProps<typeof ComponentParts.Trigger>, 'children' | 'asChild'>
    /** Positioning wrapper props; preserve functional positioning rules. */
    positioner?: Omit<ComponentProps<typeof ComponentParts.Positioner>, 'children'>
    /** Surface props. */
    content?: Omit<ComponentProps<typeof ComponentParts.Content>, 'children'>
    /** Arrow props. */
    arrow?: Omit<ComponentProps<typeof ComponentParts.Arrow>, 'children'>
  }
}

/**
 * Editable markup lives in ./svelte/tooltip-composition.svelte.
 * Content props are snippets; pass primitive state and callbacks through parts.root.
 * Use the compound API for bind:ref and individual primitive bindings.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/tooltip
 * @example
 * <Tooltip trigger="Synced">{#snippet content()}Last synced 2 minutes ago{/snippet}</Tooltip>
 * <Tooltip>
 *   {#snippet content()}Copy to clipboard{/snippet}
 *   {#snippet trigger(props)}<Button {...props()}>Copy</Button>{/snippet}
 * </Tooltip>
 */
export const Tooltip = Object.assign(AssembledComponent, ComponentParts)
