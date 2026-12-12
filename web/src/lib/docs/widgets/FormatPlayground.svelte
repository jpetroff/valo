<!-- Try a format specification: valo formats the value as `'{v:SPEC}'` would,
     here in the page, with the real compiler and VM. -->
<script lang="ts">
  import { run, warmUp } from '$lib/valo/runtime'

  const presets = [
    { value: "'disk'", spec: '*^10' },
    { value: '91.256', spec: '8.2' },
    { value: '0.256', spec: '.0%' },
    { value: '1234567', spec: ',' },
    { value: '42', spec: '+06' },
    { value: '255', spec: 'X' },
    { value: "'valo docs'", spec: '.4' },
    { value: '255', spec: 'b' },
    { value: '1234.5', spec: 'e' },
  ]

  let value = $state(presets[1].value)
  let spec = $state(presets[1].spec)
  let output = $state('')
  let error = $state('')
  let busy = $state(false)

  const program = $derived(`let v = ${value}\nprint('[{v:${spec}}]')`)

  $effect(() => {
    const source = program
    busy = true
    let stop: (() => void) | undefined
    const timer = setTimeout(() => {
      const handle = run(source, { name: 'format.vl' }, { timeoutMs: 3000 })
      stop = handle.stop
      handle.done.then((r) => {
        if (source !== program) return
        busy = false
        output = r.code === 0 ? r.stdout.trimEnd() : ''
        const first = (r.stderr || r.message || '').split('\n').find((l) => l.trim()) ?? ''
        error = r.code === 0 ? '' : first.replace(/^error\[(\w+)\]:\s*/, '$1: ')
      })
    }, 200)
    return () => {
      clearTimeout(timer)
      stop?.()
    }
  })

  $effect(() => warmUp())
</script>

<div data-layout="frame" class="format-playground not-prose my-6 rounded-spark-control border border-spark-border-4" data-spark-layer="1">
  <div data-layout="outer row wrap end" class="gap-spark-stack border-b border-spark-border-4">
    <label data-layout="column grow" class="min-w-32 gap-spark-list text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">
      Value
      <input bind:value class="rounded-spark-control border border-spark-border-4 bg-spark-surface px-2 py-1.5 font-mono text-spark-body normal-case text-spark-text" spellcheck="false" />
    </label>
    <label data-layout="column" class="w-36 gap-spark-list text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">
      Format
      <input bind:value={spec} class="rounded-spark-control border border-spark-border-4 bg-spark-surface px-2 py-1.5 font-mono text-spark-body normal-case text-spark-text" spellcheck="false" />
    </label>
    <div data-layout="grow" class="min-w-40">
      <p class="text-spark-caption font-spark-label tracking-spark-caps text-spark-text-muted uppercase">Result</p>
      <p class="mt-1 min-h-[2.1rem] rounded-spark-control px-2 py-1.5 font-mono text-spark-body whitespace-pre {busy ? 'opacity-60' : ''}" aria-live="polite">
        {#if error}<span class="text-spark-error-text whitespace-normal">{error}</span>{:else}{output}{/if}
      </p>
    </div>
  </div>
  <div data-layout="wide row wrap" class="text-spark-caption">
    <span class="text-spark-text-muted">Try:</span>
    {#each presets as p (p.value + p.spec)}
      <button
        type="button"
        class="rounded-spark-control border border-spark-border-4 px-2 py-1 font-mono hover:bg-spark-secondary-hover
          {p.value === value && p.spec === spec ? 'bg-spark-secondary-active' : ''}"
        onclick={() => ((value = p.value), (spec = p.spec))}>{p.value}:{p.spec}</button
      >
    {/each}
  </div>
  <pre data-layout="wide" class="border-t border-spark-border-4 font-mono text-spark-caption text-spark-text-muted">{program}</pre>
</div>
