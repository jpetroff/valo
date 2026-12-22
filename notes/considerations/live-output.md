# Terminal experiments and callback behavior

The 2026-12-01 experiments used a pseudo-terminal, `pyte` and a 60-line callback stub. The observations describe that setup. See [phase 6](../phase-6-terminal.md) for the terminal libraries, [phase 9](../phase-9-concurrency.md) for background commands and [phase 10](../phase-10-state.md) for event handling.

## Output measurements

Three prints spaced 0.5 s apart all became visible on exit at 1.5 s. A line comparison in Valo took 0.6 ms for 24 styled lines. In a separate 20-row example with one changed line, updating that line wrote 37 bytes versus 1,490 bytes for all rows.

| Experiment | Observation |
|---|---|
| progress between blocking steps | `print('\r…', end='')` invisible until exit; flush via `tty::raw(() => ok(()))` (needs terminal input) |
| same inside `$(…)` | `fs::write('/dev/tty', …)` (Linux/macOS) |
| stderr | `fs::write('/dev/stderr', …)` ok on a terminal, truncates a file |
| mixing both | wrong order (unbuffered write shows first) |
| clock/sleep | `/proc/uptime` busy-wait, 10 ms, Linux only |

During a 1.5 s operation in raw mode, Ctrl+C did not interrupt the operation because `ISIG` was off. An outstanding read could consume the next reader’s first byte.

## Input mechanisms compared
| option | keys | timer | others | cost |
|---|---|---|---|---|
| A `VMIN=0 VTIME=n` | yes | 100 ms | no | nothing new; 8 ms CPU per 2 s |
| B `rustix::event::poll` | Linux/BSD | 1 ms | child pipes, sockets | feature `event`, safe |
| B' `select` | +macOS | 1 ms | same | `unsafe fn` — forbidden |
| C threads + one `mpsc` | yes | `recv_timeout` | all, all OSes | readers must stop in time |
| D `mio`/`polling` | not macOS ttys (kqueue) | yes | sockets, children | dependency; only for many sockets |

The macOS terminal behavior was unverified. Phase 10.1 records the implementation of `Host::next_event`, the wake pipe and the scripted clock.

## Callback behavior

A native that calls `Vm::call_value` can enter `execute` again. This occurs in collection helpers, replacement callbacks and hooks. [I05](../phase-8-backlog.md) tracks bytecode loops for collections and comprehensions. Blocking task waits already work from callbacks (phase 9).

## Passing terminal settings

In the sample, `prompt.vl` threads `t: term` through 9 params (~28 lines); `layout` reads global `term::out` (5 places, `mark=` repeated); `term::out` never sees resize.

| Transport | resize | test | `print(layout::box('x'))` |
|---|---|---|---|
| A parameter `t` | yes | `view(s, term(width=40))` | unchanged |
| B global `term::out` | no | env only | unchanged |

The callback examples reused `prompt::state`, `step` and `view`. The experiment measured 14 and 11 lines for the two sample callers. The stub and terminal driver were temporary.

## Sources
Web 2026-12-01: gnulib poll/tty; asciinema macOS tty; Lua 5.4 §4.5; JEP 491; Rich Live; indicatif `ProgressDrawTarget`; Compose CompositionLocal; Ink; Bubble Tea (v2 mode 2026); Ratatui inline + `scrolling-regions`; Mosaic; contour synchronized-output spec; signal-hook; Textual inline. The study did not verify physical terminals, macOS or Windows.
