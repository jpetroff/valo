# Considerations: concurrency in Rust and what valo takes from it

Source: `.memory/research-rust-concurrency.md`, 2026-12-04 against `19298bb`. Research only; everything **PROPOSAL**; valo syntax marked PROV does not parse. Part I = Rust survey mapped to the VM; Part II = comparison with `reactive-state.md` (RS), `live-output.md` (LO), research review R6 (`.memory/research-reactive-state/reports/06-review.md`).
Plan links: `phase-8-backlog.md` 8.7 (L0), 8.8 (L1), 8.11 (L3). ID warning: integration levels **L0–L3 here** ≠ RS locked L1–L7 ≠ phase-6 milestones L0–L6.

## Key fact
Rust checks thread safety at compile time (`Send`/`Sync`); `Rc` is neither. Every heap `Value` (`Str List Dict Obj Closure`, `vm/src/value.rs`) is `Rc` → **a valo value cannot cross a thread today.** Closures copy captures at creation (D5).

## Five things called "async"
| ability | question | Rust tool |
|---|---|---|
| parallelism | use 8 cores | `std::thread`, `thread::scope`, rayon |
| concurrency of waiting | 10 000 sockets | `async`/`await`, `Future`, tokio/smol |
| communication | hand results between workers | `mpsc`, crossbeam-channel (`select!`, `tick`, `after`), `Mutex`, atomics |
| events | wake on key/file/socket | `mio`, `crossterm`, `notify` (own thread), `signal-hook` |
| coroutines | pause/resume a fn | `Iterator`, `gen` (nightly, RFC 3513), `async` (stackless), `corosensei` (stackful, asm) |

## Rust facts that matter (Part I, condensed)
- `thread::spawn` needs `FnOnce + Send + 'static` → clone context + `move`; dropping `JoinHandle` detaches (work and errors lost; matklad "join your threads"; `#[must_use]` proposal); panics stay inside (`join` → `Err`); 2 MiB stacks (valo VM already runs on a 64 MiB thread for 200 re-entry levels).
- `thread::scope` (1.63): all children joined before return → may borrow (structured). Old `thread::scoped` removed (leak soundness hole).
- `Rc`→`Arc` = atomic counters; cost unmeasured for valo. Erlang alternative: copy plain data (Host already does: "only plain data comes").
- Channels move messages (no races); `recv_timeout` suffices for an event loop with timers; crossbeam `select!` ≈ a block with several `on` arms. `Arc<Mutex<T>>` is anti-functional; valo state changes are transitions (S33).
- rayon `par_iter`/`join`/`scope`: work stealing, CPU-bound only (blocking io starves the pool), closures `Send`.
- `Future::poll` (lazy, `Waker`, `Pin`); `async fn` → enum state machine (zero cost, stackless) → **function colouring** (`map` needs async versions). No executor in std: tokio (work stealing, `spawn` requires `Send`; tasks start immediately; dropped handle detaches; `abort()` at next `.await`; `JoinSet` aborts on drop; `spawn_local`/`LocalSet` for `!Send`; `spawn_blocking` not abortable; `CancellationToken` tree), smol `LocalExecutor`. `select!` losers dropped (cancel safety is an unchecked whole-program property; no async drop). No sound scoped async spawn (without.boats "scoped task trilemma"; `moro` approximates nurseries). Async closures stable since 1.85 (= valo MSRV). `Stream` async counterpart of `Iterator`; `AsyncIterator` unstable.
- Coroutines: stackless (small, needs colouring) vs stackful (suspend anywhere, per-arch). **Lua model fits valo**: interpreted frames are data (`Vec<Frame>`, `Vec<Value>`); suspend = leave the dispatch loop; limit = no yield across a C call without continuation (`lua_yieldk`) ≈ valo `call_value` under `map filter each`, comprehensions, hooks.
- TUI pattern with or without async: all sources → one queue, one loop handles events and draws (Elm architecture; ratatui tutorial: tokio task reading `EventStream` in `select!` + tick).

## VM facts (19298bb)
| fact | consequence |
|---|---|
| all heap values `Rc` | no thread crossing |
| immutable, acyclic, closures copy captures | cloning context = refcount bump; child sees a snapshot |
| `execute` keeps no Rust-local state between instructions | Lua-style coroutines cheap (RS prototype 246 ns resume→run→wait, 400 B/task) |
| callback natives nest `execute` (`MAX_REENTRY` 200) | no suspension inside `map`, `each`, hooks, comprehensions without extra work |
| all effects via `&mut dyn Host` | io can move to threads/async runtime invisibly |
| VM runs on a dedicated thread | main thread free as event pump |
| effects inferred per fn (S22, planned) | compiler can tell pure fns (needed for safe parallelism) |

## What "inheriting Rust's async" can mean
Valo fns are bytecode, not Rust futures → cannot reuse `Pin`/`Waker`/state machines. Three layers:
| layer | reused from Rust | who sees it |
|---|---|---|
| 1 event sources in Host | threads, `mpsc`/crossbeam, `mio`, `crossterm`, `notify`, `signal-hook`, pipes, optional tokio/smol for HTTP/sockets | valo sees events on open objects |
| 2 parallel natives | rayon/scoped threads inside a native on plain data (`proc::all`, `fs::read_all`, parallel sort) | an ordinary blocking call |
| 3 VM as a future (optional) | `Vm::poll` driven by `LocalExecutor`/`LocalSet` (`!Send` ok) | nobody; for embedding and WASM |
Valo builds itself: green tasks (saved stack + frames) + scheduler (Lua/Erlang). More expressive than Rust async for users: no colouring, any fn may wait (except under a native callback), tasks cost hundreds of bytes.

## Integration levels (smallest first)
| level | shape | new deps | VM change | unlocks |
|---|---|---|---|---|
| **L0** | Host threads → mpsc → one VM thread, one task | none | `Host::next_event(timeout)` | spinners, progress, log tail, single-loop TUI (= LO V1–V5) |
| **L1** | Host threads → scheduler → many tasks | none (opt. crossbeam) | tasks, scheduler, `WAIT`/`SPAWN` (RS §13.1) | `with` blocks, servers, child per connection, dialogs |
| **L2** | async runtime drives `Vm::poll` + Host io | tokio (`rt net time`) or smol | `Vm::poll` returns `Pending` when idle | async crates (`reqwest`, `hyper`), WASM page |
| **L3** | N VMs on N threads, `Arc<Program>`, values copied or Arc'd | rayon or scoped threads | `Program` behind `Arc`, deep copy for crossing values, effect-free worker Hosts | `par_map(xs, f)` for pure `f` |
L3 vs LO "`f` cannot run on a thread": true for today's `Rc` closures, not forever — `Proto` immutable (share by `Arc`); closure = Proto + copied captures; copying immutable acyclic values is always safe (Erlang copies messages, refcounts big binaries); S22 tells purity (worker Host refuses effects or compiler rejects impure `f`); pays off only for heavy `f` (copy cost).

## Rust → valo mapping
| Rust | valo (S33 where it exists) | VM |
|---|---|---|
| `thread::spawn` + dropped handle | waiting `with` in tail position of an arm runs beside (S33 5) | `SPAWN` task with copied captures |
| `join`, `.await` | `with` elsewhere waits, yields last value | `WAIT` |
| `thread::scope`, `JoinSet` drop-abort | "parent closes children first" (RS L3) | closing drops child tasks at their waits |
| `mpsc` | open object receiving events (`on conn->line(t)`) | live table + queue |
| `select!` | several `on` arms | scheduler matches event → arm |
| `CancellationToken` tree | the block tree | `LEAVE`: children, then objects in reverse |
| `spawn_blocking` | Host job (`proc::start`, worker thread for a slow native) | Host thread → event |
| `rayon::par_iter` | `proc::all` now; `par_map` for pure fns (L3) later | Host threads / worker VMs |
| `Iterator`, `gen` | lists, comprehensions; lazy = Q-S23 | – |
| `Future<T>` | **none** (LO decision 14): field `waiting \| T \| err` or one-event source | – |

## Answers (Part I, adjusted by Part II)
1. **Coverage**: port runtime pieces, not the surface (`async fn`, `Future`, `.await`, `Pin`, `Send` would import colouring and cancel-safety puzzles). Estimates (judgement): run commands side by side (high → L0 + `proc::all`), spinner/progress/timer/log tail (high → L0), interactive TUI (medium → L1, L0 for simple), socket server per connection (low–medium → L1 + mio or tokio in Host), parallel HTTP (medium → Host threads or L2), CPU-heavy parallel valo (low → **only L3**), shared mutable memory (unwanted, not offered). **L0 + L1 ≈ 85–90 %**; unchanged after Part II (LO's V1–V4 reach the scripting half before any S33 syntax).
2. **Functional fit**: very good — `Iterator`, rayon; good — threads + move + channels, scoped threads; fair — futures as values; poor — async with higher-order fns (colouring), cancel by drop; anti — `Arc<Mutex<T>>`. Take Rust's parallel and event machinery underneath; offer Erlang/Elm semantics on top (isolated tasks, messages as values, pure transitions) — the S33 direction.
3. **TUI**: counter in ratatui + tokio ~20 lines + 5 crates (hand-written loop + `select!`, mutation, `restore()` + panic hook, file watch = another branch + thread + channel) vs S33 ~10 lines (implicit cycle, pure undoable transition, redraw only on change with Host diff, close-block restore, file watch = one header object + one arm). RS §8.2 full app ~75 lines vs several hundred in Rust (estimate). Efficiency: 100 rows 16 µs (0.1 % of 60 Hz); task switch 0.25 µs; real costs are data structures (copy-update beside 10 000 list 24 µs, `==` 18 µs) → `imbl` + pointer-first equality (8.10). Legibility cost: users must learn cycle, `later`, innermost-takes-keys (RS 6), tail-position spawning (RS 5); remedy: "why did this arm run" debugger.
4. **Fire-and-forget vs result**:
| | Rust | valo (S33 + R6) | gap |
|---|---|---|---|
| fire-and-forget | `spawn` + drop: detached, may outlive parent, errors lost, needs token to cancel, no back-pressure, hard to test | tail-position `with` runs beside, bounded by parent block, errors to `on ! e`; context snapshot free | a *computation* cannot be fired off (only a block with a source); N children from a list need `proc::pool` / `on each` (LO 2) |
| result | `JoinHandle.await`, `join`, `scope`, `JoinSet` | `with` elsewhere waits and yields last value; one-shot sources (`http::get`, `time::after`); `waiting \| T \| err` fields; `proc::all` | in an arm waiting ends the run and commits; later values may differ (must be taught) |
| child err | `JoinError` / lost | waiting: `?` works; beside: `serve(c)?` warning (R6 D4) | which `on ! e` gets a beside-child's err |
| cancel | drop/abort at `.await` | close block, at a wait | jobs at block end: LO 13 kill |
  **Recommendation:** A (beside) cheap but always scoped to the nearest `with` (Trio nursery); a process-wide job = explicit object in `main`'s header (`with jobs::pool() as bg:`, PROV). B: values, not futures — B1 `proc::all` now, B2 event + state field for UIs, B3 `par_map` for pure CPU work. Sketches (PROV): beside child per connection with snapshot `let motd = state.status`; `proc::all([`curl -s {u}` for u in urls], limit=4)?`; `on state.query: with http::get(…)? as req: on req->response(r): state->got(r)`; `par_map(texts, t => len(t->words()))` (pure ok; `fs::read` inside rejected).

## Part II: RS/LO decisions against Rust
| # | RS/LO decision | Rust | verdict |
|---|---|---|---|
| 1 | no async runtime; Host threads + mpsc | same pattern with plain threads (ratatui uses tokio, unnecessary for few sources) | confirmed (tokio stays an option inside Host) |
| 2 | `Rc`, single VM thread, only plain data crosses | `!Send` Rc; `spawn_local`/`LocalExecutor` exist for it | confirmed |
| 3 | tasks = saved stack + frames | stackless async needs colouring; stackful needs asm | confirmed, better for valo |
| 4 | parent closes children first | `thread::scope`, `rayon::scope`, `JoinSet`; no sound scoped async spawn | confirmed (nurseries without the trilemma) |
| 5 | cancel only at waits; no `finally`; cleanup in objects | tokio `abort()` at next `.await` | confirmed; no async-drop pain (Host closes in Rust) |
| 6 | runs transactional; io stays | cancel safety unchecked per API | confirmed with caveat: done io not undone ("send then fail" duplicates; R6 D6, send queuing D2) |
| 7 | several `on` arms | `select!` | confirmed; arms not cancelled mid-run |
| 8 | natives block everything (RS 11) | "never block the executor", `spawn_blocking` | contradicted in spirit, defensible (visible commit points; LO 5 accepts frozen spinners; Host jobs = spawn_blocking) |
| 9 | waits in native callbacks rejected | Lua same; sync closure in `Iterator::map` cannot await | confirmed (bytecode loops = Lua continuations) |
| 10 | no futures, no `async fn` | colouring, Pin, Waker, Send | confirmed |
| 11 | `par_map` rejected | rayon, Erlang copying | **contradicted as a permanent answer** → L3 |
| 12 | WASM needs `Vm::run` poll form | `LocalExecutor`/`LocalSet` | confirmed |
| 13 | `later` / bundled changes | n/a (Rust apps mutate in update, draw after = "forbid") | not applicable |
| 14 | bounded queue per source, full queue stops reading | bounded channels give back-pressure | confirmed (sim: 0 ms key delay under flood) |
Count: 10 confirmed (2 with caveat), 1 defensible contradiction (8), 1 contradiction (11), 2 out of scope.

## Gaps the notes did not cover (PROPOSALS)
| gap | proposal |
|---|---|
| CPU parallelism of valo code | L3 `par_map` for S22-pure fns on worker VMs over `Arc<Program>`, args copied; measure copy vs `f` cost first |
| `Rc`→`Arc` cost | micro-benchmark before choosing L3-by-copy vs L3-by-Arc (copy needs no `Value` change) |
| owner of long-lived background work | every job belongs to a block; process-wide = object in `main`'s header, never detached |
| errors of beside-children | child's own `on ! e`, then the parent's (R6 rule 21 "then the opener's, outwards"), stated for children |
| cancelling Host threads | every source thread polls with a timeout or uses `mio` + `Waker` so closing a block ends its threads |
| timers | Host `recv_timeout` with nearest deadline; no thread |
| signals | `signal-hook` (LO 8) feeding the same channel as `os::signals()` |
| HTTP/TLS | blocking client on a Host thread first; tokio in Host (L2) only for many connections |
| lazy streams (Q-S23) | valo already has push (open sources); a pull form is a separate functional feature |

## Where valo's design beats Rust
No colouring · structured lifetimes free (L3 + tail position through calls) · transactional runs · undo/history from immutable versions · deterministic order (one outside event per cycle, internal before external, outer before inner, FIFO per source; R6 rules 22–25) · tests by scripting the Host (`tui::script`, TestHost) · cheap context capture. Rust has: real parallelism (→ L3), io ecosystem (→ Host), zero overhead (irrelevant at human event rates).

## Decisions worth revisiting (PROPOSALS)
| decision | proposal | reason |
|---|---|---|
| LO Q-S24/§4 `par_map` impossible | reopen as L3 for S22-pure fns after Arc-vs-copy benchmark | pure fns over immutable data are safe to parallelise |
| LO 13 jobs at block end | keep kill + rule "every background job has an owning block" | lesson of detached `JoinHandle` |
| R6 D4 / RS 5 tail position through calls | keep; warn on every tail-position call that may spawn, not only `?` | invisible concurrency is the remaining legibility risk |
| RS 11 natives block | keep + Host-side `spawn_blocking` turning slow natives (hashing, big reads) into one-shot sources | escape hatch without colouring |
| LO 11 waits in native callbacks | keep error; prioritise bytecode `map`/`each` once L3 exists | one implementation serves both |
| LO 2 N jobs from a list | `proc::pool` first, then `on each` | matches `JoinSet` |
| RS §13.1 WASM poll form | design `Vm::poll` now | only seam L2 or a browser needs |

## Sources
Rust Book ch. 13, 16.4, 17; Rustonomicon Send/Sync; std `thread::spawn`, `JoinHandle`, `thread::scope`, RFC 3151, `mpsc`, `Future`; async book (Future, executor, structured concurrency, cancellation); RFC 2592; Turon zero-cost futures; Comprehensive Rust state machines; without.boats scoped task trilemma; Wuyts tree-structured concurrency, async cancellation; `moro`; Rust 1.85 release; Nystrom "What color is your function"; Ronacher "Threads beat async/await"; Oxide RFD 400; LWN async cancellation; tokio task/JoinHandle/JoinSet/LocalSet/shutdown (Context7); async-executor/smol LocalExecutor; rayon join/scope (Context7); crossbeam-channel; RFC 3513 gen blocks, edition 2024 `gen`; generalized coroutines notes; corosensei; Lua 5.4 §4.5; Erlang efficiency guide (message copying); `imbl`; ratatui async tutorials and rendering. Full URLs in the source file. Evidence mostly search summaries (s); Context7 docs (d) for tokio and rayon.
