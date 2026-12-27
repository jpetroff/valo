<!-- Editable composition; the public index documents every prop and part. -->
<script lang="ts">
  import type { TocProps } from '../index.ts'
  import { Toc as ComponentParts } from './ark/index.ts'

  let { items, title, children, parts = {} }: TocProps = $props()
  let contentRef = $state<HTMLElement | null>(null)
</script>

<ComponentParts.Root scrollEl={children ? () => contentRef : undefined} {...parts.root} {items}>
  {#if children}<ComponentParts.Content {...parts.content} bind:ref={contentRef}>{@render children()}</ComponentParts.Content>{/if}
  <ComponentParts.Nav {...parts.nav}>
    <ComponentParts.Title {...parts.title}>{#if title}{@render title()}{:else}On this page{/if}</ComponentParts.Title>
    <ComponentParts.List {...parts.list}>
      <ComponentParts.Indicator {...parts.indicator} />
      {#each items as item (item.value)}
        <ComponentParts.Item {...parts.item} {item}>
          <ComponentParts.Link data-combo="block" {...parts.link} href={`#${item.value}`}>
            <span data-combo="mid"><span>{item.label}</span></span>
          </ComponentParts.Link>
        </ComponentParts.Item>
      {/each}
    </ComponentParts.List>
  </ComponentParts.Nav>
</ComponentParts.Root>
