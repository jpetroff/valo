<script lang="ts">
  import type { Snippet } from 'svelte'
  let { children }: { children: Snippet } = $props()
</script>

<kbd class="rounded-spark-control border border-spark-border-4 bg-spark-surface px-1.5 py-0.5 font-mono text-[0.8em] shadow-[0_1px_0_var(--color-border-control)]"
  >{@render children()}</kbd
>
