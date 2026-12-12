<!-- A highlighted block that does not run: shell commands, output, file trees. -->
<script lang="ts">
  import { highlight, languageReady } from '$lib/highlight'
  import { dedent } from './dedent'

  let { code, lang = 'text', title }: { code: string; lang?: string; title?: string } = $props()

  let ready = $state(false)
  $effect(() => {
    languageReady(lang).then(() => (ready = true))
  })
  const html = $derived((void ready, highlight(dedent(code).trimEnd(), lang)))
</script>

<figure class="code-block not-prose overflow-hidden rounded-spark-control border border-spark-border-4">
  {#if title}
    <figcaption data-layout="wide" class="border-b border-spark-border-4 font-mono text-spark-caption text-spark-text-muted" data-spark-layer="1">{title}</figcaption>
  {/if}
  {@html html}
</figure>
