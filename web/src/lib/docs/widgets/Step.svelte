<script lang="ts">
  import type { Snippet } from 'svelte'
  let { title, children }: { title: string; children: Snippet } = $props()
</script>

<li>
  <p class="!mt-0 pt-0.5 font-spark-title">{title}</p>
  <div class="mt-2 [&>*+*]:mt-3">{@render children()}</div>
</li>
