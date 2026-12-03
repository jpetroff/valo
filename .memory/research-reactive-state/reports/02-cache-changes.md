# P2 — Cached functions, io, and "what changed"

Pass report, 2026-11-30. Nothing here is implemented; `@cached`, `changed(…)`, `on … from old`, `on screen->draw():` are PROVISIONAL.
Run: plain valo on the built binary (`p2/*.vl`), two small Python simulations (`p2/policy.py` cache policies, `p2/deliver.py` lost/repeated lines). The rest is design.

## 1. Short answer

1. **`@cached` above a pure top-level fn or method.** Its result depends only on its parameters (+ receiver). Nobody can observe whether it ran, only how long it took.
   An effect inside is a compile error; what the compiler cannot see ("maybe io", S22) is caught by a run-time guard.
2. **Two arguments are equal if no program could tell them apart** ("the same"). That is *stricter* than `==`: today `==` values can give different results (§2.3). One relation for `@cached`, `on` lines and marks.
3. **Rendering needs no mark of its own on functions.** Drawing is an effect, so `@cached` on it does not compile, and everything not marked always runs.
   What is needed is an arm that runs in *every* cycle and in a fixed order: value arms do not give L6 (§3).
4. **IO is never cached by arguments. IO stands in arms, and the `on` line is the key**: it runs when what it lists changed, its result goes into state, and everybody reads the state (§4).
5. **Marks are a comparison of two versions, per reader**: `changed(state.port)` = "differs from the version this arm last handled successfully". Not flags stored in the value (§5).
6. **`on x from old:` becomes its own kind, the *change arm*:** never at entry, only on a change, may read anything. It replaces `@ref` for "send since last" in two lines and
   loses nothing when states are skipped or an arm fails (§4.3).
7. Marks say *which*, arms say *when*. Neither is redundant, but the arm comes first (§6). **Marks must not be used to skip work; `@cached` is for that** (§5.5).

## 2. (a) `@cached`

### 2.1 Facts from other systems

"read" = I read the source text of the page/file; "summary" = tool summary with quotes.

| Source | Fact | Use |
|---|---|---|
| Salsa [1] (read) | program must be "a purely deterministic function of its inputs, or else this whole setup makes no sense". Re-executed with equal result: "*backdate* the result, meaning … even though the inputs changed, the output didn't". Unbounded by default, `lru = 128` opt-in | purity; early cutoff (§2.5) |
| React `useMemo` [2] (read) | compares with the last render only, `Object.is`; "You should only rely on `useMemo` as a performance optimization. If your code doesn't work without it, find the underlying problem" | unobservable |
| React rules [3] (read) | "Side effects should not run in render, as React can render components multiple times" | opposite choice to L6, see §3 |
| React Compiler [4] (read) | arrow in a prop "creates a new function every time the component renders … breaking memoization" | compare closures by code + captures |
| React `cache` [5] (read) | "will also cache errors"; invalidated per server request; two calls of `cache(f)` = two caches | `err` cached; one cache per fn |
| Python `lru_cache` [6] (read: docs summary + source) | `f(a=1,b=2)` and `f(b=2,a=1)` "may have two separate cache entries"; keeps "references to the arguments and return values"; does not make sense for "functions with side-effects … impure functions such as time() or random()"; exceptions are not stored (source: `cache[key] = result` after the call); methods hold `self` alive [7] | key after defaults; bound; pure |
| Reselect FAQ [8] (summary) | shared selector with different arguments needs a larger `maxSize` or weak maps | one result per fn is not enough |
| Typst comemo `evict` [9] (summary) | age "grows by one during each eviction and is reset to zero when the result produces a cache hit" | generations (§2.4) |
| Svelte `$derived` [10] (read) | "referentially identical to its previous value, downstream updates will be skipped" | cutoff |
| Incremental [11] (read: cutoff part) | default cutoff `phys_equal`, changeable per node; `derivedStateOf` in Compose [12] "is expensive, … only … when a result hasn't changed" | pointer first |
| Compose strong skipping [13] (read) | unstable parameters by `===`, stable ones by `equals`; comparing every element "can be slower … or recomposing directly"; lambdas remembered by captures | pointer first, then content |

### 2.2 Who may carry it

```
@cached
fn wrap(lines: list<str>, width: int) -> list<str> = …

@cached
fn paint(s: str) -> () = print(s)
# error: `paint` is cached but has an effect: `print` (line 2)
#   Help: return the text and print it outside; a cached fn may not run at all
@cached
@needs(state: board)
fn header(width: int) -> str = 'port {state.port}'
# error: `header` is cached but needs `state: board`        (P1 rule 7)
```
| Case | Rule |
|---|---|
| io, sending, `live` (directly or through calls) | compile error with the call chain, from S22's fixpoint |
| "maybe io" (call of an unknown fn value, unknown receiver, `str` hook) | allowed; a run-time guard: an io native while a cached fn is running = fault, names both |
| open needs | error (P1) |
| parameter defaults | count as body: `t: float = time::now()` is an error (defaults run at each call, verified `defio.vl`) |
| top-level `let` it reads | fine: immutable, constant for the program (verified `global.vl`) |
| local `fn`, lambda | not allowed: captures would be inputs outside the signature. (A *called* closure is fine) |
| function parameters | allowed; same = same code and same captures; a capture that is live is an error (P1) |
| methods | allowed; `self` is the first part of the key, whole. `state->view(w)` therefore runs after *every* change of `state`. Better a fn of the needed fields. (The compiler may later narrow the key to the fields read: unobservable) |
| generics | nothing special: the key is values |
| `overload` family | not in v1 (as S31.4) |
| class `on` lines, hooks, operators, `done` | not allowed; they may call cached fns |
| marks (`changed`, `from`) | impossible: they need an open object. A parameter is a plain value |
| `assert`, `err`, `?` | allowed: deterministic |

### 2.3 Equality: "the same"

`==` is not usable, for two reasons. It is partial (R0201 on mixed types, R0205 on functions, NaN), and it is **not enough**: verified,
```
let a = {'x': 1, 'y': 2}
let b = {'y': 2, 'x': 1}
a == b                      # true
a->keys() == b->keys()      # false        → @cached fn first_key(d) would return the wrong key
0.0 == -0.0                 # true, but str() gives '0.0' and '-0.0'
context(err('x'), 'one') == context(err('x'), 'two')     # true; a program sees no difference today, but the report of an unhandled err (R0601) prints the chain
```
Rule: **same(a, b) holds if no valo expression can tell a from b.** Total, never fails.

| Values | Same if |
|---|---|
| same pointer | yes, at once (also for lists of any size, and for lists containing NaN or functions) |
| int, bool, str, `none`, `()` | same type and value; `1` and `1.0` differ |
| float | same bits (so NaN = NaN, `0.0` ≠ `-0.0`) |
| list, tuple | length, then elements |
| dict | the same keys **in the same order**, same values |
| record | same `def`, fields |
| ok / err | payload **and** context chain (visible in the R0601 report; careful choice) |
| fn | same code and same captures; partials likewise; otherwise not |

Only cost: two separately built equal lists are walked (18 µs per 10 000, note §5.3). It stops at the first difference and, after a run that returned an equal result, §2.5 makes the next comparison a pointer test.

### 2.4 How many results, how long

Simulated (`policy.py`, hit rate, "most kept"):

| Trace | last, per fn | last, per call place | LRU 128 | used in the last cycle | **last cycle in which the fn was called, and the newest 64** |
|---|---|---|---|---|---|
| one state, 15 % of events touch it | 86 %, 1 | 86 %, 1 | 86 %, 128 | 86 %, 2 | 86 %, 65 |
| two boards, one fn | **0 %** | 84 %, 2 | 84 %, 128 | 84 %, 4 | 84 %, 66 |
| 200 rows in `map`, one changes | **0 %** | **0 %** | **0 %** | 99 %, 201 | 99 %, 201 |
| undo/redo between two values | 67 % | 67 % | 99 % | 67 % | 99 %, 2 |
| popup shown every 10th cycle | 97 % | 97 % | 97 % | **0 %** | 97 %, 1 |
| 200 rows, drawn every 10th cycle | – | – | – | 31 % (+ newest 64) | 97 %, 200 |

- One result per fn (the note's `@memo`) fails as soon as two things use the function. Per call place needs identities of places: that is the machinery of hidden references; it also fails in `map`.
- Recommended: **one cache per function, for the whole program. A result stays while it was used in the last cycle in which the function was called; the newest 64 always stay.**
  A cycle = one round of §4.3 until the VM sleeps. Outside blocks there are no cycles: the newest 10 000 stay. `@cached(100000)` raises this number (proposed; PROVISIONAL).
- It may be dropped at any time without changing the program. So no `clear()`, no statistics in the language; `valo run --trace=cache` prints hits and misses.
- Nothing to undo, roll back or close: entries are facts about pure functions, not state. Two blocks share them safely.

### 2.5 Details

- **Key = arguments after defaults and checks, plus `self`.** `f(x)` and `f(x, k=2)` with default 2 are one entry (Python: two).
- **Early cutoff**: if a new result is the same as a recent one, the old object is returned. Then everything after it compares by pointer (Salsa "backdate", TanStack "structurally shared" [14]). Invisible.
- **`err` is cached** like any result: it follows from the arguments. Faults are not (the program, or the arm, ends); the next call runs again.
- **Recursion** goes through the cache: `@cached fn fib(n)` is linear. A call with the same arguments that is still running can never finish: fault "`f(3)` needs its own result" instead of 200 000 frames.
- **Own tail calls are not looked up**: they are jumps (S31), so `@cached` + `@tail` loops keep constant stack; only the outside call is stored.
- **`@acc` + `@cached`**: only outside calls are looked up. Own calls carry accumulators, which are not in the key. Legal together, in any order.
  A cached call in tail position of *another* fn is a tail call of that fn; mutual tail recursion through a cached fn uses stack (the result must be stored afterwards).
- **Tests**: empty cache at the start of each `test`. `valo test --check-cache`: on every hit also run and compare (React Strict Mode calls twice [2]); finds holes in the guard, not in user code.
- **Memory**: entries keep arguments and results alive. Documented, as Python does.

### 2.6 Options

```
A  @cached        fn wrap(lines: list<str>, w: int) -> list<str>     # pure, key = arguments
B  (nothing)      the compiler caches pure fns where it thinks it pays                    # React Compiler
C  let rows = once lines, w: wrap(lines, w)                           # at the call, deps listed (useMemo)
D  @cached        also io and needs, dependencies recorded while it runs                  # Salsa, MobX
```
| | A | B | C | D |
|---|---|---|---|---|
| Readability | visible at the definition, not at the call; but there is nothing to know at the call | nothing visible | visible, list can be wrong | key invisible |
| Composition | any caller, any place | same | needs a place identity (= `@ref` again) | hidden keys cross libraries (P1 §6) |
| Predictability | meaning identical without it | same; time unpredictable | stale if a dep is forgotten | depends on recording |
| Testing | none needed | – | needs a block | needs a block |

**PREFERRED A.** Name: `@cached` (user's word; says what is true afterwards) rather than `@memo`. `@pure` + automatic caching mixes two wishes.

## 3. (b) Rendering

1. `screen->put(…)` is io on a live object, so a function that draws, or calls one that draws, cannot be `@cached` (compile error through any depth). No marker is needed on it.
2. Pure parts used by rendering may be cached: `wrap(state.lines, look.mark, width) |> each(row)`; `wrap` cached, `row` draws. That is where the time goes anyway.
3. **Value arms do not fulfil L6.** They run only if a listed value changed. Two actors:
```
on state.lines: list_view(state.lines)          # draws rows 0–20
on popup.text:  box(popup.text)                 # draws over rows 8–12
```
`state.lines` changes → only the first arm draws → the popup disappears. Skipping *one* of several drawers is wrong as soon as they overlap: result and order depend on all of them.
So drawing is all or nothing: either nobody draws (nothing changed at all) or everybody draws, in order. Ratatui: "the order in which widgets are rendered will affect the final UI"; a buffer is compared with the previous one and only the difference is written [15] (summary).

| Option | Form | Judgement |
|---|---|---|
| R1 one arm draws all | `on state, popup, look, screen.typed: app(80)` | works with no new rule; children cannot add to it: a popup block must put its state where the outer arm sees it |
| **R2 draw arm** | `on screen->draw(): app(80)` in any block | the screen sends `draw` once per cycle in which anything changed, after all value and change arms; outer blocks first, then source order; buffer cleared before, difference written after the last one |
| R3 marker on fns | `@render fn app() …` | the marker would say what the effect already says; does not give order |

PREFERRED R2 (P3 decides): no dependency list at all, so nothing can be forgotten; "every change cycle" is literally the rule; order is visible in the block structure. `screen->put` outside a draw arm = error, so nobody draws "in between".
Consequences: (i) children must be allowed to listen to `draw` of an *outer* screen: an exception to "event arms listen only to objects of their own header"; (ii) P1 rule 8 (an arm lists every need) is not needed for draw arms, only for value arms;
(iii) at draw time all objects are settled, so every function of a frame sees one version; what a send inside `body()` means is P3's question.

## 4. (c) IO

### 4.1 What others do

| System | What makes io skippable |
|---|---|
| Bazel [16] (read) | "Required inputs and expected outputs are declared explicitly for each action"; a leaked environment variable is a listed problem |
| Nix [17] (read) | a builder may use the network only if the hash of the *output* is fixed before: "carefully controlled impurity" |
| Shake [18] (read: source doc) | outside facts are *oracles*: "will be run in every build they are required, even if nothing else changes … If the result … does not change it will not invalidate any rules depending on it" |
| HTTP [19] (read: §2, §4.3) | key = method + URI, **and** freshness or a validator (`ETag`, `Last-Modified`) |
| TanStack Query [14] (read) | key is only the name; data is "stale" by default at once; `staleTime` = the programmer's bet |
| SWR [20] (read) | same key at almost the same time: "only 1 network request will be made" |
| Solid `createResource` [21] (read) | "Each change [of the source] triggers the fetcher again" |
| Excel [22] (read) | *volatile* functions: value "cannot be assumed to be the same … even if none of its arguments … has changed"; recomputed at every recalculation |
| LiveView [23] (read) | a query in a template "will never re-render … even if the number of users in the database changes"; "data loading should never happen inside the template" |

Nobody caches io by its arguments alone. Either the outside is an input with a version (Bazel, HTTP validator, Shake oracle), or somebody bets on time (`staleTime`), or it runs always (Excel).

### 4.2 Options

```
1  @cached forbidden for io; results come through arms                         on file.modified: state->load(fs::read(file.path)?)
2  @cached with a declared version                                              @cached
                                                                                fn read_at(path: str, modified: float) -> str ! err = fs::read(path)
3  = 1; the value arm is the cache
4  child block for requests                                                     on state.query:
                                                                                    with http::get(url(state.query))? as req: on req->response(r): …
```
Option 2 is unsound in two ways. The version is taken *before* the read (the file may already be newer: wrong until the next event), and equal versions do not mean equal content (two writes within the clock's
resolution: wrong forever). And the function lies: called with an old `modified` it returns new content. It is also useless for writes. If a version is wanted, the *result* should carry it.

**Rule (PREFERRED, 1 + 3 + 4): io is not a function to be cached but a reaction to be triggered.**
> Only arms do io. An arm runs when what its `on` line names has changed. What io returns goes into an object's state; reading state costs nothing. An equal result is no change, so it stops there.

In the words of L6: *the arguments of io are its `on` line*. What a cache needs is there: key = the listed values; one entry, as long as the arm lives; invalidation = an event from the outside (`file.modified`, `tick`, a button) which is also in the `on` line; early cutoff = "equal value, no version".

| Example | Code | Runs |
|---|---|---|
| Read a file | `on file.modified: state->load(fs::read(file.path)?)` | at entry, then once per change of the file. Same content → `load` gives an equal state → nothing after it runs |
| …path may change | `on state.path:` `with fs::watch(state.path)? as file: on file.modified: …` | old watch closed, new one opened |
| HTTP GET on a changed query | below | once per different query; the old request is closed, so no late answer can overwrite a newer one |
| …poll | `on state.query, clock.count:` with `time::every(60)` | + every minute (this is `staleTime`, written down) |
| …wait until typing stops | `on state.typed: with time::after(0.3) as pause: on pause->tick(): state->ask(state.typed)` | the block is replaced at each key |
| …same request from two places | open `http::get` in the outer block, both read the state it fills | once. Dedupe is sharing an object, not a hidden table |
| …A → B → A without asking again | `found: dict<str, list<str>>` in the state: `if state.query not in state.found:` | as the programmer wrote; staleness is visible |
| Expensive parse | `@cached fn parse(t: str) -> doc`, or a field computed in `on load(text)` | once per text. Field if there is one; `@cached` if many, or called from several places |
| Write a file | `on doc.text from old: fs::write(doc.path, doc.text)?` | once per cycle in which the text changed, newest text; **not at entry** (a plain value arm would write an unchanged file at start) |
| Drawing | `on screen->draw():` | every cycle |

```
on state.query:
    if state.query != '':
        with http::get('https://example.org/find?q={state.query}')? as req:
            on req->response(r): state->found(r.body)
            on req ! e: state->say('{e}')
```
Write + watch does not circle: own write → `change` → read → equal text → no new version. (Fails if the program normalises the text on load; then 100 rounds error. Document.)

### 4.3 "Send since last" without `@ref`

Three ways. `diff` and `without` are plain fns, tested (`p2/since2.vl`, 9 asserts: append, append an equal line, shrink, change in the middle, own lines, equal lines of two peers).

**(i) Change arm** — PREFERRED
```
on server->connect(c):
    with c as conn:
        on conn->line(text): out->write('{text}\n')?
        on state.lines from old:
            diff(old, state.lines).added |> each(l => conn->send(l))
```
`old` is what this arm last handled; at first, the value when the block opened. No counter. Two of the three limits of the note's §4.6 go away: lines changed in the middle and a shrunk file are handled by `diff` (common start and end removed).

**(ii) A cursor in a state object of the connection**
```
def feed as
    sent: int = 0
    on reached(n: int) = feed(**self, sent=n)
…
    with c as conn, feed(sent=len(state.lines)) as me:
        on state.lines from old:
            since(state.lines, me.sent) |> each(l => conn->send(l))
            me->reached(len(state.lines))
```
Declared, typed, visible in the header, set only by a named event: not a hidden reference. But five lines more for a number the runtime has anyway. Right when the cursor is *news for others* ("3 peers are behind") or must survive the block.
Under the present §4.2 it cannot be written as a value arm: reading `me.sent` unlisted is an error, and listing it makes `me->reached` an error. This is the first hard argument for change arms.

**(iii) With echo suppressed**: what this peer sent is real state of the connection, so it is an object:
```
def peer as
    own: list<str> = []                                        # sent by this peer, not yet come back through the file
    on got(l: str) = peer(**self, own=self.own + [l])
    on passed(ls: list<str>) = peer(**self, own=without(self.own, ls))

with c as conn, peer() as me:
    on conn->line(text):
        out->write('{text}\n')?
        me->got(text)
    on state.lines from old:
        let fresh = diff(old, state.lines).added
        without(fresh, me.own) |> each(l => conn->send(l))
        me->passed(fresh)
```
`without` removes *one* occurrence per line, which also fixes "two equal lines from two peers confuse `own`" (the third limit; tested). Compared with the `@ref` version: longer by the `def`, but the two changes have names, `peer` can be tested alone, and undo/rollback hold for it as for everything.

**What must the memory be relative to?** Simulated, 200 cycles × 50 runs:

| Lines lost / sent twice | bundles of 1–3 events | reader skips half the cycles | 10 % of arms fail halfway |
|---|---|---|---|
| since the last transition (one event) | 50 % / 0 | 75 % / 0 | 52 % / 0 |
| since the last cycle | 0 / 0 | 50 % / 0 | 5 % / 0 |
| since this arm last *ran* | 0 / 0 | 0 * / 0 | 5 % / 0 |
| **since this arm last ran *successfully*** | 0 / 0 | 0 * / 0 | **0 / 5 %** |
| cursor field, rolled back with the arm | same as the line above | | |

\* 0.6 % not yet sent when the simulation stops.
Kafka describes the last two lines as at-most-once (save position, then process) and at-least-once (process, then save position) [24] (read). Exactly once is impossible for sent bytes; losing is worse than repeating.
**So: `old` moves on only when the arm ends well.** A failed arm still does not run again by itself (note §4.4), but its next run covers the failed span too. Same property as `@ref` rule 4, without `@ref`. Cursor and state rolled back together agree with it.

## 5. (d) Marks

### 5.1 Other systems

| System | Relative to | Equal value assigned | At the start |
|---|---|---|---|
| Bevy `is_changed` [25] (read: source) | this *system's* last run: "either since the last time the system ran or, if the system never ran, since the beginning of the program" | marked: "Bevy does not compare components to their previous values"; helper `set_if_neq` | added counts as changed |
| Bevy messages [26] (read) | each reader has its own cursor: "messages this MessageReader has not seen yet" | – | – |
| LiveView `changed?` [23] (read: source) | last render, then cleared | not marked (matched against `^value`) | `__changed__: nil` → **true for every key** |
| Ecto changeset [27] (read) | the loaded data | "no changes are added (and any existing changes are removed)" | – |
| Rails Dirty [28] (read: source) | last save; `previous_changes` = the save before | "leaves the attribute unchanged"; in-place edits are missed | new object: unchanged |
| EF Core [29] (skimmed) | snapshot of values taken when tracking starts | compared with the snapshot | – |
| Immer patches [30] (read) | one producer run; list of paths | – | – |

Pattern: value comparison everywhere except Bevy, which offers `set_if_neq` because it lacks it. Systems with several readers at different times (Bevy, Kafka) keep the position **per reader**; systems with one reader (Rails, LiveView, Ecto) may keep it at the object.
valo has many arms, skipped states, failures and children: per reader.

### 5.2 Definition

> An arm's **previous version** of an object is the one it last handled successfully (event arm: the one before its event). `changed(p)` is true if the path `p` is not *the same* in the previous and the present version.

Why a comparison and not flags or ticks: versions are immutable and kept anyway; an untouched field is one pointer comparison; A → B → A between two runs is *not* a change (with ticks it would be); flags in the value would make equal values different and break `@cached`, `==`, tests.
For "marks every field on transition" (L5): the mark set *is* a function of the two versions, so it cannot be wrong, stale, or forgotten in a constructor. The VM may store it per version as bits; nothing visible depends on it.

| Question | Answer |
|---|---|
| What is a transition? | for a reader: from what it last handled to now. One bundle for an arm that runs every cycle; several, if it skipped some. P3 may change when bundles end; the definition stays |
| Equal value assigned | not marked |
| Opened, first run of a value or draw arm | no previous version: **everything marked** (first drawing must do all) |
| Change arm at the start | does not run; previous = version at opening |
| Undo, redo | a transition like any other: fields that differ are marked |
| Rollback | the failed change never was; the reader's previous version stays |
| Nested field | `changed(state.user.name)`; a path that exists in only one version (`user` was `none`) is changed |
| List | `changed(state.lines)`: the list as a whole. Which elements: `on state.lines from old` + `diff(old, state.lines)` (std). No element marks |
| System objects | the same: `changed(file.size)` |
| Several objects | `on state, file:` `if changed(file.size): …` |
| Plain value | `let s = state` then `changed(s.port)`: error "`s` is a value; only an open object has a previous version" |
| Filled by hand, `header(80, state=b)` | no previous version: everything marked. (P1 proposed "nothing"; with "nothing" a function that uses marks silently does nothing, e.g. in every test. LiveView decides the same way) |
| Set of names (logs, debugger) | `state->changes() -> list<str>`, e.g. `['port', 'status']`. Not for program logic: names are unchecked text |

### 5.3 Spelling

```
M1  if changed(state.port): …                                   # same paths as in an `on` line
M2  if state->changed(s => s.port): …                           # ordinary method + lambda; `_.port` is not a value today (E0206, verified)
M3  if 'port' in state->changes(): …                            # names as text
M4  on state from old:  if state.port != old.port: …            # two plain values
M5  if state->before().port != state.port: …                    # note §6
```
| | M1 | M2 | M3 | M4 | M5 |
|---|---|---|---|---|---|
| Reads well | best | noise | ok | well | long |
| Checked | path at compile time | at run time | typo = silent false | yes | yes |
| Total | yes | fault in the lambda on the old version (`none`) | yes | no: `!=` fails on fns, NaN | no |
| New syntax | `changed` takes a path, not a value | none | none | `from` | none |
| In nested functions | yes, by need | yes | yes | pass `old` as parameter | yes |
| Old value available | no | no | no | yes | yes |

PREFERRED **M1 + M4**: marks for "which", `from old` for "what was it". Drop `x->before()` (M5): it is per event, so an arm that handles several events sees too little. `changed` is an ordinary name today (verified);
it would be a predeclared name that only accepts a path beginning with an open name or a need.

### 5.4 In functions

```
@needs(state: board)
fn status_line(width: int) -> str
    if changed(state.port): '*** port {state.port} ***'
    else: 'port {state.port}'

on screen->draw(): screen->put(status_line(80))
```
- The need hands over the pair (version, previous version) of the running arm; the function sees the marks *of the arm that called it*. Two arms may see different marks; both are right.
- Function values and lambdas filled at mention (P1) keep the pair they were filled with.
- Functions that need the old value take it as a parameter and stay pure, cacheable, testable: `report(state, old)` (runs, `p2/hist.vl`).
- Where visible: arms, `@needs` functions, methods with needs. Not in the first lines of a block (compile error "nothing has changed yet"). Not in `@cached`, class `on` / `fn` lines (`self` is a plain value), hooks.
- Reading marks makes a function depend on history. That is why they hang on needs: the line above the function shows it, and a fn without needs is never history-dependent. Hover could add "reads what changed".

### 5.5 The trap: marks are not a cache

```
on screen->draw():
    if popup.open: popup_view()

@needs(state: board)
fn popup_view() -> ()
    if changed(state.lines): … recompute …          # wrong
```
`state.lines` changes while the popup is closed. The draw arm ran, so *it* has handled the change. When the popup opens, nothing is marked. Marks belong to the arm, not to the call; per-call memory would need an identity per place = `@ref`.
Rule for the docs: **use marks to show or send a change; never to skip a calculation. `@cached` compares with what it itself saw last, and cannot miss anything.** Possible lint: `changed(…)` in a function that is called only under an `if`.

### 5.6 Alternatives rejected

Flags inside the value (Ecto style): copies carry old marks; same value ≠ same value. Global marks "since the last transition": 50 % lost with bundles (§4.3). Visible ticks (`state.port` changed at 17, `since=me.tick`): hand-written cursors everywhere, and no old value. Change arms only, no marks: then functions several levels down need `old` passed through; acceptable as v1, but L5 asks for more.

## 6. (e) Arms and marks

| | When it runs | At entry | Reads | May skip states | For |
|---|---|---|---|---|---|
| value `on state.port:` | a listed value differs from the last handled | yes | only listed | yes | things that *exist while* a value holds: a listener, a watch, a request |
| **change** `on state.port from old:` | the same | **no** | anything | yes, `old` covers the gap | output that cannot be taken back: send, write, log |
| event `on state->use_port(p):` | each event | no | anything | no | exactly this happened |
| draw `on screen->draw():` | each cycle | yes | anything | – | the screen |

`on state.port: A` ≈ `on state: if changed(state.port): A` (the same for success, entry and skipping, by the definitions above). So for one field the arm wins: one line, checked reads, its child block is replaced only when the port changes
(with `on state:` every keystroke would close and reopen the listener). Marks add what arms cannot say: which of several listed things, inside one common reaction, or far down in functions. Guideline: *if a whole reaction depends on one field, write an arm; `changed` only inside.*
`from old` is not redundant with marks: marks give a bool. It also resolves two things in the note: the entry question (Q5) becomes a choice of the author, and "a value arm that remembers how far it came" (§4.2) no longer needs a memory.
With several listed values, one name each: `on state.lines, look.mark from lines, mark:`. `old` is the old value of the *listed path*.

## 7. Recommendation

1. `@cached` (pure, top-level fn or method, key = arguments + `self` after defaults; §2.2–2.5).
2. One relation *same* for cache, `on`, marks, "equal = no version" (§2.3). Replace "total comparison" in step 2 of the note by it.
3. No rendering marker; draw arm (P3), drawing only there.
4. IO only in arms; the `on` line is the key; async io as child block of a value arm; results into state.
5. Change arm `on x from old:`: never at entry, reads anything, `old` moves on only after success.
6. Marks: `changed(path)`, per reader, by comparison, through needs; everything marked when there is no previous version.
7. `@ref` is not needed for any example of §4.6/§4.7: `sent` → 5; `own` → state object; last result → 1.

Effect: readability: every "when" is in an `on` line, every "what memory" is a declared object or `old`. Composition: cached fns compose anywhere; marks reach nested fns. Predictability: cache unobservable; no state skipped silently. Testing: cached and reporting fns are plain calls.

## 8. Consequences for other passes

- **P1**: rule 8 not needed for draw and change arms. Filled by hand = all marked, not "nothing changed". A need is a pair; needs a fill form with history for tests, e.g. `status_line(80, state=b from a)`. Closures as arguments of cached fns compare by code + captures.
- **P3**: a cycle must have a defined end (draw once, cache generations, marks). Draw after everything is settled. May change arms send to what they list (`on state.port from old: if state.port > 65535: state->use_port(old)` is useful)? Event arms on outer objects (`draw`; also `state->say(…)` from a connection) need a decision.
- **P4**: opening = no previous version → all marked, change arms silent. An init event sent in the first lines counts as "before the first run". Children opened later take the present version as previous.
- **P5**: `changed(state.clipboard)` through a partial interface is fine: the path is checked against the interface.
- **P6**: new predeclared name `changed`, method `changes()` may collide with user members; `fs::read` in first lines is allowed (once).
- S22 becomes load-bearing: fixpoint with call chain, plus the guard (io natives carry `effect` already, nothing reads it).

## 9. Unsure / open

1. R2 (draw arm) is my reading of L6; if value arms are kept for drawing, L6's "every change cycle" is not met.
2. Keeping 64 / 10 000: numbers from reasoning and synthetic traces, not from real programs. How to look up in many entries without hashing a big list: hash lengths, scalars and the first elements, then *same*; not built.
3. No `print` in a cached fn makes debugging harder: `--trace=cache`, or a `debug(…)` that is exempt?
4. `changed(path)` looks like a call but takes a path (M2 is the pure alternative).
5. Failed change arm: wait for the next change (chosen), or offer a retry? An explicit `on conn ! e:` with `time::after` works.
6. At-least-once repeats up to a whole span. Sending one line per event would need an event arm on an outer object (P3).
7. Field-narrowed key for methods: later; unobservable.
8. `same` distinguishes dict order, `==` does not: "equal but changed" can happen once when only key order changes. Harmless, but surprising in a trace.
9. Not checked: performance of anything; Shake beyond the Oracle source; Make, git, MobX (not read; general knowledge only where named); EF and Compose only in part.

## 10. Sources

1 https://salsa-rs.github.io/salsa/reference/algorithm.html, …/overview.html, …/tuning.html (read as raw md; overview by search) · 2 https://react.dev/reference/react/useMemo (read by search, quotes) · 3 https://react.dev/reference/rules/components-and-hooks-must-be-pure (read by search)
4 https://react.dev/learn/react-compiler/introduction (read by search) · 5 https://react.dev/reference/react/cache (read: reference part) · 6 https://docs.python.org/3/library/functools.html (summary) + CPython `Lib/functools.py` (searched) · 7 https://docs.python.org/3/faq/programming.html#how-do-i-cache-method-calls (read)
8 https://redux.js.org/reselect/faq/ (summary) · 9 https://docs.rs/comemo/latest/comemo/fn.evict.html (summary) · 10 https://svelte.dev/docs/svelte/$derived (read) · 11 https://github.com/janestreet/incremental `src/incremental_intf.ml` (cutoff parts)
12 https://developer.android.com/develop/ui/compose/side-effects (derivedStateOf part) · 13 https://developer.android.com/develop/ui/compose/performance/stability/strongskipping (parts)
14 https://tanstack.com/query/latest/docs/framework/react/guides/important-defaults, …/query-keys, …/caching, …/query-cancellation (read as md; keys and cancellation: first part) · 15 https://ratatui.rs/concepts/rendering/under-the-hood/ (summary)
16 https://bazel.build/remote/caching (parts) · 17 Nix manual, store/derivation/outputs/content-address (fixed-output part) · 18 https://github.com/ndmitchell/shake `Internal/Rules/Oracle.hs` (read); https://shakebuild.com/manual (summary)
19 https://www.rfc-editor.org/rfc/rfc9111 §2, §4.3 (parts) · 20 https://swr.vercel.app/docs/advanced/performance (deduplication) · 21 https://docs.solidjs.com/reference/basic-reactivity/create-resource (first half)
22 https://learn.microsoft.com/en-us/office/client-developer/excel/excel-recalculation (read) · 23 https://hexdocs.pm/phoenix_live_view/assigns-eex.html (read, two thirds) + `lib/phoenix_live_view/utils.ex` (`assign`, `changed?`)
24 https://kafka.apache.org/documentation/#design (`docs/design/design.md`, consumer position and delivery semantics: by search) · 25 https://docs.rs/bevy_ecs (`change_detection/traits.rs`, `query/filter.rs` `Changed`; example `change_detection.rs`) · 26 Bevy `message/message_reader.rs`
27 https://hexdocs.pm/ecto/Ecto.Changeset.html `put_change` (source doc) · 28 https://api.rubyonrails.org/classes/ActiveModel/Dirty.html (source doc, first two thirds) · 29 https://learn.microsoft.com/en-us/ef/core/change-tracking/change-detection (skimmed) · 30 https://immerjs.github.io/immer/patches (read, middle)

---

# Appendix: summary the subagent returned

### P2 summary: caching, io, "what changed"
Full report: reports/02-cache-changes.md (tests and simulations in runs/p2/). The repo was only read. All new syntax is PROVISIONAL.

**(a) `@cached`** (preferred over `@memo`, automatic caching, deps-at-call, and recorded reads)
- Only on a pure top-level fn or method, not on local fns or overload families. Key = arguments after defaults, plus whole `self`. An effect, `live`, an open need or an io default is a compile error. S22 "maybe io" gets a run-time guard: an io native called inside a cached fn faults.
- **`==` is the wrong equality (verified):** `{'x':1,'y':2} == {'y':2,'x':1}` is true but `keys()` differ. `0.0 == -0.0` is true but `str` differs. So a cached fn would return wrong results. It is also partial (R0201, R0205, NaN).
- New relation **same(a,b)** = no valo expression can tell them apart: pointer first, floats by bits, dict order counts, functions by code + captures. One relation for cache, `on` lines, marks and "no new version".
- How many results (simulated): one per fn gives 0 % hits with two boards or 200 rows in `map`. One per call place fails in `map` and needs place identity (= `@ref` machinery). LRU 128 gives 0 % on 200 rows.
- Best policy: one cache per fn for the whole program. A result stays if it was used in the last cycle in which the fn was called; the newest 64 always stay. Outside blocks the newest 10 000 stay; `@cached(n)` changes that (numbers not validated on real programs).
- An equal new result returns the old object, so later comparisons are by pointer (Salsa "backdate").
- `err` is cached; faults are not. Recursion goes through the cache. Own tail calls are not looked up, so `@tail` keeps constant stack. With `@acc` only outside calls are looked up. Re-entry with the same arguments faults with "needs its own result". Each test starts with an empty cache.

**(b) Rendering**
- No marker on functions: drawing is an effect, so `@cached` on it does not compile, and unmarked always runs. Pure parts (`wrap(lines, width)`) may be cached.
- **Value arms do not meet L6.** If only the list arm reruns, it paints over the popup. Drawing must be all or nothing, in order.
- Preferred: **draw arm `on screen->draw():`**, once per cycle in which anything changed, after all other arms, outer blocks first, then source order; buffer + diff. Drawing elsewhere is an error; no dependency list. Children must be allowed to listen to an outer screen (P3 decides). Ratatui docs: "the order in which widgets are rendered will affect the final UI".

**(c) IO**: of the systems read, none reuses io on arguments alone. Nix needs a fixed output hash, HTTP a validator, Shake re-asks oracles, TanStack's `staleTime` is a bet; Excel just always recomputes volatile functions.
- Rule: **only arms do io; the `on` line is io's argument list; results go into state; an equal result is no change.** `@cached` with a version (`file.modified`) is rejected: the version is taken before the read, equal timestamps are not equal content, and it is useless for writes.
- Read: `on file.modified: state->load(fs::read(file.path)?)`.
- HTTP: `on state.query: with http::get(…)? as req: on req->response(r): …`. A new query closes the old request; dedupe = share the object; polling = `on state.query, clock.count:`; debounce = child `time::after`.
- Parse: `@cached`, or a field computed in the transition.
- Write: `on doc.text from old: fs::write(…)`.
- **Change arm `on x from old:`** (redefined `from`): never at entry, may read anything, `old` = value at this arm's last *successful* run.
- §4.6 without `@ref`:
```
with c as conn, peer() as me:
    on conn->line(text):
        out->write('{text}\n')?
        me->got(text)
    on state.lines from old:
        let fresh = diff(old, state.lines).added
        without(fresh, me.own) |> each(l => conn->send(l))
        me->passed(fresh)
```
- Without echo suppression it is two lines and no counter. `diff`, `without` and `peer` run as plain valo (9 asserts) and fix all three limits of §4.6 that concern `sent`/`own`: shrink, change in the middle, equal lines. A cursor field in a per-connection object also works, but is longer, and cannot be a value arm under §4.2 (unlisted read is an error, send to a listed object is an error).
- Simulation, lost lines: "since last transition" 50–75 %; "since last cycle" 50 % with a skipping reader, 5 % with failing arms; "since last run" 5 % with failing arms; **"since last successful run" 0 % lost, 5 % repeated** (Kafka's at-least-once).

**(d) Marks**
- Definition: `changed(state.port)` = path not *same* between now and the version **this arm** last handled successfully (event arm: before its event). A comparison of two immutable versions, not flags in the value (those would break equality and caching) and not ticks (A→B→A would count as changed).
- Equal assignment: unmarked (Rails, Ecto, LiveView agree; Bevy does not compare). Opening or no previous version: **everything marked**. Undo = ordinary transition. Rollback = never happened. Nested paths are ok; a path missing on one side = changed. Lists as a whole; elements through `diff`.
- **Correction to P1:** `header(80, state=plain)` = everything marked, not "nothing changed". LiveView `changed?` with nil is true; with "nothing", functions silently do nothing in tests.
- Spelling preferred: `changed(path)` + `from old`. Alternatives: `state->changed(s => s.port)` (`_.port` is not a value today, E0206), names as text, `old.port != …`, `before()` (dropped: per event). `state->changes() -> list<str>` only for logs.
- A need hands over the pair (version, previous) of the running arm, so nested fns see the marks of the arm that called them. Marks are never visible in `@cached`, class `on`/`fn`, hooks, or on plain values. Pure reporters take `old` as a parameter.
- **Trap:** marks belong to the arm, not to the call. A fn called only under an `if` misses changes. So use marks to show or send a change, never to skip a calculation; that is what `@cached` is for. A lint is possible.

**(e)** Not redundant: arms say *when* (one field → arm, checked reads, child lives as long as the value); marks say *which* inside a common reaction or far down; `from old` gives the value. Kinds: value (at entry, exists while), change (never at entry, irreversible output), event, draw, error.

**Consequences.** P1: "arm lists all needs" only for value arms; a need is a pair; tests need e.g. `f(state=b from a)`. P3: needs a defined cycle end; draw after settling; may change arms send to what they list; event arms on outer objects. P4: opening = all marked, change arms silent; children take the present version as previous. P5: `changed` through partial interfaces is fine. P6: predeclared name `changed`, method `changes()` may collide. S22 becomes load-bearing (call chain + guard).

**Open**: draw arm vs value arms for rendering; cache limits and lookup without hashing big lists; `print` debugging in cached fns; `changed(path)` looks like a call; a failed change arm waits for the next change (no retry); at-least-once repeats a whole span; normalising loads can circle write → watch → write.

**Sources**. Read, whole or the cited part (raw docs or source): Salsa algorithm/tuning, React cache, Svelte derived, LiveView assigns + source, Bevy change detection and messages source, Rails Dirty, Ecto `put_change`, Immer patches, Shake Oracle source, Nix content-address, TanStack defaults/keys/caching, Excel recalculation. Read by search: React useMemo/rules/compiler, Salsa overview, RFC 9111, Kafka design, Bazel remote caching, Compose, SWR, Solid createResource, Incremental. Summary only: Python functools docs, Reselect FAQ, comemo evict, ratatui, Shake manual. EF Core skimmed. URLs in report §10.
