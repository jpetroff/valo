# Considerations: live output (spinners, progress, parallel bars, log tail + selector)

Source: `.memory/considerations-live-output.md` (LO), L5 of stage 6, 2026-12-01. Research only, no code. **Everything is a PROPOSAL** except quotes of S33/S35. Read with `reactive-state.md` (RS).
Plan: `phase-8-backlog.md` 8.7 (V1–V5) and 8.8 (F0–F7). Evidence: run = valo in a Python pty checked with `pyte` · sim = Python model · code · web · design (untested). Timer in runs = Ctrl+T every 100 ms.

## Result
1. Callbacks suffice for all four programs (spinner, progress bar, two bars, log tail + selector) if a timer can wake the loop (run).
2. Four runtime pieces missing, in order: flushed output, wait with timeout, Host-kept frame, processes beside the program.
3. `print` is buffered until exit (3×0.5 s steps all appear at 1.5 s; `host.rs` StdHost) — fix first.
4. The frame belongs in the Host (`tty::frame(lines)`): only the Host sees every `print`, can print above and leave the cursor right after a crash. Model (line diff, print above, held-back partial lines) passed 2000 random histories (sim).
5. Two bars need no tasks: Host jobs + one wait. `Value` is `Rc` → valo never runs on a second thread; plain data may cross.
6. S33 adds structure (scopes, closing, context, reactions), not abilities, for these programs; needed for servers, dialogs, one live part per connection.
7. Coroutines stop at natives: `map filter reduce flat_map each`, `replace`, `tty::raw`, hooks nest the dispatch loop; comprehensions are `map`.
8. Recommendation: minimal path V1–V4 first; S33 throws away only the ~30-line driver loop.

## Works today / traps
| wanted | today |
|---|---|
| progress between blocking steps | `print('\r…', end='')` invisible until exit; flush via `tty::raw(() => ok(()))` (needs terminal input) |
| same inside `$(…)` | `fs::write('/dev/tty', …)` (Linux/macOS) |
| stderr | `fs::write('/dev/stderr', …)` ok on a terminal, truncates a file |
| mixing both | wrong order (unbuffered write shows first) |
| clock/sleep | `/proc/uptime` busy-wait, 10 ms, Linux only |
| spinner, resize redraw, log tail, timeout, debounce | impossible: `tty::read_key` blocks forever |
| two things at once | impossible; no processes (S23 not implemented) |
| `with`, `on`, `@needs` | do not parse (E0101, E0410, E0803) |

| trap | consequence |
|---|---|
| `print` in a callback while a frame is up → overwritten, frames pile up | print above the frame |
| runtime error inside a frame overwrites its last line | Host ends the frame before writing errors |
| raw mode + 1.5 s work: Ctrl+C dead (ISIG off) | no raw mode for output-only; long work → jobs |
| no raw mode: keys and `^C` echoed into frame | "quiet" mode: `ECHO` off, `ISIG` on |
| Ctrl+C with hidden cursor leaves it hidden | do not hide outside raw, or handle signals (decision 8) |
| a thread blocked in `read` steals a byte from the next reader | reader threads must be cancellable |

## Event sources (Q1)
| option | keys | timer | others | cost |
|---|---|---|---|---|
| A `VMIN=0 VTIME=n` | yes | 100 ms | no | nothing new; 8 ms CPU per 2 s |
| B `rustix::event::poll` | Linux/BSD | 1 ms | child pipes, sockets | feature `event`, safe |
| B' `select` | +macOS | 1 ms | same | `unsafe fn` — forbidden |
| C threads + one `mpsc` | yes | `recv_timeout` | all, all OSes | readers must stop in time |
| D `mio`/`polling` | not macOS ttys (kqueue) | yes | sockets, children | dependency; only for many sockets |
- macOS `poll` fails on ttys (unverified here). **Rec:** minimal path B on Linux/BSD, A on macOS (same API). Full path C (as RS §13.1): key thread loops `VTIME=1` + stop flag (ends ≤100 ms), reads only while a wait is open.
- Resize is not a source: compare `tty::size()` each wake-up, wake ≥ every 250 ms while a frame is up. No signal handler.
- Child process: one thread per pipe, lines as `String`. File: `fs::watch` (notify); minimal path re-reads per tick (10 MB = 9 ms + `lines()`), later `fs::read_from(path, offset)`.
- Values never cross threads; callbacks run on the VM thread between events; each source its own queue in the Host, taking turns.
- Host additions: `now() -> Duration` (TestHost virtual time) · `next_event(timeout) -> Event | Timeout` (`Key(name) | Resize | Line(id, text) | Exit(id, status)`, plain data) · `frame(&[String])` · `spawn(argv) -> id`, `kill(id)` (V5). TestHost script `[(ms, event)]`; DapHost no terminal, timers/jobs work.
- `tty::wait_key(ms) -> str | none ! err` (none = timeout), `time::sleep` = thin natives over `next_event`; type checks today (`match tty::wait_key(100)?:` with `none` arm ran with a stub).

## Futures, streams, coroutines (Q2)
- Coroutine = saved `stack` + `frames` (RS §13.1: resume→run→wait 246 ns, 400 B). `execute` keeps no Rust-local state between instructions; `call_value` breaks this (nested `execute`, `reentry_depth`).
| native calling back | wait inside |
|---|---|
| `map filter reduce flat_map each`, comprehensions | v1 error; later bytecode loops → works |
| `s->replace(p, f)`, `\/` | error for good |
| hooks `str`, `len`, operators | error for good |
| `tty::raw(f)` | error; `with tui::screen()` is the waiting form |
- Options for row 1: **a) reject** at run time (`reentry_depth > 0` at `WAIT`; name from `native_marks`), at compile time for a visible lambda (Lua: yield across C call is an error unless continuation) · **b) bytecode loops** (hand-made prototypes, state in registers; native 83 ns/elem, comprehension 105, valo loop `any` 256, `list<int>` 1500 → raw bytecode without checks) · c) resumable natives (`enum State`, M–L) · d) pin (JVM virtual threads) — rejected (freezes frame, reverse-order ends). **Rec: a, then b** when needed (precedent E0208 for `?` in comprehensions).
- Futures/streams as values: **no**. An open source *is* the stream (`on p->line(t)`); one answer = state field `waiting | T | err` or a one-event source. A future needs `await`, cancellation by drop, `future<T>` leaking into signatures.
- Q-S23 not needed (`io::lines()`/`fs::watch` + `read_from`). Q-S24: not `par_map` (f cannot run on a thread); `proc::all(cmds, limit=4) -> list<out ! err>` = one blocking native, Host runs processes side by side.

## Async, cancel, `?`, terminal (Q3)
| | A `async`/`await` | **B by position (S33 5)** | C all natives may suspend |
|---|---|---|---|
| marker | every fn up the chain | none; only `with … on` waits | none |
| `map` with async f | second version | error / bytecode loop | only with b everywhere |
| change visible at | `await` | waiting `with` | any io call |
| fits S22, RS D11 | no | **yes** | no |
- **Rec B.** Accept: a blocking native/calculation freezes every spinner (Rich/indicatif hide this with a draw thread → optional Host animation `tty::frame(lines, spin=…)`, decision 5).
- Cancel = close block: children first, then objects in reverse (L3); task frames dropped, no `finally`; cleanup belongs to objects. Tasks drop only at a wait, never with a native below → `tty::raw` always reaches `leave_raw`.
- `?` in an arm ends the run; in a block's own lines it closes the block and leaves the fn (`LEAVE` before `RETURN`).
- Terminal: `with tui::screen()` and `tty::raw` share Host state `saved`; screen inside `tty::raw` or `read_key` while a screen is open = err. Restore stays in Host (`Drop for StdHost`); signals not covered (decision 8). `prompt::select` in an arm blocks everything (allowed, D11); waiting selector = block around the same `prompt::state/step/view`.

## Context and drawing (Q4, Q5)
Today `prompt.vl` threads `t: term` through 9 params (~28 lines); `layout` reads global `term::out` (5 places, `mark=` repeated); `term::out` never sees resize.
| transport | resize | test | `print(layout::box('x'))` |
|---|---|---|---|
| A parameter `t` | yes | `view(s, term(width=40))` | unchanged |
| B global `term::out` (today) | no | env only | unchanged |
| C `@needs(t: term)` (RS §3.4) | only via `@needs(screen.term: term)` | `with term(width=40) as t:` | **breaks** (rule 8: no defaults) |
| C' `@needs(t: term = term::out)` | as C | as C | unchanged |
- **Rec:** now A for `view`, B for defaults (as built); with S33 C' for libraries, `@needs(screen.term: term)` in live programs. C' changes RS rule 8: defaults only for plain records, evaluated where declared (Compose precedent). A library cannot inject context into a callback (RS rule 5) → `view: (S, term) -> list<str>` (= `prompt::view` shape).

| who keeps the frame | valo library (like `prompt.vl`) | **Host `tty::frame(lines)`** |
|---|---|---|
| previous lines | threaded through the loop | in Host |
| foreign `print` | corrupts (run) | goes above (sim) |
| crash, `?` out | trace overwrites last line | Host ends frame first |
| diff | valo 0.6 ms / 24 styled lines | Rust |
| not a terminal | library decides | ignored; caller prints result |
`tty::frame(lines: list<str>) -> ()`: lines at the bottom; new call replaces; `[]` removes; final text = `frame([])` + `print`; works outside raw mode; one frame per program. S33 `screen->put` fills a buffer ending in the same call.
| point | proposal |
|---|---|
| diff | by line; same count → only changed lines (20 rows, 1 change: 37 B vs 1490) |
| print above | erase + text + frame in one write; text after last `\n` held back until `\n`, `frame([])`, or a read (prior art: Rich, Ink, Bubble Tea `Println`, Ratatui `insert_before`, indicatif `println`/`suspend`, Mosaic) |
| synchronized output | always `ESC[?2026h … l` without asking (asking returns key `unknown`); not VTE |
| inline vs alternate | inline only v1; `tui::screen(full=true)` later |
| taller than window | keep `rows - 1`, last `… n more` |
| width | Host cuts to `columns - 1`, closes styles |
| resize | move `wrapped`/`upwards` from `prompt.vl` to Rust |
| rate | ≤ 1 write / 16 ms, last frame always written (Rich 4/s, indicatif 20, Ink 30, Bubble Tea 60) |
| not a terminal / dumb | draw nothing; prints as lines |
| cursor | hide only in raw mode |
| stream | stdout; `$(…)` gets no frame (indicatif: stderr) — decision 6 |

## Minimal path (V1–V5) — recommended first
| | addition | layer, size | enables |
|---|---|---|---|
| V1 | flush after `\n` when stdout is a terminal and before any wait; `io::flush()`; `time::now() -> float`, `time::sleep(s)` | VM S, Host S | `\r` progress, visible logs, durations |
| V2 | `tty::wait_key(ms)`, `Host::next_event`, quiet mode | Host M, VM S | spinner while waiting for keys, resize, debounce, log tail + selector |
| V3 | `tty::frame(lines)` in Host; errors end frame first | Host M, VM S | print above, two bars, safe crashes, diff |
| V4 | `libs/live.vl`: `run show finish bar spinner`, pure `step`/`view` | libs M | callback style |
| V5 | `proc::start(argv)`, lines/exit events, `live::run(jobs=…)`, `proc::all` | Host M, VM M | spinner over a command, parallel bars, Q-S24 |
- V1–V4: no language/compiler/bytecode change. Without V5 a spinner turns only while waiting for keys/time. After V2 `prompt.vl` can redraw on resize (`wait_key(250)`).
- Cannot: one live part per connection, dialog beside work, reactions to state, scoped closing, `serve` in an arm → one big state + `step` (Elm/TEA style; fine for hundreds of lines).

## Full path (S33 on top, F0–F7)
F0 union check, dropped values, `try_each` (RS order 0) → F1 `with` without arms → F2 call-graph facts, `@needs` → F3 tasks, arms, `WAIT` (uses `next_event`, jobs) → F4 `on` in `def`, marks → F5 screen, draw (uses V3) → F6 children, proc/net → F7 bytecode loops, `on each`.
| needed | language | compiler | VM | Host | size |
|---|---|---|---|---|---|
| flush, clock, `wait_key` | – | headers | natives | `now`, `next_event` | S+M |
| frame | – | header | native | state, diff, rate, resize | M |
| streams = sources | `with … on` | jump table, `LEAVE` | `WAIT`, queue | open/close/send | L |
| futures | none (field `waiting \| T \| err`) | – | – | – | 0 |
| async methods | none (by position) | inferred "waits" | tasks, scheduler, fault marks | threads → channel | L |
| wait in `map`/comprehensions | – | desugar to loop prototypes | un-nest 5 natives | – | M |
| context | `@needs`, record default (C') | call-graph fixpoint | hidden args | – | L |
| events, transitions | `on` in `def` | event types | live table, `SEND`, total comparison | – | L |
| `screen`, draw | `on screen->draw()` | "draws" fact | cycle, settled → frame | V3 | M |
| N jobs from a list | `on each` or `map` (decision 2) | M | child tasks | V5 | M |
| debugger, tests | – | – | stack per task | TestHost script, virtual time (`tui::script`) | M |
F2 is unprototyped anywhere and decides how simple F3–F6 are; start the full path there.
Milestone order: V1 → V2 → V3 → V4 (usable release) → V5 (with 8.5) → F0 → F2 prototype → F1, F3, F4, F5 → F6 → F7. Checks: V1 pty "line visible before sleep ends"; V2 virtual-time goldens; V3 frame model as Rust proptest; V4 four programs as goldens; F3 fault in a task, wait in `map` = error.

## Four programs (Q6), summary
Callback form ran in a pty against a 60-line stub of `live` (does not exist yet; `live::start` stood in for `proc::start`). S33 form: design only, does not parse; `tui::screen(inline=true)` and process field `status` are additions to RS §13.3.
- 9.1 spinner over a command: `def wait` (n, out), `step(w, e)` on `e.kind` `'tick'`/`'line'`, `view` → `live::run(wait(), step, view, done, jobs=[j])`. S33: `def spin` with `on turn()`, `with (proc::start(c)? as p, spin() as s, time::every(0.1) as clock, tui::screen(inline=true)? as screen) while p.status == none:` + `on clock->tick()`, `on screen->draw()`.
- 9.2 progress between blocking steps (most common): `live::show([live::bar(…)])` per step, `live::finish`; S33 needs decision 3 (`screen->show` as io).
- 9.3 two parallel bars: state `list<int>`, events with `id`; `log=` callback prints "job n done" above. S33: one name per source → no place for `n` hosts (decision 2).
- 9.4 log tail + selector: `app(menu: prompt::state, lines)`, tick re-reads file, key → `prompt::step`; `prompt.vl` unchanged. S33: `fs::watch`, `on a.lines from old`, `on screen->key(k)`, `on ! e`.
| | callback | S33 |
|---|---|---|
| lines (9.1/9.4) | 14 / 11 | 9 / 7 + `on` lines |
| new concepts | none (`event` record) | `with`, `on`, arms, transitions, draw event, `from` |
| closing on error | `live::run`, all at once | by scope, in order |
| second part, dialog | same `step`/`view` | own block |
| testable | `step`, `view` | `on` lines |

## Reuse of phase 6
`prompt::state/new/step/view/fit` reused unchanged · `upwards drawn wrapped` → Host frame (V3), `prompt::run` shrinks to wait + step + `tty::frame` · `term`, `layout::cut`, `pad` unchanged (`layout` defaults → C' later) · `tty::read_key`, `tty::raw` stay blocking forms · `tty::decode` may add cursor/mode replies as events · `TestHost.keys` → timed script · goldens with `.keys`/pty tests keep the harness, `common/screen.rs` checks frames.

## Risks
Two frame owners until `prompt` moves to `tty::frame` (do both in V3) · held-back partial line (`print('a', end='')` invisible under a frame; `term::ask` must drop/redraw the frame around `read_line`) · children inheriting stdout write through the frame (jobs get pipes; interactive child needs `suspend`) · emoji/East Asian width errors shift the diff by a row · per-line flush cost (terminals only, unmeasured) · Windows: no raw mode, frames without keys only.

## Open decisions (most important first)
| # | question | options | recommendation |
|---|---|---|---|
| 1 | order | **V1–V4 now** · straight to S33 · wait for S33 prototype | V1–V4 (no syntax, reusable; progress and log tail complete; spinner/bars with V5) |
| 2 | N jobs (only the last `with` of an arm runs beside) | `on each h in hosts:` · `map(hosts, h => with …)` + bytecode loops · `proc::pool(cmds)` with `on pool->line(i, t)` | `proc::pool` first, `on each` after v1 |
| 3 | straight-line progress (block without `on` has no cycle) | `screen->show(lines)` as io · every transition draws · only `live::show` | `show` as io (like `out->write`) |
| 4 | floods (L6: render every cycle; 0.6 ms → >1600 ev/s only draws) | write ≤ 16 ms · a cycle takes all waiting events of a source · skip if next event waiting | first always; then "skip while more waiting, ≥ 10/s" — changes L6 wording → user |
| 5 | spinner during a blocking native | freeze · Host thread animates frames · waiting natives | freeze v1; Host thread add-on (waiting natives contradict RS D11) |
| 6 | frame target | **stdout** · stderr · `/dev/tty` if stdout not a terminal | stdout; `/dev/tty` opt-in |
| 7 | frame owner | **Host** · library + `live::print` | Host |
| 8 | signals leave raw/hidden cursor | document · `signal-hook` (`emulate_default_handler`) | `signal-hook` with V3 (also closes phase 6 risk) |
| 9 | stdout flushed per line on terminals | **yes, terminals only** · only `io::flush()` · unbuffered | yes |
| 10 | context default (RS rule 8) | none · **`@needs(t: term = term::out)` for plain records** | with default |
| 11 | waits in native callbacks | **error** · error now, loops later · pinning | error now, loops later (F7) |
| 12 | `live::run` events | **record `event(kind, text, id)`** · str names · callback per kind | record |
| 13 | job when its block/`live::run` ends early | kill (SIGTERM, 1 s, SIGKILL) · leave · wait | kill; `detach=true` later |
| 14 | futures, `async fn` | **neither** · `future<T>` + `await` | neither |

## Sources
Web 2026-12-01: gnulib poll/tty; asciinema macOS tty; Lua 5.4 §4.5; JEP 491; Rich Live; indicatif `ProgressDrawTarget`; Compose CompositionLocal; Ink; Bubble Tea (v2 mode 2026); Ratatui inline + `scrolling-regions`; Mosaic; contour synchronized-output spec; signal-hook; Textual inline. Full URLs in the source file §12. Not verified: macOS, Windows, real terminals (only `pyte`), resize with Host frame, terminals without mode 2026, per-line flush cost. Runs (pty driver, `live` stub, frame model) not kept; rebuild the frame model as V3 proptest and the stub as first `libs/live.vl`.
