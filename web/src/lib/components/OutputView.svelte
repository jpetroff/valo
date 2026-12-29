<!-- What a program printed and, unless `plain`, a bar with its exit status and time. -->
<script lang="ts">
  import type { Chunk } from '$lib/valo/runner.svelte'
  import type { RunOutcome } from '$lib/valo/runtime'
  import IconCircleX from '@tabler/icons-svelte-runes/icons/circle-x'
  import IconLoader2 from '@tabler/icons-svelte-runes/icons/loader-2'
  import IconPlayerStop from '@tabler/icons-svelte-runes/icons/player-stop'
  import IconStopwatch from '@tabler/icons-svelte-runes/icons/stopwatch'

  interface Props {
    chunks: Chunk[]
    outcome?: RunOutcome
    running: boolean
    /** Only the output, without the status bar. */
    plain?: boolean
    /** Text shown before the first run. */
    placeholder?: string
    class?: string
  }

  let { chunks, outcome, running, plain = false, placeholder = 'Press Run to see the output.', class: className = '' }: Props =
    $props()

  // Without the bar, a run that was cut short says so after its output.
  const note = $derived(
    outcome?.message && (outcome.status === 'crash' || (plain && outcome.status !== 'done')) ? outcome.message : undefined,
  )
</script>

<div data-layout="frame" class="min-h-0 {className}">
  {#if !plain}
    <div data-layout="wide oneline row" class="text-spark-caption text-spark-text-muted">
      <span class="font-spark-label tracking-spark-caps uppercase">Output</span>
      <span data-layout="row push">
        {#if running}
          <IconLoader2 aria-hidden="true" class="size-3.5 animate-spark-spin" /> running…
        {:else if outcome}
          {#if outcome.status === 'timeout'}
            <IconStopwatch aria-hidden="true" class="size-3.5 text-spark-warning-text" /> {outcome.message}
          {:else if outcome.status === 'stopped'}
            <IconPlayerStop aria-hidden="true" class="size-3.5" /> stopped
          {:else if outcome.status === 'crash'}
            <IconCircleX aria-hidden="true" class="size-3.5 text-spark-error-text" /> crashed
          {:else}
            <span class={outcome.code === 0 ? '' : 'text-spark-error-text'}>exit {outcome.code}</span>
            <span aria-hidden="true">·</span>
            <span>{outcome.ms < 1 ? '<1' : Math.round(outcome.ms)} ms</span>
            {#if outcome.thread === 'main'}<span aria-hidden="true">·</span><span>on page</span>{/if}
          {/if}
        {/if}
      </span>
    </div>
  {/if}
  <pre data-layout="wide" class={['output', { plain }]} aria-live="polite">{#if chunks.length}{#each chunks as c, i (i)}<span class={c.stream}>{c.text}</span
        >{/each}{#if note}<span class="stderr">{'\n' + note}</span
        >{/if}{:else if note}<span class="stderr">{note}</span>{:else if outcome}<span class="muted">(no output)</span>{:else if !running}<span class="muted"
        >{placeholder}</span
      >{/if}</pre>
</div>

<style>
  .output {
    margin: 0;
    /* Inline padding comes from data-layout="wide"; the bar above already gives top room. */
    padding-block: 0.25rem 0.9rem;
    font-family: var(--font-family-mono);
    font-size: 13px;
    line-height: 1.25rem;
    white-space: pre-wrap;
    word-break: break-word;
    overflow: auto;
    min-height: 2.5rem;
  }
  .plain {
    padding-block-start: 0.9rem;
  }
  .stderr {
    color: var(--color-text-danger);
  }
  .muted {
    color: var(--color-text-secondary);
    opacity: 0.75;
  }
</style>
