<!-- The same step in several variants (per platform, per tool), one tab each. -->
<script lang="ts">
  import { Tabs } from '$lib/components/ui/tabs'
  import Code from './Code.svelte'

  interface Item {
    label: string
    code: string
    lang?: string
    title?: string
  }
  let { items, label = 'Variants' }: { items: Item[]; label?: string } = $props()
</script>

<div class="code-tabs not-prose">
  <Tabs.Root defaultValue={items[0]?.label}>
    <Tabs.List aria-label={label}>
      {#each items as item (item.label)}
        <Tabs.Trigger value={item.label} data-combo="block"><span data-combo="mid"><span>{item.label}</span></span></Tabs.Trigger>
      {/each}
    </Tabs.List>
    {#each items as item (item.label)}
      <Tabs.Content value={item.label}>
        <div class="pt-3"><Code code={item.code} lang={item.lang ?? 'bash'} title={item.title} /></div>
      </Tabs.Content>
    {/each}
  </Tabs.Root>
</div>
