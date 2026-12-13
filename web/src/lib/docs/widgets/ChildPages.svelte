<!-- Cards for the pages below this one (or below `of`), in navigation order.
     New child pages appear here without editing the parent. -->
<script lang="ts">
  import { currentPage } from '$lib/docs/versioned/context'
  import { linkFrom } from '$lib/docs/versioned/registry.svelte'
  import Card from './Card.svelte'
  import Cards from './Cards.svelte'

  let { of, cols = 2 }: { of?: string; cols?: 2 | 3 } = $props()

  const page = currentPage()
  const parent = $derived(of === undefined ? page : linkFrom(page, of).node)
  const children = $derived(parent?.children.filter((c) => !c.hidden && c.page) ?? [])
</script>

<Cards {cols}>
  {#each children as c (c.id)}
    <Card to={'/' + c.slug} />
  {/each}
</Cards>
