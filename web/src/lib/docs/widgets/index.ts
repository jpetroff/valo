// The building blocks of a versioned docs page (src/content/docs/<version>/…):
//
//   <script lang="ts">
//     import { Example, Callout, DocLink } from '$lib/docs/widgets'
//   </script>
//
// Plain HTML (<h2>, <p>, <ul>, <table>, <code>) is styled as prose; h2 and h3
// headings get anchors and appear in the page's table of contents.
export { default as Callout } from './Callout.svelte'
export { default as Card } from './Card.svelte'
export { default as Cards } from './Cards.svelte'
export { default as ChildPages } from './ChildPages.svelte'
export { default as Code } from './Code.svelte'
export { default as CodeTabs } from './CodeTabs.svelte'
export { default as Diagram } from './Diagram.svelte'
export { default as DocLink } from './DocLink.svelte'
export { default as Example } from './Example.svelte'
export { default as FormatPlayground } from './FormatPlayground.svelte'
export { default as Kbd } from './Kbd.svelte'
export { default as Step } from './Step.svelte'
export { default as Steps } from './Steps.svelte'
export type { DocMeta } from '$lib/docs/versioned/types'
