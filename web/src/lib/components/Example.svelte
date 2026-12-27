<!-- A runnable, editable program in a doc page. -->
<script lang="ts">
  import { Button } from '$lib/components/ui/button'
  import CodeEditor from './CodeEditor.svelte'
  import OutputView from './OutputView.svelte'
  import { Runner } from '$lib/valo/runner.svelte'
  import { usesDom, warmUp } from '$lib/valo/runtime'
  import { playgroundHref } from '$lib/share'
  import { Play, RotateCcw, Square, SquareArrowOutUpRight } from '@lucide/svelte'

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
  <div data-layout="wide oneline row" class="gap-spark-list border-b border-spark-divider pr-1.5" data-spark-layer="1">
    <span class="text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">valo</span>
    {#if runner.modified}<span class="text-spark-caption text-spark-text-muted">· edited</span>{/if}
    <span data-layout="row push" class="gap-spark-list">
      {#if runner.modified}
        <Button.Root variant="ghost" size="sm" data-icon-only onclick={() => runner.reset()} title="Restore the example" aria-label="Restore the example">
          <span data-slot="icon"><RotateCcw /></span>
        </Button.Root>
      {/if}
      <a
        class="spark-button spark-button-ghost"
        data-combo="block sm square"
        href={playgroundHref(runner.source)}
        title="Open in the playground"
        aria-label="Open in the playground"
      >
        <span data-slot="icon"><SquareArrowOutUpRight /></span>
      </a>
      {#if runner.running && !usesDom(runner.source)}
        <Button.Root variant="secondary" size="sm" onclick={() => runner.stop()}>
          <span data-slot="icon"><Square /></span> Stop
        </Button.Root>
      {:else}
        <Button.Root size="sm" onclick={() => runner.run()} title="Run (Ctrl+Enter)">
          <span data-slot="icon"><Play /></span> Run
        </Button.Root>
      {/if}
    </span>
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
