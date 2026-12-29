<!-- A runnable, editable snippet in a doc page. -->
<script lang="ts">
  import { Button } from '$lib/components/ui/button'
  import { Tooltip } from '$lib/components/ui/tooltip'
  import CodeEditor from './CodeEditor.svelte'
  import OutputView from './OutputView.svelte'
  import { Runner } from '$lib/valo/runner.svelte'
  import { usesDom, warmUp } from '$lib/valo/runtime'
  import { playgroundHref } from '$lib/share'
  import type { HTMLAnchorAttributes } from 'svelte/elements'
  import IconCheck from '@tabler/icons-svelte-runes/icons/check'
  import IconCopy from '@tabler/icons-svelte-runes/icons/copy'
  import IconExternalLink from '@tabler/icons-svelte-runes/icons/external-link'
  import IconPlayerPlay from '@tabler/icons-svelte-runes/icons/player-play'
  import IconPlayerStop from '@tabler/icons-svelte-runes/icons/player-stop'
  import IconRotate from '@tabler/icons-svelte-runes/icons/rotate'

  interface Props {
    code: string
    stdin?: string
    /** Files the program can import or read, by path. */
    files?: Record<string, string>
    /** The program's file name, for error messages and relative imports. */
    name?: string
  }

  let { code, stdin, files, name = 'main.vl' }: Props = $props()

  // Without the final newline, which the editor would number as an empty line.
  // svelte-ignore state_referenced_locally
  const runner = new Runner(code.trimEnd(), { name, stdin, files })

  $effect(() => {
    void runner.source
    runner.scheduleCheck()
  })

  let copied = $state(false)
  let copiedTimer: ReturnType<typeof setTimeout> | undefined
  async function copy() {
    try {
      await navigator.clipboard.writeText(runner.source)
    } catch {
      return
    }
    copied = true
    clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => (copied = false), 1600)
  }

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
  <CodeEditor bind:value={runner.source} diagnostics={runner.diagnostics} onrun={() => runner.run()} />
  <div data-layout="oneline row sm" class="gap-spark-list border-t border-spark-divider" data-spark-layer="1">
    {#if runner.running && !usesDom(runner.source)}
      <Button.Root variant="secondary" onclick={() => runner.stop()}>
        <span data-slot="icon"><IconPlayerStop aria-hidden="true" /></span> Stop
      </Button.Root>
    {:else}
      <Button.Root variant="secondary" onclick={() => runner.run()} title="Run (Ctrl+Enter)">
        <span data-slot="icon"><IconPlayerPlay aria-hidden="true" /></span> Run
      </Button.Root>
    {/if}
    <div data-layout="row push" class="gap-[-1px]">
      {#if runner.modified}
        <Tooltip>
          {#snippet content()}Restore the example{/snippet}
          {#snippet trigger(props)}
            <Button.Root {...props({ onclick: () => runner.reset() })} variant="secondary" data-icon-only aria-label="Restore the example">
              <span data-slot="icon"><IconRotate aria-hidden="true" /></span>
            </Button.Root>
          {/snippet}
        </Tooltip>
      {/if}
      <!-- Stays open on click, to say that the code was copied. -->
      <Tooltip parts={{ root: { closeOnClick: false } }}>
        {#snippet content()}<span aria-live="polite">{copied ? 'Copied' : 'Copy'}</span>{/snippet}
        {#snippet trigger(props)}
          <Button.Root {...props({ onclick: copy })} variant="secondary" data-icon-only aria-label="Copy">
            <span data-slot="icon">{#if copied}<IconCheck aria-hidden="true" />{:else}<IconCopy aria-hidden="true" />{/if}</span>
          </Button.Root>
        {/snippet}
      </Tooltip>
      <Tooltip>
        {#snippet content()}Open in the playground{/snippet}
        {#snippet trigger(props)}
          <a
            {...props() as HTMLAnchorAttributes}
            type={undefined}
            class="spark-button spark-button-secondary"
            data-combo="block square"
            href={playgroundHref(runner.source)}
            aria-label="Open in the playground"
          >
            <span data-slot="icon"><IconExternalLink aria-hidden="true" /></span>
          </a>
        {/snippet}
      </Tooltip>
    </div>
  </div>
  {#if stdin}
    <div data-layout="wide column" class="gap-spark-list border-t border-spark-divider text-spark-caption" data-spark-layer="1">
      <span class="font-spark-label tracking-spark-caps text-spark-text-muted uppercase">Input</span>
      <pre class="font-mono text-[13px] leading-5 whitespace-pre-wrap">{stdin.trimEnd()}</pre>
    </div>
  {/if}
  {#if runner.running || runner.outcome}
    <OutputView
      class="border-t border-spark-divider"
      chunks={runner.chunks}
      outcome={runner.outcome}
      running={runner.running}
      plain
    />
  {/if}
</figure>
