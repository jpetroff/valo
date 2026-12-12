<!-- What a program printed, its exit status, and how it compares with the output the docs expect. -->
<script lang="ts">
  import type { Chunk } from '$lib/valo/runner.svelte'
  import type { RunOutcome } from '$lib/valo/runtime'
  import { CircleCheck, CircleX, LoaderCircle, Timer, Square } from '@lucide/svelte'

  interface Props {
    chunks: Chunk[]
    outcome?: RunOutcome
    running: boolean
    expected?: string
    /** Text shown before the first run. */
    placeholder?: string
    class?: string
  }

  let { chunks, outcome, running, expected, placeholder = 'Press Run to see the output.', class: className = '' }: Props =
    $props()

  const norm = (s: string) => s.replace(/\s+$/g, '').replace(/[ \t]+\n/g, '\n')
  // The docs' expected output can include error messages, so compare everything printed.
  const printed = $derived(chunks.map((c) => c.text).join(''))
  const matches = $derived(
    expected !== undefined && outcome?.status === 'done' ? norm(printed) === norm(expected) : undefined,
  )
  const showExpected = $derived(!running && !outcome && expected !== undefined)
</script>

<div data-layout="column" class="min-h-0 {className}">
  <div data-layout="inner oneline row" class="gap-spark-gap text-spark-caption text-spark-text-muted">
    <span class="font-spark-label tracking-spark-caps uppercase">{showExpected ? 'Expected output' : 'Output'}</span>
    <span data-layout="row" class="ml-auto gap-spark-gap">
      {#if running}
        <LoaderCircle class="size-3.5 animate-spark-spin" /> running…
      {:else if outcome}
        {#if outcome.status === 'timeout'}
          <Timer class="size-3.5 text-spark-warning-text" /> {outcome.message}
        {:else if outcome.status === 'stopped'}
          <Square class="size-3.5" /> stopped
        {:else if outcome.status === 'crash'}
          <CircleX class="size-3.5 text-spark-error-text" /> crashed
        {:else}
          <span class={outcome.code === 0 ? '' : 'text-spark-error-text'}>exit {outcome.code}</span>
          <span aria-hidden="true">·</span>
          <span>{outcome.ms < 1 ? '<1' : Math.round(outcome.ms)} ms</span>
          {#if outcome.thread === 'main'}<span aria-hidden="true">·</span><span>on page</span>{/if}
        {/if}
        {#if matches === true}
          <span class="ml-1 flex items-center gap-1 text-spark-success-text"><CircleCheck class="size-3.5" /> matches the docs</span>
        {:else if matches === false}
          <span class="ml-1 flex items-center gap-1 text-spark-warning-text"><CircleX class="size-3.5" /> differs from the docs</span>
        {/if}
      {/if}
    </span>
  </div>
  <pre class="output" aria-live="polite">{#if showExpected}<span class="muted">{expected}</span
      >{:else if chunks.length}{#each chunks as c, i (i)}<span class={c.stream}>{c.text}</span
        >{/each}{#if outcome?.message && outcome.status === 'crash'}<span class="stderr">{'\n' + outcome.message}</span
        >{/if}{:else if outcome}<span class="muted">(no output)</span>{:else if !running}<span class="muted"
        >{placeholder}</span
      >{/if}</pre>
</div>

<style>
  .output {
    margin: 0;
    padding: 0.25rem 1rem 0.9rem;
    font-family: var(--font-family-mono);
    font-size: 13px;
    line-height: 1.25rem;
    white-space: pre-wrap;
    word-break: break-word;
    overflow: auto;
    min-height: 2.5rem;
  }
  .stderr {
    color: var(--color-text-danger);
  }
  .muted {
    color: var(--color-text-secondary);
    opacity: 0.75;
  }
</style>
