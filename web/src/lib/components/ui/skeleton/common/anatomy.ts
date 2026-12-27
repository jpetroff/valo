/**
 * Skeleton anatomy, shared by the React and Svelte primitives. The theme styles the parts by
 * their data-skeleton attribute; these classes are hooks for your own CSS, and the functional
 * rules (functional.css) use them only to size and clip each placeholder.
 */
export const classes = {
  root: 'spark-skeleton',
  bar: 'spark-skeleton-bar',
  icon: 'spark-skeleton-icon',
  block: 'spark-skeleton-block',
  item: 'spark-skeleton-item',
} as const

export type SkeletonPart = keyof typeof classes

/** A CSS length, or a number read as a percentage of the available width. */
export type SkeletonLength = string | number

/**
 * Text widths, in percent, that rows cycle through, so a column of placeholders reads as varied
 * text instead of a striped block. Short enough that a row never looks full.
 */
export const skeletonWidths = [68, 46, 82, 57, 74] as const

/** Width, in percent, of the row at `index` in a placeholder list. */
export function skeletonWidth(index: number): number {
  const n = skeletonWidths.length
  return skeletonWidths[((index % n) + n) % n]
}

/** A CSS length: numbers are percentages, strings pass through. */
export function skeletonLength(value: SkeletonLength | undefined): string | undefined {
  if (value == null) return undefined
  return typeof value === 'number' ? `${value}%` : value
}

/**
 * Custom properties that size a placeholder; undefined entries are left out. A numeric width
 * also sets a floor of the same fraction of 10em, because a percentage resolves to nothing in a
 * container sized by its content, such as a tree or an auto-width trigger.
 */
export function skeletonVars(vars: {
  width?: SkeletonLength
  height?: SkeletonLength
  size?: SkeletonLength
}): Record<string, string> {
  const out: Record<string, string> = {}
  const width = skeletonLength(vars.width)
  const height = typeof vars.height === 'number' ? `${vars.height}px` : vars.height
  const size = typeof vars.size === 'number' ? `${vars.size}px` : vars.size
  if (width) out['--s-skeleton--width'] = width
  if (typeof vars.width === 'number') out['--s-skeleton--min-width'] = `${vars.width / 10}em`
  if (height) out['--s-skeleton--height'] = height
  if (size) out['--s-skeleton--size'] = size
  return out
}

/** The same custom properties as a style attribute string, for Svelte. */
export function skeletonStyle(
  vars: Parameters<typeof skeletonVars>[0],
  style?: string | null,
): string | undefined {
  const text = Object.entries(skeletonVars(vars))
    .map(([key, value]) => `${key}: ${value}`)
    .join('; ')
  const merged = [text, style ?? ''].filter(Boolean).join('; ')
  return merged || undefined
}
