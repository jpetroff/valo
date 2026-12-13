<!-- A link to a page of the same version:
       to="language/functions"        from the version's root (also "/language/functions")
       to="./recursion", "../errors"  from this page's folder
       to="language/errors#results"   with an anchor
     Links survive a new version: copied pages point into their own version.
     A link to a page that does not exist shows as broken, and the dev server
     and the build warn about it. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { currentPage } from '$lib/docs/versioned/context'
  import { linkFrom } from '$lib/docs/versioned/registry.svelte'

  let { to, children }: { to: string; children?: Snippet } = $props()

  const page = currentPage()
  const link = $derived(linkFrom(page, to))
  const broken = $derived(!link.node || !link.node.page)
</script>

<a
  href={link.href}
  class={broken ? '!text-spark-error-text !decoration-dashed' : undefined}
  title={broken ? `Missing page: ${to}` : undefined}
  >{#if children}{@render children()}{:else}{link.node?.title ?? to}{/if}</a
>
