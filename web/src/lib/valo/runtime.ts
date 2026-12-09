// The page's handle on valo: run and check programs with the wasm build of
// tooling/web (src/lib/valo/pkg, made by `npm run wasm`).
//
// - Programs run in a Web Worker, one per run, so `stop()` or a timeout can
//   end a program that never returns. The wasm module is compiled once here
//   and handed to each worker, which only instantiates it; one spare worker is
//   kept warm so the next Run starts at once.
// - A program that imports `dom` needs the page's document, which a worker does
//   not have: it runs on the main thread instead (and cannot be stopped).
// - `check` (diagnostics while typing) uses one long-lived worker.
import wasmUrl from './pkg/valo_web_bg.wasm?url'
import type { Diagnostic, RunOptions, RunResult, WorkerRequest, WorkerResponse } from './protocol'

export type { Diagnostic, RunOptions, RunResult }

export type RunStatus = 'done' | 'stopped' | 'timeout' | 'crash'

export interface RunOutcome extends RunResult {
  status: RunStatus
  /** Why the run ended early, for stopped, timeout and crash. */
  message?: string
  /** Where it ran: a worker, or the page (programs that import dom). */
  thread: 'worker' | 'main'
}

export interface RunHandlers {
  onStdout?: (text: string) => void
  onStderr?: (text: string) => void
  /** End the run after this many milliseconds (worker runs only). Default 10 s. */
  timeoutMs?: number
}

export interface RunHandle {
  done: Promise<RunOutcome>
  stop(): void
}

let modulePromise: Promise<WebAssembly.Module> | undefined
/** The compiled wasm module, fetched and compiled once. */
export function wasmModule(): Promise<WebAssembly.Module> {
  modulePromise ??= WebAssembly.compileStreaming(fetch(wasmUrl)).catch(async () =>
    // Servers that send the wrong MIME type for .wasm.
    WebAssembly.compile(await (await fetch(wasmUrl)).arrayBuffer()),
  )
  return modulePromise
}

let versionText: string | undefined
/** The valo version reported by the wasm build, once a worker has started. */
export const valoVersion = () => versionText

interface Booted {
  worker: Worker
  ready: Promise<void>
}

function spawn(): Booted {
  const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' })
  const ready = new Promise<void>((resolve, reject) => {
    const onMessage = (e: MessageEvent<WorkerResponse>) => {
      if (e.data.type === 'ready') {
        versionText = e.data.version
        worker.removeEventListener('message', onMessage)
        resolve()
      }
    }
    worker.addEventListener('message', onMessage)
    worker.addEventListener('error', (e) => reject(new Error(e.message || 'worker failed to start')), {
      once: true,
    })
    wasmModule().then(
      (module) => worker.postMessage({ type: 'init', module } satisfies WorkerRequest),
      reject,
    )
  })
  return { worker, ready }
}

let spare: Booted | undefined
function takeWorker(): Booted {
  const w = spare ?? spawn()
  spare = undefined
  return w
}
/** Start a worker ahead of the first Run (call when an example comes into view). */
export function warmUp() {
  spare ??= spawn()
}

let nextId = 1
const empty = (): RunResult => ({ code: 0, stdout: '', stderr: '', files: {}, diagnostics: [], ms: 0 })

/**
 * Variables every program sees unless its options set them. A page shows
 * UTF-8, and `term` (libs/term.vl) draws Unicode boxes only when the locale
 * says so.
 */
const DEFAULT_ENV: Record<string, string> = { LANG: 'C.UTF-8' }
const withDefaults = (options: RunOptions): RunOptions => ({ ...options, env: { ...DEFAULT_ENV, ...options.env } })

export const usesDom = (source: string) => /^\s*(import|from)\s+dom\b/m.test(source)

/** Run a program. Output streams to the handlers; `done` resolves with everything. */
export function run(source: string, opts: RunOptions = {}, handlers: RunHandlers = {}): RunHandle {
  const options = withDefaults(opts)
  if (usesDom(source)) return runOnMainThread(source, options, handlers)

  const id = nextId++
  const { worker, ready } = takeWorker()
  let stdout = ''
  let stderr = ''
  let finish!: (o: RunOutcome) => void
  const done = new Promise<RunOutcome>((resolve) => (finish = resolve))
  let settled = false
  let timer: ReturnType<typeof setTimeout> | undefined
  const started = performance.now()

  const end = (outcome: Partial<RunOutcome> & { status: RunStatus }) => {
    if (settled) return
    settled = true
    clearTimeout(timer)
    worker.terminate()
    finish({ ...empty(), stdout, stderr, ms: performance.now() - started, thread: 'worker', ...outcome })
    warmUp()
  }

  worker.addEventListener('message', (e: MessageEvent<WorkerResponse>) => {
    const msg = e.data
    if (msg.id !== id) return
    if (msg.type === 'stdout') {
      stdout += msg.text
      handlers.onStdout?.(msg.text)
    } else if (msg.type === 'stderr') {
      stderr += msg.text
      handlers.onStderr?.(msg.text)
    } else if (msg.type === 'done') {
      end({ ...msg.result, status: 'done' })
    } else if (msg.type === 'crash') {
      end({ status: 'crash', code: 1, message: msg.message })
    }
  })
  worker.addEventListener('error', (e) => end({ status: 'crash', code: 1, message: e.message }))

  ready.then(
    () => {
      if (settled) return
      worker.postMessage({ type: 'run', id, source, options } satisfies WorkerRequest)
      const timeoutMs = handlers.timeoutMs ?? 10_000
      timer = setTimeout(
        () => end({ status: 'timeout', code: 1, message: `stopped after ${timeoutMs / 1000} s` }),
        timeoutMs,
      )
    },
    (error) => end({ status: 'crash', code: 1, message: String(error) }),
  )

  return { done, stop: () => end({ status: 'stopped', code: 1, message: 'stopped' }) }
}

type Pkg = typeof import('./pkg/valo_web.js')
let mainPkg: Promise<Pkg> | undefined
function mainThread(): Promise<Pkg> {
  mainPkg ??= Promise.all([import('./pkg/valo_web.js'), wasmModule()]).then(async ([pkg, module]) => {
    await pkg.default({ module_or_path: module })
    return pkg
  })
  return mainPkg
}

function runOnMainThread(source: string, options: RunOptions, handlers: RunHandlers): RunHandle {
  const done = mainThread().then(
    (pkg): RunOutcome => {
      const started = performance.now()
      try {
        const r = pkg.run(source, {
          ...options,
          stdout: (t: string) => handlers.onStdout?.(t),
          stderr: (t: string) => handlers.onStderr?.(t),
        }) as RunResult
        return { ...r, ms: performance.now() - started, status: 'done', thread: 'main' }
      } catch (error) {
        return { ...empty(), code: 1, status: 'crash', message: String(error), thread: 'main' }
      }
    },
    (error): RunOutcome => ({ ...empty(), code: 1, status: 'crash', message: String(error), thread: 'main' }),
  )
  return { done, stop: () => {} }
}

let checker: Booted | undefined
const pendingChecks = new Map<number, (d: Diagnostic[]) => void>()

/** Compile errors of a program, without running it. */
export async function check(source: string, options: RunOptions = {}): Promise<Diagnostic[]> {
  if (!checker) {
    checker = spawn()
    checker.worker.addEventListener('message', (e: MessageEvent<WorkerResponse>) => {
      const msg = e.data
      const resolve = pendingChecks.get(msg.id)
      if (!resolve) return
      if (msg.type === 'checked') resolve(msg.diagnostics)
      else if (msg.type === 'crash') resolve([])
      else return
      pendingChecks.delete(msg.id)
    })
  }
  await checker.ready
  const id = nextId++
  return new Promise((resolve) => {
    pendingChecks.set(id, resolve)
    checker!.worker.postMessage({ type: 'check', id, source, options } satisfies WorkerRequest)
  })
}
