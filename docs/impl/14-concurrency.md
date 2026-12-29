# 14. Tasks and processes

Tasks run valo functions in parallel, `$(…)` and `$&(…)` run programs (S37). For users: lang §9.9, lang §1.13. No opcode and no kind of value was added; the VM stays single-threaded.

Code: `vm/src/portable.rs` (copies), `task.rs` (runtime, workers), `process.rs`, `host.rs`; `compiler/src/std/task.vl`, `time.vl`, `proc.vl`.

## 14.1 Worker VMs

A task is a VM of its own on an OS thread; waiting blocks, so `task::wait` works anywhere, also in callbacks.

- **Program**: serialised once with `postcard` at the first spawn; each worker reads it once.
- **Values** cross as `Portable`, a tree without `Rc`. **Functions** cross as the number of their prototype (`Protos::new` counts the same on both sides) and their captures.
- **Globals** are written once, so a worker copies a slot when a job first needs it.
- **Pool**: an idle worker waits 5 s (`IDLE`). There is no upper bound, so tasks that wait for tasks cannot block. `task::map(limit=n)` is valo code.
- Natives: `task::start`, `result`, `finished`, `ready`; the rest is in `task.vl`.

## 14.2 Faults and the end of a run

`Vm::run` ends only when all tasks have ended (`task::join`). A fault is kept as `PortableError` and raised at `wait`: the task's frames, `<task>`, then the frames of the waiter. A fault or `err` nobody looked at ends the program at `join`.

## 14.3 The shared host

`Host::share` gives a worker a handle on the same output (a lock per `print`, so lines stay whole), files, servers and processes, but no input (R0501). `None` (`TestHost`): no tasks.

## 14.4 Commands

Lexer mode (`Lexer::command`, `command_body`, `shell_syntax` for E0014) → `ExprKind::Command` → desugared to the natives behind `proc`:

```text
$(ls -l {d}x {*more} | wc)   →   proc$::pipe([['ls', '-l', '{d}x'] + more, ['wc']])
```

`proc$` is an implicit import, so the name `proc` stays free. `process.rs`: `std::process::Command` without a shell; threads read stdout and stderr, so a full pipe never blocks; the exit code is that of the last program that failed, a signal is `128 + n`; the timeout kills the pipeline. Background commands live in a `Table`; `terminate` sends SIGTERM, a second later SIGKILL; dropping the main `StdHost` ends them all (`shutdown`).

## 14.5 Debugger and limits

Breakpoints in tasks do not stop. Commands need Unix. No tasks in the browser and in embedded programs.

## 14.6 Measurements

Spawn and wait with a warm pool: 13 µs. Copy of a list of 10 000: 0.4 ms. Programs without tasks: no change. More: [notes/phase-9-concurrency.md](../../notes/phase-9-concurrency.md).
