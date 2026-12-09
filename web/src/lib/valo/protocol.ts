// Messages between the page (runtime.ts) and the worker (worker.ts).

/** One compile error, as `check` and `run` report it (1-based lines and columns). */
export interface Diagnostic {
  code: string
  message: string
  file: string
  line: number
  column: number
  endLine: number
  endColumn: number
  label?: string
  help?: string
}

/** What the program is given besides its source; mirrors `run`'s options in tooling/web. */
export interface RunOptions {
  name?: string
  args?: string[]
  env?: Record<string, string>
  files?: Record<string, string>
  stdin?: string
}

export interface RunResult {
  /** 0, 1 after a runtime error, 2 after compile errors, or what `env::exit` gave. */
  code: number
  stdout: string
  stderr: string
  files: Record<string, string>
  diagnostics: Diagnostic[]
  /** Wall time of the run in milliseconds. */
  ms: number
}

export type WorkerRequest =
  | { type: 'init'; module: WebAssembly.Module }
  | { type: 'run'; id: number; source: string; options: RunOptions }
  | { type: 'check'; id: number; source: string; options: RunOptions }

export type WorkerResponse =
  | { id: 0; type: 'ready'; version: string }
  | { id: number; type: 'stdout' | 'stderr'; text: string }
  | { id: number; type: 'done'; result: RunResult }
  | { id: number; type: 'checked'; diagnostics: Diagnostic[] }
  | { id: number; type: 'crash'; message: string }
