# Phase 10 — Stateful execution: `@state`, loops, frames, `defer`, `on`

Status: **in progress** (10.0–10.6 done 2026-12-06). Rules: `decisions.md` **S38** (Round 15; supersedes S33 2 and 5, §4). Code comments
cite `(S38)` or the step (`(10.2)`). Was `considerations/stateful-execution.md`; the step log is §5.5, the design §1–§4 and §6–§8 below.
Marks: **U** user (all 13 questions answered 2026-12-06, §8), **D** agent default. Each step: goldens first, then code, `make ci`.
Input: the user's brief of 2026-12-06 (`@state(keep=X)`, `state.current/previous/stack`, frames with a deferred stack, flush, timed
defers, hidden changed flags, `on a, b if g:`, stacked `on` lines, the loop flowchart) and the Q&A of the same day. Background: S33
(`decisions.md`), the archived `considerations/reactive-state.md` and `research-reactive-state/web/w1…w9` (branch
`isolate-consideration-docs`), `considerations/live-output.md`, `phase-9-concurrency.md`.

**Words.** **state** — a value of a `@state` type: `current` plus up to `keep` older values · **open state** — a state bound by
`with … as s`, living in the loop's table · **loop** — the runtime of one `with` block · **frame** = **tick** — one pass of the loop (U:
"frame = loop tick"; there is no `frame` object) · **stack** — the loop's list of deferred work, resolved at the end of every frame ·
**change** — one `set`/`immediate_set` call, applied at the end of the frame. Rust names must avoid `Frame` (the VM call frame,
`vm.rs:106`) and the live-output "frame" (one drawing): `Loop`, `Tick`.

---

## 1. Gaps in the brief and where they are closed
| # | gap | closed by |
|---|---|---|
| G1 | the flowchart loops back at once → busy spin; no end condition | §3.4 wake/sleep/end rules |
| G2 | writes while the body runs; lost updates (`n + 1` twice) | §3.3: every change is deferred; `set` arguments evaluated when applied |
| G3 | `flush` signalled by new input runs after older work | §3.5: body runs first, stack last; `immediate_set` in an `on` block drops the stack before it runs |
| G4 | equal events change nothing; bursts merge | §3.8: event fields are pulses; one input event per frame, never dropped |
| G5 | `on` inside `if` misses changes | §3.6: `on` only directly in a `with` body |
| G6 | nested `with` identity; sources known only later (port typed by the user) | §3.9: nested `with` = child loop mounted when reached, `key=` reopens |
| G7 | history per change or per frame; flags vs `previous` | §3.4: one apply per frame → one history entry per frame; `on s.x` ⇔ `s.current.x` ≠ `s.previous.x` |
| G8 | "async coroutines" in a valo without `async` | §3.8: none; tasks + `defer(when=t)` |
| G9 | errors in deferred work, hook, body | §3.7: end the `with` with the `err` (v1) |
| G10 | `.current` vs S30 "`.` is data only" | §3.2: constant for the whole frame |
| G11 | `set` outside a loop in a language without mutation | §3.2: returns a new state value |
| G12 | handles escaping the loop or entering a task | §3.7: runtime errors; handles hold only an id |

---

## 2. Prior art (what each does, what valo takes)
| system | mechanism | valo takes |
|---|---|---|
| **Verilog** non-blocking `<=`, delta cycles | reads see old values; writes applied together after the step | the frame sees one frozen state; all changes applied at its end |
| **SVA** `$past(e, n)`, `$stable`, `$changed` | sampled values n clocks back; change predicates per clock | `keep` and `previous` = one *frame* back; `on` = change predicate per frame |
| **Svelte 3** compiled `$$.dirty` bitmask | one bit per tracked name, set by `$$invalidate`, tested `dirty & 1`, reset after update | changed flags as a bitmask per state, computed at apply |
| **Esterel / Céu** | synchronous instants; signals present/absent per instant; reactions run to completion; input during a reaction waits for the next | run-to-completion frames; events as pulses; one input per frame |
| **Elm / Bubble Tea** | `update → (model, Cmd)`; `Cmd` runs off-thread and returns a message; `Tick`; view after every update | task result → deferred function; the body (view) after every apply |
| **React** batching, `setState(updater)`, transitions | updates batched; updater form avoids stale reads; urgent input discards stale work | `set` arguments evaluated at apply (updater form); `immediate_set` = discard stale work |
| **Kotlin** `collectLatest`, **Rx** `switchMap` | a new value cancels work for the previous one | `defer(key=…)` replaces the pending item with that key |
| **JS event loop** / **asyncio** | microtasks queued by microtasks starve; asyncio runs only callbacks ready at the iteration start | the stack is a snapshot: work deferred while resolving waits for the next frame |
| **Godot** `call_deferred` | flushed at idle time after `_process` | the stack resolves after the body |
| **MobX** `intercept` | sees a change before it applies; may modify or cancel | `fn commit(prev)` hook may normalise or reject |
| **Vue** `watch([a, b])` | fires on *any* change; lazy unless `immediate` | contrast: valo's comma is AND (U), `on` fires on mount (U) |
| **Compose / React hooks** | instance identity = call site + order + `key`; not reached → removed | child loops identified the same way |
| **Redux undo** | one history entry per action; unchanged state adds none | one entry per frame with a change |
| **Python `with`**, **Trio** | scoped resources; children end first | S33 L3 closing order kept |

---

## 3. The model

### 3.1 Declaring state
```valo
@state(keep=2)                                   # PROVISIONAL-SYNTAX
def config as
    port: int = 8080
    host: str = 'localhost'
    fn commit(prev: config | none) -> config ! err
        if self.port < 1 or self.port > 65535: err('port must be 1..65535, got {self.port}')
        else: ok(self)
```
- **U** `@state(keep=N)` on a `def` (record or class); N an int literal 0…1024 (else E09xx), default 0; `keep` belongs to the type (Q13).
- **D** Calling the constructor of a `@state` type gives a **state** `state<config>`: `current` = the record, nothing older; the plain
  record type is still `config` (annotations `config` vs `state<config>`). Fields named `current`, `previous`, `stack` are an error.
- **U** Optional hook `fn commit(prev: T | none) -> T ! err` (Q9; S36 hook rules, shape checked E0705): `self` = proposed value, `prev`
  = current (`none` at construction). Returns the value to commit (may normalise) or `err` (§3.7). Runs once per state per apply, on the
  accumulated value, never on its own output; may not call `set`, `immediate_set` or `defer` (runtime error).

### 3.2 Reading and changing a state
| expression | type | outside a loop | on an open state (inside its loop) |
|---|---|---|---|
| `s.current` | `T` | the value | value fixed at the start of this frame; the same in body, `on`, deferred functions |
| `s.previous` | `T \| none` | `stack[1]` | same; **compile error when keep = 0** |
| `s.stack` | `list<T>` | `[current, …]`, ≤ keep+1 | same |
| `s->set(field=v, …)` | `state<T>` / `()` | **returns a new state** (current = new value, old current pushed into history, hook applied) (U) | **queues a change**, returns `()` (U) |
| `s->immediate_set(field=v, …)` | `()` | compile error (D: no stack outside a loop) | queues an *immediate* change (§3.5) |
- **U** `set` takes named fields only; replacing the whole value is `s->set(**v)`.
- **U** Inside a loop `set` and `immediate_set` are deferred by themselves: `defer s->set(…)` means the same as `s->set(…)`.
- **U** A queued change evaluates its argument expressions **when it is applied**, in order, with `s.current` meaning the value built so far
  in this apply; locals are captured by value when `set` is called (D5). Two `s->set(n = s.current.n + 1)` in one frame add 2.
- **D** Outside a loop, dropping the returned state (`s->set(n = 1)` as a statement) is a compile error: a silent no-op otherwise
  (needs the dropped-value check of RS order 0).
- `.current` is the one non-plain `.` read (S30); it is honest because it never changes within a frame. Phase 9 rejected live `.` fields
  on processes because they change under the reader; these do not.

### 3.3 `defer`
`defer EXPR` / `defer(after=s, key=k, when=t) EXPR` / `defer` + indented block: puts a deferred function on the loop's stack (locals
captured by value; state read when it runs, i.e. the frame-start value). **U** `later` is renamed `defer`.
| form | becomes ready |
|---|---|
| `defer e` | at the end of this frame (stack resolution) |
| `defer(after=0.3) e` | at the end of the first frame at least 0.3 s later (virtual time in TestHost) |
| `defer(key='q', …) e` | same; replaces any pending item of this loop with key `'q'` (debounce, switchMap) |
| `defer(when=t) r => e` | when task `t` (S37 worker) finishes; `r` = its result (**U** Q-task) |
- **D** `defer` directly in a body, outside `on`, is a compile error: the body runs every frame and would schedule every frame.
  Allowed in `on` blocks and deferred functions. `set`/`immediate_set` are allowed anywhere in the frame (they are changes, not work).

### 3.4 The loop
```text
mount: evaluate the header left to right; each state is opened (hook already applied at construction);
       every field counts as changed for frame 0 (U Q4); header `?` failure closes what is open in reverse, error goes out
frame:
  1 STATE    the state is fixed for the whole frame; changed = fields where current ≠ value at the previous frame
             (identity-first total equality, not `==`); `while COND` false → the loop ends, value = last body value
  2 BODY     run the body top to bottom; `on` clauses test `changed`; nested `with` mount/run (§3.9);
             `set`/`immediate_set` collect changes; `defer` pushes onto the stack
  3 STACK    take the snapshot of ready items (pushed in this frame, due timers, finished tasks), run them in order;
             each sees the frame-start state; their `set`s are collected; items they `defer` wait for the next frame;
             skipped or cut short by `immediate_set` (§3.5)
  4 APPLY    if any `immediate_set` in this frame: drop every collected `set` of every state, apply the immediate changes in order
             else: apply the collected `set` changes in order (arguments evaluated now)
             then the `commit` hook per changed state; then at most one input event (§3.8, never dropped);
             a state whose value changed pushes the old current into its history (≤ keep); one entry per frame
  5 WAKE     something applied or ready → next frame at once; else block on Host::next_event(timeout = next timer);
             no ready item, no timer, no open source, no pending task → the loop ends (quiescent)
  6 SETTLE   more than 100 frames in a row with changes but no outside cause (input, timer, task) → R10xx, names the changes
```
Consequences:
- A `with` without `on` and without sources runs its body once and ends (S33 L1 unchanged).
- A → B → A within one apply is no change (comparison with the previous frame, not dirty bits).
- `on s.x` fires ⇔ `s.current.x` ≠ `s.previous.x` when keep ≥ 1; with keep = 0 the loop keeps the previous value internally (one `Rc`).
- The value of a `with` is its body's value in the last frame (errors: §3.7).

### 3.5 `immediate_set` (replaces `flush`)
**U** "New input makes earlier work invalid": calling `s->immediate_set(…)` anywhere in a frame (body, `on`, deferred function) means:
| | effect |
|---|---|
| in the body / an `on` block | the body finishes; the stack is **not resolved** this frame (its ready items are dropped) |
| in a deferred function | that function finishes; the rest of the stack is dropped |
| at apply | every `set` change of this frame, of **every state of the loop**, is dropped; the immediate changes apply in order; the next frame starts |
| kept | timers not yet due, `when=` registrations, input events, running tasks (**U** "ready stack, whole loop") |
Several `immediate_set` calls in one frame all apply, in call order. Work deferred after an `immediate_set` in the same frame lands on
the dropped stack (if ready) or survives (if timed).

### 3.6 `on` clauses
```valo
on s.port, s.host if s.current.port != 0:     # PROVISIONAL-SYNTAX
    restart(s.current)
on keys.key:                                  # stacked: either line → block runs once
on clock.count:
    s->set(ticks = s.current.ticks + 1)
```
- Paths after `on` are field paths of T (`s.port` = `s.current.port`; nested `s.net.port`; whole state `on s:`), checked at compile time.
- **U** (Q3) A line fires when **all** its paths changed **in the same frame** and its guard is true or absent; fields changing in
  different frames never fire it. Stacked lines = OR; the block runs at most once per frame. Guards are evaluated only for lines whose
  paths changed, top to bottom, stopping at the first hit.
- **U** (Q4) Every `on` fires in frame 0 (also AND lines: everything changed). Skip the first frame with a guard on `s.previous`.
- `on` only as a direct statement of a `with` body (not in `if`, `match`, fns, other `on`). Runs in body order; value discarded; may do io.

### 3.7 Errors (v1, **U** Q6)
| where | what happens |
|---|---|
| a deferred function returns `err`/faults; a queued change fails while applied (e.g. `?` in its arguments); `commit` returns `err` | the frame's changes are not applied; the loop closes (children first, then states in reverse); the root `with` evaluates to that `err` |
| body or `on` faults, `?` fails | same |
| child loop fails (e.g. `net::listen(p)?` in its header) | same: propagates to the root (an `on ! e:` clause can be added later without breaking programs) |
| settle limit | R10xx |
| open state used after its loop closed, or captured into a task | R10xx (open states hold only an id: no `Rc` cycles) |

### 3.8 Sources, events, tasks
- **U** (Q11) Sources are std states opened by `with` (root or nested): `tty::keys()` (`key`, `count`), `time::every(s)` (`count`),
  `net::listen(p)` (`conn`), `fs::watch(p)` (`size`, `modified`). The Host owns them; user code cannot `set` them.
- **D** Event fields are **pulses**: changed on every delivery, even if equal to the last (two `'up'` presses are two changes).
- **D** One input event per frame (applied last in step 4); bursts are never merged; `immediate_set` never drops input.
- **U** (Q12) No coroutines: deferred functions run to completion, bodies never wait, long work goes to tasks (S37);
  `defer(when=t) r => s->set(…)` brings a result back; `key=` makes a newer request make an older result be ignored.

### 3.9 Nested loops (components, **U** Q2)
- A `with` reached while a body runs mounts a **child loop**: identity = source site + order in the parent body + optional `key=`. Its
  header is evaluated only at mount; a new key value closes it and mounts a fresh one.
- Each frame, children run inline where the parent body reaches them; a child not reached is closed (its timers, stack items and
  sources dropped). One stack per root loop; parent items before children's; bodies outer first.
- A `with` outside any running body is a **root**: it blocks the surrounding code until it ends. `with` inside a deferred function or a
  hook is an error in v1.
- This is how sources known only later enter: the port example in §6.

### 3.10 Invariants (for the implementation and the goldens)
1. Within a frame, every `s.current`, `s.stack`, changed flag and guard input is constant.
2. `on s.x` fires ⇔ `s.x` differs (total equality) from the previous frame; with keep ≥ 1 that is `s.previous.x`.
3. Only the apply step changes open states; a frame applies all its changes or none; the hook sees each changed state once per frame.
4. No input event is dropped or merged; work is dropped only by `immediate_set` or key replacement.
5. Every frame has a cause; no cause → sleep; no possible cause → end.
6. A loop closes children first, then its states in reverse; nothing of a closed loop runs again.
7. Open states never cross into tasks and never outlive their loop.
8. Programs without `with` run no new code (no opcode, no `Value` variant, no check on the call path).

---

## 4. Relation to S33 (U-locked lines; the answers above supersede)
| S33 line | now |
|---|---|
| L1 `with EXPR as NAME, … [while COND]:`, runs once without `on` | **kept** |
| L2 classes with `on name(args) = …` transition lines | **replaced** by `@state` + `set`/`immediate_set` + `commit` hook (named transitions = methods returning T: `s->set(**s.current->add(5))`) |
| L3 beside vs waits by position | **replaced** (Q2): inside a running body = child beside; outside = root, blocks |
| L4 context visible to nested functions | **kept**: states are passed as parameters (open-state parameter type: §8 F1) |
| L5 marks every changed field | **kept**: comparison with the previous frame, bitmask |
| L6 cached functions; rendering every cycle | **kept**: the body runs every frame (Q1); `@cached` separate, not in this plan |
| L7 no `@ref` | **kept**; RS `from old` → `s.previous`; RS `@history(n)` → `keep` (undo = `s->set(**s.stack[2])`, no redo); RS `later` → `defer` |

---

## 5. Implementation plan (phase 10; goldens first per step, `make ci` green per step)

### 5.1 Compiler
| part | change | notes |
|---|---|---|
| lexer/token | **hard keywords `with`, `on`, `defer`** (U Q10) | renames in the same step: `let on` in `libs/prompt.vl:126` and `examples/rich.vl:24`; method `fn with` in golden `types/classes/class.vl` (+ its call line 14; stdout unchanged) |
| parser | `@state(keep=N)` on `def` (today E0803 misplaced); `WithExpr {items, while_, key, body}`; `OnClause {lines: [(paths, guard)], body}` with stacking (an `on` header directly followed by another `on` header at the same indent); `DeferExpr {after, key, when, body}` | long headers `with ( … ):` (S33 decision 19) |
| desugar | `with` → `state$::run(…)` with body and `while` closures; `on` → `if state$::changed(h, mask) and guard:`; `defer` → `state$::defer(thunk, after, key, when)`; `s->set(k=e)` → `state$::set(s, mask, () => (e, …))` (arguments become a thunk: evaluated now outside a loop, at apply inside) | hidden `import state as state$`, like `proc$` (9.3); resolver/codegen see ordinary calls |
| resolver/types | `state<T>` (std generic record, id-based like `task<T>`); constructor of a `@state` type returns `state<T>`; `.current/.previous/.stack` typing; keep = 0 → `previous` error; `on` paths against T's fields → bit indexes; placement errors (`on` not direct in a body, `defer` in a body outside `on`, `immediate_set` outside a loop, `with` in a deferred function); open vs plain states (§8 F1) | new range **E09xx** |
| codegen | none in v1 | a fused `CHANGED` opcode only if measured necessary |

### 5.2 VM / runtime (`vm/src/state.rs`, std `compiler/src/std/state.vl`)
- `Loop`: open states `Vec<Open { stack: VecDeque<Value>, prev: Option<Value>, mask: u64 (+ overflow), hook, ty, keep }>`, `stack:
  VecDeque<Item>`, `timers: BinaryHeap<(due, seq)>`, `keys: HashMap<Value, seq>`, `changes: Vec<Change>`, `immediate: Vec<Change>`,
  children tree, frame counter, settle counter.
- Driver native `state$::run` runs §3.4 and calls bodies, deferred functions and change thunks with `call_value` (re-entry +1 per
  nesting level; the 200 limit is far).
- Total equality for change detection (pointer first; floats by bits; dict order counts). Apply runs `CHECKTYPE` against T, skipping
  fields shared by pointer with the previous value (RS speed note: typed lists are deep-checked otherwise).
- Errors **R10xx** (settle, closed open state, open state in a task, hook misuse), registered in `ErrorKind::ALL` with goldens.

### 5.3 Host
- `Host::next_event(timeout) -> Event | Timeout` (live-output V2), `Event = Key | Resize | TaskDone(id) | Source(id, payload)`.
  StdHost: one `mpsc` fed by a key reader thread (VTIME + stop flag), the task `Runtime` (completion notify), later `notify`/sockets.
- TestHost: scripted `[(ms, event)]` + **virtual clock** → deterministic goldens; the golden harness gets a timed-events file
  (`<name>.events`). DapHost: no keys; timers and tasks work.

### 5.4 Milestones
| step | content | goldens (`compiler/tests/golden/state/…`) |
|---|---|---|
| 10.0 decisions | S38 in `decisions.md` from §8; S33 supersessions (§4); this note → `phase-10-state.md` (**done**) | – |
| 10.1 host-events | `next_event`, virtual clock, task-done notifications, `tty::wait_key(ms)` as test vehicle | `state/host` |
| 10.2 state-values | `@state`, `state<T>`, constructor + `commit` hook, `set` outside loops, `keep`/`stack`/`previous`, keywords + renames | `state/values` |
| 10.3 loop-runtime | `state.rs` loop, stack, apply, wake/sleep/end, settle; Rust tests of invariants 1–5 (proptest over random schedules) | Rust tests |
| 10.4 with-defer | `with` syntax, open states, queued `set`, `defer` (after/key), `while`, quiescence, errors (§3.7) | `state/with`, `state/defer`, `state/errors` |
| 10.5 on | `on` lines, AND/OR, guards, frame-0 rule, placement errors | `state/on` |
| 10.6 immediate | `immediate_set` in body/`on`/deferred, what it drops and keeps | `state/immediate` |
| 10.7 sources-tasks | `tty::keys`, `time::every`, pulses, one input per frame, `defer(when=t)` | `state/sources` (timed scripts) |
| 10.8 nested | child loops, site/order/key identity, unmount, close order, `net::listen` example | `state/nested` |
| 10.9 docs-tooling | `docs/lang` chapter, `docs/impl/15-state-loops.md`, TextMate + showcase, `valo fmt`, LSP hover (`state<T>`, keep), DAP Variables (open states, history, stack), `examples/` counter + debounced search + port listener, PRODUCT.md | fmt stability |
Depends on live-output V1 (flush), V2 (`next_event`, folded into 10.1) and V3 (`tty::frame`) for drawing.
Budgets: hot loop and hello-world start-up unchanged (invariant 8); empty frame < 5 µs; frame with 100 states and 50 `on` lines < 50 µs.

### 5.5 Step log
| step | status | notes |
|---|---|---|
| 10.0 decisions | **done** 2026-12-06 | S38 in `decisions.md`; S33 rows 2 and 5 marked superseded; `README.md` rows; backlog 8.8 → here |
| 10.1 host-events | **done** 2026-12-06 | `vm/src/event.rs` (`Event`, `Notifier`, `Script`); `Host::next_event`/`notifier`; `StdHost` polls stdin + a wake pipe written by the task runtime, 0.1 s slices for resizes; `TestHost` virtual clock (`now`/`sleep`/waits); `ScriptHost` + hidden `valo run --events FILE`; golden `.events`; native `tty::wait_key(ms)`; `DapHost` tasks + time. Goldens `state/host` (6), pty test `wait_for_keys`. **Deviations:** no key reader thread (poll on fd 0 keeps one reader and nothing read ahead after the program); `Source(id, payload)` waits for 10.7; extra events `InputEnd`, `End`; new natives go at the end of `NATIVES` (snapshots shift global slots) |
| 10.2 state-values | **done** 2026-12-06 | Hard keywords `with`, `on`, `defer` (renames in `libs/prompt.vl`, `examples/rich.vl`, golden `class.vl`); `@state(keep=N)` (`StateDecl`, `MAX_KEEP` 1024) above a `def`; `state<T>` with `current`/`previous`/`stack`; `s->set(f=v, …)` / `s->set(**v)` outside loops make a new state (E0904 when dropped); `commit` hook (E0705 shape, R1001 on `err`); E0901–E0905. Natives `state::new`/`set`/`put` (internal: not importable). Goldens `state/values` (11). **Deviations:** (a) `state<T>` is not one generic std record: record type args are erased, so the compiler makes one record type `state<T>` per `@state` type (`StateType::States`), and `T` carries `StateType::Value { keep, ctor, states }`; (b) inside the methods of a `@state` type its constructor makes a plain `T` (a hidden plain constructor), else `commit` building a `T` would recurse and transitions (§4) could not return `T`; (c) a `commit` rejection outside loops is the runtime error R1001 (in loops: §2 rules, 10.4); (d) on a class only `set(**v)`; (e) `immediate_set` outside a loop is a lexical compile-time check (E0903); (f) `state<X>` where `X` is a type variable or `any` is not checked (lowers to `any`) |
| 10.3 loop-runtime | **done** 2026-12-06 | `vm/src/state_loop.rs`: `Loop` (open states with history, per-field change flags, stack of `Item`s with `Ready::{Now, At, Task}` and keys, queued and immediate changes, inputs), `run` = §3.4 steps 1–6 over a `Driver` trait (body, work, change, commit, input, now, wait, close); `value::same` (total equality); R1002 settle, R1003 misuse (goldens pending until 10.4, `codes.rs` `PENDING`). Tests: 20 unit tests and 5 proptests (512 cases each) of invariants 1–5 over random schedules (sets, immediates, defers with timers/keys, failing changes, `commit` clamp/reject, timed inputs). **Deviations / defaults:** (a) the scheduling is generic over `Driver`, so it is tested without the VM; the VM driver (closures, `state$::run`) comes with `with` in 10.4; (b) input that arrives while the loop is busy is polled with a zero wait and applied in the next frame's apply (a frame later); input that wakes an idle loop is applied at once; (c) `immediate_set` drops ready items and due timers but never task results (outside work, like input); (d) `after=` counts from the start of the frame; (e) due timers and finished tasks count as outside causes for the settle limit, and frames kept going by deferred work alone also count toward it; (f) the stack snapshot runs in `defer` order, timers included; (g) budgets (empty frame < 5 µs) not measured yet: they need the VM driver (10.4) |
| 10.4 with-defer | **done** 2026-12-06 | Parser `with_expr` (`while` contextual), `defer_expr` (`after=`, `key=`; E0908); AST `With`, `Defer`, `LambdaOrigin::{Loop, Change}`; `desugar.rs` makes body/condition/deferred work lambdas of the states and wraps the values of `set` on a state of an enclosing `with` into lambdas of that state; resolver: open states (loop lambda parameters), `with` heads must be states (E0906), `defer` outside a loop (E0907), queued `set`/`immediate_set` typed `()` with field types for the value lambdas; codegen `state::run`/`queue`/`later`; VM `state::run` + `VmLoop` driver over `state_loop::run`, hidden handle in open-state records. Goldens `state/with` (6), `state/defer` (3), `state/errors` (10, incl. R1002/R1003). **Deviations / defaults:** (a) `defer` directly in a body is allowed until `on` exists; the placement rule (§3.3) comes with 10.5, and these goldens guard their `defer`s with `if`; (b) a `with` inside a running loop is R1003 until nested loops (10.8); (c) heads are evaluated before the loop starts (plain states have nothing to close); (d) whether `s->set` queues is decided by name in `desugar.rs` (the states of the `with`s around) and checked by the resolver: a `let` hiding the state is E0903; (e) the `with` expression's type is not inferred (`any`); (f) any `err` value returned by the body ends the loop, not only one from `?`; (g) `state::set`/`put` on a state of a running loop (passed into a fn) is R1003 until open-state parameters (§8 F1); (h) the native is `state::later` (`defer` is a keyword); (i) `immediate_set` already works (goldens in 10.6); (j) loop and change lambdas are not type-checked at runtime: the driver passes the states, `with_fields` checks the values; (k) grammar keyword list updated for `with`, `on`, `defer` (missed in 10.2) |
| 10.5 on | **done** 2026-12-06 | Parser `on_expr` (stacked lines when `:` ends the line and the next line is `on`); AST `On`, `Changed`; `desugar.rs` turns an `on` directly in a `with` body into `if` of `Changed` tests (`and` for commas and the guard, `or` for stacked lines: guards run only for changed lines, first hit wins) and marks `defer`s directly in the body; resolver: field paths → indexes (`on_paths`), E0909 misplaced `on`, E0910 `defer` directly in a body, E0911 not a field of a state of the loop; codegen `state::changed(s, path)`; runtime `Loop::changed_path` with `Open::before` for nested paths. Goldens `state/on` (5); the 10.4 goldens that guarded `defer` with `if` now use `on` (outputs unchanged). **Deviations / defaults:** (a) a nested path `s.f.g` fires when `f`'s flag is set and the value at the path differs from the value before the last change of the state (not a per-subfield flag); (b) the `on` paths of a misplaced `on` are not resolved (only E0909); (c) `defer` in a lambda written directly in a body counts as in the body (E0910); in a guard too |
| 10.6 immediate | **done** 2026-12-06 | No new code: `immediate_set` ran since 10.4 (`Loop::immediate_set`, `drop_ready`, `state::queue(…, immediate)`); goldens `state/immediate` (4) pin §3.5: in body/`on` the block goes on and ready work (also deferred after the call) is dropped, timers not due stay; in deferred work the function finishes and the rest of the stack goes; every `set` of every state of the frame is dropped; several immediates apply in call order on the value built so far; the debounce pattern. Docs lang §7.10. **Deviations / defaults:** (a) inputs, `when=` registrations and task results are kept by construction (10.3 (c)) but their goldens wait for sources and tasks (10.7) |
| 10.7 sources-tasks | **done** 2026-12-06 | `std/tty.vl` and `std/time.vl` became modules with code: `@state` types `tty::keyboard` (`key`, `count`) and `time::ticks` (`count`), `tty::keys()` and `time::every(s)` make a plain state that a native (`tty::keys_of`, `time::every_of`) marks with a hidden fourth value; `state::run` opens marked states as sources (`Loop::make_source`), raw mode for keys while the loop runs; `VmLoop::wait`: ended tasks (`Loop::pending_tasks`), due ticks (one per call), then `Host::next_event` cut at the next tick; keys and ticks are `Pulse`s (all fields change, one per frame). `defer(when=t)`: parser option (E0908 with `after=`, or when the work is no function), fifth argument of `state::later` → `Ready::Task(t.id)`, work called with the states, then its value with the result. `set` on a source is R1003. Goldens `state/sources` (13). **Deviations / defaults:** (a) a source is not a `Host`-owned object with an id (`Event::Source` of §5.3 stays unused): the driver polls host events and keeps the tick clock itself; (b) `tty::keys()` is an err without a terminal, before the loop opens; raw mode failing at `with` makes the `with` evaluate to an err; (c) the input ending switches raw mode off at once and ends the keys source; the loop goes on while ticks or tasks remain; (d) the first tick is one period after the loop opens, then every period after the previous due time (late ticks catch up one per frame); (e) `when=` and `after=` exclude each other; (f) the task's result type is not inferred (`r` is `any`): record type arguments are erased (10.2 (a)); (g) a source state passed around before the `with` is a plain state; `set` on it outside a loop makes an unmarked plain state |
| 10.8 nested | **done** 2026-12-06 | Parser `key=` in the `with` header (contextual, before `while`); codegen `with_loop`: `state::mount(body, key)` decides whether the heads are evaluated (in place, so `?` leaves the parent's body), then `state::run(heads \| none, cond, body, key)`. Runtime: `Running` = one `Loop` for a root and its children, `Slot` per state (type, keep, source, group), `Group` per loop (site = the body's function, occurrence in the parent's body, key; depth, reached, ended, last value); `child_frame` runs `while` + body inline; `VmLoop::sweep` closes unreached groups after the root body (`close_group`: children first, states in reverse, items dropped, raw mode off with the last keys source); `Loop::close_state` (places reused), `drop_items`, `defer_ranked` (parent items before children's); handles `(group, index)`; an `err` in a child ends the root, which resets the VM's frames (`Vm::depth`/`back_to`, a latent bug: an error never crossed VM frames before). Goldens `state/nested` (9); unit tests for ranks and closing. **Deviations / defaults:** (a) with `key=` a child is found by its key among the children of that `with` (list items keep their loops when others go); without, by occurrence; a new key at the same place closes the old child before the new one mounts; (b) a child whose `while` is false closes but stays ended (not remounted, value = last frame's) while reached; (c) a `with` in deferred work, a change, `commit` or a `while` condition of a running loop is R1003 (not a compile error: whether a `with` is a child is known only at run time); (d) `key=` on a root loop is allowed and does nothing; (e) the `net::listen` example of §6 waits for `net` (not in the std library): `state/nested/source` shows a child opening a source (`time::every`) instead (closed in 11.5: `http::incoming`, golden `std/http/listener_child`); (f) keys go to the first open keys source when several loops open one |
| 10.9 docs-tooling | **done** 2026-12-06 | Lang chapter `docs/lang/11-states-and-loops.md` (11.1–11.7; §7.9/§7.10 became stubs that point to it, links relinked); impl chapter `docs/impl/15-state-loops.md` (states, frames, tooling, tests, change points; impl §7.10 a stub); file guides of `state.rs`/`state_loop.rs` point to it. TextMate: `with … :` header rule (`while`, `key=` scoped inside it), `with`/`on`/`defer` as `keyword.control.state`; showcase section S38. LSP hover: a `@state` type shows `@state(keep=N)` and what `state<T>` holds; an open state of a `with` says so (`Resolved::open_states`, `state_keep`). DAP: a **Loop** scope (between Locals and Globals, only while a loop runs) with `frame`, each open state (history via `current`/`previous`/`stack`), `queued changes`, `deferred`, `child loops` (`VmView::running_loop`, `state::summary`). `examples/counter.vl`, `search.vl` (debounce + task), `stopwatch.vl` (child ticker). Tests: lsp `states`, dap `loops_show_their_states`, fmt `loops_keep_their_shape`. **Deviations / defaults:** (a) `valo fmt` needed no change (token re-indenter): a unit test pins stacked `on`, `defer` blocks and child `with … key=`; (b) the port-listener example waits for `net` (10.8 (e)): `stopwatch.vl` shows a child loop instead (closed in 11.5: `examples/chat.vl`); (c) the examples use 4 spaces like the other `examples/`; (d) the DAP shows loop state in its own scope, not inside Locals, so a body's lambda parameters stay plain records; (e) LSP completion (keyword arguments of calls) and signature help are unchanged: `defer`'s `after=`/`key=`/`when=` and `with`'s `key=` are syntax, not call arguments |

---

## 6. Examples (PROVISIONAL-SYNTAX)
```valo
@state
def counter as
    n: int = 0

with tty::keys()? as keys, counter() as c while keys.current.key != 'q':
    on keys.key if keys.current.key == 'up':
        c->set(n = c.current.n + 1)
    tty::frame(['count: {c.current.n}  (up, q)'])
```
```valo
@state
def search as
    query: str = ''
    hits: list<str> = []

with tty::keys()? as keys, search() as s while keys.current.key != 'esc':
    on keys.key if keys.current.key == 'ctrl-u':
        s->immediate_set(query = '', hits = [])                 # pending lookups never run
    on keys.key if keys.current.key != 'ctrl-u':
        s->set(query = edit(s.current.query, keys.current.key))
    on s.query if len(s.current.query) >= 3:
        defer(key='find', after=0.3)                            # debounce
            let q = s.current.query
            defer(when=task::spawn(() => find(q)), key='found') r => s->set(hits = r)
    tty::frame([s.current.query] + s.current.hits)
```
```valo
@state
def server as
    input: str = ''
    port: int | none = none
    log: list<str> = []

with tty::keys()? as keys, server() as s while keys.current.key != 'esc':
    on keys.key if keys.current.key == 'enter':
        s->set(port = int::parse(s.current.input) |> or_else(none), input = '')
    on keys.key if keys.current.key != 'enter':
        s->set(input = s.current.input + keys.current.key)
    if s.current.port != none:
        with net::listen(s.current.port)? as srv key=s.current.port:   # child loop: opens once the port is known
            on srv.conn:
                s->set(log = s.current.log + ['client {srv.current.conn.peer}'])
    tty::frame(['port: {s.current.input}'] + s.current.log)
```
Trace of the search for keys `a b c` 0.1 s apart: frames 1–3 (one per key) each queue a `query` change; frame 4 sees `abc`, arms the
debounce; 0.3 s later the lookup task starts; its result arrives as a ready item; `ctrl-u` drops any ready lookup result and clears.
Weak spot shown by the third: `listen(p)?` failing (port in use) ends the whole program in v1 (§3.7) until `on ! e:` exists.

---

## 7. Known costs and weak points
- A key that changes app state costs two frames (the event frame queues the change, the next shows it); cheap with a Host-diffed frame.
- Io in the body repeats every frame (a `print` prints per frame); a warning needs effect inference (8.4).
- A child loop's header is evaluated only at mount ("props → state" trap); documented; change `key=` to reset.
- Comma = AND is unlike every precedent: docs and LSP hover must say so; a golden shows two fields changing in different frames not firing.
- `set` returns a state outside loops but `()` inside: functions that take a state parameter need the open/plain distinction (§8 F1).
- `set` arguments run at apply, not at the call: an error in them is reported at apply (span still points at the argument).

---

## 8. Decisions (user, 2026-12-06)
| # | question | answer |
|---|---|---|
| Q1 | body re-runs every frame? | **U yes** (immediate mode) |
| Q2 | nested `with` | **U child beside the parent**, identity site + order + `key=`; closed when unreached (replaces S33 L3) |
| Q3 | `on a, b` | **U AND** in the same frame; OR by stacking `on` lines |
| Q4 | `on` on mount | **U yes**, everything counts as changed in frame 0 |
| Q5 | flush | **U** no `frame` object, frame = loop tick; `s->immediate_set(…)` drops the frame's `set` changes and the rest of the stack, applies only immediate changes, starts the next frame; stack resolved at the **end** of each frame; each deferred function sees the frame-start state |
| Q5a | where `immediate_set` may be called | **U** body, `on` and deferred functions |
| Q5b | what it drops | **U** ready stack and `set` changes of the whole loop; timers not yet due survive |
| Q5c | spelling | **U** `immediate_set` (snake_case) |
| Q6 | error in deferred work/hook | **U** ends the root `with` with the `err` (v1); `on ! e:` later |
| Q7 | history granularity | resolved by Q5: one apply per frame → one entry per frame with a change |
| Q8 | where state changes | **U** only through `s->set(field=…)` (named fields); deferred by itself, `defer s->set()` ≡ `s->set()`; arguments evaluated at apply |
| Q8a | `set` outside a loop | **U** returns a new state (current = new, old pushed to history); inside a loop queues and returns `()` |
| Q9 | modifier hook | **U** `fn commit(prev: T \| none) -> T ! err` on the class |
| Q10 | keywords | **U** hard keywords `with`, `on`, `defer`; rename existing uses |
| Q11 | sources | **U** std states opened by `with`; sources known later through nested `with` (Q2) |
| Q12 | coroutines | **U** none in v1; tasks + `defer(when=t)` (**U** task results) |
| Q13 | `keep` placement | **U** on the type |
| – | `later` | **U** renamed `defer` |

### Follow-ups (agent defaults, D — work proceeds on them unless changed)
| # | question | default |
|---|---|---|
| F1 | how a function parameter receives an *open* state (its `set` queues) vs a plain one (its `set` returns) | annotation `state<T>` accepts both; `set` on a parameter compiles to the runtime check (open → queue, returns `()`; plain → new state) and its result type is `state<T> \| ()`, so writers use it as a statement only inside loops; revisit with `@needs` |
| F2 | constructor of a `@state` type returns `state<T>`, not `T` | yes; `.current` for the record |
| F3 | `key=` placement on `with` | after the last item, before `while`: `with a() as x key=k while c:` |
| F4 | `defer` in a body outside `on` | compile error |
| F5 | `immediate_set` outside a loop | compile error |
| F6 | dropped state value outside a loop (`s->set(…)` as a statement) | compile error (needs the dropped-value check, RS order 0) |
| F7 | event fields are pulses; one input event per frame | yes |
| F8 | error codes | E09xx compile, R10xx runtime |

---

## Sources
Archived (branch `isolate-consideration-docs`): `research-reactive-state/web/w6` (LiveView, StateFlow, GenServer), `w7` (IMGUI, Compose
identity, React memo), `w8` (Céu, Trio, Python `with`), `w9` (QML, Erlang `receive`, gen_statem, Redux undo).
Web 2026-12-06 (search summaries, pages not all read in full):
Svelte 3 dirty bitmask — https://github.com/sveltejs/svelte/issues/1922, https://dev.to/tanhauhau/compile-svelte-in-your-head-part-2-33n0 ·
MobX intercept — https://mobx.js.org/intercept-and-observe.html ·
SVA sampled-value functions — https://asic-world.com/systemverilog/assertions7.html ·
Kotlin `collectLatest` — https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/collect-latest.html ·
Bubble Tea commands — https://www.mintlify.com/charmbracelet/bubbletea/api/cmd ·
Esterel — https://en.wikipedia.org/wiki/Esterel, https://www.cs.columbia.edu/~sedwards/classes/2002/w4995-02/esterel.pdf ·
HTML timers/microtasks — https://html.spec.whatwg.org/dev/timers-and-user-prompts.html, https://developer.mozilla.org/en-US/docs/Web/API/HTML_DOM_API/Microtask_guide/In_depth ·
React transitions — https://github.com/reactwg/react-18/discussions/41 ·
Vue watch — https://vuejs.org/guide/essentials/watchers, https://github.com/vuejs/docs/issues/1668 ·
Godot `call_deferred` — https://forum.godotengine.org/t/can-someone-explain-to-me-about-the-idle-meaning-and-the-call-deferred-function/1348 ·
asyncio scheduling — https://pymotw.com/3/asyncio/scheduling.html.
Not verified: SVA `$changed` exact semantics; asyncio "snapshot of ready callbacks" is from memory of `base_events._run_once`.
