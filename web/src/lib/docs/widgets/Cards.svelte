<!-- A grid of <Card>s. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  let { cols = 2, children }: { cols?: 2 | 3; children: Snippet } = $props()
</script>

<div class="not-prose grid gap-4 {cols === 3 ? 'sm:grid-cols-2 lg:grid-cols-3' : 'sm:grid-cols-2'}">
  {@render children()}
</div>
