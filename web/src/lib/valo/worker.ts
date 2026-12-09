/// <reference lib="webworker" />
// Runs valo programs off the main thread, so a long or endless program can be
// stopped by terminating the worker. The page compiles the wasm module once
// and sends it here; this side only instantiates it.
import { initSync, run, check, version } from './pkg/valo_web.js'
import type { WorkerRequest, WorkerResponse } from './protocol'

const post = (msg: WorkerResponse) => (self as DedicatedWorkerGlobalScope).postMessage(msg)

/** Output arrives in many small writes; batch them so a printing loop does not flood the page. */
function batcher(id: number, stream: 'stdout' | 'stderr') {
  let buf = ''
  let last = Date.now()
  const flush = () => {
    if (buf) post({ id, type: stream, text: buf })
    buf = ''
    last = Date.now()
  }
  const write = (text: string) => {
    buf += text
    if (buf.length > 8192 || Date.now() - last > 40) flush()
  }
  return { write, flush }
}

self.onmessage = (e: MessageEvent<WorkerRequest>) => {
  const msg = e.data
  switch (msg.type) {
    case 'init':
      initSync({ module: msg.module })
      post({ id: 0, type: 'ready', version: version() })
      break
    case 'run': {
      const out = batcher(msg.id, 'stdout')
      const err = batcher(msg.id, 'stderr')
      const started = performance.now()
      try {
        const r = run(msg.source, { ...msg.options, stdout: out.write, stderr: err.write })
        out.flush()
        err.flush()
        post({ id: msg.id, type: 'done', result: { ...r, ms: performance.now() - started } })
      } catch (error) {
        out.flush()
        err.flush()
        post({ id: msg.id, type: 'crash', message: String(error) })
      }
      break
    }
    case 'check':
      try {
        post({ id: msg.id, type: 'checked', diagnostics: check(msg.source, msg.options) })
      } catch (error) {
        post({ id: msg.id, type: 'crash', message: String(error) })
      }
      break
  }
}
