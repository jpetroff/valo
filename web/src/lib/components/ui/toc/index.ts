import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import { Toc as ComponentParts } from './svelte/ark/index.ts'
import AssembledComponent from './svelte/toc-composition.svelte'
export * from './svelte/ark/index.ts'

/** Editable assembled Toc. Subcomponents remain available as Toc.Root, etc. */
export interface TocProps {
  /**
   * Headings to track, in document order. `value` is the heading element id; `depth` is its level
   * (2 for h2) and indents nested entries.
   */
  items: { value: string; label: string; depth: number }[]
  /** Navigation heading. */
  title?: Snippet
  /**
   * The document whose headings are tracked. When given, it renders in Toc.Content, which scrolls;
   * leave it out to track headings elsewhere on the page.
   */
  children?: Snippet
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** value/defaultValue, onValueChange, rootMargin, threshold and scrollEl. Items come from items. */
    root?: Omit<ComponentProps<typeof ComponentParts.Root>, 'children' | 'items'>
    /** Scrolling document props. */
    content?: Omit<ComponentProps<typeof ComponentParts.Content>, 'children'>
    /** Navigation landmark props. */
    nav?: Omit<ComponentProps<typeof ComponentParts.Nav>, 'children'>
    /** Heading props. */
    title?: Omit<ComponentProps<typeof ComponentParts.Title>, 'children'>
    /** Link list props. */
    list?: Omit<ComponentProps<typeof ComponentParts.List>, 'children'>
    /** Props shared by entries. */
    item?: Omit<ComponentProps<typeof ComponentParts.Item>, 'children' | 'item'>
    /** Props shared by links. */
    link?: Omit<ComponentProps<typeof ComponentParts.Link>, 'children' | 'href'>
    /** Active-entry marker props. */
    indicator?: Omit<ComponentProps<typeof ComponentParts.Indicator>, 'children'>
  }
}

/**
 * Editable markup lives in ./svelte/toc-composition.svelte.
 * Content props are snippets; pass primitive state and callbacks through parts.root.
 * Use the compound API for bind:ref and individual primitive bindings.
 * Ark anatomy and behavior: https://ark-ui.com/docs/components/toc
 * @example
 * <Toc items={[{ value: "install", label: "Install", depth: 2 }]}>…</Toc>
 */
export const Toc = Object.assign(AssembledComponent, ComponentParts)
