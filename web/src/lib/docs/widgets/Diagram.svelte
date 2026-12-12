<!-- A Mermaid diagram (flowchart, sequence, state…), drawn in the page. Mermaid
     is loaded only on pages that have a diagram. Until it is drawn, and if the
     text cannot be drawn, the diagram's source is shown. -->
<script module lang="ts">
  let mermaid: Promise<typeof import('mermaid').default> | undefined
  let next = 0

  function load() {
    mermaid ??= import('mermaid').then(({ default: m }) => {
      m.initialize({
        startOnLoad: false,
        theme: 'dark',
        securityLevel: 'strict',
        fontFamily: 'inherit',
        // Natural size: a wide diagram scrolls sideways instead of shrinking its text.
        flowchart: { curve: 'basis', useMaxWidth: false },
        sequence: { useMaxWidth: false },
        state: { useMaxWidth: false },
        class: { useMaxWidth: false },
      })
      return m
    })
    return mermaid
  }
</script>

<script lang="ts">
  import { dedent } from './dedent'

  let { code, caption }: { code: string; caption?: string } = $props()

  const source = $derived(dedent(code).trimEnd())
  let svg = $state('')
  let error = $state('')

  $effect(() => {
    const text = source
    let cancelled = false
    load()
      .then((m) => m.render(`valo-diagram-${next++}`, text))
      .then(
        (r) => {
          if (!cancelled) ((svg = r.svg), (error = ''))
        },
        (e) => {
          if (!cancelled) ((svg = ''), (error = String(e?.message ?? e)))
        },
      )
    return () => (cancelled = true)
  })
</script>

<figure data-layout="outer" class="diagram not-prose my-6 overflow-x-auto rounded-spark-control border border-spark-border-4" data-spark-layer="1">
  {#if svg}
    <div data-layout="row" class="w-max min-w-full justify-center">{@html svg}</div>
  {:else}
    <pre class="font-mono text-spark-caption leading-5 text-spark-text-muted">{source}</pre>
    {#if error}<p class="mt-2 text-spark-caption text-spark-error-text">This diagram could not be drawn: {error}</p>{/if}
  {/if}
  {#if caption}<figcaption class="mt-3 text-center text-spark-body text-spark-text-muted">{caption}</figcaption>{/if}
</figure>
