<!-- The version dropdown, a Spark UI Menu with one radio item per version.
     Choosing a version opens the same page there when it exists, else that
     version's first page. -->
<script lang="ts">
  import { Check, ChevronsUpDown } from '@lucide/svelte'
  import { Menu } from '$lib/components/ui/menu'
  import { navigate } from '$lib/router.svelte'
  import { defaultVersion, docHref, findNode, versions, type DocVersion } from './registry.svelte'

  let { collection, version, slug }: { collection: string; version: string; slug: string } = $props()

  const list = $derived(versions(collection))
  const current = $derived(list.find((v) => v.id === version))

  const target = (v: DocVersion) => {
    const same = findNode(collection, v.id, slug)
    return docHref(same?.page ? same : v.root)
  }

  const tag = (v: DocVersion) =>
    v.id === defaultVersion(collection) ? 'latest' : v.status === 'next' ? 'unreleased' : v.status === 'archived' ? 'archived' : ''

  function choose(id: string) {
    const v = list.find((x) => x.id === id)
    if (v && id !== version) navigate(target(v))
  }
</script>

<Menu.Root positioning={{ placement: 'bottom-start', sameWidth: true }}>
  <Menu.Trigger class="w-full !justify-between" aria-label="Documentation version: {current?.label ?? version}">
    <span class="flex min-w-0 items-baseline gap-2">
      <span class="text-spark-caption text-spark-text-muted">Version</span>
      <span class="font-mono font-spark-label">{current?.label ?? version}</span>
      {#if current && tag(current)}<span class="text-spark-caption text-spark-text-muted">{tag(current)}</span>{/if}
    </span>
    <Menu.Indicator><ChevronsUpDown /></Menu.Indicator>
  </Menu.Trigger>
  <Menu.Positioner>
    <Menu.Content aria-label="Versions">
      <Menu.RadioItemGroup value={version} onValueChange={(e) => choose(e.value)}>
        {#each list as v (v.id)}
          <Menu.RadioItem value={v.id}>
            <Menu.ItemText class="flex min-w-0 flex-1 items-baseline gap-2">
              <span class="font-mono">{v.label}</span>
              {#if tag(v)}<span class="text-spark-caption text-spark-text-muted">{tag(v)}</span>{/if}
              {#if v.released}<span class="ml-auto text-spark-caption text-spark-text-muted">{v.released}</span>{/if}
            </Menu.ItemText>
            <Menu.ItemIndicator><Check /></Menu.ItemIndicator>
          </Menu.RadioItem>
        {/each}
      </Menu.RadioItemGroup>
    </Menu.Content>
  </Menu.Positioner>
</Menu.Root>
