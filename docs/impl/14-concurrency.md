# 14. Tasks and processes

Phase 9 (decision S37) added three things to a VM that is single-threaded by design
(`Value` holds `Rc`, so it is `!Send`): **tasks** (`import task`), which run valo
functions in parallel; **commands** `$(…)`, which run a program and wait; and
**background commands** `$&(…)`. The language side is in
[§1.13](../lang/01-core-syntax.md#113-commands) and
[§9.9](../lang/09-standard-library.md#99-task-time-and-proc); this chapter covers how
they are built. None of it adds an opcode or a `Value` variant: the main VM's dispatch
loop is unchanged, and a program that spawns nothing pays nothing.

| Part | Code |
|------|------|
| copies of values and of the program | `vm/src/portable.rs` |
| task runtime, worker threads | `vm/src/task.rs` |
| processes | `vm/src/process.rs` |
| host: shared output, time, commands | `vm/src/host.rs` |
| natives `task::*`, `time::*`, `proc::*` | `vm/src/builtins.rs` (end of `NATIVES`) |
| the valo side | `compiler/src/std/task.vl`, `time.vl`, `proc.vl` |
| `$(…)` lexing, parsing, desugaring | `compiler/src/lexer.rs` (`command*`), `parser.rs` (`command`), `desugar.rs` (`command`, `argv`) |

## 14.1 Worker VMs

A task is a VM of its own on a worker thread (Erlang's model, not green threads:
waiting is a plain blocking call on an OS thread, so `task::wait` works anywhere,
also in a callback of `map` or in a hook, and the VM needs no way to suspend a
frame).

```text
  main VM ──spawn──► Runtime (Arc, one per run) ──Job──► worker thread
     ▲                 tasks: id → running | value | fault      │ own Program (from bytes)
     └────wait─────────  globals: write-once slots  ◄──────────┘ own Vm per job
```

- **Program.** At the first `spawn`, the main VM serializes its `Program` with
  `postcard` (serde derives on every type in `chunk.rs`, `opcode.rs` and the text
  patterns; a `Re` is written as its source and compiled again). Each worker thread
  reads the bytes once and keeps its `Program` for every job it runs. This is half of
  the bytecode-file work of backlog 8.1.
- **Values** cross as a `Portable`: a tree without `Rc` (strings as `String`, lists,
  dicts, tuples, records with their `TypeId`, `err` values with their sites). Values
  are immutable and acyclic, so a copy behaves like the original; a part shared twice
  (`[xs, xs]`) is copied twice.
- **Functions** cross as a number plus their captured values. `Protos::new` numbers
  every `Proto` of the program (inits, then main, pre-order); both sides compute the
  same numbering from the same bytes, so the number is all a closure needs.
- **Globals** are write-once (top-level `let` and `fn`), so the runtime keeps an
  append-only table of their copies. A worker copies a slot the first time a job
  needs it, so each global crosses once per worker, not once per task.
- **Pool.** A finished worker waits `IDLE` (5 s) for another job, then ends. A spawn
  reuses a waiting worker or starts a thread (`WORKER_STACK_BYTES`, 16 MiB, enough
  for `MAX_REENTRY` nested callbacks). There is no upper bound: a task that waits for
  another can never block the pool. `task::map(xs, f, limit=n)` bounds the work in
  valo, with `n` tasks each taking every `n`-th item.

The natives are small: `task::start(f)` copies `f` and returns a number,
`task::result(id)` waits on the runtime's `Condvar` and turns the copy back into a
`Value`, `task::finished(id)` looks, and `task::ready(ids)` waits until one of them
has ended. `wait`, `all`, `first`, `next` and `map` are written in valo on top of
them (`task.vl`), and `task<T>` is a record with one field `id`.

## 14.2 Faults and the end of a run

`Vm::run` is now `prepare` + `run_program` + `task::join`: the program ends only when
every task has ended (no orphans). A runtime error in a task is stored as a
`PortableError` (code, message, spans, trace) and raised again at the `wait` for it:
the task's frames stay innermost, then a `<task>` entry, then the frames that led to
the `wait` (`Vm::unwind` extends the trace instead of replacing it). At the end,
`join` reports the first fault nobody waited for, or an `err` result nobody looked at
(R0601), as the program's error.

Starting a thread that fails, and reading input in a task, are R0501; an unknown task
number and `ready([])` are R0401.

## 14.3 The shared host

`Host` stays a trait object of the main VM. `StdHost` keeps its output in an
`Arc<Mutex<BufWriter<Stdout>>>` and `share()` gives a worker a handle with the same
output and the same process table; each `print` locks once, so lines of different
tasks never tear. A worker's handle cannot read input (`read_line`, `read_key`
return R0501). `DapHost` (the debugger, `tooling/dap/src/host.rs`) shares its
console the same way. `TestHost` returns `None` from `share()`, so a spawn there is
R0501; the goldens run the `valo` binary and so use `StdHost`. New `Host` methods: `now`,
`sleep` (flushes first), and the five command methods below.

## 14.4 Commands

The lexer has a command mode, entered at `$(` or `$&(` (`Lexer::command`), on the
same mode stack as string interpolation: `{` inside a command lexes an expression and
its `}` returns to `command_body`. It emits `CMD_START(background)`, `CMD_TEXT`
(decoded text), `CMD_SEP` (unquoted blanks), `CMD_PIPE` and `CMD_END`, with
interpolations as `INTERP_START [*] expr INTERP_END`. Balanced `( )` are text; a shell
character outside quotes is E0014 with a hint per character (`shell_syntax`); the end
of the line is E0013. The parser turns the tokens into
`ExprKind::Command { background, commands: Vec<Vec<CmdArg>> }` (E0015 for an empty
command or side of `|`, or `{*xs}` glued to text), and the desugarer rewrites it:

```text
$(ls -l {d}x {*more} | wc)   →   proc$::pipe([['ls', '-l', '{d}x'] + more, ['wc']])
$&(sleep 9)                 →   proc$::start_pipe([['sleep', '9']])
```

`proc$` is an implicit `import proc as proc$`, added when a file has a command, so the
user's name `proc` stays free. Resolution and code generation never see a
`Command`.

`process.rs` runs a pipeline with `std::process::Command`, no shell. Each program's
stderr, and the last one's stdout, are read by threads of their own into buffers, so
a full pipe never blocks a program. The code is that of the last program that failed
(pipefail); a signal `n` gives `128 + n`. `run` waits with a backoff from 200 µs to
10 ms and kills the pipeline at its timeout. `$&(…)` goes into the process `Table`
(`Arc<Mutex<…>>`, shared with workers): `poll` takes a snapshot of the buffers and the
exit state, `wait` waits, `terminate` sends SIGTERM (`rustix`), then SIGKILL a second
later. A background program that cannot start has code 127, as in a shell. When the
main `StdHost` is dropped, `shutdown` ends every command still running the same way.

The valo side (`proc.vl`) turns the natives' tuples into the records `out`, `state`
and `proc`, and an exit code other than 0 into an `err` naming the command and the
last line of its stderr.

## 14.5 Debugger and limits

The debugger (§13) sees only the main VM: breakpoints in code that runs in a task do
not stop. Commands run on Unix only. Not built yet (phase 9 *Later*): tasks fed by
events (S33 `on`), `task::cancel`, `detach=true` for background commands, the effect
handler over tasks and commands, Windows.

## 14.6 Measurements

Release build, 24 cores (`notes/phase-9-concurrency.md`):

| What | Result |
|------|--------|
| hot loop on the main VM | −1.7 % (noise; no change on the hot path) |
| print-heavy loop | +2.1 % (one lock per `print`) |
| hello world start-up | 1.7 ms, unchanged |
| `spawn` + `wait` of a trivial function, warm pool | 12.9 µs |
| 8 × `fib(25)`: sequential vs tasks | 0.18 s vs 0.03 s (6.6×) |
| copy of a captured 10 000-element list | 0.43 ms |
