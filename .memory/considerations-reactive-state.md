# Considerations: reactive state, events and side effects

Status: CONSIDERATION 2026-11-29. Nothing here is decided or implemented. All new syntax is PROVISIONAL.
Consumed by AI agents. Decided syntax goes to `decisions-syntax.md`; references S/D/M/E/R-codes are to the files in `.memory/`.
Facts about valo were checked on branch `i0-c4` (3b518ee plus the uncommitted single-quote string change, S12). Sources are in §10; `(unverified)` = primary page not read; table cells and remarks without a number are general knowledge.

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
Nodes not used in a pass are dropped after it. So there is no disposer for users to forget (MobX's leak). Job end is the only cleanup (R16).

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

Step 3 before 5 is deliberate: it tests whether `use` is needed. For a small screen, re-running the whole view per batch is cheap
enough; `use` pays off for readability (visible dependencies) first, for speed second.

## 9. Open questions (defaults apply)

| Q | Question | Options | Default |
|---|---|---|---|
| 1 | Header form | `live T` parameter / `reactive fn` / inferred | `live T` |
| 2 | Return value of a re-run | cached node + `use f()` / nearest root / `()` only | cached node |
| 3 | Screen output | return a `frame` / captured `print` per function | return |
| 4 | Writing | event + transition / setters / both | event + transition |
| 5 | `use` position | only `let x = use …` / any expression | only `let` |
| 6 | Read without subscribing | none / `peek state.x` | none in v1 |
| 7 | Fault in a re-run | stop / keep last screen | stop |
| 8 | Passing `live` down | explicit parameter / ambient inside `tui::run` | explicit |
| 9 | Non-terminal use (daemon, server) | same loop without `view` / separate module | same loop; name `tui` then too narrow |
| 10 | Action in the transition's result | `step` record / tuple `(state, actions)` | record |
| 11 | Job result typing | `str ! err` / generic `job[T]` | `str ! err` until generic `def` exists |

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
Also: https://github.com/JakeWharton/mosaic · https://github.com/janestreet/bonsai_term · https://en.wikipedia.org/wiki/Reactive_programming (glitches)
Not read, no claim rests on them alone: Elm "A Farewell to FRP" (empty page), Electric Clojure semantics, Brick guide (503), Bonsai API, Verse `when`.
