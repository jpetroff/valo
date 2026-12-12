<!-- A note set apart from the text: a tip, something to watch out for, or a
     feature that is not there yet. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { CircleAlert, Construction, Info, Lightbulb } from '@lucide/svelte'

  type Kind = 'note' | 'tip' | 'warning' | 'planned'
  let { kind = 'note', title, children }: { kind?: Kind; title?: string; children: Snippet } = $props()

  const look = {
    note: { icon: Info, cls: 'border-spark-info-border bg-spark-info-surface', head: 'text-spark-info-text', label: 'Note' },
    tip: { icon: Lightbulb, cls: 'border-spark-success-border bg-spark-success-surface', head: 'text-spark-success-text', label: 'Tip' },
    warning: { icon: CircleAlert, cls: 'border-spark-warning-border bg-spark-warning-surface', head: 'text-spark-warning-text', label: 'Watch out' },
    planned: { icon: Construction, cls: 'border-spark-border-4 bg-spark-surface', head: 'text-spark-text-muted', label: 'Not in this version' },
  } as const
  const l = $derived(look[kind])
</script>

<aside data-layout="wide row start" class="callout gap-spark-stack rounded-spark-control border text-[0.95rem] {l.cls}" data-kind={kind}>
  <l.icon class="mt-1 size-4 shrink-0 {l.head}" />
  <div data-layout="column grow" class="gap-spark-gap">
    <p class="font-spark-title {l.head}">{title ?? l.label}</p>
    {@render children()}
  </div>
</aside>
