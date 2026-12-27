<!-- The version dropdown, a Spark UI Menu with one radio item per version.
     Choosing a version opens the same page there when it exists, else that
     version's first page. -->
<script lang="ts">
  import IconCheck from '@tabler/icons-svelte-runes/icons/check'
  import IconSelector from '@tabler/icons-svelte-runes/icons/selector'
  import { Button } from '$lib/components/ui/button'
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
  <Menu.Trigger>
    {#snippet asChild(props)}
      <Button.Root {...props()} variant="outline" class="w-full !justify-between" aria-label="Documentation version: {current?.label ?? version}">
        <span data-layout="row baseline" class="min-w-0">
          <span class="text-spark-caption text-spark-text-muted">Version</span>
          <span class="font-mono font-spark-label">{current?.label ?? version}</span>
          {#if current && tag(current)}<span class="text-spark-caption text-spark-text-muted">{tag(current)}</span>{/if}
        </span>
        <Menu.Indicator data-combo="trailing"><IconSelector aria-hidden="true" /></Menu.Indicator>
      </Button.Root>
    {/snippet}
  </Menu.Trigger>
  <Menu.Positioner>
    <Menu.Content aria-label="Versions">
      <Menu.RadioItemGroup value={version} onValueChange={(e) => choose(e.value)}>
        {#each list as v (v.id)}
          <Menu.RadioItem value={v.id} data-combo="block">
            <Menu.ItemText data-layout="row baseline grow">
              <span class="font-mono">{v.label}</span>
              {#if tag(v)}<span class="text-spark-caption text-spark-text-muted">{tag(v)}</span>{/if}
              {#if v.released}<span data-layout="push" class="text-spark-caption text-spark-text-muted">{v.released}</span>{/if}
            </Menu.ItemText>
            <Menu.ItemIndicator data-combo="trailing"><IconCheck aria-hidden="true" /></Menu.ItemIndicator>
          </Menu.RadioItem>
        {/each}
      </Menu.RadioItemGroup>
    </Menu.Content>
  </Menu.Positioner>
</Menu.Root>
