export const variants = {
  default: 'spark-button-default',
  secondary: 'spark-button-secondary',
  outline: 'spark-button-outline',
  ghost: 'spark-button-ghost',
  inline: 'spark-button-inline',
}
/** Sizes are data-combo keywords on the root: the block loads that density profile itself. */
export const sizes = {
  default: 'block',
  sm: 'block sm',
  lg: 'block lg',
  icon: 'block square',
}
/**
 * Button anatomy. Parts sit directly inside the native button, which is the combo block itself:
 * the icon is a leading (or trailing) slot, the label the mid column, the shortcut a trailing slot.
 */
export const classes = {
  root: 'spark-button',
  icon: 'spark-button-icon-slot',
  label: 'spark-button-label',
  shortcut: 'spark-button-shortcut',
} as const
export const baseClass = classes.root
export type ButtonVariant = keyof typeof variants
export type ButtonSize = keyof typeof sizes

/**
 * data-combo value for a variant and size; `square` (icon-only) keeps the size's density. The
 * inline variant is no block: it is one icon or one text line tall and follows the density of
 * its host, so `size` is ignored for it.
 */
export function comboFor(
  variant: ButtonVariant,
  size: ButtonSize,
  square = false,
): string | undefined {
  if (variant === 'inline') return undefined
  return square && size !== 'icon' ? `${sizes[size]} square` : sizes[size]
}

/**
 * Shimmer utility classes, drawn by the theme (loading.css). Both run one keyframe on the same
 * beat, so a label and a fill switched on together sweep in step.
 */
export const shimmerClasses = {
  text: 'spark-shimmer-text',
  background: 'spark-shimmer-bg',
} as const

/** Which shimmer a loading Button shows: on the label, across the fill, both, or none. */
export type ButtonShimmer = 'text' | 'background' | 'both' | 'none'

/**
 * Shimmer classes for a loading Button's root and label. A button without a label has no text
 * to shimmer, so `text` falls back to the fill there.
 */
export function shimmerFor(
  shimmer: ButtonShimmer,
  loading: boolean,
  hasLabel: boolean,
): { root?: string; label?: string } {
  if (!loading || shimmer === 'none') return {}
  const text = (shimmer === 'text' || shimmer === 'both') && hasLabel
  const background = shimmer === 'background' || shimmer === 'both' || (shimmer === 'text' && !hasLabel)
  return {
    root: background ? shimmerClasses.background : undefined,
    label: text ? shimmerClasses.text : undefined,
  }
}
