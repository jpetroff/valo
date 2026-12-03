# Considerations: live output (spinners, progress, parallel bars, log tail + selector)

Status: L5 of `plan-stage-6.md`, 2026-12-01. Research only, no code changed. **Everything here is a PROPOSAL**, except what it quotes from S33/S35 (§1).
Read together with `considerations-reactive-state.md` (below: *RS*; "RS §13" is its §13). Facts and runs: working tree of 2026-12-01 (1cac238 + L1–L4, not committed).

Evidence marks: **run** = valo in a Python pty, screen checked with the emulator `pyte` · **sim** = Python model · **code** = file:line · **web** = §12 · **design** = not tested.
Sizes: S up to 200 lines, M up to 800, L more, with tests; guesses. Keys in pty runs stood in for the missing timer: Python sent Ctrl+T every 100 ms.

## 1. Result in one page
1. **Callbacks are enough for all four programs.** Spinner, progress bar, two bars and log tail + selector run today as plain valo, if a timer can wake the loop (run, §9).
2. **Four runtime pieces are missing**, in this order: output that is flushed, a wait with a timeout, a frame kept by the Host, processes that run beside the program.
3. **`print` is the first problem.** Output is buffered until the end: 3 steps of 0.5 s all appear at 1.5 s (run; `host.rs:108-112`). Live output cannot start before that is fixed.
4. **The frame belongs into the Host** (`tty::frame(lines)`), not into valo. Only the Host sees every `print`, so only it can put text above the frame and leave the cursor below it after a crash.
   A model of it (line diff, print above, held-back partial lines) passed 2000 random histories (sim).
5. **Two bars need no tasks.** They need jobs of the Host (processes) and one wait for all. `Value` is `Rc` (`value.rs:92-110`), so valo code never runs on a second thread; plain data may cross.
6. **S33 adds structure, not abilities**, for these four programs: scopes, closing, context, reactions to state. It becomes necessary for servers, dialogs and one live part per connection.
7. **Coroutines stop at natives.** `map`, `filter`, `reduce`, `flat_map`, `each`, `replace`, `tty::raw` and hooks nest the dispatch loop. Comprehensions *are* `map` (`desugar.rs:273-279`), so a wait in one hits the same wall.
8. **Recommendation:** minimal path V1–V4 first (§7). Nothing of it is thrown away by S33 except the driver loop (about 30 lines of valo).

Locked and used here: L1–L7 of RS §1 and S33 1–7; S35 4 and 7. Where a locked point makes live output hard, it is an open decision (§11, 2–4), not changed.

## 2. What works today (no new primitive)

| Wanted | Today | Evidence |
|---|---|---|
| Progress bar between blocking steps | `print('\r…', end='')` shows nothing until exit; flush it with `tty::raw(() => ok(()))`, which needs a terminal as input | run |
| The same, also in `x=$(valo run …)` | `fs::write('/dev/tty', text)`: not buffered, shown, not captured. Linux/macOS only | run |
| stderr | `fs::write('/dev/stderr', text)` works if it is a terminal. If it is a file, it is truncated (the native is `std::fs::write`) | run / code |
| Mixing both | wrong order: `print('first')` then `fs::write('/dev/tty', …)` shows the second first | run |
| Clock, sleep | `fs::read('/proc/uptime')`, 10 ms steps, Linux; busy waiting (100 % CPU) | run |
| Spinner, redraw on resize, log tail, timeout, debounce | not possible: `tty::read_key` waits forever | code `tty.rs:326` |
| Two things at once | not possible; there are no processes either (S23 is not implemented) | code |
| `with`, `on`, `@needs` | do not parse: E0101, E0410, E0803 | run |

Traps found, for every design:

| Trap | Evidence | Consequence |
|---|---|---|
| `print` in a callback while a frame is up: the text is overwritten, frames pile up | run | print above the frame (§6) |
| A runtime error in a frame: the trace is written over the last frame line (`three` was lost) | run | the Host must end the frame before it writes errors |
| Raw mode + work of 1.5 s: Ctrl+C does nothing (`ISIG` off, nobody reads) | run | no raw mode for output without keys; long work goes into jobs |
| No raw mode: typed keys and `^C` are echoed into the frame | run | switch off `ECHO` only, keep `ISIG` ("quiet") |
| … and Ctrl+C kills the program with the cursor hidden | run | do not hide it, or handle signals (decision 8) |
| A thread blocked in `read` takes one byte from the next reader (child got `bc` of `abc`) | run (Python) | reader threads must be cancellable (§3) |

## 3. Event sources (question 1)

| Option | Keys | Timer | Others | Cost |
|---|---|---|---|---|
| A `VMIN=0 VTIME=n` | yes | 100 ms steps | no | nothing new; 10 wake-ups/s = 8 ms CPU per 2 s (run) |
| B `rustix::event::poll` | Linux, BSD | 1 ms | pipes of children, sockets | feature `event`, safe fn (`rustix-1.1.6/src/event/poll.rs:45`) |
| B' `select` | also macOS | 1 ms | same | `unsafe fn` (`select.rs:118`), forbidden here (`Cargo.toml:54`) |
| C threads + one `mpsc` channel | yes | `recv_timeout` | all, all systems | reader must stop in time, see above |
| D `mio`/`polling` | not macOS ttys by kqueue | yes | sockets, children | a dependency; needed only for many sockets |

macOS: `poll` does not work on ttys (10.15, [1]), asciinema works around a kqueue bug with helper threads and `select` [2]. Not verified here on a Mac.

**Recommendation**
- *Minimal path:* B on Linux/BSD, A on macOS. Same API, the timer is only coarser there. No thread.
- *Full path:* C (RS §13.1 has the same). The key thread loops with `VTIME=1` and a stop flag, so it ends within 100 ms. It reads only while a wait is open.
- Resize is **no source**: compare `tty::size()` at each wake-up, and wake up at least every 250 ms while a frame is up (one ioctl). No signal handler.
- Child process: one thread per pipe, lines as `String`. File: `fs::watch` (notify, RS §13.1); in the minimal path read again at a tick. A log of 10 MB costs 9 ms per read + `lines()` (run), so up to a few MB
  polling is fine; then `fs::read_from(path, offset)`.
- Values never cross threads. Callbacks always run on the VM thread, between events.

```
trait Host  (additions)
  now() -> Duration                          monotonic; TestHost: virtual, so tests with timers take no time
  next_event(timeout) -> Event | Timeout     Key(name) | Resize | Line(id, text) | Exit(id, status) | … : plain data
  frame(&[String])                           §6
  spawn(argv) -> id, kill(id)                V5
TestHost: script = [(ms, event)]. DapHost: no terminal; timers and jobs work.
```
`tty::wait_key(ms) -> str | none ! err` (none = time is over) and `time::sleep` are thin natives over `next_event`. Its type fits today's checker: `match tty::wait_key(100)?:` with a `none` arm runs (run, with a stub).

Nothing is lost while another source is handled: each has its own queue in the Host, and they take turns (RS §5.3, simulated there).

## 4. Futures, streams, coroutines (question 2)
**A coroutine is a saved pair `stack` + `frames`** (RS §13.1 prototype: resume → run → wait 246 ns, 400 B). `execute` (`vm.rs:408`) keeps no state of its own in Rust locals between instructions,
so it can be left and entered again. `call_value` (`vm.rs:1147`) breaks this: it calls `execute` inside a native's Rust frame (`reentry_depth`, `vm.rs:276`).

| Native that calls back | Where | When a wait happens inside |
|---|---|---|
| `map filter reduce flat_map each`, comprehensions | `builtins.rs:993-1061` | first version: error. Later: bytecode loops, then it just works |
| `s->replace(p, f)`, `\/` | `text.rs:401` | error, for good (a text function has no reason to wait) |
| hooks `str`, `len`, operators of a `def` | `vm.rs:1187, 1217` | error, for good (`print`, `==`-like syntax must not wait) |
| `tty::raw(f)` | `builtins.rs:1229` | error; `with tui::screen()` is the waiting form (§5) |

| Option for the first row | Note |
|---|---|
| **a) reject** at run time (`reentry_depth > 0` at `WAIT`, the name from `native_marks`), at compile time where the callback is a lambda with a visible `with` | S. Lua does the same: yield across a C call is an error, except where the C function gave a continuation [3] |
| **b) bytecode loops**: the five natives become hand-made prototypes whose loop state is in registers | M. 83 ns per element native, 105 as comprehension, **256 as valo loop with `any`**, 1500 with `list<int>` (types are checked again at each turn) (run). So: no valo source, but raw bytecode without checks |
| c) resumable natives (`enum State` per native) | M–L, Rust-side state machines for the same result |
| d) pin: the wait nests the scheduler and blocks other tasks | what JVM virtual threads do at native frames [4]. Rejected: freezes the frame, and blocks can end only in reverse order |

**Recommendation:** a, then b when someone needs `hosts |> map(h => with …)`. Precedent in valo: `?` in a comprehension is already E0208, for the same reason (hidden function).

**Futures and streams as values: no.** An open source *is* the stream (`on p->line(t)`); one answer is a state field `waiting | T | err` (RS §6) or a source that closes after one event (RS §13.3).
A future value would need `await` (= a second kind of wait), cancellation by dropping, and types `future<T>` that leak into every signature.
- **Q-S23** (lazy lines): not needed for live output. `io::lines()` / `fs::watch` + `read_from` cover logs. A pull iterator is a separate topic.
- **Q-S24** (many hosts): not `par_map(xs, f)`, as `f` cannot run on a thread. `proc::all(cmds, limit=4) -> list<out ! err>` is one blocking native in which the *Host* runs processes side by side; live form: §9.3.

## 5. Async methods, cancelling, `?`, the terminal (question 3)

| | A `async fn` / `await` | **B by position (S33 5)** | C all natives may suspend |
|---|---|---|---|
| Marker | on every function up to the top | none; only `with … on` waits | none, anywhere |
| `map(xs, f)` with an async `f` | `map` needs a second version | error / bytecode loop | works only with b) everywhere |
| What can change while I look? | at `await` | at a waiting `with` | at any io call |
| Fits S22 (no marker), D11 of RS | no | **yes** | no (D11: natives block) |

**Recommendation: B**, as S33 5 says. Consequence to accept: a blocking native or a calculation stops every spinner of the program, also with S33. Rich and indicatif hide this with a thread that
draws [5][6]. The same is possible in the Host, because frames are strings: `tty::frame(lines, spin=…)` animated by a Host thread (decision 5).

- **Cancelling** = closing a block: children first, then objects in reverse (L3, RS §2). The task's frames and registers are dropped; no valo code runs in them, so there is nothing like `finally`, and cleanup belongs to objects.
- A task is only ever dropped at a wait, and waits never have a native below them (§4). So no Rust frame is skipped, and `tty::raw` always reaches its `leave_raw`.
- **`?`** in an arm ends the run (RS §2), in the block's own lines it closes the block and leaves the function: `LEAVE` before `RETURN` (RS §13.1).
- **Terminal.** Two owners must not meet: `with tui::screen()` and `tty::raw` share the one Host state `saved`. Rule: opening a screen inside `tty::raw`, or `read_key` while a screen is open, is an err.
  Restore stays in the Host (`Drop for StdHost`, `host.rs`), so faults, panics and dropped tasks are covered; signals are not (decision 8).
- `prompt::select` inside an arm blocks everything (allowed, D11). A waiting selector is a block around the *same* `prompt::state`, `step`, `view` (§9.4).

## 6. Context and drawing (questions 4, 5)

### 6.1 How `term`/`screen` reaches nested functions
Today: `prompt.vl` has 9 parameters `t: term`, about 28 lines mention `t` as an argument; `layout` takes `border`, `mark`, `width` from the global `term::out` (5 places), so `mark=` is repeated (`prompt.vl:165`).
`term::out` also never sees a resize.

| | Transport | Resize | Test | Simple script `print(layout::box('x'))` |
|---|---|---|---|---|
| A parameter `t` | every signature and call | yes (`term::detect()` again) | `view(s, term(width=40))` | unchanged |
| B global `term::out` (today) | none | no | environment only | unchanged |
| **C `@needs(t: term)`** (RS §3.4) | one line where used | no for a plain record; **yes** for `@needs(screen.term: term)` | `with term(width=40) as t: …` | **does not compile** (RS §3.4 rule 8: no defaults) |
| **C' `@needs(t: term = term::out)`** | one line where used | as C | as C | unchanged |

**Recommendation:** now A for `view` functions and B for defaults, as built. With S33: C' for libraries such as `layout`, `@needs(screen.term: term)` inside live programs. C' changes RS rule 8 (a proposal): a default only for
plain records, evaluated where the need is declared. Compose has defaults for its context [7] (the official example; nothing found on when they hurt).
A library cannot put its context into your callback (RS rule 5), so `live::run(…, view)` passes `t` to `view` as a parameter: `view: (S, term) -> list<str>`. That is already the form of `prompt::view`.

### 6.2 Who keeps the frame

| | valo library (as `prompt.vl`) | **Host: `tty::frame(lines)`** |
|---|---|---|
| Previous lines | threaded through the loop; a plain callback cannot keep them (values do not change, captures are copies) | in the Host |
| `print` of other code | corrupts (run) | goes above (sim) |
| Crash, `?` out of the loop | trace overwrites the last line (run) | Host ends the frame first |
| Diff | valo: 0.6 ms for 24 styled lines with `layout::cut` (run, release) | Rust |
| Not a terminal | library decides | Host ignores it; the caller prints the result |

`tty::frame(lines: list<str>) -> ()`: the lines at the bottom of the output; a new call replaces them, `[]` removes them. Final text = `tty::frame([])` + `print`. Works outside of raw mode. One frame per program.
S33's `screen->put` fills a buffer that ends in the same call, so this is the base of both paths.

| Point | Proposal | Evidence |
|---|---|---|
| Diff | by line; same number of lines → only changed lines, else all. 20 rows, one changes: 37 bytes instead of 1490 | sim. Ink has the same as an option [8] |
| Print above | `erase + text + frame` in one write. Text after the last `\n` is held back until its `\n`, until `frame([])`, or a read | sim, 2000 random histories: scrollback + frame as expected, also with wrapped text and frames higher than the window |
| | Prior art: Rich redirects stdout, Ink patches the console, Bubble Tea `Println`, Ratatui `insert_before`, indicatif `println`/`suspend`, Mosaic `StaticEffect` | web [5][6][8][9][10][11] |
| Synchronized output | always write `ESC[?2026h … l` around a frame, without asking | web: asking needs `CSI ? 2026 $ p` and its answer, which arrives as key `unknown` today. Unknown private modes are ignored by terminals (not tested by us). Supported by most; not VTE/GNOME Terminal in the list [12] |
| Inline or alternate screen | inline only in v1; alternate later as `tui::screen(full=true)` | all libraries above default to inline, Ratatui to full. Scrollback stays |
| Higher than the window | keep `rows - 1` lines, last one `… n more` (Rich: `ellipsis` [5]) | sim for the cut |
| Width | the Host cuts to `columns - 1` and closes styles | design; `layout::cut` does it in valo today |
| Resize | move `wrapped`/`upwards` of `prompt.vl` to Rust (rows that terminals wrap anew) | code `prompt.vl`; not simulated for the Host model |
| Rate | at most one write per 16 ms, the last frame always written. Defaults elsewhere: Rich 4/s, indicatif 20/s, Ink 30/s, Bubble Tea 60/s | web [5][6][8][9] |
| Not a terminal, `TERM=dumb` | nothing is drawn; `print`s appear as lines; the caller prints the end state | Rich and Ink show the last frame, indicatif nothing [5][6][8] |
| Cursor | hide only in raw mode (restored there today) | run (Ctrl+C leaves it hidden otherwise) |
| stdout or stderr | stdout as today; `$(…)` gets no frame. indicatif defaults to stderr [6] | decision 6 |

## 7. Minimal path: smallest set of runtime additions

| | Addition | Layer, size | Enables |
|---|---|---|---|
| V1 | Flush: after `\n` if stdout is a terminal, before any wait; `io::flush()`. `time::now() -> float`, `time::sleep(s)` (`Host::now`) | VM S, Host S | progress bar by `\r`, visible logs, durations |
| V2 | `tty::wait_key(ms) -> str \| none ! err`, `Host::next_event`; "quiet" mode (no `ECHO`) | Host M, VM S | spinner while waiting for keys, resize, debounce, log tail + selector |
| V3 | `tty::frame(lines)` in the Host; errors end the frame first | Host M, VM S | print above, two bars (data from anywhere), safe crashes, line diff |
| V4 | `libs/live.vl`: `run`, `show`, `finish`, `bar`, `spinner` (pure `view`/`step` as in `prompt`) | libs M | the callback style of §9 |
| V5 | `proc::start(argv)`, lines and exit as events, `live::run(jobs=…)`, `proc::all` | Host M, VM M | spinner over a command, parallel bars, Q-S24 |

V1–V4 have no language, compiler or bytecode change. Without V5 a spinner can only turn while the program waits for keys or time.
After V2, `prompt.vl` can redraw on resize: replace `read_key` by `wait_key(250)` and treat `none` as "draw again if the size changed". Its step and view stay.

What the minimal path cannot do: one live part per connection, a dialog beside running work, reactions to state, closing in the right order by scope, `serve` inside an arm. A program with many features becomes one
big state and one big `step`. That is the Elm style (Bubble Tea, Ratatui's TEA: `web/w2-tui-effects.md` §5), usable for hundreds of lines.

## 8. Full path: S33 on top

```
 V1 flush, clock ─► V2 next_event ─► V3 frame ─► V4 live.vl ─► V5 jobs        (minimal path)
                         │              │                          │
 F0 union check, dropped values, try_each (RS §10 order 0)         │
 F1 `with` without arms ─► F2 call-graph facts, @needs ─► F3 tasks, arms, WAIT ─► F4 `on` in def, marks
                                                              ▲              └─► F5 screen, draw ─► F6 children, proc/net
                                                              └── uses next_event, jobs             └─► F7 bytecode loops, `on each`
```

| Needed | Language | Compiler | VM | Host | libs | Size | After |
|---|---|---|---|---|---|---|---|
| Flush, clock, `wait_key` | – | headers | natives | `now`, `next_event` | – | S+M | – |
| Frame | – | header | native | state, diff, rate, resize | – | M | V1 |
| Streams (= sources) | `with … on` | jump table, `LEAVE` | `WAIT`, queue | `open/close/send` | – | L (RS §13.1) | F1 |
| Futures | none (field `waiting \| T \| err`) | – | – | – | – | 0 | – |
| Async methods | none (by position) | inferred fact "waits" | tasks, scheduler, marks for faults | threads → channel | – | L | F2 |
| Waiting in `map`, comprehensions | – | `desugar` to loop prototypes | remove nesting for 5 natives | – | – | M | F3 |
| Context | `@needs`, default for records (C') | call-graph fixpoint, fill by name | hidden arguments | – | `layout`, `live` | L | F1 |
| Events, transitions | `on` in `def` | types of events | live table, `SEND`, total comparison | – | – | L | F3 |
| `screen`, draw event | `on screen->draw()` | "draws" fact | cycle, settled → frame | V3 | `tui` std module | M | F4, V3 |
| N jobs from a list | `on each` or `map` (decision 2) | M | child tasks per element | V5 | – | M | F6 |
| Debugger, tests | – | – | one stack per task | `TestHost` script, virtual time | `tui::script` | M | F3 |

F2 (call-graph facts) is the part nobody has prototyped (RS §10) and decides how simple F3–F6 are. Start the full path there.

## 9. The four programs (question 6)
Callback form: **checked and run** in a pty against a 60-line stub of `live` (valo): timer = Ctrl+T, a job's line = key `1`/`2`, frame = escape codes, `live::start('a')` instead of `proc::start(argv)`.
`live::*` and `proc::*` **do not exist yet**. S33 form: **no part of it exists**, it does not parse (run); `tui::screen(inline=true)` and the field `status` of a process are additions to RS §13.3.

### 9.1 Spinner over a command
```
# callback                                                      # run
import live
import term
let marks = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏' \ 1
def wait as
    n: int = 0
    out: str | none = none
fn step(w: wait, e: live::event) -> wait
    match e.kind:
        'tick' ~> wait(**w, n=w.n + 1)
        'line' ~> wait(**w, out=e.text)
        _ ~> w
fn view(w: wait, t: term) -> list<str> = [t->cyan(marks[w.n % len(marks)]) + ' working']
let j = live::start('a')?
let w = live::run(wait(), step, view, w => w.out != none, jobs=[j])?

# S33                                                           # design
def spin as
    n: int = 0
    on turn() = spin(n=self.n + 1)
pub fn run(c: list<str>) -> int ! err
    with (proc::start(c)? as p, spin() as s, time::every(0.1) as clock,
          tui::screen(inline=true)? as screen) while p.status == none:
        on clock->tick(): s->turn()
        on screen->draw(): screen->put(marks[s.n % len(marks)] + ' working')
        ok(p.status)
```
### 9.2 Progress bar between blocking steps (the most common case)
```
# callback                                                      # run; today: flush by tty::raw(() => ok(())) or /dev/tty
fn one(i: int) -> ()
    live::show([live::bar(files[i], i, len(files))])
    work(files[i])                                # may print: goes above the frame (V3)
each(range(len(files)), one)
live::finish([live::bar('all', 4, 4)])

# S33                                                           # design; needs decision 3
with tui::screen(inline=true)? as screen:         # no arms: runs once, closes
    each(range(len(files)), i => one(i, screen))  # in it screen->show([...]): io like out->write, no transition, no draw event
```
`live(f)` that hands `show` to its callback also checks and runs (`f: ((list<str>) -> ()) -> T ! err`), but with the frame in the Host it gives nothing over `live::show`.
### 9.3 Two parallel bars
```
# callback                                                      # run
fn step(got: list<int>, e: live::event) -> list<int> =
    [got[i] + (if e.kind == 'line' and e.id == i + 1 then 1 else 0) for i in range(len(got))]
fn view(got: list<int>, t: term) -> list<str> = [live::bar('job {i + 1}', got[i], 3) for i in range(len(got))]
fn news(a: list<int>, b: list<int>) -> list<str> =
    ['job {i + 1} done' for i in range(len(b)) if b[i] == 3 and a[i] < 3]
let jobs = [live::start('a')?, live::start('b')?]      # `?` in a comprehension is E0208
print(live::run([0, 0], step, view, g => g == [3, 3], jobs=jobs, log=news)?)

# S33                                                           # design
with (proc::start(a)? as one, proc::start(b)? as two, bars() as bs,
      tui::screen(inline=true)? as screen) while one.status == none or two.status == none:
    on one->line(_): bs->add(0)
    on two->line(_): bs->add(1)
    on one->exit(_): print('job 1 done')               # above the frame
    on screen->draw(): view(bs.got, screen.term) |> each(l => screen->put(l))
```
With `n` hosts the callback form stays the same. The S33 form has no place to write it: one name per source (decision 2).
### 9.4 Log tail + selector
```
# callback                                                      # run; prompt.vl unchanged
def app as
    menu: prompt::state
    lines: list<str> = []
fn step(a: app, e: live::event) -> app
    match e.kind:
        'tick' ~> app(**a, lines=or_else(fs::read('log.txt'), '')->lines())
        'key' ~> app(**a, menu=prompt::step(a.menu, e.text))
        _ ~> a
fn view(a: app, t: term) -> list<str> = prompt::view(a.menu, t)
let menu = prompt::new('Level?', ['all', 'warn', 'error'])
let a = live::run(app(menu=menu), step, view, a => a.menu.done != '', log=(a, b) => b.lines[len(a.lines):])?

# S33                                                           # design
with (fs::watch('log.txt') as file, app(menu=menu) as a,      # app with: on load(t: str) = … ; on key(k: str) = …
      tui::screen(inline=true)? as screen) while a.menu.done == '':
    on file->change(_, _): a->load(fs::read('log.txt')?)
    on a.lines from old: a.lines[len(old):] |> each(print)     # print goes above the frame
    on screen->key(k): a->key(k)
    on screen->draw(): prompt::view(a.menu, screen.term) |> each(l => screen->put(l))
    on ! e: print(e)
```

| | Callback | S33 |
|---|---|---|
| Lines (9.1 / 9.4) | 14 / 11 | 9 / 7 and the `on` lines of `app` |
| New concepts | none (`event` record) | `with`, `on`, arms, transitions, draw event, `from` |
| Source closed on error | by `live::run`, all at once | by scope, in order |
| Second part, dialog | into the same `step` and `view` | own block |
| Pure and testable with key lists | `step`, `view` | `on` lines, drawing in a block without `on` |

## 10. What L1–L4 give, and what must change

| Piece | Live output |
|---|---|
| `prompt::state/new/step/view/fit` | reused unchanged in both styles (run, 9.4) |
| `upwards`, `drawn`, `wrapped` in `prompt.vl` | become the Host's frame (V3); then `prompt::run` shrinks to wait + step + `tty::frame` |
| `term` (record, `detect`, styles), `layout::cut`, `pad` | unchanged; `layout` defaults from `term::out` → C' later |
| `tty::read_key`, `tty::raw` | stay as the blocking form; `wait_key(ms)` and `with tui::screen()` beside them, on the same Host calls |
| `tty::decode` | add the answers `CSI … R` (cursor) and `CSI ? … $ y` (mode) as own events instead of `unknown` (only if ever asked) |
| `TestHost.keys` | becomes a script with times; `prompt` tests keep working with time 0 |
| goldens with `.keys`/pty tests | same harness; `common/screen.rs` checks the frame |

**Milestones in order:** V1 → V2 → V3 → V4 (a usable release) → V5 (with S23/M14) → F0 → F2 prototype on paper and in code → F1, F3, F4, F5 → F6 → F7.
Checks per step: V1 pty test "line visible before the sleep ends"; V2 virtual-time goldens; V3 the Python property test of §6 as a Rust proptest; V4 the four programs as goldens; F3 fault in a task, wait in `map` is an error.

### Risks
- **Two frame owners** (Host frame, `prompt`'s own codes) until `prompt` is moved to `tty::frame`. Do both in V3.
- **Held-back partial line**: `print('a', end='')` shows nothing while a frame is up. `term::ask` in a frame: the Host must drop the frame before `read_line`, then draw it again.
- **Programs started beside** (`proc` with inherited stdout) write through the frame. Jobs get pipes; an interactive child needs `suspend`.
- **Emoji, East Asian width**: a wrong width makes a line wrap and the diff wrong by one row. `columns - 1` helps only by one.
- **Flush per line** costs speed for programs that print a lot to a terminal. Only there; pipes stay buffered. Not measured.
- **Windows**: no raw mode today (S35), so frames without keys only.

## 11. Open decisions (most important first)

| # | Question | Options | Recommendation |
|---|---|---|---|
| 1 | **Order**: minimal path before S33? | **V1–V4 now** · straight to S33 · nothing until S33 is prototyped | V1–V4: no syntax, all reusable, two of the four programs are complete with them (progress, log tail); spinner and bars over commands with V5 |
| 2 | **L3/S33 5 and N jobs**: only *the last* `with` of an arm runs beside, so `hosts` jobs cannot be started from a list | `on each h in hosts:` (reserved, RS §10) · `map(hosts, h => with …)` with bytecode loops · jobs in one Host object `proc::pool(cmds)` with `on pool->line(i, t)` | `proc::pool` first (no language), `on each` after v1 |
| 3 | **L1 and straight-line progress**: a block without `on` runs once and has no cycle, so nothing would ever be drawn in it (RS §4.2: one frame, for tests) | `screen->show(lines)` as io, not a transition · every transition in such a block draws · no progress in `with`, only `live::show` | `show` as io: same kind as `out->write`, breaks no rule |
| 4 | **L6 and floods**: "rendering runs on every change cycle". 24 styled lines cost 0.6 ms (run), so over about 1600 events/s the program only draws | draw each cycle, *write* at most every 16 ms · a cycle takes all waiting events of one source · skip drawing if the next event is already there | first one always; then "skip while more is waiting, but at least 10/s". The second half changes the wording of L6, so it is yours |
| 5 | Spinner during a blocking native or calculation | it freezes · a Host thread animates a list of frames · blocking natives become waiting | freeze in v1; the Host thread is an add-on (strings only). Waiting natives contradict RS decision 11 |
| 6 | Where frames go | **stdout** · stderr · `/dev/tty` if stdout is no terminal | stdout, then `/dev/tty` as opt-in: `x=$(…)` would show prompts and bars (run by `fs::write`) |
| 7 | Frame in the Host or in valo? | **Host `tty::frame`** · library only, with `live::print` for text above | Host: the only way that foreign `print`s and crashes are safe |
| 8 | Signals: SIGTERM/SIGINT leave raw mode or a hidden cursor | document (today) · crate `signal-hook` (safe API, `emulate_default_handler` [13]) | add it with V3; solves the open risk of `plan-stage-6.md` too |
| 9 | Is stdout flushed per line on a terminal? | **yes, only on terminals** · only `io::flush()` · never buffered | yes; today a slow script shows nothing until it ends |
| 10 | Context default (RS §3.4 rule 8) | no defaults · **`@needs(t: term = term::out)` for plain records** | with default, else `print(layout::box('x'))` stops compiling |
| 11 | Waits in callbacks of natives | **error** · error now, loops later (F7) · pinning | error now, loops later |
| 12 | `live::run` events | **record `event(kind, text, id)`** · str names, as keys · one callback per kind | record; ids are weakly typed, accepted |
| 13 | What happens to a job when its block or `live::run` ends early | kill (SIGTERM, 1 s, SIGKILL) · leave running · wait | kill; `detach=true` later |
| 14 | Futures as values, `async fn` | **neither** · `future<T>` + `await` | neither (§4, §5) |

## 12. Sources and runs
Web, read 2026-12-01 (d = documentation via Context7, s = only a search summary, f = page fetched, read by a summarising tool):
[1] gnulib patch, `poll` and ttys https://lists.gnu.org/r/bug-gnulib/2022-12/msg00006.html (f) · [2] asciinema macOS tty https://docs.rs/crate/asciinema/3.2.0/source/src/tty/macos.rs (f) ·
[3] Lua 5.4 §4.5 https://www.lua.org/manual/5.4/manual.html (f) · [4] JEP 491 https://openjdk.org/jeps/491 (s) · [5] Rich Live https://github.com/textualize/rich/blob/main/docs/source/live.rst (d), `live.py` (f) ·
[6] indicatif https://docs.rs/indicatif/latest/indicatif/struct.ProgressDrawTarget.html (d; hidden without a terminal, stderr, 20 Hz, `println`, `suspend`; the ticking thread is from memory, not read) · [7] Compose https://developer.android.com/develop/ui/compose/compositionlocal (s) ·
[8] Ink https://github.com/vadimdemedes/ink/blob/master/readme.md (d) · [9] Bubble Tea https://pkg.go.dev/github.com/charmbracelet/bubbletea (d) and v2 uses mode 2026 https://charm.land/blog/v2/ (s) ·
[10] Ratatui inline https://ratatui.rs/examples/apps/inline (d: worker threads + `mpsc`, the shape of option C) and `scrolling-regions` https://ratatui.rs/highlights/v029 (d: `insert_before` flickered before) ·
[11] Mosaic https://github.com/JakeWharton/mosaic/releases (s) · [12] mode 2026 https://github.com/contour-terminal/vt-extensions/blob/master/synchronized-output.md (f) · [13] signal-hook https://github.com/vorner/signal-hook (d).
Textual inline https://textual.textualize.io/blog/2024/04/20/behind-the-curtain-of-inline-terminal-applications/ (s). Textual, Ratatui TEA, Mosaic README, Céu, Trio: `research-reactive-state/web/w2`, `w8`.

Not verified: macOS and Windows; real terminals (only `pyte`); resize with a Host frame; terminals that do not know mode 2026; cost of flushing per line; everything marked design.
The runs (pty driver, stub of `live`, Host frame model, timings) were in a session scratch folder and are not kept. The two worth rebuilding: the frame model as a proptest (V3) and the stub as the first `libs/live.vl` (V4).
