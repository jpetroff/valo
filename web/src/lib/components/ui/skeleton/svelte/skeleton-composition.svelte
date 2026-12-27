<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { SkeletonProps } from '../index.ts'
  import Root from './skeleton-root.svelte'
  import Item from './skeleton-item.svelte'

  let { count = 3, icon = false, label, parts = {}, ...props }: SkeletonProps = $props()
</script>

<Root {label} {...props}>
  {#each { length: count }, index (index)}
    <Item {index} {icon} {...parts.item} />
  {/each}
</Root>
