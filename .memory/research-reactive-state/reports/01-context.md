# P1 — Passing context to nested functions

Pass report, 2026-11-30. Nothing here is implemented. `@needs` and all new syntax are PROVISIONAL.
Run on the built binary: version A of §7 (`passes/p1/A.vl`), function values with defaults (`p1/defval.vl`), which spellings are free (`p1/kw*.vl`, `p1/dec.vl`). Everything else is design.

## 1. Short answer

1. **Declare it above the function, like `@acc`**: `@needs(state: board)`. S31.2 already says "not a parameter: not in the signature, fn type, hover, arity, `_` or overload choice". That is what is asked for.
2. **Meaning = a hidden argument, filled by name at the call, checked at compile time.** Without `live` it is passed by value: a fixed, ordinary value for the whole call.
   With `live` it is the open object itself: it may change, and events may be sent.
3. **`@needs` is written where a function uses the name. Pass-through is inferred** (S22 style). Exceptions that must be written: `pub fn`, and `live` (on each function of the chain).
4. **A function name used as a value is filled at that place.** So function types never mention context, S32 is unchanged, and `map(xs, row)` is safe.
5. **A cached function has no unfilled needs.** Then its signature is truthfully everything that decides its result. It may call functions with needs if it fills them from its parameters: `paint(s, look=lk)`.
6. The two alternatives in the question are not rivals: ambient context for the part that is never cached (arms, rendering, handlers), explicit parameters for calculations.

The wish "context is declared, but is not part of what a cached result depends on" cannot be met in any other way:
```
@cached                                              # key = width only
@needs(state: board)
fn header(width: int) -> str = 'port {state.port}'   # port 9000 → 9001, width still 80: shows 9000 forever
```
Either it does not read context, or what it reads is an input. There is no third sound case.

## 2. What other languages show

"read" = I opened the page and read the parts cited; "summary" = only a tool summary of the page.

| Source | Fact | Use for valo |
|---|---|---|
| Kotlin context parameters, KEEP-0367 [1] (read) | Prefix clause on the line above, `context(users: UserService)`. Named because receivers polluted the scope: "It becomes much harder to establish where a certain member is coming from." By type: nearest level, "exactly one", else ambiguity error. **References to functions "are resolved eagerly… The resulting type does not mention context"**; reason: passing one to `map` while "reusing the context from the outer declaration" is "quite important". Not on constructors | place, names, capture at mention |
| Kotlin KEEP-0448 [2] (summary) | later added `foo(theA = oneA)`: nesting a block to give one argument "has proven too rigid" | fill by keyword |
| Scala `CanThrow` [3] (read) | `xs.map(f)` expands to `xs.map(x => f(x)(using ctl))`: "The signature of map does not have to account for effects." Caveats: a `pureMap` cannot be enforced, and captured capabilities escape their scope | confirms 4; shows the two holes to close |
| Effekt [4][5] (read) | "an effect is an open demand; a capture is a fixed capability." `parallel(f: () => Unit at {})` demands a function without captures | need = open demand; a function value has only captures |
| Koka `effect val width` [6] (read) | "we did not need to change the structure of the original library functions. However the types of the functions still change" | declaring at every level = drilling moved from values to types |
| Unison [7] (read) | `A -> B` means `A ->{e} B`; requirement sets are in function types | alternative for S32, rejected (§4) |
| GHC implicit parameters [8] (read) | "dynamic scoping with static types"; "the default is to always propagate them"; adding a type signature changes a result from `0` to `5`: "rather counter-intuitive" | inference must not change meaning (§5 rule 3) |
| Rust `with` clauses [9] (read) | capability is "only a *name*" with a bound; lets context pass "through code you don't control"; closures on other threads need "scoped bounds" | by name + type; partial interface as bound |
| Odin `context` [10] (read) | every call gets one pointer; per scope, copy-on-write; purpose is "to intercept third-party code" | one fixed global bag: for loggers, not for app state |
| JEP 506 scoped values [11] (read) | against thread-locals: "unconstrained mutability", "unbounded lifetime"; for: "one-way transmission of data from caller to callees"; `get` unbound = run-time exception | by value by default; check at compile time instead |
| React `useContext`, `memo`, "deeply" [12][13][14] (first summary, others read) | "memo does not prevent the children receiving fresh context values." Advice: "Read what you need from the context in the outer component, and pass it down to a memoized child as a prop." "Start by passing props… it makes it very clear which components use which data" | exactly point 5 |
| Compose CompositionLocal [15] (read) | "makes a composable's behavior harder to reason about… implicit dependencies"; wrong for a screen's ViewModel "because not all composables below… need to know"; **static** = whole content re-runs, **dynamic** = only readers | cost of undeclared ambient |
| Flutter InheritedModel [16] (read) | dependants are rebuilt "only if there was a change in the model that corresponds to the aspect they provided" | cache key by field (option 2b) |
| Vue provide/inject [17] (read) | "keep any mutations to reactive state inside of the provider whenever possible"; missing key = run-time warning | reads are the normal case |
| Swift TaskLocal, SE-0311 [18] (read) | reserve for "metadata that does not affect the logical outcome of function calls… err on the side of passing it explicitly"; detached tasks inherit nothing | a cached result is a logical outcome |
| Go `context` [19][20] (read) | stored in a struct it "obscure[s] lifetime to the callers"; critique: "Context is like a virus" | cost of explicit-everywhere, and of context stored in data |

Pattern: every statically checked design ends with a visible requirement and (Kotlin, Scala) filling at the mention of a function. Every UI framework ends with "context at the top, plain values into memoised children".

## 3. (a) Where to declare

```
1  fn header(width: int, state: board) -> str = …                # parameter
2  fn header(width: int, state: board = with) -> str = …         # defaulted parameter, default = the open object
3  fn header(width: int) -> str with state: board = …            # clause after the signature
4  @needs(state: board)                                          # decorator
   fn header(width: int) -> str = …
5  fn header(width: int) -> str = 'port {state.port}'            # inferred: an unknown name is context
```

| | For | Against |
|---|---|---|
| 1 | nothing hidden | all of §7 A |
| 2 | no new syntax: keyword-only (S19); verified: a defaulted parameter is already absent from the fn type (`ap(f)`, `g: int -> int`, accepts `f(x, k=2)`) | inside the signature; a cached fn must count some defaults and not others |
| 3 | same word as the block; free today | `… with state: board = 'x'` reads as a default value; `T ! err with …` is long; `with` then means "provide" and "require" |
| **4** | precedent S31 (chosen by the user), Kotlin; line breaks free inside `( )`; works for methods; visually outside the signature; free today (E0803) | one more line |
| 5 | shortest | a typo is context, not E0201; no type to check; the reader cannot tell a global from a context name |

PREFERRED 4. Name: `@needs` ("this function needs an open `state`"). `@with(state: board)` mirrors the block, but looks as if it opens something. `@context` is close to `context(r, 'msg')` (S10), which means something else.
Hover: `fn header(width: int) -> str` + second line `needs state: board`. Inferred ones: `needs (via row) look: look`.

Who writes `@needs`?

| | Text | Effect |
|---|---|---|
| all levels (Kotlin, Scala, Koka) | every function between block and leaf | each signature area complete; adding a need at a leaf edits the whole chain (no call sites) |
| **uses only; pass-through inferred** | the leaf | one line to add; the middle stays free of things it does not use; hover and `valo check --effects` show the rest |
| + **`pub fn` writes all** | module boundary | the contract of a module is in its text; a new inner need cannot silently break importers |

## 4. Function values, lambdas, methods, modules, tests

**Function values are filled where the name is written** (no new function type):
```
@needs(look: look)
fn row(l: str) -> str = '{look.mark}{l}'

fn body(lines: list[str]) -> list[str] = map(lines, row)          # body needs look (inferred); the value is an ordinary str -> str
fn body2(lines: list[str]) -> list[str] = map(lines, l => row(l)) # the same: a lambda's needs belong to the fn around it
let f = row                                                       # top level, nothing open: compile error (below)
let g = row(_, look=look(mark='* '))                              # a partial, filled: fine anywhere
```
| How can `map(xs, f)` stay safe? | |
|---|---|
| requirement in the type: `str -> str needs look` (Unison, Kotlin function types) | S32 gets a second dimension; `map`, `filter`, every std fn must become polymorphic in it; a field of type `str -> str` rejects it |
| not in the type, found when called | `f` runs somewhere else with another `look` or none: run-time error, or silently the wrong one |
| **filled at the mention** | `map` and S32 unchanged; an unknown function value never has needs, so the compile-time check is complete without a "maybe" |

Price: a library cannot push context into a callback. `themed(dark, () => row('x'))` uses the `look` of the place where the lambda stands. Write the block there, `with dark as look: row('x')`, or let the callback take a parameter.
Dynamic against lexical is thereby decided: direct calls take from the caller, function values from where they were written. A handler, an arm or a child block run by the scheduler sees the block it is written in, never whoever happens to be running.

**What a function value keeps.** By-value need: a copy, so plain D5. `live` need: the binding; storing or returning such a value is the error of §4.5. (This shrinks the D5 exception of the note to `live`.)

**Methods.** `@needs` allowed. The receiver's class must be known, else the call is an error: the limit S30 already has for keyword arguments. Not allowed on: class `on` lines, `done`, `str`, `len`, operators (they run where no call is visible, or must be pure); overload families (S31.4).
**Records cannot need context** (Kotlin dropped it on constructors and classes too).

**Modules.** `pub` writes everything. A cycle of private functions is solved by the S22 fixpoint.

**Tests** need no block for reads; keywords fill, and a plain value is enough:
```
test 'header':
    assert header(80, state=board(path='a', port=1)) == 'a on port 1'
test 'choose':                            # a live need: open one; `with` without `on` runs once
    with board(path='a') as state:
        choose(3)
        assert state.picked == 3
```

Errors (proposed):
```
error: `footer` needs `state: board`, but nothing named `state` is open here
  9 │ let s = footer(80)
    Help: call it inside `with board(…) as state:`, or pass one: `footer(80, state=…)`
error: `state` is a parameter here, not the open object; `header` would not use it
    Help: write `header(80, state=state)`
```
The second is an error, not a silent choice: a local `state` (parameter, `let`) does not provide context, but hiding it would mislead every reader. (Kotlin reports "receiver shadowed by context" as an error for the same reason [1, §7.10].)

## 5. (b) Binding, (c) reading and writing

**By name, then the type is checked.** Never skip a name because its type does not fit.

| | `with board() as a, board() as b: header(80)` | inner `with http::get(u)? as r` (also has `status: str`) around `fn f` needing only `status: str` |
|---|---|---|
| by type (Kotlin, Scala) | ambiguous | **silently takes `r`**: fatal with partial interfaces (P5) |
| **name + type** | "no `state` open; `a` and `b` are boards: `header(80, state=a)`" | still `state`; nothing happens |
| name only | same | same, but the error comes at run time |

Two boards: `header(80, state=a)` fills the whole subtree, also for needs that `header` only passes through. An inner `with … as state` shadows the outer one for everything called inside, as `let` does (S5).
If two libraries use one name for different types, the one place that needs both gets an error and fills one by keyword. Cost of names: renaming `as state` can break callees, always at compile time, with the help above.

**Rules of meaning**
1. `@needs(state: board)`: an immutable value, passed by value. `state.port` is the same on the first and the last line of the function, whatever happens in between. Equal in meaning to a parameter.
2. `@needs(state: live board)`: the open object. `state.port` is the newest value; `state->use_port(1)` sends.
3. Inferred pass-through is also by value from the function's entry, so adding a written read need never changes a result (the Haskell trap). Sending does not travel through inference: **every function between the block and the sender writes `live`**.
   Reason: in such a function values may move between two lines, and that must be visible in its text.
4. Inside an arm of a `with` in a function, outer names must be `live` (that block waits; a value from entry would be old).
5. Version, not only value: a by-value need also carries "what changed" (L5). An explicit parameter is an ordinary `board` and does not (P2).

```
@needs(state: board)
fn footer(width: int) -> str = …                        # reads

@needs(state: live board)
fn choose(i: int) -> board = state->pick(i)             # sends; `->` at the place, `live` above

fn body(width: int) -> … = … choose(3) …                # error: `body` calls `choose`, which sends to `state`; add @needs(state: live board)
```
Must sending be allowed at all? Yes for handlers and arms. For rendering, the frameworks advise against (Vue, Compose: "state flows down and events flow up"). valo needs no ban: the chain of `live` makes it visible, and the rule of §4.2 "a value arm must not send to an object it lists" becomes checkable through calls: `on state: app(80)` is an error with the chain app → body → choose, if P3 keeps that rule.
The other rule of §4.2, "a value arm reads only what it lists", also becomes checkable through calls: `on state, look:` must name every need below it. So the arm's `on` line is the complete dependency list of the rendering, the thing missing from React and Compose.

Compile time or run time: **compile time, through the call graph**. The only dynamic case is an unknown receiver, which is refused.

Plain records: `with look(mark='* ') as skin:` should be legal (a value without events, never `live`), otherwise a theme must fake an `on` line. (P4.)

Implementation note: semantics 1 can be a hidden register, a per-`with` record on the heap, or both; nothing visible depends on it. Only needs actually used below cost anything; code without `with` pays nothing.

## 6. (d) Cached functions

Chain: `run` (arm, effect) → `app` → `body` → `row`, with one expensive calculation, `wrap(lines, mark, width)`. (`@cached` stands for what P2 chooses.)

**(1) A cached function has no unfilled needs** — PREFERRED
```
@needs(state: board, skin: look, screen: live tui::screen)
fn body(width: int) -> () = wrap(state.lines, skin.mark, width) |> each(row)

@needs(screen: live tui::screen)
fn row(l: str) -> () = screen->put(l)

@cached
fn wrap(lines: list[str], mark: str, width: int) -> list[str] = …
```
Reading `wrap` alone tells when it runs again. Boundary = the line where context becomes arguments, and it is in `body`.

**(2) Context fields become hidden inputs**
```
@cached
@needs(state: (lines: list[str]), skin: (mark: str))       # 2b: by declared partial interface; key = width, state.lines, skin.mark
fn wrap(width: int) -> list[str] = …
```
2a reads are recorded while it runs (MobX, Solid; Salsa records reads of db fields and inputs, search summary only); 2b from the declaration; 2c the whole object.

**(3) Explicit everywhere**: no `@needs`; `wrap` as in (1); `app`, `body`, `row` take `state, look, screen`.

| | (1) | 2a | 2b | 2c | (3) | unsound: context not in the key |
|---|---|---|---|---|---|---|
| `wrap` runs, of 100 events (80 typing, 15 lines, 5 status; arithmetic) | 15 | 15 | 15 | 100 | 15 | 0, and up to 15 wrong frames |
| Inputs visible at the definition | all | none | all (in two places) | coarse | all | – |
| Inputs visible at the call | all | width | width | width | all | – |
| A leaf starts to use context | compile error, fill it | key grows silently | partial interface of every cached caller must grow | – | signature change up to the top | wrong result |
| Two instances (`a`, `b`) | two argument values | needs an identity in the key | same | same | two values | – |
| Function argument (closure) | by-value captures are comparable | reads inside the closure must be recorded too | hole: captures are not declared | – | comparable | – |
| New mechanism | none | read tracking | interface-keyed cache | – | none | – |

2b is sound, if the needs of everything called inside are included. But then it says exactly what parameters say, in a second place, and only for functions that must show their inputs anyway. No gain.

**Libraries.** `md` has `@cached layout(text, width)`, `skins` has `@needs(skin: look) paint(s)`. A program joins them:
```
fn page(t: str, w: int) -> str = paint(md::layout(t, w))                       # fine: the costly part is cached, paint is not
@cached
fn page(t: str, w: int, lk: look) -> str = paint(md::layout(t, w), skin=lk)    # fine: filled from a parameter
@cached
fn page(t: str, w: int) -> str = paint(md::layout(t, w))
# error: `page` is cached but needs `skin: look` (paint, line 2); results may depend only on its parameters
#   Help: take it as a parameter and fill it: `paint(…, skin=lk)`
```
So (1) is no wall: filling by keyword turns context into an argument. Under 2 the third form compiles and its key has an input that appears nowhere in this file.

Two holes found in Scala's version, closed here: a closure with a **live** capture must not be an argument of a cached fn (compile error where visible, else R-error); other closures compare as (code, captures) or always miss (P2; today functions are not comparable, R0205).
Method `state->view(w)`: the receiver is an explicit argument; the key is the whole state unless P2 refines it.
Cached io (`@cached fn fetch(url: str) -> str ! err`): no difference, its io natives need no context. Caching a function that sends is refused by the same rule: it has a `live` need.

## 7. (e) Same program, three ways

A, explicit (runs today, `passes/p1/A.vl`):
```
fn app(state: board, look: look, width: int) -> list[str] =
    [header(state, width)] + body(state, look, width) + [footer(state, width)]
fn header(state: board, width: int) -> str = fit('{state.path} on port {state.port}', width)
fn body(state: board, look: look, width: int) -> list[str] = map(state.lines, l => row(l, look, width))
fn row(l: str, look: look, width: int) -> str = fit('{look.mark}{l}', width)
fn footer(state: board, width: int) -> str = fit(state.status, width)
```
B, ambient, declared where used:
```
fn app(width: int) -> list[str] = [header(width)] + body(width) + [footer(width)]
@needs(state: board)
fn header(width: int) -> str = fit('{state.path} on port {state.port}', width)
@needs(state: board)
fn body(width: int) -> list[str] = map(state.lines, l => row(l, width))
@needs(look: look)
fn row(l: str, width: int) -> str = fit('{look.mark}{l}', width)
@needs(state: board)
fn footer(width: int) -> str = fit(state.status, width)
```
C, ambient inferred: B without the `@needs` lines.

| | A explicit | B declared | C inferred |
|---|---|---|---|
| Mentions that only transport (declarations + pass-on) | 15 | 5 | 0 |
| New context at the leaf `row` | 6 places (signature + call at 3 levels, incl. the arm) | 1 line (3 if every level declares) | 0 |
| What does `row` depend on? | signature | signature + line above | read the body, and all bodies below |
| What does `body(80)` depend on? | at the call | hover, or the `on` line of the arm | nowhere |
| Is a middle function burdened with what it does not use? | yes (`app` knows `look`) | no | no |
| Typo `statee.port` | E0201 | E0201 | "needs context `statee`", far away |
| Reuse elsewhere | pass other values | `header(80, state=x)` | a name must happen to exist |
| Test | `header(b, 80)` | `header(80, state=b)` | open a block |
| Reads stay equal during the call | yes | yes (rule 1) | depends |
| May it send? | `live` in the signature | `live` above | look for `->` everywhere |
| Carries "what changed" (L5) | no, only the value | yes | yes |

**Does storage on the heap instead of registers matter to the reader?** Not the storage. Three other things do:
1. *Snapshot or current?* A register holds a value that cannot move under the reader; a heap cell read twice can give two answers, so header and footer of one frame may disagree. Rule 1 keeps the register meaning for reads; `live` marks the rest.
2. *Is the dependency visible?* Passing shows it at every call. B shows it at definitions and at the arm, not at calls in between. That is the real price of B. It is paid in hover and in "why did this change"; it buys middle functions that do not change when leaves do.
3. *Who decides which object?* With passing, the caller, in text. By name: the nearest enclosing `as state`, also findable in text. By type: the compiler.

**Composition.** A composes by the plainest rule and couples all layers: `app` must know `look` though only `row` uses it; a library between two layers of yours must carry your types or cannot be used between them (JEP 506: "all intermediate methods as well"). B lets `lib::frame(() => row('x'))` sit in between unchanged, because `row` is filled where it is written.
Also possible without any context, and first choice for one or two levels: pass finished parts down (`frame(title, rows(…))`; React: "you forgot to extract some components"; Compose: inversion of control).

When to use which (for the docs): a calculation → parameters. A handler or drawing function several levels below the block → `@needs`. One level → parameter. Data of this call (`width`, the row's line) → always a parameter.

## 8. Options in one view

| | O1 explicit only | **O2 `@needs`, by value, filled by name; cached = no needs** | O3 `@needs` everywhere, also cached (2b) | O4 inferred, read tracking |
|---|---|---|---|---|
| L4 | barely (passing) | yes | yes | yes |
| Key = signature | yes | yes | no | no |
| Readability | all visible, noisy | uses visible, transport silent | two lists of inputs | short, opaque |
| Composition | couples layers | free layers; calculations explicit | as O2; hidden keys cross libraries | free, opaque |
| Predictability | best | same for reads (rule 1) | good | weakest |
| Testing | best | keyword | keyword | block |
| S22 | no contact | same fixpoint, same tool | same | same |
| S32 | no contact | unchanged (filled at mention) | unchanged | function values leak reads |

## 9. RECOMMENDATION: O2

1. `@needs(name: type, …)` above `fn` and methods. Outside signature, arity, `_`, function type and cache key. `type` may be a partial interface (P5). Names may not clash with parameters or accumulators (E0207).
2. Filled at each call, at compile time: from the enclosing `with … as name`, from the caller's own need, or inferred through the caller. Or by keyword: `f(x, name=value)`.
3. Name first, then the type must fit; nearest block wins; no skipping; a local of the same name is an error.
4. By value. `live T` = the open object, current reads, sending; every function of the chain writes it.
5. Private pass-through is inferred; `pub` writes all.
6. A function value is filled where it is written. Unfillable there = error.
7. A cached function, class `on`, hooks and operators have no unfilled needs.
8. A value arm lists every need below it (extension of the §4.2 rule).

S22: needs use the same call-graph fixpoint, but with a full answer (no "maybe", see §4), and are enforced, unlike effects. This is not an effect marker: it says which object, not "impure". `valo check --effects` prints both: `body  pure  needs state (via header), skin (via row)`.
S32: no change. S31: the second decorator with names outside the signature; `@acc` names are set by own calls only, `@needs` names by any caller. S19: keyword fills behave like defaulted parameters (known callee only, E0422).

Minimal first step: 1, 2, 3, 6, 7 with by-value needs; `live` chain and `pub` rule with step 4 of the note's §8.

## 10. Consequences for other passes

- **P2**: the cache key is exactly the parameters (+ receiver). Cached functions may not take closures with live captures. "What changed" must hang on the version handed over by a need (marks are lost when a plain value is passed), so decide whether `state.changed…` is legal on by-value needs (I assume yes) and what it gives for `header(80, state=plain)` (I suggest: nothing changed, no previous value).
- **P3**: rule 4 gives a frame in which all read-only functions see one version, if no function in the chain is `live`. If P3 bundles events until the end of the arm, the "write `live` at every level" rule could be relaxed to inference, because the order of reads no longer matters. If events apply at once, keep it.
  Drawing functions need `screen: live tui::screen` at each level. That is the noisiest consequence; see open question 2.
- **P4**: allow plain records in `with` headers (provide a value, no events). Opening an already live object again (`with a as state`) opens a copy of its snapshot (§3.1): a trap when someone only wants to rename; help: "use `f(state=a)`".
- **P5**: structural partial interfaces are safe here because the name is fixed first. For `live` needs an interface must also list events (`on copy(s: str)`). Inside the function only listed fields are visible.
- **P6**: L4 "and objects": records never contain context. Methods may need it, constructors may not.

## 11. Unsure / open

1. Pass-through inferred or written everywhere? I chose inferred; a reader who wants every dependency next to every function will prefer Kotlin's way. It can be tightened by a lint (`valo check --needs=all`) without new syntax.
2. Is `live` on each level too noisy for drawing? Alternatives: (a) treat system objects without fields that the app reads as "may be passed silently", (b) a file-level line `needs screen: live tui::screen` for drawing modules, (c) drawing functions return values and one arm draws. (c) conflicts with nothing in L6, but is not how the user described rendering.
3. Name: `@needs` / `@with` / `@context`.
4. By-value for pass-through could surprise in an arm that sends and then calls a render function: it gets the new value (filled at that call). I think this is what people expect; not tested on users.
5. Names as contract across libraries is my weakest point: std should document fixed names (`screen`, `log`).
6. Not modelled or prototyped: the fixpoint with `live`, help texts, cost. Not checked: how strict hover/LSP must be for inferred needs.
7. SwiftUI `@Environment`, Jai, Solid, Svelte (only skimmed), MobX: not used as evidence.

## 12. Sources

1 https://github.com/Kotlin/KEEP/blob/main/proposals/KEEP-0367-context-parameters.md (read, raw file: §1–7.5, 7.9–7.10, Q&A) and https://kotlinlang.org/docs/context-parameters.html (summary)
2 https://github.com/Kotlin/KEEP/blob/main/proposals/KEEP-0448-explicit-context-arguments.md (summary) · 3 https://docs.scala-lang.org/scala3/reference/experimental/canthrow.html (read from the `map` motivation to the caveats); also https://docs.scala-lang.org/scala3/reference/contextual/using-clauses.html and context-functions.html (summary)
4 https://effekt-lang.org/tour/captures (read) · 5 https://effekt-lang.org/docs/concepts/effect-polymorphism (read) · 6 https://koka-lang.github.io/koka/doc/book.html (read: value operations)
7 https://www.unison-lang.org/docs/language-reference/abilities-and-ability-handlers/ (read: first part) · 8 https://ghc.gitlab.haskell.org/ghc/doc/users_guide/exts/implicit_parameters.html (read)
9 https://tmandry.gitlab.io/blog/posts/2021-12-21-context-capabilities/ (read: second half; start: summary) · 10 https://odin-lang.org/docs/overview/#implicit-context-system (read: that section)
11 https://openjdk.org/jeps/506 (read: motivation, description by search) · 12 https://react.dev/reference/react/useContext (summary with quotes) · 13 https://react.dev/reference/react/memo (read: context section) · 14 https://react.dev/learn/passing-data-deeply-with-context (read: "Before you use context" on)
15 https://developer.android.com/develop/ui/compose/compositionlocal (full page text) · 16 https://api.flutter.dev/flutter/widgets/InheritedModel-class.html (read: first part)
17 https://vuejs.org/guide/components/provide-inject.html (read: by search) · 18 https://github.com/swiftlang/swift-evolution/blob/main/proposals/0311-task-locals.md (read: by search)
19 https://go.dev/blog/context-and-structs (read) · 20 https://faiface.github.io/post/context-should-go-away-go2/ (read: critique section; opinion)
Salsa (https://salsa-rs.github.io/salsa/overview.html): skimmed plus search summary.

---

# Appendix: summary the subagent returned

### P1 context passing: summary
Full report: reports/01-context.md (repo untouched). All new syntax is PROVISIONAL. I ran only the explicit version (`passes/p1/A.vl`) and syntax probes; the recommended design is not prototyped.

#### Core result
The user's two alternatives are not rivals. Ambient context fits what is never cached (arms, rendering, handlers). Explicit parameters fit calculations.
"Context declared but not part of what a cached result depends on" is unsound if the cached function reads it: a cached `header(width)` reading `state.port` shows the old port forever. What it reads must be an input, or it must not read context.

#### Recommendation (O2)
```
@needs(state: board)                       # above the fn, like @acc: outside signature, arity, `_`, fn type (wording of S31.2)
fn header(width: int) -> str = fit('{state.path} on port {state.port}', width)
@needs(look: look)
fn row(l: str, width: int) -> str = fit('{look.mark}{l}', width)
fn app(width: int) -> list[str] = [header(width)] + body(width)      # pass-through inferred
@needs(state: live board)
fn choose(i: int) -> board = state->pick(i)                          # may send
header(80, state=a)                        # fill by keyword: tests, two boards, across libraries
@cached                                    # provisional name (P2)
fn page(t: str, w: int, lk: look) -> str = paint(md::layout(t, w), skin=lk)   # cached: no unfilled needs
```
1. A need means a hidden argument, filled at each call and checked at compile time.
2. Name first, then the type must fit. Nearest `with … as name` wins; a misfit is an error, never skipped. A local `let`/parameter of the same name is an error (help: `f(state=state)`).
3. Without `live` it is by value: fixed for the whole call, same meaning as a parameter, so D5 closures hold. `live T` = the open object: current reads, may send. Every fn between block and sender writes `live`.
4. Pass-through of reads is inferred in private fns; `pub fn` writes all its needs.
5. A function value is filled where it is written. `map(xs, row)` stays `str -> str`, so S32 is unchanged and no unknown function value ever has needs.
6. Cached fns, class `on` lines, hooks and operators have no unfilled needs. The cache key is then exactly the signature.
7. A value arm's `on` line lists every need below it (§4.2 extended through calls): the complete dependency list of the rendering.
8. Not on overload families (as @acc). A method with needs requires a receiver of known class (the S30 keyword-argument limit).

S22: same call-graph fixpoint, but complete and enforced; `valo check --effects` can show needs.

#### Evidence (per-source reading marks are in report §2/§12)
- Kotlin KEEP-0367 (https://github.com/Kotlin/KEEP/blob/main/proposals/KEEP-0367-context-parameters.md, read): clause on the line above. Receivers were dropped for scope pollution: "much harder to establish where a certain member is coming from". Function references are "resolved eagerly… The resulting type does not mention context", motivated by `map`. KEEP-0448 (summary only) added fill by name.
- Scala CanThrow (https://docs.scala-lang.org/scala3/reference/experimental/canthrow.html, read): "The signature of map does not have to account for effects". Holes: no `pureMap`, captured capabilities escape.
- Effekt (https://effekt-lang.org/tour/captures, read): "an effect is an open demand; a capture is a fixed capability".
- Koka (https://koka-lang.github.io/koka/doc/book.html, section read): structure unchanged, but "the types of the functions still change". So declaring at every level is drilling in types.
- GHC implicit params (https://ghc.gitlab.haskell.org/ghc/doc/users_guide/exts/implicit_parameters.html, read): adding a signature changes a result from 0 to 5. Hence the rule that a written read need never changes meaning.
- React memo (https://react.dev/reference/react/memo, section read): "Read what you need from the context in the outer component, and pass it down to a memoized child as a prop". useContext (summary): memo does not block context updates.
- Compose (https://developer.android.com/develop/ui/compose/compositionlocal, full page): "harder to reason about… implicit dependencies".
- Swift SE-0311 (https://github.com/swiftlang/swift-evolution/blob/main/proposals/0311-task-locals.md, parts read): reserve for "metadata that does not affect the logical outcome of function calls".
- JEP 506 (https://openjdk.org/jeps/506, parts read): "one-way transmission of data from caller to callees".

#### Options
| | O1 explicit | **O2 @needs** | O3 @needs also as hidden cache key | O4 inferred |
|---|---|---|---|---|
| L4 | only by passing | yes | yes | yes |
| Key = signature | yes | yes | no | no |
| Transport-only mentions (5-fn example) | 15 | 5 | 5 | 0 |
| New context at the leaf | 6 places | 1 line | 1 line, plus every cached caller's interface | 0 |
| Typo `statee` | E0201 | E0201 | E0201 | error far away |
| Test | plain args | keyword | keyword | open a block |

Other placements: defaulted parameter (works today, already absent from fn types, but inside the signature); clause `-> str with state: board = 'x'` (reads as a default value). Both rejected.
O3 by declared partial interface is sound, but only repeats what parameters say. Whole-object keys recompute 100 of 100 events against 15 (arithmetic, not measured).
By-type binding rejected: with partial interfaces an inner object that happens to fit is taken silently; `with board() as a, board() as b` is ambiguous.

#### Heap vs registers (question e)
Storage itself does not matter to the reader. Three things do:
- Snapshot or current: by-value needs keep "cannot move under me"; `live` marks the rest.
- Visible dependency: `@needs` shows it at definitions and at the arm, not at calls in between. That is the real price, paid in hover/check.
- Who chooses the object: name, findable in text.

Gain: middle functions and foreign libraries stay unchanged.
Price of fill-at-mention: a library cannot inject context into a callback.

#### Consequences for other passes
- P2: key = parameters + receiver. No closures with live captures as cached arguments. L5 marks must travel with the version handed over by a need; an explicit plain value loses them.
- P3: if nobody in the chain is `live`, all functions of a frame see one version. If P3 bundles events, the "`live` on every level" rule can relax to inference. §4.2's "a value arm must not send to what it lists" becomes checkable through calls, but conflicts with the user's "body triggers a change" unless P3 changes it.
- P4: allow plain records in `with` headers (by-value context). `with a as state` on a live object opens a copy: trap, help `f(state=a)`.
- P5: structural interfaces are safe because the name is fixed first; `live` interfaces must list events too.
- Inside arms of a `with` within a function, outer needs must be `live` (by-value would be stale).

#### Open / unsure
1. Pass-through inferred (chosen) or written on every fn (Kotlin)? Could be a lint.
2. `screen: live tui::screen` on every drawing fn is noisy. Alternatives: silent passing for system objects without read fields; a file-level `needs` line; drawing fns return values.
3. Name: `@needs` / `@with` / `@context` (`context(r, 'msg')` exists).
4. Names as contract across libraries is the weakest point; std needs fixed names.
5. A handler lambda made in a by-value fn keeps the old value (stale closure); needs `live`.
