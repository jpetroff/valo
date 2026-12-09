// State of one editable program: its source, the output of its last run and
// its compile errors. Shared by the examples in the docs and the playground.
import { check, run, type Diagnostic, type RunHandle, type RunOptions, type RunOutcome } from './runtime'

export interface Chunk {
  stream: 'stdout' | 'stderr'
  text: string
}

export class Runner {
  source = $state('')
  readonly original: string
  chunks = $state<Chunk[]>([])
  outcome = $state<RunOutcome | undefined>()
  running = $state(false)
  diagnostics = $state<Diagnostic[]>([])

  #handle: RunHandle | undefined
  #checkTimer: ReturnType<typeof setTimeout> | undefined
  #checkedSource: string

  constructor(
    source: string,
    public options: RunOptions = {},
  ) {
    this.source = source
    this.original = source
    this.#checkedSource = source
  }

  get modified() {
    return this.source !== this.original
  }

  get stdout() {
    return this.chunks
      .filter((c) => c.stream === 'stdout')
      .map((c) => c.text)
      .join('')
  }

  #append(stream: Chunk['stream'], text: string) {
    const last = this.chunks.at(-1)
    if (last && last.stream === stream) last.text += text
    else this.chunks.push({ stream, text })
  }

  async run() {
    this.stop()
    this.chunks = []
    this.outcome = undefined
    this.running = true
    const handle = run(this.source, this.options, {
      onStdout: (t) => this.#append('stdout', t),
      onStderr: (t) => this.#append('stderr', t),
    })
    this.#handle = handle
    const outcome = await handle.done
    if (this.#handle !== handle) return
    this.#handle = undefined
    // Main-thread runs report output only in the result.
    if (!this.chunks.length && (outcome.stdout || outcome.stderr)) {
      if (outcome.stdout) this.#append('stdout', outcome.stdout)
      if (outcome.stderr) this.#append('stderr', outcome.stderr)
    }
    this.outcome = outcome
    this.diagnostics = outcome.diagnostics ?? []
    this.running = false
  }

  stop() {
    this.#handle?.stop()
  }

  reset() {
    this.stop()
    this.source = this.original
    this.chunks = []
    this.outcome = undefined
    this.diagnostics = []
  }

  /** Re-check after the source has changed (debounced); call from an effect. */
  scheduleCheck(delay = 350) {
    clearTimeout(this.#checkTimer)
    const source = this.source
    if (source === this.#checkedSource) return
    this.#checkTimer = setTimeout(async () => {
      const found = await check(source, this.options)
      this.#checkedSource = source
      if (this.source === source) this.diagnostics = found
    }, delay)
  }
}
