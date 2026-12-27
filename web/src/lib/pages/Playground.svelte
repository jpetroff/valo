<script lang="ts">
  import { Button } from '$lib/components/ui/button'
  import CodeEditor from '$lib/components/CodeEditor.svelte'
  import OutputView from '$lib/components/OutputView.svelte'
  import { Runner } from '$lib/valo/runner.svelte'
  import { usesDom, warmUp } from '$lib/valo/runtime'
  import { decodeSource, encodeSource } from '$lib/share'
  import IconCheck from '@tabler/icons-svelte-runes/icons/check'
  import IconEraser from '@tabler/icons-svelte-runes/icons/eraser'
  import IconLink from '@tabler/icons-svelte-runes/icons/link'
  import IconPlayerPlay from '@tabler/icons-svelte-runes/icons/player-play'
  import IconPlayerStop from '@tabler/icons-svelte-runes/icons/player-stop'

  const STORAGE_KEY = 'valo-playground'

  const HELLO = `# Edit me, then press Run (or Ctrl+Enter).
fn greet(name: str) -> str = 'Hello, {name}!'

let names = ['Ada', 'Grace', 'Barbara']
names |> map(_, greet) |> each(_, print)

let squares = [n * n for n in range(1, 6)]
print('squares: {squares}')
print('sum: {reduce(squares, 0, (a, b) => a + b)}')
`

  // The repository's examples/*.vl, as starting points.
  const files = import.meta.glob('$valo/examples/*.vl', { query: '?raw', import: 'default', eager: true }) as Record<
    string,
    string
  >
  const examples = [
    { name: 'hello.vl', source: HELLO },
    ...Object.entries(files)
      .map(([path, source]) => ({ name: path.split('/').pop()!, source }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  ]

  function initialSource() {
    const m = location.hash.match(/^#code=(.+)$/)
    const shared = m ? decodeSource(m[1]) : undefined
    return shared ?? localStorage.getItem(STORAGE_KEY) ?? HELLO
  }

  let runner = $state(new Runner(initialSource(), { name: 'main.vl' }))
  let stdin = $state('')
  let copied = $state(false)
  let chosen = $state('')

  $effect(() => {
    warmUp()
    document.title = 'Playground · valo'
  })

  $effect(() => {
    const source = runner.source
    runner.scheduleCheck()
    localStorage.setItem(STORAGE_KEY, source)
  })

  $effect(() => {
    runner.options.stdin = stdin
  })

  function load(name: string) {
    const ex = examples.find((e) => e.name === name)
    if (!ex) return
    runner.stop()
    runner = new Runner(ex.source, { name: ex.name, stdin })
    history.replaceState(null, '', '/playground')
  }

  async function share() {
    const url = `${location.origin}/playground#code=${encodeSource(runner.source)}`
    history.replaceState(null, '', url)
    await navigator.clipboard?.writeText(url).catch(() => {})
    copied = true
    setTimeout(() => (copied = false), 1600)
  }
</script>

<div data-layout="frame" class="h-[calc(100vh-3.5rem)]">
  <div data-layout="wide row wrap" class="border-b border-spark-divider" data-spark-layer="1">
    <h1 class="mr-2 text-spark-body font-spark-title">Playground</h1>
    <label data-layout="row" class="text-spark-body text-spark-text-muted">
      <span class="sr-only sm:not-sr-only">Example</span>
      <select
        bind:value={chosen}
        onchange={() => load(chosen)}
        class="h-spark-control rounded-spark-control border border-spark-border-4 bg-spark-secondary px-2 text-spark-body text-spark-text"
      >
        <option value="" disabled>Load an example…</option>
        {#each examples as ex (ex.name)}
          <option value={ex.name}>{ex.name}</option>
        {/each}
      </select>
    </label>
    <span data-layout="row push">
      <Button.Root variant="ghost" onclick={share} title="Copy a link to this program">
        <span data-slot="icon">{#if copied}<IconCheck aria-hidden="true" />{:else}<IconLink aria-hidden="true" />{/if}</span>
        {copied ? 'Link copied' : 'Share'}
      </Button.Root>
      {#if runner.running && !usesDom(runner.source)}
        <Button.Root variant="secondary" onclick={() => runner.stop()}>
          <span data-slot="icon"><IconPlayerStop aria-hidden="true" /></span> Stop
        </Button.Root>
      {:else}
        <Button.Root onclick={() => runner.run()} title="Run (Ctrl+Enter)">
          <span data-slot="icon"><IconPlayerPlay aria-hidden="true" /></span> Run
        </Button.Root>
      {/if}
    </span>
  </div>

  <div data-layout="grow" class="grid grid-rows-2 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:grid-rows-1">
    <CodeEditor
      class="min-h-0 border-spark-divider max-lg:border-b lg:border-r"
      bind:value={runner.source}
      diagnostics={runner.diagnostics}
      onrun={() => runner.run()}
    />
    <div data-layout="frame" class="min-h-0">
      <OutputView class="min-h-0 flex-1" chunks={runner.chunks} outcome={runner.outcome} running={runner.running} />
      {#if runner.diagnostics.length}
        <ul data-layout="wide" class="max-h-40 overflow-auto border-t border-spark-divider font-mono text-spark-caption">
          {#each runner.diagnostics as d, i (i)}
            <li class="py-0.5">
              <span class="text-spark-error-text">{d.code}</span>
              <span class="text-spark-text-muted">{d.line}:{d.column}</span>
              {d.message}{#if d.help}<span class="text-spark-text-muted"> · {d.help}</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      <div data-layout="wide column" class="gap-spark-list border-t border-spark-divider">
        <div data-layout="row between">
          <label for="stdin" class="text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">Input (stdin)</label>
          {#if runner.chunks.length}
            <Button.Root variant="ghost" size="sm" onclick={() => ((runner.chunks = []), (runner.outcome = undefined))}>
              <span data-slot="icon"><IconEraser aria-hidden="true" /></span> Clear output
            </Button.Root>
          {/if}
        </div>
        <textarea
          id="stdin"
          bind:value={stdin}
          rows="3"
          spellcheck="false"
          placeholder="Lines for io::read_line()"
          class="w-full resize-y rounded-spark-control border border-spark-border-4 bg-spark-secondary p-2 font-mono text-[13px] outline-none focus:border-spark-focus"
        ></textarea>
      </div>
    </div>
  </div>
</div>
