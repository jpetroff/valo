<!-- A link to another page, with a title and a line about it. `to` is a page of
     this version (see DocLink); `href` any address. Without a body the card shows
     the target page's description. -->
<script lang="ts">
  import type { Component, Snippet } from 'svelte'
  import IconArrowRight from '@tabler/icons-svelte-runes/icons/arrow-right'
  import { currentPage } from '$lib/docs/versioned/context'
  import { linkFrom } from '$lib/docs/versioned/registry.svelte'

  interface Props {
    to?: string
    href?: string
    title?: string
    icon?: Component
    children?: Snippet
  }
  let { to, href, title, icon: Icon, children }: Props = $props()

  const page = currentPage()
  const link = $derived(to !== undefined ? linkFrom(page, to) : undefined)
  const target = $derived(link?.href ?? href ?? '#')
  const heading = $derived(title ?? link?.node?.title ?? to ?? href)
  const broken = $derived(to !== undefined && !link?.node?.page)
</script>

<a
  href={target}
  data-layout="outer column"
  class="group gap-spark-list rounded-spark-control border border-spark-divider !no-underline transition-colors hover:border-spark-border-3 hover:bg-spark-secondary
    {broken ? 'border-dashed !border-spark-error-border' : ''}"
  title={broken ? `Missing page: ${to}` : undefined}
>
  <span data-layout="row" class="font-spark-title text-spark-text">
    {#if Icon}<Icon aria-hidden="true" class="size-4 text-spark-text-muted transition-colors group-hover:text-spark-text" />{/if}
    {heading}
    <IconArrowRight aria-hidden="true" data-layout="push" class="size-4 text-spark-text-muted transition-[translate,color] group-hover:translate-x-0.5 group-hover:text-spark-text" />
  </span>
  <span class="text-spark-body text-spark-text-muted">
    {#if children}{@render children()}{:else}{link?.node?.description ?? ''}{/if}
  </span>
</a>
