# Considerations: reactive state, events and side effects

Status: CONSIDERATION 2026-11-29. Nothing here is decided or implemented. All new syntax is PROVISIONAL.
Consumed by AI agents. Decided syntax goes to `decisions-syntax.md`; references S/D/M/E/R-codes are to the files in `.memory/`.
Facts about valo were checked on branch `i0-c4` (3b518ee plus the uncommitted single-quote string change, S12). Sources are in §10; `(unverified)` = primary page not read; table cells and remarks without a number are general knowledge.

Revision 2 (2026-11-29, user's questions): sinks and loops until an end condition §6.1, memory and speed §8.1. Caching is no longer a
language question (§5.1). Measurements: 329d7cc, release build, so before
`@acc`/`@tail` (A0–A4); A3 changes loop and append costs, repeat them before deciding on speed.
Revision 3 (2026-11-29, user's `while` proposal): §7.1. If accepted it replaces §7's `live`/`use`/`jobs`/`step` surface; §4 and §6 still apply.

Two readings of the request, to be corrected by the user if wrong:
- "actions that log one of the app state machines" = an action advances one of several independent state machines
  (file scan, upload, connection); the screen is drawn from all of them.
- "return to this function and re-run it" = run it again from its first line, not resume at the `use` line.

## 1. Short answer

- React is not the best model for valo. It has no separate place for state changes or actions, so effects end up attached
  to rendering. valo is immutable and single-threaded, which fits a different combination:
  1. **Elm / Bubble Tea** for writing: event → pure transition → new state. One writer.
  2. **Signals / Riverpod** for reading: `use` = explicit, path-level subscription with an equality check.
  3. **XState `invoke` / Elm subscriptions** for ongoing work: a request or timer exists because the state says so.
- One rule covers all side effects: **a function that can be re-run never performs an effect; it returns a description**
  (screen content, or a list of work). The runtime compares it with the previous description and acts on the difference.
- The hard problem of `use` in a plain function is the return value: the caller has already consumed it (§5.1).
- `use` should be legal only on a parameter or field typed `live T`. Then the header says "re-runs when T changes".

## 2. Facts in valo that constrain the design

- No mutation: `let`, records, lists; closures capture by value (D5). State must be the only entity with identity that changes.
  A lambda that captured `count` keeps the value of its run. This is React's "stale closure", but here it is simply the rule.
- `Value::Obj` has no identity (structural `==`), and class instances are copied on update. "A reactive object" therefore
  needs a key: (method, `self`, arguments), not an address.
- No loops, no event source. `trait Host` (`vm/src/host.rs`) has stdout, stderr, one blocking `read_line` and files.
  It has no clock, key, poll, redraw or cancel. Natives block the only thread.
- `Value` uses `Rc`, so values cannot cross threads. Background work (HTTP, processes) must be described by plain data and
  reply with plain data. WASM has no threads; there the Host must supply events.
- `Vm::call_value` (`vm/src/vm.rs:1069`) can run a loop from a native (one level of `MAX_REENTRY` = 200). On a runtime fault
  it leaves frames in place for the trace; continuing after a fault needs a frame/stack reset that does not exist.
- `values_equal` (`vm/src/vm.rs:1317`) is unusable as the change check. It raises R0201 for different types and for
  functions, and NaN != NaN (a value that "changes" forever). Reproduced: comparing `sending(…)` with `failed(…)`, i.e. a machine
  changing state, is R0201. A separate total comparison is needed (pointer equality first, then structure, functions by pointer).
- `NativeDef.effect` is set on `print`, `io::read_line`, `fs::read`, `fs::write`, but nothing reads it. Effect inference
  (S22) is not implemented. A run-time guard is enough for v1: while a reactive function runs, calling an `effect`
  native raises. It also covers unknown function values, `str` hooks and operators, where inference says "maybe io".
- State machines can be written today: a union alias of records (`def sync_state as idle | sending | failed`) with type-test
  patterns. Tagged variants (S18, E0009) and exhaustiveness make it shorter and safer, but do not block this work.
- `use`, `live`, `peek` are ordinary identifiers now. `state` is a local name in golden `c2/methods.vl`: do not reserve it.
- Keyword arguments and known types exist only for statically known callees and receivers (S19, C2). `any` hides a `live` value
  from the compiler, so every compile-time rule below needs a run-time twin.

## 3. Survey

| System | Unit that re-runs | Dependency is | Who writes state | Where effects live | Terminal |
|---|---|---|---|---|---|
| React + Ink | component | hook call; effect deps listed by hand | any handler | handlers; `useEffect` as escape hatch | Ink, `<Static>` for logs |
| Compose + Mosaic | composable | any read of snapshot state | anyone | keyed `LaunchedEffect`, cancelled on key change | Mosaic |
| Signals (TC39, Solid) | computed / effect | any read while running | anyone | effects; left out of the TC39 core | no |
| Svelte 5 | `$derived` / `$effect` | any synchronous read | anyone | `$effect`, with teardown | no |
| MobX | computed / reaction | any read while running | actions | `autorun`, `reaction`, `when` | no |
| Riverpod | provider / widget | explicit `ref.watch` | notifier methods | `ref.listen`, event handlers | no |
| Textual | widget `render` | declared reactive attributes | anyone | `watch_<name>` methods | yes |
| Elm, Bubble Tea, Ratatui TEA | whole view | none, the view gets the model | `update` only | commands; subscriptions from model | Bubble Tea, Ratatui |
| re-frame | subscription, view | explicit subscription graph | event handlers | effects returned as data | no |
| XState | — (machine) | — | transitions | entry/exit actions, `invoke` | no |
| Salsa / Incremental | tracked function | recorded calls | inputs only | none | Bonsai_term |
| Electric Clojure | expression (unverified) | language-level | — | — | no |

What to take, what to avoid:
- **React.** Take: `use` is legal in branches and loops, unlike hooks [1]. Hook order rules exist because state is stored per call,
  in call order [2]; valo's `use` stores nothing, so it needs no such rule. Take: render must be pure, effects "never during
  render" [3]. Avoid: effects for derived data and for user events, which its own docs call unnecessary [4].
- **Ink, Bubble Tea.** Take: permanent lines and the redrawn area are different channels. Ink `<Static>` prints each new
  item once, above the live area [5]; Bubble Tea `Println` prints above the program [6]. Note: Bubble Tea prints nothing
  there on the alternate screen [6].
- **Compose.** Take: ongoing work has a key; new key = cancel and restart; leaving = cancel [7]. Avoid: a constant key, which its
  docs call as suspicious as `while(true)` [7]; and keys listed by hand, which can be wrong.
- **Signals.** Take: lazy cached computeds, equality cutoff, no glitches, dynamic dependencies, errors cached like
  values [8]. Avoid: the proposal does not prevent writes inside computeds [8]. Effects were left to frameworks because
  they tie into scheduling and disposal [8, page summary only].
- **Solid 2 / MobX `reaction`.** Take: tracking and acting are two functions; the first reads, the second acts on its
  result [9][10]. Cost: early users of Solid's beta find the split cumbersome [9].
- **Svelte 5, MobX.** Avoid: implicit tracking. Reads after `await` or inside `setTimeout` are not tracked, silently [10][11].
  Avoid: writing state in effects, which leads to endless cycles [11]. MobX: reactions "should rarely be used", and not where
  cause and effect are directly related [10].
- **Riverpod.** Closest spelling to the request. `watch` = `use`; `read` = one-off in handlers; `listen` = act on a change;
  `select` = a part of the state [12]. Avoid: `read` in a build function is a known bug (a lint exists); make it impossible.
- **Textual.** Take: several changes = one refresh; an equal value does nothing [13]. Its gap, undetected in-place mutation of lists
  (page summary), cannot occur in valo.
- **Elm, Bubble Tea, Ratatui.** Take: one writer, `update : Msg -> Model -> (Model, Cmd Msg)` [14];
  `subscriptions : Model -> Sub Msg`, work declared from state [15]. View is pure [16]. Avoid: the view re-runs
  as a whole, and messages are passed by hand through nested parts; `use` removes both.
  Elm itself removed signals in 0.17 in favour of this for simplicity (search excerpt; article body unverified).
- **re-frame.** Take: handlers return effects as data; state = reduce over all events, hence replay [17].
- **XState.** Take: invoked work starts on entering a state and stops on leaving it; a late promise result is discarded; a state
  entered and left at once starts nothing [18].
- **Salsa.** Take: the algorithm. Each result stores its dependencies; on a new revision check them first and re-run only if
  one changed; an equal result is "backdated", so dependents do not re-run [19]. No subscription lists to clean up.
  It is a Rust library, but its typed static queries do not fit a dynamic VM; take the idea, about one page of code.

**Conclusion.** Most suitable: Elm/Bubble Tea as the skeleton, with Riverpod-style explicit `use` on top, Salsa-style
validation underneath, and XState-style lifetimes for work. Bonsai_term (OCaml, incremental terminal UIs) may be the nearest existing whole;
its API was not read, so check it before implementing.

## 4. Requirements

Easy to read
- **R1** Every dependency is a visible `use`. There is no implicit tracking.
- **R2** `use` stands alone at the start of a `let`: `let x = use path`. Dependencies can be found by scanning the left margin.
- **R3** A `live` value cannot be read in any other way in a reactive function. A forgotten `use` is an error, not a stale screen.

Clear side effects
- **R4** A reactive function performs no effect, directly or through callees, `str` hooks or unknown function values.
- **R5** Each state has exactly one owner and one transition function. Nothing else can write it.
- **R6** Effects have three named places: screen, action, job (§6). Nothing runs "because a function re-ran".
- **R7** Re-running any reactive function any number of times changes nothing outside (testable: run everything twice).

Predictable from the description
- **R8** The header shows that a function re-runs and on which state type (`live T` parameter, or `live T` field of its class).
- **R9** Same arguments and same used values give the same result. No clock, random, or environment; time arrives as an event.
- **R10** Events are handled one at a time, in arrival order; a transition runs to completion.
- **R11** During one pass every function sees the same state (no glitches). State never changes while one runs.
- **R12** One pass per batch of waiting events. A function re-runs at most once per pass, and only if a used value changed.
- **R13** Equal value = no change. Equality is total and never raises.
- **R14** Order is fixed: transitions → actions → reactive functions → screen and job differences.
- **R15** No cycles: a reactive function cannot write, emit an event, or reach itself with the same arguments through `use`.

Operation
- **R16** A job ends when the state no longer declares it. Its late result is dropped. Exit cancels all jobs.
- **R17** The terminal is restored on normal exit, unhandled `err`, runtime fault and Ctrl-C.
- **R18** A program runs under `TestHost` with scripted events and no terminal; transitions are testable as plain functions.
- **R19** The event list alone reproduces a run (record/replay, S22).
- **R20** The runtime can say why: "`status` re-ran: `files_updated` 1 → 2" (trace flag, debugger).

## 5. Limitations and hard questions

### 5.1 Where does a re-run's return value go?
`fn f(s) -> int` with `use` inside was called by `g`, which already used the int. Re-running `f` alone produces a value nobody reads.
- (a) Nearest root: `use` subscribes the root (screen, jobs) at the bottom of the call stack; everything re-runs. Simple (React);
  the function with `use` is not the one that re-runs, contrary to the request.
- (b) PREFERRED. A reactive function is a cached node. Callers read it with `use f(s)` and so depend on its result. If
  `f` re-runs and gives an equal value, the caller does not re-run.
- (c) Only functions returning `()` may contain `use`. Easy, but their only point is effects (breaks R4).
- Revision 2: because reactive functions are pure (R4, R7), (a) and (b) give the same output. `use` only PERMITS skipping work; how much
  is cached is the interpreter's choice and may change later (§8.1). `use f(s)` is needed for (b) only; under (a) a plain call would do.
- With (b), the runtime needs starting points: the functions given to `tui::run` (§7). Plain call `f(s)` of a reactive
  function is an error with help "write `let x = use f(s)`".

### 5.2 How does the header show reactivity? (tension with S22: no effect markers)
- Global state + inferred: shortest, but nothing in the description shows it (breaks R8).
- Marker (`reactive fn`): shows that, not on what.
- PREFERRED: a parameter type, `state: live app`. Matches "functions use state parameters to trigger an update". No new
  kind of function, testable with any state, works for class fields. S22 is kept: it is a type, not an effect marker.
- Cost: `live` must be passed down. Accepted: it is the dependency, made visible.

### 5.3 Granularity
`use state.files_updated` depends on that path, not on all of `state`. Values are immutable, so no proxies are needed: store
(path, value seen) and compare on the next pass (Riverpod `select`). Unchanged parts are the same `Rc`, so the check is
usually a pointer comparison. Building a large new record per event is still O(fields).
Paths are fields and fixed keys only. `use state` alone is allowed and means "on any change".

### 5.4 Where is `use` legal?
- Yes: body of a fn or method with a `live` parameter/field, including branches and `match` arms. Dependencies are those of the last run.
- No (compile error, like E0208 for `?`): lambdas, comprehensions (hidden lambdas), parameter defaults, top level,
  local `fn`s without their own `live` parameter, transition functions. A lambda may run after the pass, when a dependency cannot be recorded.
- Consequence: per-row reactivity in a list is not expressible in v1. Write `let files = use state.files`, then `[row(f) for f in files]`
  with a pure `row`. Re-drawing all rows is fine for a terminal.
- Recursion through `use f(…)` with other arguments is allowed (another node); with the same arguments it is a cycle error (R15).
  Loops by tail recursion must not carry `live`; use the value first, then loop.
- `?` inside works as today: the node's result is the `err`. `let x = use f(s)?` means `(use f(s))?`.

### 5.5 Who writes?
- Assignment (`state.n = 1`): reintroduces mutation; any line may be a cause. Rejected.
- Setter (`set(state, …)`): many writers; two handlers may overwrite each other from stale captures. Rejected for v1.
- PREFERRED: transition `(state, event) -> step` as clauses (O3). "Why did this change" has one answer: an event and a clause.
- Cost: an event type per cause, and boilerplate in small scripts. Possible sugar later: event with a lambda `s => app(**s, n=…)`.
- Several machines = several fields of one state, each with its own helper. Independent owners need messages between them: deferred.

### 5.6 Classes
- A class with a `live` field may have reactive methods: `let n = use self.state.files_updated`; `let t = use bar->line()`.
- Node key = (method, `self`, arguments), compared totally, `live` by identity. So two equal instances share one node, which is
  harmless because the result is pure. An instance must not hold private state: there is none in an immutable language.
- `==`, printing and JSON of a record with a `live` field: `live` prints `<live app>`, equal only to itself, not encodable.

### 5.7 Lifetime and memory
Nodes not used in a pass are dropped after it (sizes: §8.1). A recorded value keeps its old version of the state part alive until the next
check, at most one pass. So there is no disposer for users to forget (MobX's leak). Job end is the only cleanup (R16).

### 5.8 Errors
- `err` result: an ordinary cached value; the reader handles it. An `err` from a root ends the program, like an unhandled top-level `err`.
- Runtime fault (R-code) in a transition or reactive function: v1 restores the terminal, prints the trace, exits 1. Keeping the
  last good screen needs the missing frame reset (§2) and hides bugs.
- The trace must show `use` edges and the event being handled.

### 5.9 Feedback and bursts
- A job that ends at once → event → state declares a new job → … is an endless loop that R15 does not catch. The stack does
  not grow, and input is still read between batches. Show it in the trace; no automatic limit in v1.
- Batching (R12) means the screen can skip a state entered and left within one batch. Therefore actions must come from
  transitions, which see every event, and never from comparing screens or states afterwards.
- A source faster than the program needs a bound: coalescing ticks is safe; key and result events must not be dropped.

### 5.10 Blocking
A transition or reactive function that computes for a second freezes the program. `fs::read` in a transition breaks R9/R19 too.
Transitions are under the same effect guard; reads become jobs or arrive in events.

## 6. Side effects

| Kind | Example | Caused by | Written as | Runs |
|---|---|---|---|---|
| Screen | status lines | state | reactive fn returning `frame` | on difference |
| Action | log line, bell, exit, save file | one event | data in `step.actions` | exactly once per event |
| Job | HTTP request, timer, key input, file watch, process | being in a state | reactive fn returning `list[job]` | from first until last pass that lists it |

Options compared:
- *Print inside the reactive function* (closest to the request): the Host captures it as that function's screen region. Short, but
  the same `print` means log in one place and region in another, and region order depends on call order. Open (Q3).
- *`on change` handler* (MobX `reaction`, Riverpod `listen`, Textual `watch_`): handy, but acts on state differences and misses
  skipped states (§5.9), and the cause is in another place. Rejected for v1.
- *Effects as data*: PREFERRED for actions and jobs. Testable (R18), replayable (R19), and the Host does the io (S22 already wants that).

Network rules
- A request is never sent by a re-run. It is either an action (send once, do not cancel: "post this event") or a job (result
  belongs to the current state, so cancel when leaving it).
- Jobs are plain data records with an `id`: no functions inside (not comparable, not `Send`). The result comes back as `job_done(id, result)`.
- Same `id` and equal data in the next pass = the same running job. A retry is a new id (`'a#2'`): the state holds the attempt number.
- Cancel = the result is dropped for certain; stopping the socket is best effort. The server may already have acted, so
  a non-repeatable POST needs a server-side idempotency key. The language cannot solve that; the docs must say so.
- Delay and backoff = a timer job in a `waiting` state. Timeout = a field of the job. No hidden retries.
- Replay feeds recorded `job_done` events and starts no jobs; `--dry-run` prints actions and jobs instead of running them.

### 6.1 Sinks: where reactive output goes, and how it ends

A view answers "what should the output be now". That fits only some outputs:

| Sink | Example | Written bytes | Reactive view fits? | Slow reader | Ends when |
|---|---|---|---|---|---|
| Replace | terminal screen | can be overwritten | yes: send the difference | skip passes; only the newest matters | state, Ctrl-C, terminal closed |
| Snapshot stream | server-sent events, websocket, with the whole value per message | final, but the newest message replaces the meaning | yes: one message per changed value | skip passes | state, client gone |
| Append | `stdout` to a pipe, log, HTTP chunked body | final | NO: a re-run cannot take lines back, and batches skip states (§5.9) | bounded queue, then stop reading events | state, reader gone |
| Reply | HTTP response, exit status | once | only the last value | – | after the one value |

- So `stdout` is two sinks: a screen on a terminal, append when piped. A reactive view on a pipe needs a rule: PREFERRED print only the final
  view (plus actions as they happen). Re-printing every pass floods a log file.
- Append output comes from transitions (`step.actions`), which see every event exactly once.
- `http_connection` as a replace sink needs a client that can patch. Phoenix LiveView does this (process per view, diffs over a
  socket, fields tracked) [20]; plain HTTP cannot, so valo would offer snapshot stream, append, and reply.
- Newest-only delivery is what `StateFlow` does: conflated, equality-checked [21]. SSE gives ids and reconnect; a server ends a
  reconnecting client with status 204 [22].
- The sink, not the node, decides "equal, do not send". It keeps the last screen (needed for the difference) or just a hash (whole messages).
- The other side can end it too. A closed pipe, dropped client or Ctrl-C must be an event, or cancel the loop; never only an `err` at the next write.

How does the loop end?

| Form | Example | For | Against |
|---|---|---|---|
| Condition on state | `until=s => s.quit` | pure, replayable, one place | a separate argument |
| Transition says stop | `step(state=s, stop=true)` | GenServer does this: `{:stop, reason, state}` [23] | one more field |
| **Return from a tail-recursive fn** | below | nothing new: ending = returning a value | blocks: one loop per VM (below) |
| Hidden `self->end()` | in a reactive method | short | an effect in a function that may be skipped or run twice (R4, R7); the header does not show it; `self` is immutable |
| Never, killed from outside | `forever` | daemons | cleanup must not depend on it: GenServer's `terminate` is not guaranteed [23] |

- PREFERRED: end condition in the state, reached by a transition. `self->end()` (spelled with `->`, since `.` is data) is acceptable only outside
  reactive functions. If wanted, let it mean "emit the event `ended`", so the transition still decides.
- Haskell has no `with X do` loop. It has two separate things, both worth taking: a scope (`withFile … $ \h -> do`, `bracket`: release
  always runs [24]) and repetition (`forever`, recursion). Keep them separate in valo as well.

Scope = a native that takes a function; loop = tail recursion. No new syntax, and checked today (stand-in `map([0], …)` as the scope):
```
fn session(out: tui::screen, s: app) -> app          # `tui` PROVISIONAL
    out->show(view(s))
    if s.quit: s                                     # end condition: return the result
    else: session(out, apply(s, out->next()).state)

let last = tui::with_screen(out => session(out, app()))   # restores the terminal on return, err or fault
```
- 1 000 000 rounds of this shape inside a native callback: 0.26 s, memory as for an empty program. A fault 3 rounds in reaches the
  native as a Rust `Err` (trace shows `<native map>`), so it can restore the terminal before passing it on (R17).
- `@tail` and `@acc` (`plan-stage-3.md`, on main since PR 6, after these measurements) let the compiler check the tail call and hide `s`. Not required.
- Anonymous block bodies cannot be call arguments (M6), so the body is a named fn or one-line lambda. A `with … as x` block is sugar for later.
- Cleanup order: cancel jobs → flush append → restore screen → return. Nested scopes unwind inside out. Release must not run valo code after a fault.
- A handle used after its scope (stored in state) must be a runtime error, the known hole of `withFile`-style scopes.

Blocking loop or declarative `run`?
- The loop waits inside `out->next()`. Right for one session: script, terminal tool. Two such loops in one VM would need suspended
  stacks: `Vm.stack` and `Vm.frames` can be swapped per loop, but natives hold Rust frames, so a loop inside a `map` callback cannot be
  suspended (Lua's "yield across a C-call boundary").
- Many connections: `http::serve(init, apply, view)`. Each is a state value, no stack; the Host picks the next event of any of them.
- Both run the same `apply` and `view`. `tui::run(init, apply, view)` is the loop above, written once in std.

## 7. Recommended shape (key example)

```
 sources (keys, files, jobs)                     ┌──────────────► screen
        │ events, one at a time                  │ difference
        ▼                                        │
   apply(state, event) ──► state ──► reactive functions (`use`)
        │                                        │ difference
        └──► actions: once, in order             └──────────────► jobs ──► events
```

Plain valo, runs today (checked with `valo run`; std would provide `file_changed`, `key`, `job_done`, `log`):
```
def idle as
    sent: int = 0
def sending as
    file: str
    attempt: int = 1
def failed as
    file: str
    attempt: int
    why: str
def sync_state as idle | sending | failed              # machine 1; S18 variants later

def file_changed as
    path: str
def key as
    name: str
def job_done as
    id: str
    result: str ! err
def event as file_changed | key | job_done

def app as
    files_updated: int = 0
    queue: list[str] = []
    sync: sync_state = idle()

def log as
    text: str
def step as
    state: app
    actions: list[log] = []

fn apply(s: app, e: event) -> step
    | s, e: file_changed ~> step(state=next(app(**s, files_updated=s.files_updated + 1, queue=s.queue + [e.path])))
    | s, e: job_done ~> finish(s, s.sync, e.result)
    | s, e: key if e.name == 'r' ~> step(state=retry(s, s.sync))
    | s, _ ~> step(state=s)

fn next(s: app) -> app
    match s.sync:
        i: idle if len(s.queue) > 0 ~> app(**s, sync=sending(file=s.queue[0]), queue=[q for q in s.queue if q != s.queue[0]])
        _ ~> s

fn finish(s: app, st: sync_state, r: str ! err) -> step
    | s, w: sending, ok(_) ~> step(state=next(app(**s, sync=idle())), actions=[log(text='sent {w.file}')])
    | s, w: sending, err(e) ~> step(state=app(**s, sync=failed(file=w.file, attempt=w.attempt, why=str(e))), actions=[log(text='failed {w.file}: {e}')])
    | s, _, _ ~> step(state=s)

fn retry(s: app, st: sync_state) -> app
    | s, f: failed ~> app(**s, sync=sending(file=f.file, attempt=f.attempt + 1))
    | s, _ ~> s

fn sync_text(st: sync_state) -> str
    | _: idle ~> 'idle'
    | w: sending ~> 'sending {w.file} (attempt {w.attempt})'
    | f: failed ~> 'failed {f.file}: {f.why} - press r'
```
New, PROVISIONAL (`live`, `use`, std module `tui`):
```
fn status(state: live app) -> str
    let count = use state.files_updated
    '{count} files updated'

def sync_bar as
    state: live app
    fn line() -> str
        let st = use self.state.sync
        sync_text(st)

fn view(state: live app) -> tui::frame
    let top = use status(state)
    let bottom = use sync_bar(state=state)->line()
    tui::lines([top, bottom])

fn jobs(state: live app) -> list[tui::job]
    let st = use state.sync
    let always = [tui::keys(), tui::watch('src')]
    match st:
        w: sending ~> always + [tui::put(id='{w.file}#{w.attempt}', url='https://nas/{w.file}', path=w.file)]
        _ ~> always

tui::run(app(), apply, view, jobs)
```
Sources send std event records, so sources and jobs need no callback; the program lists the ones it handles in its `event` union.
Checked: with `live`, `use` and `tui::` replaced by plain stand-ins this part runs as well; `live` and `use` are the only new syntax.

One batch, event `job_done('a#1', err('timeout'))`:
1. `apply` → `sync = failed(a)`, actions `[log('failed a: timeout')]`. `files_updated` unchanged.
2. Action: the log line is printed above the screen, once.
3. `view`: check `status` first: its `files_updated` is equal → not re-run. `sync_bar->line`: `sync` changed → re-run → new text → `view` re-runs.
4. `jobs` re-runs: `put a#1` is gone. It had finished; if it had not, it would be cancelled. `keys` and `watch` are unchanged and keep running.
5. The screen difference is one line. Pressing `r` later gives `attempt=2` → new id `a#2` → a new request.

The same in naive React style (`use` + effects in one function), and what goes wrong:
```
fn status(state)                                   # not valid in the recommended shape
    let count = use state.files_updated
    let st = use state.sync
    print('{count} files updated')                 # prints again for every re-run, also when only `sync` changed
    if st == sending: http::put(url, body)         # a new file event re-runs this: second upload of the same file
```

Check of the example against §4: R1–R15 hold by construction, if the guard (§2) exists. R16, R17, R19, R20 depend on the runtime.
R18 holds for `apply` today. R9/R4 also apply to transitions (§5.10). Known weak points: a duplicate path in `queue` is sent once, `job_done` is accepted by state and not
compared with `id` (the runtime drops late results, R16), and `sync_text` is not checked for exhaustiveness.

### 7.1 Alternative: a `while` loop over stateful objects (user's proposal, PREFERRED direction)

User's form: `while http and screen do` with `http->on_request(f)`, `screen->render(header(), …)`, `screen->on_keypress(g)`. The loop runs on
every change and ends when the objects are closed. Nested loops pause the outer one. Precedents: immediate-mode UI (the program owns its
state and describes everything each round; it "does not need a continuous loop", and the library may retain state [25]); Go `select`
(blocks until one case can proceed, page summary [26]); truth hooks (`__bool__` [27]).

**Verdict: simpler.** One visible loop replaces `tui::run`, `jobs`, event unions, `step.actions`, and with the change below also `live` and `use`.

Changes proposed to the user's form:
```
fn press(s: app, k: key) -> app                      # handler: (state, event) -> state, may have effects
fn handle(s: app, r: request) -> app
fn header(n: int) -> view                            # cached: returns `view`, pure

let last = while http or screen with s = app() do
    http->on_request(handle)
    screen->render(header(s.files_updated), body(s.sync), footer())
    screen->on_key(press)
```
1. *The example has no place for state.* `header()` takes nothing and valo has no mutation, so a handler cannot change what `header()` shows.
   PREFERRED: the loop owns it (`with s = app()`); handlers return the next one; the loop's value is the last one. A shared cell with
   `update(s => …)` also works, but brings back identity, hidden reads (so `use`) and many writers (§5.5).
2. *`and` ends when EITHER closes.* "Until both are closed" is `or`. Both are useful. The header reads as the end condition (R8).
3. *Truth of objects.* `and`/`or` accept only bool (R0203 today, S11). Options: `screen->open()` in the condition, or a hook `fn bool()` like
   `str`/`len` (C3), used only in `while`. PREFERRED the hook, not for `if`. It must return bool, without effects. The condition sees `s`: `while screen and not s.quit`.
4. *`on_…` declares, it does not call.* A pass has fixed phases (R10, R11, R14):
   a. body, no effects: handlers and view are collected → b. screen difference → c. wait for ONE event of the objects in the header →
   d. its handler runs, effects allowed → e. its result is the new `s` → condition → next pass.
   If `on_key` called the function at once, a handler below `render` would change state already drawn in the same pass.
   Handlers are replaced every pass: no unsubscribe, no leak, no stale capture (a pass follows every change). `if st == 'edit': screen->on_key(edit)` works.
5. Two handlers for one event in one pass = error. No handler: keys are dropped, a request gets an automatic 503. `resize` and `close` are always handled.
6. Work started by state (§6 jobs) is declared in the body as well: `http->request(id='a#1', …, on_done=f)` starts when first seen and is
   cancelled when absent. No separate `jobs` function.
7. Effects live in handlers, so they run once per event (log, reply, save). Cost: handlers are no longer pure, so replay (R19) must record at the Host
   (S22 plans that), and unit tests need the mock Host or a pure helper the handler calls.
8. One event per pass (no batches): no state is skipped, §5.9 disappears. Bursts cost a pass each; drawing may be limited to 60 per second.

**Nested loops.** A `while` inside a handler runs to its end before the handler returns: the outer loop is paused by the ordinary call stack, no
coroutine. `let yes = while dialog with a = draft() do …` gives a value back. Only one loop waits at any time. Rules:
- Not in a body (phase a): the outer view would be half built from an old `s`. Only in handlers (and in functions they call).
- The header lists what the inner loop waits for. Events of other objects queue (bounded); when full, requests are refused and keys dropped.
  So an open dialog stalls `http`, unless the inner header names `http` too. This is the price of "only one loop".
- The inner loop needs its own object (`screen->dialog()`), or closing it would close the outer screen. On return the outer view is drawn in full.
- The loop must be bytecode, not a native: through `call_value` nesting would count against `MAX_REENTRY` (200).
- Objects are released by their scope (§6.1), not by the loop: an inner loop must not close what the outer one uses.

**Function parameters typed by signature.** Exists today: `def on_key as (app, key) -> app`, used as a parameter type; functions, lambdas and
`a->m(_)` can be passed. Reproduced gaps: only the number of parameters is checked when passed. A handler with wrong types is accepted and
fails at the first event (R0204), or never; a wrong lambda result type is not noticed at all (`-> str` returned a list). Needed:
- compile-time check when the argument is a known fn (its annotations are required, S13), part of E0404;
- run-time check of declared types when a closure is passed (`Proto` lacks parameter types today);
- the result of a handler checked against the state type at phase e.

**Cached call stack.** It is not a stack (stacks are gone when calls return) but a tree of finished calls.
- *With state passed as arguments there is nothing to look up.* Values are immutable and view functions pure, so equal arguments mean an equal
  result, for the function AND all its children. Same arguments → reuse the result, skip the subtree without visiting it.
  "Do the children have changed subscriptions?" never arises. Dependencies are visible at the call: `header(s.files_updated)`.
- *With `use` inside functions* the child question is real. Each record then stores a 64-bit mask of the paths read in its subtree; a pass computes the mask of
  changed paths; `mask & changed == 0` and equal arguments → skip. Collisions only re-run too much. A changed child can be re-run directly from
  its stored arguments, without its parent's frame; only if its result differs does the parent re-run (else cutoff). A record needs its OWN mask
  too: if the parent itself is changed, it goes first, because the child's arguments may be old.
- Compose does not skip functions with a return value [28]: the return value problem of §5.1 again. Pure functions and stored results solve it here.
- Which functions: only those declared `-> view`. Visible in the header, no marker, no cost for small helpers (46 ns a call, cheaper than a record).
- Arguments that are functions: React's `memo` fails for closures made during render [29]. valo captures by value, so two closures are equal if
  code and captures are equal. Needs the total equality of §8.1 (`==` on functions is R0205 today).

Memory layout: a slab `Vec<Record>`, children linked by `u32` indices (`first`, `next`), one argument `Vec` per function call or a shared pool. A
re-run walks its old children with a cursor and matches by call site, then by order (Compose: call site, then execution order [28]). Match → keep the
subtree in place, O(1). No match → new record. Not reached → freed. No hash lookup. Inserting at the front of a list shifts all
later items (arguments differ, all re-run); a key argument can come later.

Prototype (Rust, flat pre-order `Vec`, walk only, functions not executed, 2 arguments per call; lower bound): 104 B per call
(56 record + 2 × 24 arguments; the links add 8).

| Calls | Shape | Memory | Nothing changed | 1 path changed (mask) | re-run / checked |
|---|---|---|---|---|---|
| 101 | 1 × 100 | 10 KB | < 0.01 µs | 0.3 µs | 3 / 101 |
| 1111 | 10 × 10 × 10 | 113 KB | < 0.01 µs | 1.1 µs | 43 / 271 |
| 1001 | 1 × 1000 | 102 KB | < 0.01 µs | 2.9 µs | 17 / 1001 |
| 11111 | 10⁴ | 1.1 MB | < 0.01 µs | 13 µs | 425 / 2681 |

Ideal re-runs are the depth (2, 4, 2, 5); the rest are mask collisions (more than 64 paths). Wide lists, not depth, cost time. All of it is below one re-run of 100 rows
(16 µs, §8.1), so v1 needs no cache at all (L0) and the semantics do not change when it is added.

Desugaring: a tail-recursive function (body → wait → one handler → itself), the shape tested in §6.1. Simulated in plain valo with two handler
types, two event kinds and a nested loop in a handler: works.

| | §7 (`live`, `use`, `tui::run`) | User's form as written | §7.1 as changed |
|---|---|---|---|
| New syntax | `live`, `use` | `while`, `do`, `use` | `while … with … do` |
| New kinds of value | `live` | objects, state cell | objects, `view` |
| Dependencies visible at | `use` lines | `use` lines | arguments |
| Cache needs | recorded paths | masks + arguments | arguments |
| Effects | data, run by Host | in callbacks | in handlers |
| Pure transitions, easy replay | yes | no | handlers may be pure, not enforced |
| Many concurrent sessions | yes (`serve`) | no | no; needs §6.1's declarative form |
| Passing values down | `live` once | nothing | every value (or whole records) |

Left open: `do` against `:` (blocks use `:` everywhere else; PREFERRED `:`), S15 says "no `while` statements" (must be revised: this one is an
expression), and several sessions: a web server with a view per client does not fit one loop with one `s`.

## 8. Implementation notes, prerequisites, order

Rejected: implicit tracking, setters, `on change` handlers, hook order rules, resuming at the `use` line (needs continuations and replays
half of a function with old locals). Deferred: several state owners, per-row nodes, async/await, streams (Q-S23), layout and widgets.

Likely touch points: `token.rs`, `parser.rs` (`use`, `live T`), `resolve.rs` (legal places, R3), `chunk::Type` + `find_mismatch` (`live`),
`value.rs` (`Value::Live(id)`), `vm.rs` (node table, guard, total equality), `host.rs` (events, screen), LSP hover ("re-runs on …").
Path reads compile to one opcode: record (live id, path, value) in the running node.

| Step | Content | Needs | Useful alone |
|---|---|---|---|
| 1 | Total equality function in the VM | – | yes, also fixes tests that compare machine states |
| 2 | `Host`: next event (with timeout), monotonic clock, screen region, restore; `TestHost` scripts | – | yes |
| 3 | `tui::run(init, apply, view)` with a plain `view(state)`: Elm shape, no `use` | 1, 2 | yes, proves the event and log model |
| 4 | Effect guard for functions called by the loop | 3 | yes |
| 5 | `live T`, `use`, nodes | 1, 4 | the feature |
| 6 | Jobs: timer, keys, watch; then process (M14), HTTP (`ureq` in a thread, data only) | 2, 3 | |
| 7 | Record/replay, "why re-run" trace, S18 variants with exhaustiveness | 5, 6 | |

Revision 2: interpreter items 1 and 2 of §8.1 come first; step 5 starts at level L0/L1, nodes only when a measurement asks for them.
Step 3 before 5 is deliberate: it tests whether `use` is needed. For a small screen, re-running the whole view per batch is cheap
enough; `use` pays off for readability (visible dependencies) first, for speed second.

### 8.1 Memory and speed

Measured on one machine (release, best of 5, loop and setup subtracted, about ±10 %; repeat before relying on single numbers):

| Operation | Time |
|---|---|
| fn call with a checked `int` · field read · match on two record types | 46 · 26 · 66 ns |
| small view (2 reads + interpolation) · method call with construction | 153 · 103 ns |
| native → valo callback (`call_value`) | 75 ns |
| view of 10 / 100 / 1000 rows joined to text | 1.6 / 16 / 155 µs |
| copy-update of a record, 3 scalar fields | 0.19 µs |
| same with a `list[str]` field of 10 / 1000 / 10 000, untouched | 0.2 / 2.5 / **24 µs** |
| same, field typed `any` | 0.16–0.18 µs at every size |
| `q + [x]` on 10 / 1000 / 10 000 | 0.1 / 5 / **47 µs** |
| `==` of two equal lists of 10 000 str · of a list with ITSELF | 34 µs · **17 µs** |
| passing 1000 strings to a `list[str]` parameter · `any` parameter (whole round) | 2.8 · 0.3 µs |

Sizes: `Value` 24 bytes, instruction 4, `Frame` 56 (computed from its fields).
Node-table prototype (Rust, outside the VM: hash lookup + compare 3 recorded values; a lower bound, real keys and paths cost more):

| Nodes | Memory, 3 deps each | Full check, 1 value changed | Reverse index (path → readers) |
|---|---|---|---|
| 10 | 2.4 KB | 0.08 µs | + about 200–260 B per node, |
| 1000 | 245 KB | 9 µs | 7–22 ns per lookup |
| 100 000 | 23 MB | 1.6 ms | |

About 240 B per node (80 node + 3 × 32 deps + arguments + index), without its result text.

**What this says**
1. *For a screen, caching hardly matters.* Re-running 100 rows costs 16 µs, 0.1 % of a 60 Hz frame. A small reactive fn takes 150 ns; checking it
   costs at least 10 ns, more likely 30–60. Caching saves about 0.1 µs per function for 240 B. It pays above roughly 1 µs of work.
2. *State updates are the real cost.* One changed int next to a 10 000-element `list[str]` costs 24 µs because a copy checks every field again (C1).
   An append costs 47 µs: the old state still holds the list, so `make_mut` must copy. Both exceed a whole 100-row view.
3. *The change check must be new code.* `==` walks even a list that is the same object. Pointer-first makes "unchanged" constant time.
4. *There is no expensive context switch.* Re-running from the first line keeps no registers: a context is (fn, arguments, deps). Resuming at
   the `use` line would keep a stack per context: for 3 frames of 10 registers 3 × (56 + 240) ≈ 0.9 KB, plus the yield-across-native problem.

**Lookup: check on demand or subscriber lists?**
- On demand (Salsa): walk the last pass's nodes, compare recorded values. O(nodes) per pass, no reverse links, nothing to unsubscribe.
- Subscriber lists (signals): O(readers of the changed path) per event, roughly doubles memory, must be maintained when branches change dependencies.
- Below about 10 000 nodes on-demand is under 0.1 ms. PREFERRED on demand. Skip the walk when the pointer of the whole state is unchanged.

**Three levels, same language semantics (§5.1)**

| Level | Keeps | Memory | Per batch | When |
|---|---|---|---|---|
| L0 | nothing; view re-runs | 0 | whole view | v1; terminal tools |
| L1 | deps of each root | 32 B per distinct path | compare paths, then whole view or nothing | idle screens, many connections, snapshot streams |
| L2 | node per `use f(…)` | 240 B + result | walk nodes, re-run changed ones | expensive parts, measured |

Estimate for 10 000 connections (4 state fields, 10 paths, 10 nodes each): state 1.4 MB; L1 + 3.2 MB; L2 + 24 MB and results; suspended loops
instead 9 MB; last text at 1 KB each 10 MB, as a hash 0.08 MB. So: L1 and hashes, no stacks.
L2 could be chosen per function: `@memo` (named in `plan-stage-3.md` §4) is the natural spelling. Bound: nodes of the last pass only.

**Interpreter work, by value**

| # | Change | Gain | Useful without reactivity |
|---|---|---|---|
| 1 | Do not re-check spread fields in `t(**x, f=…)` when `x` is a `t` (immutable, already checked) | 24 µs → about 0.2 µs | yes |
| 2 | Pointer-first total equality | 17 µs → ns | yes |
| 3 | Persistent lists and dicts (`imbl`, already planned) | append O(n) → O(log n), but slower small lists and reads: measure | yes |
| 4 | A `USE` opcode that pushes an ordinary frame with a "store result in node" mark | hit: no frame; no `MAX_REENTRY` limit (200 nested `use`) as with `call_value` | – |
| 5 | Field index known from the record type (`Resolved` types, else a small per-site cache) | part of 26 ns | yes |
| 6 | Interned paths; node id cached per call site, hash only as fallback | part of the hit cost | – |
| 7 | One effect-guard flag, tested only when an `effect` native is called | no cost elsewhere | – |

Not worth it now: per-expression nodes, parallel re-runs (`Rc`), resumable functions. GC: `Rc` frees at once; state is a tree without back links,
so no cycles, but dropping a large old state is O(size) at that moment.

## 9. Open questions (defaults apply)

| Q | Question | Options | Default |
|---|---|---|---|
| 1 | Header form | `live T` parameter / `reactive fn` / inferred | `live T` |
| 2 | Caching (not a language rule any more) | L0 / L1 / L2 (§8.1) | L0 first, then L1; L2 per function when measured |
| 3 | Screen output | return a `frame` / captured `print` per function | return |
| 4 | Writing | event + transition / setters / both | event + transition |
| 5 | `use` position | only `let x = use …` / any expression | only `let` |
| 6 | Read without subscribing | none / `peek state.x` | none in v1 |
| 7 | Fault in a re-run | stop / keep last screen | stop |
| 8 | Passing `live` down | explicit parameter / ambient inside `tui::run` | explicit |
| 9 | Non-terminal use (daemon, server) | same loop without `view` / separate module | same loop; name `tui` then too narrow |
| 10 | Action in the transition's result | `step` record / tuple `(state, actions)` | record |
| 11 | Job result typing | `str ! err` / generic `job[T]` | `str ! err` until generic `def` exists |
| 12 | View on a pipe (`stdout` not a terminal) | final view only / every pass / error | final view only |
| 13 | End of a loop | state condition / `stop` in `step` / `self->end()` | state condition; `self->end()` only as an event, if at all |
| 14 | Loop form | tail-recursive fn in a scope native / declarative `run` / `while … with s = …` (§7.1) | `while` as sugar over the first |
| 15 | Where state lives | loop variable / shared cell / `live` parameter | loop variable (§7.1) |
| 16 | `on_…` in a body | declare, run after the body / call at once | declare |
| 17 | Object in a condition | `bool` hook, `while` only / explicit `->open()` | hook |
| 18 | Which functions are cached | `-> view` only / all called in a body / `@memo` | `-> view` |
| 19 | Events of the outer loop during an inner one | queue, then refuse / run their handlers / error | queue, then refuse |

## 10. Sources

1 https://react.dev/reference/react/use · 2 https://acko.net/blog/react-the-missing-parts/ · 3 https://react.dev/reference/rules/components-and-hooks-must-be-pure
4 https://react.dev/learn/you-might-not-need-an-effect · 5 https://github.com/vadimdemedes/ink (readme, `<Static>`)
6 https://pkg.go.dev/github.com/charmbracelet/bubbletea (`Println`) · 7 https://developer.android.com/develop/ui/compose/side-effects
8 https://github.com/tc39/proposal-signals (README, Stage 1; second half read as summary)
9 https://docs.solidjs.com/v2/reference/reactivity/create-effect and https://www.infoq.com/news/2026/05/solidjs-2-async/ (search excerpts only; the docs page gave 404)
10 https://mobx.js.org/reactions.html, https://mobx.js.org/understanding-reactivity.html (second: search excerpt) · 11 https://svelte.dev/docs/svelte/$effect
12 https://riverpod.dev/docs/concepts2/refs; lint: https://nikoro.github.io/many_lints/docs/rules/riverpod-state/avoid-ref-read-inside-build (search excerpt)
13 https://textual.textualize.io/guide/reactivity/ (first half read in full) · 14 https://guide.elm-lang.org/effects/http · 15 https://guide.elm-lang.org/effects/time
16 https://ratatui.rs/concepts/application-patterns/the-elm-architecture/ · 17 https://day8.github.io/re-frame/a-loop/, https://day8.github.io/re-frame/EffectfulHandlers/
18 https://stately.ai/docs/invoke · 19 https://salsa-rs.github.io/salsa/reference/algorithm.html
20 https://phoenix-live-view.hexdocs.pm/Phoenix.LiveView.html, https://phoenix-live-view.hexdocs.pm/assigns-eex.html
21 https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/-state-flow/ · 22 https://html.spec.whatwg.org/multipage/server-sent-events.html
23 https://elixir.hexdocs.pm/GenServer.html · 24 https://hackage-content.haskell.org/package/base-4.22.0.0/docs/Control-Exception.html (release guarantee: page summary only)
25 https://github.com/ocornut/imgui/wiki/About-the-IMGUI-paradigm (draft page) · 26 https://go.dev/ref/spec#Select_statements · 27 https://docs.python.org/3/library/stdtypes.html#truth-value-testing
28 https://developer.android.com/develop/ui/compose/lifecycle (the slot-table article was blocked) · 29 https://react.dev/reference/react/memo
Also: https://github.com/JakeWharton/mosaic · https://github.com/janestreet/bonsai_term · https://en.wikipedia.org/wiki/Reactive_programming (glitches)
Not read, no claim rests on them alone: Elm "A Farewell to FRP" (empty page), Electric Clojure semantics, Brick guide (503), Bonsai API, Verse `when`.
