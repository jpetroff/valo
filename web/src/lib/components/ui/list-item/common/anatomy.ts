/**
 * ListItem anatomy, shared by the React and Svelte primitives. Layout and styling come from the
 * theme's data-combo attributes and the shared data-slot="checkmark" box; these classes are hooks for your own
 * CSS only, and no Spark stylesheet depends on them.
 */
export const classes = {
  root: 'spark-list-item',
  divider: 'spark-list-item-divider',
  leading: 'spark-list-item-leading',
  checkbox: 'spark-list-item-checkbox',
  content: 'spark-list-item-content',
  label: 'spark-list-item-label',
  description: 'spark-list-item-description',
  shortcut: 'spark-list-item-shortcut',
  trailing: 'spark-list-item-trailing',
} as const

export type ListItemPart = keyof typeof classes

/** Static checkbox state. Leave it out to follow the host row's data-state. */
export type ListItemChecked = boolean | 'indeterminate'

/** data-state for a static checkbox mark; undefined lets the host row's data-state decide. */
export function checkboxState(checked: ListItemChecked | undefined) {
  if (checked === undefined) return undefined
  if (checked === 'indeterminate') return 'indeterminate'
  return checked ? 'checked' : 'unchecked'
}

/** 16×16 stroked glyphs drawn inside the checkbox mark; CSS shows the one matching the state. */
export const checkboxPaths = {
  check: 'M3.5 8.5l3 3 6-7',
  dash: 'M4 8h8',
} as const

/** Optional section metadata for a host's flat collection of selectable rows. */
export interface ListItemSection {
  /** Consecutive rows with the same group share a header. A divider separates groups. */
  group?: string
  /** Separate this row from the previous row, even within the same group. */
  dividerBefore?: boolean
}

/** Preserve collection order and only group visible rows, so filtering cannot leave empty groups. */
export function listSections<T extends ListItemSection>(items: T[]) {
  const sections: { label?: string; rows: T[] }[] = []
  for (const item of items) {
    const label = item.group || undefined
    const previous = sections.at(-1)
    if (previous && previous.label === label) previous.rows.push(item)
    else sections.push({ label, rows: [item] })
  }
  return sections
}
