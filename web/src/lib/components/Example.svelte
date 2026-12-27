<!-- A runnable, editable program in a doc page. -->
<script lang="ts">
  import { Button } from '$lib/components/ui/button'
  import CodeEditor from './CodeEditor.svelte'
  import OutputView from './OutputView.svelte'
  import { Runner } from '$lib/valo/runner.svelte'
  import { usesDom, warmUp } from '$lib/valo/runtime'
  import { playgroundHref } from '$lib/share'
  import IconExternalLink from '@tabler/icons-svelte-runes/icons/external-link'
  import IconPlayerPlay from '@tabler/icons-svelte-runes/icons/player-play'
  import IconPlayerStop from '@tabler/icons-svelte-runes/icons/player-stop'
  import IconRotate from '@tabler/icons-svelte-runes/icons/rotate'

  interface Props {
    code: string
    stdin?: string
    expected?: string
    /** Files the program can import or read, by path. */
    files?: Record<string, string>
    /** The program's file name, for error messages and relative imports. */
    name?: string
  }

  let { code, stdin, expected, files, name = 'main.vl' }: Props = $props()

  // svelte-ignore state_referenced_locally
  const runner = new Runner(code, { name, stdin, files })

  $effect(() => {
    void runner.source
    runner.scheduleCheck()
  })

  let root: HTMLElement
  $effect(() => {
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          warmUp()
          io.disconnect()
        }
      },
      { rootMargin: '400px' },
    )
    io.observe(root)
    return () => io.disconnect()
  })
</script>

<figure bind:this={root} data-layout="frame" class="example not-prose my-6 rounded-spark-control border border-spark-divider">
  <div data-layout="oneline row sm" class="gap-spark-list border-b" data-spark-layer="1">
    <div data-layout="oneline wide" class="box-border w-full">
      <span class="text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">valo</span>
      {#if runner.modified}<span class="text-spark-caption text-spark-text-muted">&nbsp;· edited</span>{/if}
    </div>
    <div data-layout="row push" class="gap-[-1px]">
      <a
        class="spark-button spark-button-secondary"
        data-combo="block square"
        href={playgroundHref(runner.source)}
        title="Open in the playground"
        aria-label="Open in the playground"
      >
        <span data-slot="icon"><IconExternalLink aria-hidden="true" /></span>
      </a>
      {#if runner.modified}
        <Button.Root variant="secondary" data-icon-only onclick={() => runner.reset()} title="Restore the example" aria-label="Restore the example">
          <span data-slot="icon"><IconRotate aria-hidden="true" /></span>
        </Button.Root>
      {/if}
      {#if runner.running && !usesDom(runner.source)}
        <Button.Root variant="secondary" onclick={() => runner.stop()}>
          <span data-slot="icon"><IconPlayerStop aria-hidden="true" /></span> Stop
        </Button.Root>
      {:else}
        <Button.Root variant="secondary" onclick={() => runner.run()} title="Run (Ctrl+Enter)">
          <span data-slot="icon"><IconPlayerPlay aria-hidden="true" /></span> Run
        </Button.Root>
      {/if}
    </div>
  </div>
  <CodeEditor bind:value={runner.source} diagnostics={runner.diagnostics} onrun={() => runner.run()} />
  {#if stdin}
    <div data-layout="wide column" class="gap-spark-list border-t border-spark-divider text-spark-caption" data-spark-layer="1">
      <span class="font-spark-label tracking-spark-caps text-spark-text-muted uppercase">Input</span>
      <pre class="font-mono text-[13px] leading-5 whitespace-pre-wrap">{stdin.trimEnd()}</pre>
    </div>
  {/if}
  {#if runner.running || runner.outcome || expected !== undefined}
    <OutputView
      class="border-t border-spark-divider"
      chunks={runner.chunks}
      outcome={runner.outcome}
      running={runner.running}
      {expected}
    />
  {/if}
</figure>
