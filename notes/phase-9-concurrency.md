# Phase 9 — Concurrency: tasks on worker VMs, `$(…)` commands, `$&(…)` background processes

Status: **done** 2026-12-05 (9.0–9.5; *Later* open). Rules: `decisions.md` S37 (Round 14). Code comments cite `(S37)` or the step (`(9.2)`).
Marks: **U** user, **D** agent default. Each step: goldens first, then code, `make ci`, a docs section.
Replaces backlog 8.5 (os-commands) and 8.11 (parallelism; `par_map` → `task::map`). Research: `.memory/research-rust-concurrency.md` (L3), `considerations/live-output.md`.

## Goal and decisions
Three abilities: (1) continue work on a separate thread (fire-and-forget, effects allowed), (2) start several jobs and gather results
(all / first / as they finish), (3) run OS commands, also in the background.
- **U** `$(…)` replaces S23 backticks, S23 argv rules inside; `$&(…)` spawns in the background (S37 1–2).
- **U** threads = **worker VMs on OS threads**: each task runs in its own `Vm` on a pool thread; captures deep-copied in, result copied back.
  Consequence: a wait is a blocking OS call, so `task::wait` works anywhere (inside `map`, hooks): the coroutine re-entry problem
  (live-output §Q2) does not arise. No new `Value` variant, no new opcode: the main VM's hot path is unchanged.
- **U** task handles through std functions (`task::spawn/wait/all/first/next/done`), no keywords, no colouring.
- **U** process fields are snapshots: `p->status()` returns a fresh immutable record.
- **D** handles are std records (`task::task<T>(id)`, `proc::proc(id, pid)`); the id indexes a process-wide registry.
- **D** structured end: the program waits for every task; a task fault re-raises at its `wait` (original R-code, note `in task spawned at …`);
  a fault in a task nobody waits for is reported at the end, exit 1.
- **D** the real Host is shared (`SharedHost`, `Arc<Mutex<…>>`); calls lock per call, so lines never tear; input (read_line, keys, raw)
  only on the main thread.
- **D** the program crosses to workers as `postcard` bytes (serde derives on `chunk` types; half of 8.1), deserialized once per worker;
  closures cross as (proto id, captures).
- **D** cached pool: reuse an idle worker or start a thread (unbounded: a waiting task never deadlocks a full pool); bounded parallelism
  is `task::map(xs, f, limit=…)`.
- Rejected: green tasks only (no CPU parallelism); `async fn` / `await` / `future<T>` (colouring, cancel-by-drop); live process fields
  (`.` would stop being pure data); `bash -c` text (S23 argv safety kept); `Rc` → `Arc` everywhere (atomic counts on every clone).

## 9.0 decisions-notes — done 2026-12-05
S37 in `decisions.md`, this file, `README.md` rows, backlog 8.5/8.11 pointers.

## 9.1 portable-values — done 2026-12-05
Serde derives on the `chunk`/`opcode`/`text` types (`Re` as its source) + `postcard`; `vm/src/portable.rs` (`Portable`, `to_portable`,
`Thaw`, `PortableError`, `program_bytes`/`program_from`, round-trip tests). `StdHost` shares its output (`Arc<Mutex<BufWriter>>`) and the
process table through `Host::share`; workers read no input. Deviations: **no `Proto::id`** in codegen — `Protos::new` numbers protos
pre-order by pointer, the same on both sides because both read the same bytes; no separate `SharedHost` type (sharing is inside `StdHost`).

## 9.2 tasks — done 2026-12-05
`vm/src/task.rs`: `Runtime` (bytes, tasks + `Condvar`, write-once globals table, idle workers), cached pool (idle 5 s, 16 MiB stacks),
`Vm::run` = `prepare` + `run_program` + `join`; `<task>` trace entry, `unwind` keeps the task's frames innermost. Natives `task::start
result finished ready`, `time::sleep now`; `task.vl` (`spawn wait done all first next map`), `time.vl`. Deviation: **no new R codes** —
input in a task and a thread that cannot start are R0501, unknown ids and `ready([])` R0401. Goldens `concurrency/tasks` (10).

## 9.3 commands — done 2026-12-05
Tokens `CmdStart(bool) CmdText CmdSep CmdPipe CmdEnd`; lexer command mode on the interpolation stack; E0013 unterminated, E0014 shell
syntax (hint per character), E0015 malformed (parser); backtick E0001 with the hint `$(…)` (was E0009). `ExprKind::Command` desugars to
`proc$::pipe([...])` with a hidden `import proc as proc$`. `process.rs` (no shell, reader threads, pipefail, `128 + signal`, backoff wait,
timeout). `proc.vl`: `out`, `run`, `pipe`, `timeout` default 30 s (S23), stdin null unless given. Deviation: **no `process` cargo
feature** (`std::process` + `rustix` `process` are Unix-only already; WASM is not built). Goldens `os/commands` (11).

## 9.4 background — done 2026-12-05
`process::Table` (`Started`/`Failed` entries; a program that cannot start has code 127), `poll` snapshot, `wait`, `terminate`
(SIGTERM, SIGKILL after 1 s), `shutdown` when the main `StdHost` drops. `proc.vl`: `state`, `proc` with `status wait kill`, `start`,
`start_pipe`. Goldens `os/background` (7).

## 9.5 docs-tooling — done 2026-12-05
`docs/lang` §1.13 commands, §2.4a/§6.13 grammar, §6.6/§6.8 tasks, §9.9 `task time proc`, appendix E0013–E0015; `docs/impl/14-concurrency.md`;
lexer/roadmap/error chapters; TextMate `command` rule for `$(`/`$&(` (balanced brackets, pipes, shell characters invalid), showcase;
`DapHost` shares its console and runs commands (DAP smoke test); `examples/parallel_files.vl`, `examples/downloads.vl`.
`valo fmt` keeps command text (covered by `tests/fmt.rs` over the goldens).

## Measurements (release, 24 cores, 2026-12-05)
| What | Result | Target |
|------|--------|--------|
| main-VM hot loop vs `main` before phase 9 | −1.7 % (noise) | ≤ 1 % slower |
| print-heavy loop | +2.1 % (one lock per print) | — |
| hello world start-up | 1.7 ms, unchanged | — |
| `spawn` + `wait`, trivial closure, warm pool | 12.9 µs | < 50 µs |
| 8 × `fib(25)`: sequential vs tasks | 0.18 s vs 0.03 s (6.6×) | ≈ min(cores, 8)× |
| copy of a captured 10 000-element list | 0.43 ms | — |
| stress: 1 000 tasks + 50 `$&` waited + 20 left running | 0.33 s, exit 0, no processes left (`ps`) | no leaks or hangs |

## Later
Event-fed tasks (S33 `on`, `fs::watch`, keys), `task::cancel` (cooperative flag), `detach=true`, effect door (8.4) for tasks and commands, Windows.

## Verification
`make ci`; `make test-golden FILTER=concurrency` / `FILTER=os`. Release numbers (recorded here per step): main-VM hot loop unchanged (≤ 1 %);
spawn+wait with warm pool (< 50 µs); 8 CPU-bound tasks vs sequential (≈ min(cores, 8)×); deep copy of a 10 000-element list; worker program load.
