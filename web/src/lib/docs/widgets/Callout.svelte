<!-- A note set apart from the text: a tip, something to watch out for, or a
     feature that is not there yet. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import IconAlertCircle from '@tabler/icons-svelte-runes/icons/alert-circle'
  import IconBarrierBlock from '@tabler/icons-svelte-runes/icons/barrier-block'
  import IconBulb from '@tabler/icons-svelte-runes/icons/bulb'
  import IconInfoCircle from '@tabler/icons-svelte-runes/icons/info-circle'

  type Kind = 'note' | 'tip' | 'warning' | 'planned'
  let { kind = 'note', title, children }: { kind?: Kind; title?: string; children: Snippet } = $props()

  const look = {
    note: { icon: IconInfoCircle, cls: 'border-spark-info-border bg-spark-info-surface', head: 'text-spark-info-text', label: 'Note' },
    tip: { icon: IconBulb, cls: 'border-spark-success-border bg-spark-success-surface', head: 'text-spark-success-text', label: 'Tip' },
    warning: { icon: IconAlertCircle, cls: 'border-spark-warning-border bg-spark-warning-surface', head: 'text-spark-warning-text', label: 'Watch out' },
    planned: { icon: IconBarrierBlock, cls: 'border-spark-divider bg-spark-surface', head: 'text-spark-text-muted', label: 'Not in this version' },
  } as const
  const l = $derived(look[kind])
</script>

<aside data-layout="wide row start" class="callout gap-spark-stack rounded-spark-control border text-[0.95rem] {l.cls}" data-kind={kind}>
  <l.icon aria-hidden="true" class="mt-1 size-4 shrink-0 {l.head}" />
  <div data-layout="column grow" class="gap-spark-gap">
    <p class="font-spark-title {l.head}">{title ?? l.label}</p>
    {@render children()}
  </div>
</aside>
