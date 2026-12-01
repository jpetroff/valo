# P4 — State initialization

Pass report, 2026-11-30. Nothing here is implemented; `with`, `on`, `from`, `later`, `@needs` are PROVISIONAL, `assert` lines and `board::validate` are proposals.
Run on the built binary: every plain part (`p4/*.vl`, `p4/mod/`, `p4/full.vl`). Simulated: cycle 0 (`p4/open.py`, output `p4/open.txt`). The rest is design.

## 1. Short answer

1. **No new construct.** What stands in the header is a complete, checked, ordinary value. Opening adds an identity to it and changes none of its fields. Law for every user class: at entry `state == EXPR`.
2. **Initialization = an ordinary function that returns the value or an `err`**: `with board::open(path)? as state:`. Defaults, `board::open`, `?`, first lines, state arms cover all nine meanings of "init" (§3) except two: dynamic children (§9) and non-crashing construction from outside data (S17 `validate`, not implemented).
3. **Drop `on open()`, `on close()` and `fn done()`.** Zero hooks. A class = fields, `on` events, `fn` queries (and later `assert` lines).
4. **Header = open the source, then read the value, the screen last.** Left to right, each item opened before the next is evaluated, later items may use earlier names; a failure closes the earlier ones in reverse.
5. **Cycle 0 is part of opening.** Version 0 = the value at the *end* of cycle 0, so undo can never go back before initialization. `from` arms start counting when their block's entry is finished (correction to P2/P3).
6. **Must or may?** Header and first lines: the block cannot exist without it; an error ends it and travels outwards. State arm: the block can live without it; `on ! e` reports it. This choice is the whole design decision of a loading function.

## 2. What other systems do (read = page or that part read; search = summary only)

| System | Facts | Taken from it |
|---|---|---|
| Rust API guidelines [1] (read) | "constructors are just a convention", static `new`; io types use domain names (`File::open`, `TcpStream::connect`); `Default` and `new` "should have the same behavior"; builders for "a large number of inputs". Validation (C-VALIDATE): types that rule out bad input first, then run-time checks | `module::open(…) -> T ! err` is exactly this, no language construct |
| Rust destructors [1] (read) | "Destructors never fail… provide a separate method… e.g. a `close` method, that returns a `Result`"; `File`: "errors detected on closing are ignored by `Drop`" [2] | explicit `x->close()?` for those who care (§5) |
| Typestate [3] (read, first part) | operations "only available when the object is in certain states"; wrong use does not compile | valo has two states per value, plain and live. `live T` already is the typestate |
| Go [4] (read) | "arrange… that the zero value of each type can be used without further initialization"; otherwise `NewFile` functions | defaults that make a usable value; no zero values in valo (missing field = E0704) |
| Python [5] (read) | `with`: expression evaluated, then `__enter__`, its result is bound; "if `__enter__` returns without an error, then `__exit__` will always be called"; several items = nested `with`. contextlib: most managers are "single use"; "advisable to create context managers directly in the header" | nesting order. Construct ≠ enter, but Python's object is the same thing before and after, so it can be entered twice wrongly. A valo value cannot (§5) |
| PEP 343 [6] (read that part) | a raising `__exit__` "means that `__exit__` itself has failed" | close errors are separate from body errors |
| Kotlin `init` [7] (read) | runs in construction; in derived classes base code sees fields that "have not yet been initialized… incorrect behavior or a runtime failure" | half-built objects are the cost of constructor bodies; valo cannot have one |
| Elm [8] (read) | `init : flags -> (Model, Cmd Msg)`; loading example: `Loading \| Failure \| Success String`, `init` returns `Loading` *and* the request | value in header + state arm that starts the request |
| GenServer [9] (read) | `start_link` "will block until" `init` returns; "if you want to take another action immediately and unconditionally, use a `:continue` instruction". handle_continue: "useful for performing work after initialization". Why [10] (read, blog): slow `init` blocks the starter; `send(self(), …)` is not guaranteed to be the first message: "race condition!" | first lines + entry state arms run before any external event: valo has `handle_continue` by position |
| GenServer `terminate` [9] (read) | "not guaranteed that `terminate/2` is called… important cleanup should be done using process links and/or monitors" | no user close hook; the opener closes |
| gen_statem state enter [11] (read) | called "right before entering the initial state"; may not change state, postpone, or produce events | confirms: entry code is either pure value or ordinary reaction, the mixture needs a list of prohibitions |
| XState [12] (read) | `input` → function of input gives the initial context (evaluated "per actor"); implicit `xstate.init` event. Restore: "Actions… will *not* be re-executed… However, invocations will be restarted, and spawned actors will be restored recursively". Caveat: "restored state may be incompatible with the new logic" | restored value in header; state arms restart their children, event arms do not (§8) |
| SCXML [13] (read) | early/late binding of data: at document start or at first entry of the state | late binding = open the inner block when the data is there (§7, L4) |
| Redux [14] (read) | `preloadedState` "wins over the state specified by the reducer"; a dummy action fills the rest | a third way is confusing: two sources of initial value need a page of precedence rules. One place only |
| React `useState` [15] (read) | initializer "should be pure, should take no arguments"; Strict Mode calls it twice to find impurities; "ignored after the initial render" | the header is evaluated once because it is *outside* the repeated part; no such trick needed |
| Compose [16] (read part) | `rememberSaveable` with `Saver`; "store the minimum state required, like IDs or keys" | save fields, not live things |
| Solid `createResource` [17] (read) | states `unresolved pending ready refreshing errored`, `initialValue` starts in `ready` | five states, not three: reload keeps the old value |
| Riverpod [18] (read: source, API page) | "Even if [isLoading] is true, it is still possible for [hasValue]/[hasError] to also be true" | same |
| LiveView [19] (read) | `mount` "is invoked twice"; effects under `connected?`; "crash… reconnects… calling mount/3 … again". `assign_async`: value + `loading` + `failed`; "If the result was previously ok?, both result and failed will be set" | an init that runs several times needs guards; valo's header runs once per opening |
| Svelte await [20] (read) | `pending` snippet "shown when the boundary is first created, but not for subsequent updates" | first load and reload look different |
| Flutter hot reload [21] (read) | "doesn't rerun `main()` or `initState()`"; changes there need a hot restart. Next fast refresh (read): state kept for functions, `@refresh reset` to force | §8 |
| CodeMirror [22], GitLab issue 628277 [23] (read) | "If you create the new state with the content already in it, instead of firing a separate transaction that sets it, undo won't delete it". GitLab: "The whole document disappears in a single undo step" | load in the header; version 0 = end of cycle 0 |
| Subscribe, then load [24] (read: forum) | 1 subscribe, 2 query the initial state, 3 handle changes "including the ones before the query" returned | source before value in the header |
| JEP 468 / 395 [25] (read) | copy-update `with` calls the canonical constructor, so invariants hold "automatically" | invariants must be checked at copy-update |
| Pydantic [26] (read) | `model_copy(update=…)`: "optional updates that aren't validated" | the hole to avoid |
| C# records [27] (read) | computed properties "should be computed on access, not initialized when the instance is created. Otherwise… original instance, not the modified copy" | the same trap exists in valo today (§3 row 3) |
| Eiffel [28] (read) | invariant "must be satisfied on exit by any creation procedure" and after every exported routine; a violation "signals a bug in the supplier" | invariant ≠ input validation (§10) |
| Parse, don't validate [29] (read part) | parse "up front, right on the boundary"; "abstract newtype with a smart constructor" for ranges | same |

## 3. (a) Nine meanings of "init"

| # | Meaning | Mechanism today | Verdict |
|---|---|---|---|
| 1 | field defaults | `port: int = 9000` | enough |
| 2 | validated construction | `fn open(…) -> board ! err`; distinct type for one field (`def port as int` + fn) | enough; hole: the constructor stays public, `port(0)` and `board(port=0)` go through (`d5.vl`, `d8.vl`) → §10 |
| 3 | computed fields | a default may use earlier fields | **trap, verified** (`d1.vl`): `board(**b, path='zzz')` keeps `title='board a'`. A default is a *start* value. What must stay true is a method; if costly, a `@cached` fn. Proposed warning: "`title` was computed from `path`; this copy changes `path` only" |
| 4 | load before the block starts | `board::open(path)?` in the header | enough |
| 5 | load after start | field of type `waiting \| list[str] \| err` + child block of a state arm (§7) | enough. Tagged unions would be nicer (`E0009` today); a union of a record, a list and `err` works (`d9.vl`) |
| 6 | open sources | header, Host | enough after one repair: what `?` means there (§5.2) |
| 7 | fields that are context objects (§3.4 of the note) | opened with the owner | in field order, all or none; nothing else new |
| 8 | restore a saved value / history | `board::restore(text)?` in the header (`mod/board.vl`) | value: enough, but S17 `board(**dict)` and `validate` are **not implemented** (R0204, verified) and a wrong type in a dict is a fault, so `restore` has to check every field by hand. History: not in v1 |
| 9 | registering children | event arm per child, state arm for one child | one child per list element that exists at the *start* (restored tabs, peers) has no form → §9 (P6) |

Defaults may do io today (`d2.vl`, `d10.vl`: `fs::read` in a default runs). Inside a class `on` line the effect guard stops it; elsewhere a lint is enough.

## 4. (b) Hooks

`on open()` is pure (note §3.2 rule 3). What could it do that a header value cannot?
| Idea | Instead |
|---|---|
| compute fields | default, or the function that builds the value; what must stay in step: method |
| reject a bad value | `T ! err` function, `assert` line (§10) |
| time stamp, random id, environment | impure: not allowed in the hook anyway; `board::open` may |
| reset transient fields of a restored value (`status=''`) | `restore` does it, visibly |
| use fields of opened children (`self.file.size`, known only when open) | a query `fn` reads them; a stored copy would be meaning 3 again |
| count or announce openings | effect: first lines |

What it would cost: the law `state == EXPR` at entry; a second place to look; "is it version 0 or 1?"; `board()->open()` as a callable transition next to module fn `open`; a pure test of `board()` that differs from the live object; rerun rules at hot reload and restore (LiveView, React need guards exactly here). **Drop.**

`on close()`: pure, its result could be seen only by the last lines or the parent. "closed" is `is_open`. Saving is an effect: last lines (normal end), or a state arm that saves on change (safe in a crash, too). **Drop.**
`fn done() -> bool`: hides the end condition in the class, while L1 has `while COND` in the header. `with dialog('sure?') as d while d.answer == none:` says it where one looks. Sources that end by themselves say so to the Host (std only). **Drop**; adding it later changes no program. (P3 phase 5 becomes "`while` conditions".)

Effects at the end that must also run on failure (remove a lock on another machine): not a hook but an outer block or a wrapper, as today:
```
fn guarded(id: str) -> () ! err
    let r = session(id)             # the block; `?` inside it ends it with an err value
    run(`docker stop {id}`)?        # runs for ok and err
    r
```
It does not run when an *unhandled fault* passes through. Give the inner block an error arm, or an object from std that cleans up (`fs::temp_dir()`). Open question 3.

### Who releases
- The block that opened it, never the object, never the garbage collector. Order: no more events are taken → children, newest first → last lines (normal end only) → objects in reverse header order. Closing twice is nothing.
- A close that fails never stops the others. If the block ended well, the first close error becomes the block's error and travels outwards; if it already ends with an error, the close error is added as context (`origin: … also: closing 'out' failed`). Never lost, never masking.
- Who needs to react: `out->close()?` in the last lines (Rust's `close` beside `Drop`).

## 5. (c) Two steps: plain → live

| | Plain value | Live object |
|---|---|---|
| Made by | constructor, function, copy-update | `with … as` only |
| Checked | names, missing fields (E0704), types (E0401/R0204), later `assert` lines (R0701) | opening: Host (`err`), children in fields; class has no `on`: read-only context |
| Print, `==`, JSON, dict, test | yes | as an expression it *is* its present plain value |
| `x->load('a')` | returns the next value | returns it and keeps it |
| Twice | `with b as x, b as y`: two independent objects, same start | – |
| Returned / stored | yes, so setup code can return a record of descriptions (`e4.vl`) | no (§4.5 of the note) |

Not possible by construction: using an object before `init`, calling `init` twice, entering a context manager twice, a half-built object seen by its own methods.

**Opening an open object**: `with a as b:` would copy the snapshot into a second object; nearly always a mistake. Compile error:
```
error: `a` is open already; this would open a second, independent board
  Help: to share it use it as it is, or `f(state=a)`; for a copy on purpose write `board(**a) as b`
```
**Plain records** (no `on`): allowed, `with look(mark='* ') as skin:`. Read-only context (P1). `live look` for it = error. It never changes, so `on skin:` = warning. Other values (int, list, dict): not in v1; use `let`, or a record: context needs a named type.

**5.1 Order.** As Python: item 1 evaluated, opened, bound; then item 2. Simulated: with `with fs::open(p)? as out, board(path=out.path) as state` the second sees the first; when the second fails, the log is `open out, err open screen, close out`: no first lines, no arm, no last lines, no frame; events already queued by `out` are dropped. The error then goes where the header's `?` goes. ("Evaluate all, then open all" was considered: it fails before touching anything but forbids using earlier items and "subscribe, then load".)
Guideline in one line: **sources, then state, then outputs, then the screen.** Sources first so that no change is lost between reading and watching (events between wait for cycle 1 and cause a second, equal load: no change). Screen last so that an error text does not appear on a screen that is just being closed.

**5.2 A repair: what does `?` cover?** The note says both "`fs::watch('a')` is data: nothing runs" and "failing to open is an `err` of the header", with `pub fn watch(path) -> watched ! err`. If the call does nothing, its `?` cannot report the missing file; if the call opens the file, plain data contains a handle.
| | Meaning | |
|---|---|---|
| a | the call opens | identity in data; opened twice = trouble. No |
| **b** | **`fs::watch(path) -> watched`, pure and total. In a header, `?` after an item covers its evaluation *and* its opening** | chosen |
| c | `with … as f else e:` | a second error path in the header; later, if wanted |
Rules for b: std declares which classes can fail to open, a class with such fields inherits it; then a missing `?` is a compile error ("opening `watched` can fail: write `fs::watch(path)?`"). `board::open(p)?` (result value) and `board(path=p)` (cannot fail) look as they look everywhere. Fields that the Host fills (`size`, `modified`) have defaults in the plain value; the opening sets them before the next item is evaluated. So the law `state == EXPR` holds for user classes, for system objects only in their own (non-Host) fields.

## 6. (d) Cycle 0

```
 with A? as a, B? as b while C:         time ──►
                                                                                                   sources may deliver
 ┌ header ─────────────────────────┐┌ entry ─────────────────────────────────────┐┌ end of cycle 0 ────────┐│
 │eval A│open a│ eval B │ open b   ││first lines│reactions│state arms │ child     ││ `while`│ draw │ version 0 ││ cycle 1 …
 │      │  │   │(sees a)│          ││ (one run) │to sends │(no `from`)│ blocks    ││  C ?   │frame │ of a, b   ││
 └──────┴──┼───┴────────┴──────────┘└───────────┴─────────┴───────────┴───────────┘└────────┴──────┴───────────┘│
           │                                                          ▲                                         │
           └─ events of a are queued from here ───────────────────────┼─────────────────────────────────────────┘
                                                                      └ `from` arms: baseline taken here, they have not run
 error in │ header: close a, outwards │ first lines: close all, outwards │ state arm: undone, `on ! e`, go on │ draw: `on ! e`
```
| Question | Answer |
|---|---|
| Event meanwhile | queued by the Host (bounded, backpressure), first taken in cycle 1 |
| Send in the first lines | a transition like any other; event arms of this block react after the first lines, before state arms (P3: events before states) |
| Wait in the first lines (`let n = with ask('name?') as d: …`) | run ends (commit); the block's own arms and draw arm do not exist yet; sources queue. Better: ask before the block |
| Marks | no previous version: `changed(p)` is true everywhere until the arm's first success, draw: until the first frame shown |
| `from` baseline | the values when the block's entry is done: after the first lines and the first run of its plain state arms. P2/P3 said "at opening". Simulated: "load in an entry arm + autosave with `from`" with baseline at opening, and also after the first lines, **writes the file just loaded back**; with baseline after entry it does not |
| `state->before()` in cycle 0 | the header value |
| Version 0 | one version per cycle in which the object *ended different from how it began*; in cycle 0 it did not exist at the beginning, so the only version is the end of cycle 0. Simulated: load in header, in first lines, in an entry arm give `['TEXT', 'TEXT!']`: undo stops at TEXT |
| … a child opened in cycle 7 | the same with cycle 7 |
| Loaded in a later cycle | `['', 'TEXT', 'TEXT!']`: undo empties the document (the GitLab bug). Use L4 |
| `while` false at once | entry runs, no frame, last lines, close |
| Error in first lines | the arms, also `on ! e`, are not in force yet (note §4.4: unhandled). The last lines do not run |
| Limit of 100 | counts in cycle 0 too; on overflow the block fails to open |

## 7. (e) Loading, side by side

```
# L1 before: complete or not at all
with fs::watch(path)? as file, board::open(path)? as state, tui::screen()? as screen:
    on file->change(_, _): state->load(fs::read(path)?)
    on screen->draw(): app()

# L2 at entry: empty value, then the first state arm
with fs::watch(path)? as file, board(path=path) as state, tui::screen()? as screen:
    on file: state->load(fs::read(path)?)
    on screen->draw(): app()
    on ! e: state->say(str(e))

# L3 after: the state says that it is loading
with board(url=url) as state, tui::screen()? as screen:          # body: waiting | list[str] | err = waiting()
    on state.url:
        with http::get(state.url)? as req:
            on req->response(r): state->got(rows(r))             # rows: response -> list[str] ! err
            on req ! e: state->got(err(e))
    on screen->draw(): app()

# L4 open when ready: the inner object is born with its data
with fetch(url=url) as load, tui::screen()? as screen:
    on load.body:
        match load.body:
            xs: list[str] ~> with editor(lines=xs) as doc:
                on screen->key(k): doc->key(k)
                on screen->draw(): edit()
            _ ~> ()
    on screen->draw(): frame()                                   # shows "loading …" or the error below the editor
```
| | L1 | L2 | L3 | L4 |
|---|---|---|---|---|
| First frame | data | data (arm ran before it) | "loading …" | "loading …" |
| While loading | nothing on screen | screen frozen if slow (one thread) | works, keys work | works |
| Data missing | block does not start, `err` outwards, terminal untouched | app starts, status line | app starts, `failed` | app starts |
| Type of the field | `list[str]` | `list[str]`, `[]` = "empty or not loaded" | union: every reader must decide | `list[str]` inside |
| Loads again when the source changes | second place | same line | list the cause: `on state.url, state.attempt:` | new inner block, new history |
| Undo to before the load | impossible | impossible (cycle 0) | possible: wrong | impossible |
| Test | `board::open('nope')` is an err (run) | needs `TestHost` | `board()->got(err('x'))->view()` (run) | both |
| Use for | local file, config, restore; **default** | a file that is the truth and changes (§4.6 of the note) | network, slow, optional parts | editors, anything with history; parts that make no sense without data |

Reload that keeps the old rows (Solid `refreshing`, Riverpod, LiveView): not a fourth union member but a second field: `rows: list[str] = []`, `load: idle | busy | err`. Rule: *union when there is nothing to show without the value; two fields when the old value stays.*
Plain parts of L1–L3 run in `full.vl`: `news: loading …`, `news: 2`, `news: timeout`.

Recommendation: **L1; L2 if the same line must also follow changes; L3 for anything that can take longer than a frame; L4 when there is undo.**

## 8. (f) Parameters, sharing, restore, reload

- *CLI, environment*: header expressions are ordinary code; `fn run(path: str, port: int) -> board ! err`. **No std function for arguments or environment exists** (std today: `fs io json` + built-in types): `os::args()`, `os::env(name) -> str | none` are needed. Read them at the top level, parse once, pass values.
- *Per child*: `with c as conn, peer(name=conn.peer) as me:` one new object per connection.
- *Share between blocks*: an inner block simply uses the outer name; another function declares `@needs(state: live board)`; another name: `serve(c, state=a)` (P1). Never reopened.
- *Missing context*: compile error, no default values at `@needs`. React and Compose have defaults because presence is dynamic there; here it is known. A library that wants one offers `fn paint_plain(s) = paint(s, skin=look())`.
- *Restore*: `with board::restore(text)? as state`. State arms run at entry and reopen what the value says (`on state.port:` → the listener again), event arms do not run again, `from` arms are silent: exactly XState's rule, without a rule. Save only fields; live things are not in them.
- *History*: starts empty. A later `with … as doc from versions:` is possible (`versions()` returns plain values); not v1.
- *Hot reload* (later): close the block, evaluate the new program, open with the *last value* instead of the header's if it still passes the class (field names, types, assert lines), else with the header. Children and sources are opened again by arms. So initialization in first lines would run twice, in the header not: one more reason for the header.

## 9. Gap: one child per element

Restored tabs, configured ports: a list of n things that each need a block. State arms hold one child, event arms one per event; `each` + lambda cannot leave a child (it would be created in a callback). Workaround: one event per element in the first lines (`state.tabs |> each(t => state->opened(t))` + `on state->opened(t): with …`), which is not repeated by undo or removal of an element. A keyed arm `on each t in state.tabs:` (child per element, closed when it disappears) would be the missing piece. For P6.

## 10. (g) Invariants (port 1..65535)

| | Code | Holds for | Against |
|---|---|---|---|
| G1 type of the field | `def port as int` + `fn new_port(n) -> port ! err`; field `port: port` (`d5.vl`: assigning an int is E0401) | that field, everywhere | `port(0)` is public; only one field |
| G2 transitions return `T ! err` | `on use_port(p: int) = …checked…` (`full.vl`) | that event | repeated per event; `board(port=0)` goes through |
| G3 default with assert | `valid: () = assert lo <= hi` | construction only: verified, `r(**x, hi=0)` **passes** (`d12.vl`) and it shows up in `print` | a trick; do not recommend |
| G4 hook `fn valid() -> () ! err`, checked at opening and after events | hook | live objects | plain values and tests may be invalid; a hook again |
| **G5 `assert` lines in `def`** | below | every construction incl. copy-update (JEP 468, Eiffel) | new line kind (E0101 today, verified); cost per copy |

```
def board as
    path: str
    port: int = 9000
    assert port > 0 and port < 65536        # whole record, pure, fields only

    on use_port(p: int) =                   # expected bad input: an err, not a fault
        if p > 0 and p < 65536: ok(board(**self, port=p)) else: err('port must be 1..65535, got {p}')
```
Division of labour: **bad input is an `err`** (function or event that takes the input: G2, or G1 when several classes share the rule); **an impossible value is a bug** (G5, R0701, shows both sides as today). In a transition that fault is contained: state unchanged, error arm (note §4.4). At the opening nothing is checked: a plain value that exists is valid.
`board::validate(raw: dict[str, any]) -> board ! err` (S17; spelling by S27, types are namespaces; today E0507): same checks, types and asserts, as an `err` with the field path. This is the one thing meaning 8 lacks.
Order of work: G1 + G2 (exist) now; `validate` with restore; G5 when the first real invariant over two fields appears.
Small contradiction found: the note says an `on` line that returns `err` "arrives at `on x ! e`" *and* that the send returns the value. Proposed: with a caller the err is the value of the send (`state->use_port(p)?`), no second report; without one (Host, `later`) it goes to the error arm.

## 11. Options

Same program: open the file's board, refuse a bad port.
```
N0  with board::open(path, port=p)? as state:               # an ordinary function makes the value
N1  with board(path=path, port=p) as state:                 # class: on open() = board(**self, title='…')      pure hook, cannot read the file
N2  def board(path: str) as … init: lines = fs::read(path)?  # constructor with effects
N3  with board(path=path) as state:                         # class: fn enter() -> board ! err = …fs::read…   effectful hook (Python, GenServer)
```
| | **N0** | N1 | N2 | N3 |
|---|---|---|---|---|
| Readability | the header shows io and failure (`open`, `?`) | hidden second step | construction may read files | `with` runs code that is not in the text |
| Composition | any number of ways: `open`, `restore`, `empty`, `from_args` | one per class | one per class | one per class |
| Predictability | `state == EXPR` | not | no plain value without io | not; order against children? |
| Testing | `board::open('nope')` is an err, without a block | hook testable, differs from value | needs Host for a record | needs a block |
| Reload / restore | value only | hook runs again | reads again | runs again |
| New | nothing | reserved name | constructors (against S30) | reserved name, effect in a class |

## 12. RECOMMENDATION: N0, full example

```
# board.vl
import fs
pub def waiting as
    tries: int = 0

pub def board as
    path: str
    port: int = 9000
    feed: str = ''
    lines: list[str] = []
    news: waiting | list[str] | err = waiting()
    status: str = ''

    on load(text: str) = board(**self, lines=text->lines(), status='')
    on use_port(p: int) = ok(board(**self, port=checked_port(p)?, status=''))     # board ! err
    on got(r: list[str] ! err) = match r: …                                       # union field, full.vl
    on say(t: str) = board(**self, status=t)

    fn title() -> str = '{self.path} on port {self.port}  {self.status}'          # computed: a method, never a stored field

pub fn checked_port(p: int) -> int ! err = if p > 0 and p < 65536: ok(p) else: err('port must be 1..65535, got {p}')

pub fn open(path: str, port: int = 9000, feed: str = '') -> board ! err
    let b = board(path=path, feed=feed)->use_port(port)?                          # plain value: `on` = a pure function
    ok(b->load(fs::read(path)?))

# main.vl
fn run(path: str, port: int, feed: str) -> board ! err
    with fs::watch(path)? as file, board::open(path, port=port, feed=feed)? as state, tui::screen()? as screen:
        on file->change(_, _): state->load(fs::read(path)?)        # follows the file; loaded once already
        on state.port:                                             # at entry and for every new port
            with net::listen(state.port)? as server: …
        on state.feed:                                             # slow part: after the first frame
            with http::get(state.feed)? as req:
                on req->response(r): state->got(rows(r))
                on req ! e: state->got(err(e))
        on state.lines from old: …                                 # reports changes; silent at opening
        on screen->draw(): app()
        on ! e: state->say(str(e))
        ok(state)                                                  # the last value, plain again
```
(One header line; a bracketed multi-line header is for P6.)

| Time | What | state | screen |
|---|---|---|---|
| 0.1 | `file` opened; the Host queues from now | – | – |
| 0.2 | `board::open`: port checked, file read. Bad port or no file: `file` closed, `run` returns the err, the terminal was never touched | complete value | – |
| 0.3 | `screen` opened | | empty |
| 0.4 | no first lines | | |
| 0.5 | `on state.port`: listener child. Port in use: undone, `on ! e`, status text; program lives | `status` | |
| 0.6 | `on state.feed`: request child | `news=waiting()` | |
| 0.7 | baseline for `from old` | | |
| 0.8 | draw, version 0 | | title, lines, "news: loading …" |
| 1 | file changed between 0.1 and 0.2: `change`, loaded again, equal: nothing | same | same |
| 2 | response | `news=[…]` | news |
| n | `screen->close()` …: children, `ok(state)`, screen, state, file | plain board returned | restored |

Run on the binary (with `fn` for `on`): `open` ok / missing file / bad port, `load`, `use_port`, `got` with ok and err, `restore` with good, wrong type, bad port (`full.vl`, `mod/main.vl`).

## 13. Consequences

- **Note**: §3.2 rule 5 (hooks) and `done` go; §3.3 `fs::watch` returns `watched`, not `watched ! err`; header `?` as in §5.2; §3.1 "failing to open is an err of the header" stays. §4.1 order of closing stays, plus close errors.
- **P1**: plain records in headers: yes. Reopening a live name: compile error. No defaults for needs.
- **P2**: "opening = everything marked" stays. `from` baseline: end of the block's entry.
- **P3**: cycle 0 as in §6; phase 5 without `done`; version 0 = end of cycle 0 (agrees with "ended different from how it began"). `later` in frame 0 is an ordinary second pass of cycle 0.
- **P5**: an interface may also be used as type of a header value's function (`fn open() -> board`), nothing special; "can fail to open" must be visible to interfaces of system objects.
- **P6**: `on each` children (§9); `board::validate` and the name clash module `board` / type `board` before `::`; `os::args`; multi-line headers; err returned by a send; std headers mark "can fail to open"; a source that carries its text (`fs::watch(path, read=true)`) makes `board(path=path)->load(file.text)` in the header possible, without a second read.

## 14. Unsure / open

1. `?` covering evaluation and opening is one sign for two steps. I think it reads as "or give up here"; not tested on users.
2. `done` removed: a reusable dialog must repeat `while d.answer == none`. If that is noise, bring it back; nothing else depends on it.
3. No cleanup with effects that survives an unhandled fault, except by an outer block with an error arm. A `finally`-like arm may be needed (`on close:`); I found no example in the note that needs it.
4. `from` baseline "after entry" is one more rule to learn; the alternative "at opening" makes autosave write at start. A first-lines send is then invisible to `from` arms.
5. Entry arm errors of L2 leave a "loaded: no" state that looks like an empty file. L1 is better by default for that reason.
6. Warning for copies that change the source of a computed default: easy for constants, unclear through methods.
7. `assert` lines cost a check per copy-update; not measured.
8. The simulation is sequential and has no nested blocks, children or failures of state arms (P3's has them); undo in cycle 0 was not run in P3's model.
9. Not read: Compose `remember` page in full, Riverpod's AsyncNotifier guide (only API page and source), Elm's `Browser` source, ProseMirror's own documentation, OTP design principles.

## 15. Sources
1 https://rust-lang.github.io/api-guidelines/predictability.html, /dependability.html, /interoperability.html, /type-safety.html · 2 https://doc.rust-lang.org/std/fs/struct.File.html · 3 https://cliffle.com/blog/rust-typestate/ · 4 https://go.dev/doc/effective_go
5 https://docs.python.org/3/reference/compound_stmts.html#the-with-statement, /reference/datamodel.html, /library/contextlib.html · 6 https://peps.python.org/pep-0343/ · 7 https://kotlinlang.org/docs/classes.html (repo md), /inheritance.html
8 https://guide.elm-lang.org/interop/flags.html, /effects/http · 9 https://hexdocs.pm/elixir/GenServer.html, https://www.erlang.org/doc/apps/stdlib/gen_server.html · 10 https://elixirschool.com/blog/til-genserver-handle-continue · 11 https://www.erlang.org/doc/apps/stdlib/gen_statem.html
12 statelyai/docs `input.mdx`, `context.mdx`, `persistence.mdx` (stately.ai/docs) · 13 https://www.w3.org/TR/scxml/ (binding) · 14 redux docs `InitializingState.md` · 15 react.dev `useState.md`
16 https://developer.android.com/develop/ui/compose/state-saving · 17 solid-docs `create-resource.mdx` · 18 riverpod `async_value.dart`, https://pub.dev/documentation/riverpod/latest/riverpod/AsyncValue-class.html · 19 https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html, …AsyncResult.html
20 svelte docs `19-await-expressions.md` · 21 https://docs.flutter.dev/tools/hot-reload, https://nextjs.org/docs/architecture/fast-refresh · 22 https://discuss.codemirror.net/t/disable-ctrl-z-undo-for-the-very-first-change/4202 · 23 https://gitlab.com/gitlab-org/gitlab/-/issues/628277 (API)
24 https://elixirforum.com/t/subscription-catchup-state-delta/47459 (forum, first part) · 25 https://openjdk.org/jeps/468, /395 · 26 https://docs.pydantic.dev/latest/concepts/models/ · 27 https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/operators/with-expression
28 https://www.eiffel.org/doc/eiffel/ET-_Design_by_Contract_%28tm%29%2C_Assertions_and_Exceptions · 29 https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/

---

# Appendix: summary the subagent returned

P4 is done. Report: reports/04-init.md

All plain-valo parts were run on the binary (`passes/p4/*.vl`, `p4/mod/`, `p4/full.vl`). Cycle 0 is simulated in `p4/open.py`, output `open.txt`. That model is sequential and has no nested blocks, so the version-0 result follows P3's definition and is not independent evidence. The repo was not touched.

**RECOMMENDATION: N0, no initialization construct, zero hooks**
1. The header holds a complete, checked, ordinary value. Opening adds an identity and changes no field. Law for user classes: at entry `state == EXPR`.
2. Initialization is an ordinary fn: `with board::open(path, port=p)? as state:`. Rust guidelines say the same ("constructors are just a convention"; `File::open`).
   - Rejected: N1 pure `on open()`, N2 constructor with effects, N3 effectful enter hook (Python, GenServer).
3. Drop `on open()`, `on close()` and `fn done()`. Defaults, functions, `while COND`, last lines and state arms cover every use found.
4. Header order: sources, then state, then outputs, screen last.
   - Each item is opened before the next is evaluated, and later items may use earlier names.
   - A failure closes the earlier ones in reverse: no first lines, no arms, no frame (simulated).
   - Sources first, because subscribe-then-load loses no change.
5. Must or may: an error in the header or first lines ends the block and goes outwards. An error in a state arm goes to `on ! e` and the program lives.

**(a) Nine meanings of init.** Existing mechanisms cover all but two:
- Restore from outside data. S17 `board(**dict)` / `validate` is not implemented (R0204, run), and a wrong type in a dict is a fault. Proposal: `board::validate(raw) -> board ! err`.
- One child per element existing at the start (restored tabs, ports). Nothing fits; perhaps a keyed `on each t in state.tabs:` (for P6).
- Trap, run: a computed default goes stale on copy-update. `board(**b, path='zzz')` keeps `title='board a'`. So a computed value is a method, plus a proposed warning. C# docs give the same advice.

**(b) Release.** The opener releases, never the object. Order: no more events, children newest first, last lines, objects reversed. A close error never stops other closes: the first becomes the block's error, or is added as context if one already exists. Explicit: `out->close()?`.

**(c) Plain → live**
- A plain value can be printed, compared, tested, and opened twice (two independent objects).
- Opening an already open name = compile error (help: use it, `f(state=a)`, or `board(**a)`).
- Plain records in headers: yes, as read-only context. Other values: not in v1.
- **Contradiction repaired**: the note says `fs::watch('a')` is data and nothing runs, yet declares `-> watched ! err`. Fix: the fn is pure (`-> watched`), and in a header `?` covers evaluation and opening. A missing `?` on an openable-with-failure class is a compile error.

**(d) Cycle 0**
```
 eval A│open a│eval B│open b│first lines│reactions│state arms, children│[from baseline]│while│draw│version 0│ cycle 1 …
         └ events of a are queued by the Host from here ───────────────────────────────────────────┘
```
- Everything is marked as changed.
- **Correction to P2/P3**: the `from` baseline is the end of the block's entry (first lines + first run of plain state arms), not "at opening". Simulated: the old baseline (and one after first lines) makes an autosave arm write back the file just loaded.
- Version 0 = value at the end of cycle 0, so undo cannot go before init. Evidence:
  - GitLab issue 628277: "The whole document disappears in a single undo step".
  - CodeMirror: "create the new state with the content already in it… undo won't delete it".

**(e) Loading**

| | First frame | Error | Undo before load | Use |
|---|---|---|---|---|
| L1 header `board::open(p)?` | data | block does not start, terminal untouched | impossible | **default** |
| L2 entry arm `on file: state->load(fs::read(p)?)` | data | `on ! e`, app lives | impossible | the same line also follows changes |
| L3 field `waiting \| list[str] \| err` + http child block of a state arm | "loading …" | `failed` in the state | possible: wrong | network, slow |
| L4 inner `with editor(lines=xs) as doc:` once data is there | "loading …" | app lives | impossible | anything with undo |

Reload that keeps old rows uses two fields, not a union (Solid, Riverpod, LiveView agree). The L3 field and transitions ran; tagged unions are E0009 today.

**(f) Parameters**
- The header is ordinary code. No std fn for args/env exists (`os::args`, `os::env` needed).
- Per child: `with c as conn, peer(name=conn.peer) as me:`. Share by name or `@needs(… live …)`, never by reopening.
- Missing context = compile error, no defaults.
- Restore: value in the header. State arms reopen what the value says, event arms do not rerun, `from` arms stay silent (XState's documented rule). History starts empty.
- Hot reload: reopen with the last value instead of the header's.

**(g) Invariants**
- Bad input → `T ! err` from the function or event that takes it, or a distinct type `def port as int`. Both work today; hole: the constructor is public, `port(0)` passes (run).
- Impossible value → bug: later, `assert` lines in `def`, checked at every construction incl. copy-update (JEP 468, Eiffel; Pydantic `model_copy` is the hole to avoid). E0101 today.
- The trick `valid: () = assert …` is **not** rechecked on copy-update (run).

**Full example** (timeline table and the board class are in the report)
```
fn run(path: str, port: int, feed: str) -> board ! err
    with fs::watch(path)? as file, board::open(path, port=port, feed=feed)? as state, tui::screen()? as screen:
        on file->change(_, _): state->load(fs::read(path)?)
        on state.port:
            with net::listen(state.port)? as server: …
        on state.feed:
            with http::get(state.feed)? as req:
                on req->response(r): state->got(rows(r))
                on req ! e: state->got(err(e))
        on state.lines from old: …
        on screen->draw(): app()
        on ! e: state->say(str(e))
        ok(state)
```

**Consequences**
- P1: plain records in headers; reopening a live name is an error; no defaults for needs.
- P2/P3: new `from` baseline; phase 5 without `done`; version 0 = end of cycle 0.
- P5: "can fail to open" must be visible for system objects.
- P6:
  - keyed children
  - `board::validate` and the module/type name clash before `::`
  - args/env
  - multi-line headers
  - `err` returned by a send is the value *and* arrives at the error arm (proposal: the value if there is a caller, else the error arm)
  - `fs::watch(path, read=true)`

**Unsure**: `?` for two steps at once; dropping `done` makes reusable dialogs repeat `while …`; no effectful cleanup survives an unhandled fault except via an outer block with an error arm; the `from` baseline is one more rule; cost of `assert` per copy not measured.

**Sources really read** (page or relevant part; all 29 entries in §15 of the report):
- Languages: [Rust predictability](https://rust-lang.github.io/api-guidelines/predictability.html), [Rust dependability](https://rust-lang.github.io/api-guidelines/dependability.html), [Effective Go](https://go.dev/doc/effective_go), [Python with](https://docs.python.org/3/reference/compound_stmts.html#the-with-statement), [contextlib](https://docs.python.org/3/library/contextlib.html), Kotlin classes, [JEP 468](https://openjdk.org/jeps/468), C# `with`, Pydantic models, Eiffel DbC
- OTP: [GenServer](https://hexdocs.pm/elixir/GenServer.html) ("take another action immediately and unconditionally, use a `:continue` instruction"), [handle_continue blog](https://elixirschool.com/blog/til-genserver-handle-continue), [gen_statem](https://www.erlang.org/doc/apps/stdlib/gen_statem.html), [LiveView](https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html) ("mount/3 is invoked twice")
- State and UI: [Elm HTTP](https://guide.elm-lang.org/effects/http), XState input/persistence, [SCXML](https://www.w3.org/TR/scxml/), Redux InitializingState, React useState, Compose state-saving (part), Solid createResource, Riverpod `async_value.dart`, Svelte await, [Flutter hot reload](https://docs.flutter.dev/tools/hot-reload) ("doesn't rerun main() or initState()")
- Undo and load order: [GitLab 628277](https://gitlab.com/gitlab-org/gitlab/-/issues/628277), [CodeMirror forum](https://discuss.codemirror.net/t/disable-ctrl-z-undo-for-the-very-first-change/4202), [Elixir forum, subscribe then query](https://elixirforum.com/t/subscription-catchup-state-delta/47459)

Not read: Compose `remember` in full, the Riverpod AsyncNotifier guide, ProseMirror docs, OTP design principles.
