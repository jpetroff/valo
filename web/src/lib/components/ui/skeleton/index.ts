import './styles.css'

import type { ComponentProps, Snippet } from 'svelte'
import SkeletonRoot from './svelte/skeleton-root.svelte'
import SkeletonItem from './svelte/skeleton-item.svelte'
import SkeletonBar from './svelte/skeleton-bar.svelte'
import SkeletonIcon from './svelte/skeleton-icon.svelte'
import SkeletonBlock from './svelte/skeleton-block.svelte'
import AssembledComponent from './svelte/skeleton-composition.svelte'
export { skeletonWidth, skeletonWidths } from './common/anatomy.ts'
export type { SkeletonLength } from './common/anatomy.ts'
export type { SkeletonRootProps } from './svelte/skeleton-root.svelte'
export type { SkeletonBarProps } from './svelte/skeleton-bar.svelte'
export type { SkeletonIconProps } from './svelte/skeleton-icon.svelte'
export type { SkeletonBlockProps } from './svelte/skeleton-block.svelte'
export type { SkeletonItemProps } from './svelte/skeleton-item.svelte'

/** Editable assembled Skeleton list. Subcomponents remain available as Skeleton.Root, etc. */
export interface SkeletonProps extends Omit<
  ComponentProps<typeof SkeletonRoot>,
  'children' | 'label'
> {
  /** Number of placeholder rows. Show about as many as the real list fills, not more. */
  count?: number
  /** Give every row an icon placeholder, when the real rows have icons. */
  icon?: boolean
  /** Announced in place of the rows. */
  label?: string | Snippet
  /** Typed primitive props. Customize markup here; use className (React) or class (Svelte). */
  parts?: {
    /** Every row; `index` and `width` are set per row unless given here. */
    item?: Omit<ComponentProps<typeof SkeletonItem>, 'icon'>
  }
}

/**
 * Placeholder rows for a list whose items are loading, inside one status region. Rows use the
 * theme's `data-combo` row layout, so they match Menu, Select and TreeView rows at every density,
 * and their text widths vary so the column reads as text. The shimmer comes from the theme
 * (loading.css); every bar runs it on the same beat.
 * Editable markup lives in ./svelte/skeleton-composition.svelte.
 * @example
 * <Skeleton count={4} icon label="Loading files" />
 */
export const Skeleton = Object.assign(AssembledComponent, {
  Root: SkeletonRoot,
  Item: SkeletonItem,
  Bar: SkeletonBar,
  Icon: SkeletonIcon,
  Block: SkeletonBlock,
})
