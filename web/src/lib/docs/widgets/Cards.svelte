<!-- A grid of <Card>s. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  let { cols = 2, children }: { cols?: 2 | 3; children: Snippet } = $props()
</script>

<div data-layout="grid" class="not-prose gap-spark-stack" style:--s-layout--column-min={cols === 3 ? '13rem' : '18rem'}>
  {@render children()}
</div>
