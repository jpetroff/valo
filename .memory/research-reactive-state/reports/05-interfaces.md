# P5 — Interfaces

Pass report, 2026-11-30. Nothing here is implemented; `with`, `on`, `@needs`, `live`, `later`, `has(…)`, live paths are PROVISIONAL.
Run on the built binary: every plain part (`p5/*.vl`, `on` written as `fn`). Simulated on top of P3's cycle: events on fields (`p5/focus.py`, output `p5/focus.txt`). The rest is design.

## 1. Short answer

1. **v1 needs no interfaces.** What a function needs is nearly always a *part* (a clipboard), a *value* (the selected text) or an *effect on the caller* (insert this). Parts are asked for by their own small class, values are parameters, effects are results.
   The arm that opened the state knows its class and connects them. One sentence for the docs: **values go in, values come out, the arm sends.**
2. **The clipboard is its own context object** (`with board() as state, clipboard() as clip`). Undo decides it: as a field of an object with history, ctrl-c becomes an undo step and ctrl-z empties the clipboard (simulated, U2).
3. **What is missing is not an interface but a *live path*:** `state.clip->copy(t)` and `app(clip=state.clip)` for a part that *is* a field. A function that needs `clip: live clipboard` cannot tell whether it got an object or a field. Needed for parts that occur more than once
   (two text inputs in one form). Plain nested copy-update; no new object, no new word (§6).
4. **Unions should be checked at compile time** (today they are not, verified): `def clipped as board | editor` is then a closed, nominal interface without new syntax.
5. **v2, only when a real library needs it: structural, inline, small, read-first:** `@needs(state: has(port: int, lines: list[str]))`. Because needs are bound by *name* first (P1), a shape never *selects* an object, it only checks the one that was named. That removes most of the danger of structural typing. Nominal interfaces: no.
6. New finding against the task's assumption: an event in an interface is used in two directions, *sent* (argument contravariant) and *listened to* (argument covariant). So **`on` arguments must be the same type** (§5.4).

## 2. What other languages show

"read" = I read the cited part of the page, source file or issue text; "search" = only a search summary.

| Source | Fact | Use for valo |
|---|---|---|
| Go review comments [1] (read) | "interfaces generally belong in the package that uses values of the interface type"; "Do not define interfaces before they are used: without a realistic example of usage, it is too difficult to see whether an interface is even necessary" | consumer-defined, therefore structural; and: wait |
| Go FAQ [2] (read) | no `implements`: "allows interfaces to be defined and used without needing to modify existing code". To force it: a dummy method `ImplementsFooer()`; "Most code doesn't make use of such constraints" | nominal is the rare case |
| Go: fields in interfaces #23796 [3] (read, body + maintainers' comments) | griesemer: "it destroys the notion of an interface being an abstract type which doesn't imply a specific implementation"; author: "We haven't seen any strong arguments in favor… Retracting". Fields in constraints #48522 declined in favour of core-type work, #51259 on hold: "it's not clear to me how often this comes up" | discussed since the first months of Go, never important enough. In valo fields are public data, so a field requirement hides nothing that was hidden |
| Rust RFC 1546 fields in traits [4] (read: RFC drawbacks, team comments) | postponed 2018: "we don't have the bandwidth". nrc: "disjointness rules, a new kind of qualified path… detailed, ugly rules"; main motive was borrow splitting | valo has no borrows: the hard part does not exist; the motive neither |
| TypeScript [5] (read) | "`x` is compatible with `y` if `y` has at least the same members"; *weak type* (all optional) and *excess property* checks were added later against silent mistakes; methods are exempt from strict (contravariant) checking [6] "to ensure generic classes… continue to mostly relate covariantly" | no optional members, then no weak-type rule; no exemptions (S32) |
| Flow [7] (read) | classes nominal, interfaces structural "to bridge that gap"; "Interface properties are invariant by default"; `readonly` makes them covariant | exactly valo's shape: nominal `def`, structural `has`. Fields are read only, so always covariant |
| Python protocols, PEP 544 + typing spec [8] (read in part) | covariant mutable attributes "Rejected because… not safe"; `isinstance` off by default, "not 100% reliable statically"; "Explicit subclassing makes it explicit that a class implements a particular protocol" | covariance is safe in valo (no assignment); a run-time test is reliable (classes are closed), but not wanted in v2 |
| Swift [9] (read) | `{ get }` / `{ get set }` requirements, `A & B`; "Boxed protocol types don't preserve type identity" (skimmed) | `get` = field, `set` = event; same-class result needs a bound |
| Scala structural types [10] (read) | reflection; "Before resorting to structural calls… one should consider alternatives". Self types (`this: User =>`) [11] (read). Cake pattern [12] (read: Warski's list): "not possible to parametrize a system with a component implementation"; self-types "need to be repeated" | no mixins, no self types |
| Scala `export` [13], Kotlin `by` [14], Go embedding [15] (read) | Scala: composition "required a verbose elaboration of a sequence of forwarders". Kotlin: overridden members "do not get called from the members of the delegate". Go: "the receiver of the method is the inner type, not the outer one" | forwarding is a well known cost; live paths avoid it instead of shortening it |
| React "Mixins considered harmful" [16] (read) | "implicit dependencies", "name clashes", "snowballing complexity" | reject mixins |
| OCaml objects [17] (read in part) | row variable `< get_x : int; .. >` keeps the rest; narrowing back "would be unsafe… no such operation"; functional update `{< x = … >}` needs the special self type `'a`, otherwise a method "will keep returning an object of the parent class" | "returns the same class" is a separate feature (§5.5) |
| PureScript rows [18] (read) | `{ language :: String \| l }` | same |
| Elm [19] (forum, read; official records page is not readable without JS) | "just never use extensible records in anything other than function signatures": "Definitely reasonable. This advice is commonly given"; heavy use = "some faux inheritance system". Guide [20] (read): "Actively trying to make components is a recipe for disaster"; "make a `viewSidebar` function and pass it whatever arguments it needs" | partial types in `@needs` and parameters only, never for fields or values |
| Elm nested TEA [21] (read) | child model as a field + wrapping messages: "Added boilerplate… best used sparingly" | the boilerplate is what live paths remove |
| Roc [22] (read in part) | "No type is a subtype of another"; open records for flexibility; methods required per function: `where [fmt.encode_bool : …]`. Abilities (nominal) dropped (search) | requirement written at the function that uses it |
| Gleam FAQ [23] (read) | type classes not planned: "easy to make challenging to understand code, tend to have confusing error messages" | a typed language lives without |
| Elixir protocols [24] (read) | nominal, implemented by anyone, later (`defimpl … for:`) | third-party implementation: needs open classes; valo's `def` is closed |
| Haskell `HasField` [25] (read); ReaderT + Has classes (search), tagged `HasState "a"` [26] (read) | per-field constraint; tags because by-type lookup cannot tell two equal states apart | P1's names are the tags |
| Om cursors [27] (read) | "Sub-cursors are produced by refining the path"; nil or primitive values cannot be cursors ("the cursor itself will also be nil"); changes during render "not visible until the next frame" | live path; same limits found there; agrees with P3 |
| Xilem `lens` [28] (read) | "allows using a component which only uses one field of the current state… `fn date_picker(&mut Date)`" | same |
| TCA `Scope(\.child, action: \.child)` [29] (read) | child reducer runs on the part; "must be combined before the additional logic" of the parent | child transition first, then the owner's reaction |
| SwiftUI `Binding` [30] (read) | "connects a property to a source of truth stored elsewhere, instead of storing data directly" | a path stores nothing |
| Redux slices, undo [31] (read) | `undoable` "at any level of the reducer composition hierarchy… so that changes to `visibilityFilter` are not reflected in the undo history" | history per part (§6.4) |
| Compose [32] (read) | "each composable should hold the least amount of information possible"; "You shouldn't pass ViewModel instances down to other composables" | values in |

Pattern: where state is immutable and passed down (Elm, Redux, TCA, Xilem, Om, Compose, SwiftUI) the answer to "works on any broader state" is a **path to a part**. Interfaces appear where behaviour must be found from an unknown object (Go, Rust, Swift, Kotlin).
Kotlin context parameters with interfaces: covered by P1 [1]; not reread.

## 3. (a) The same task, seven ways

Task: copy and paste on ANY state. `board` and `editor` both have `fn selected() -> str`, `on insert(t: str)`, `@history(100)`.
```
def clipboard as
    text: str = ''
    on copy(t: str) = if t == '' then self else clipboard(text=t)
```
**(1) concrete class**
```
@needs(state: live board)
fn copy_key() -> board = state->copy(state->selected())        # board has text field `clip` and `on copy`; editor: everything once more
```
**(2) composition**
```
@needs(clip: live clipboard)
fn copy_key(selected: str) -> clipboard = clip->copy(selected)

with board() as state, clipboard() as clip, tui::screen()? as screen:          # editor: the same header and arms
    on screen->key('ctrl-c'): copy_key(state->selected())
    on screen->key('ctrl-v') if clip.text != '': state->insert(clip.text)
```
**(2b)** the same function, the part is a field: `copy_key(state->selected(), clip=state.clip)` (§6).

**(3) functions** — `fn clip_key(key: str, selected: () -> str, copy: str -> any, insert: str -> any) -> ()`
```
on screen->key(k): clip_key(k, () => state->selected(), t => clip->copy(t), t => state->insert(t))
```
(3b) a record of functions (`def editing as` `selected: () -> str` `insert: str -> any`) runs today and is an interface without a construct (`rec.vl`). But P1/§4.5 forbid storing lambdas with live captures in a field, so it works only on plain values.

**(3c) results instead of callbacks** — a waiting block returns a value, so even a popup needs no callback:
```
match clipboard::choose():                # @needs(clip: clipboard, screen: live tui::screen) … -> str | none
    t: str ~> state->insert(t)
    none ~> ()
```
**(4) structural** — `@needs(state: live has(clip: str, fn selected() -> str, on copy(t: str), on insert(t: str)))`

**(5) nominal** — `def clippable as interface …`, and in `board` a line `is clippable`. (`def board as clippable` is taken: class over a type, S30.)

**(6) union** — `def clipped as board | editor`, `@needs(state: live clipped)`. Run (`a1.vl`): `fn copy_any6(s: clipped) -> clipped = s->copy(s->selected())` works for both; a third class is E0404 at the call.

**(7) any** — runs too (`a1.vl`); `R0211 editor has no method copy` when it does not fit.

| | 1 | **2 / 2b** | 3 | 3c | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Code per further state class | all again | 0 (2b: 1 keyword) | 1 arm line | 1 arm | field + events, matching names | the same + `is` line | union member + field + events | field + events |
| Says what it touches | whole board | the clipboard, nothing else | 4 functions | in: values, out: value | 4 members | 4 members, elsewhere | whole of both | nothing |
| Error when it does not fit | – | "no `clip` open" / E0404 | E0404 with both function types (run) | E0404 | at the fill, list of members | at the class | **none at compile time today** (§4) | run time |
| Undo leaves the clipboard alone | no: in `board` | **yes** (2b: if history sits on the document part) | as built | yes | no: field of the state | no | no | no |
| ctrl-c is an undo step | yes | no | – | no | yes | yes | yes | yes |
| Marks | `changed(state.clip)` | `changed(clip.text)`; a draw arm of `state` alone is not disturbed | none | – | ok | ok | ok | no |
| Two clipboards / two states in one block | no | `clip=left` | yes | yes | `state=left` | same | same | same |
| Test | build a board | `with clipboard() as clip: copy_key('x')` | plain call | plain call | any record with the members | a class that says `is` | a board | anything |
| New language | – | – (2b: live path) | – | – | `has`, checks | interface, conformance | compile-time check | – |

**Are interfaces needed for context objects? No.** The clipboard case shows why: what "any state" has in common is a *part*, and a part has a class. The rest (`selected`, `insert`) belongs to the state's class and is used in the arm, where the class is known.
What remains, honestly:

| Need left over | v1 answer | Would an interface be better? |
|---|---|---|
| function in the middle reads computed things (`selected()`) of any state | pass the value (laziness: pass `() => …`) | shorter with > 3 members |
| drawing function several levels down sends to any state (`later state->pick(i)`) | function parameter `pick: int -> any`, or draw + `hit` function + arm (P3) | yes: here it reads best |
| std: "a thing that sends lines" (`io::lines`, `net::conn`, tail of a file) | union in std: `def line_source as …`, closed | yes: user's own sources and fakes |
| std: "a thing one can write to" | `str -> () ! err` function | equal |
| list of different shapes, each drawn | union | union is better (exhaustive) |
| test with a small fake instead of a big state | defaults make `board(path='a')` short | slightly |
| library for any state (undo menu, inspector) | built-in events exist on every live object: `live any` could allow only those | a little |

## 4. A repair that pays now: members of unions

Verified: `fn f(s: board | editor) -> any = s->copy('a')` compiles although *neither* class has `copy` (`u1.vl`, also `s.copy`, `u2.vl`); it fails at run time (R0211, R0401). For a single class E0703 exists.
Proposal: on a union of `def` types, a field or method must exist in **every** member; result type = union of the results.
```
error[E0703]: `editor` has no method `copy` (`clipped` is board | editor)
   Help: match on the class first, or add it to `editor`
```
With `any`, type variables and unannotated lambdas nothing changes. `x | none` gets the same check (`none` has no method), which also protects `desk.pop->answer('y')` (run-time R0211 today, `u9.vl`). Could be a warning at first.
Result: option 6 is a checked, closed, nominal interface with exhaustive `match`, also for `live (board | editor)`.

## 5. (b) If interfaces: the design (v2)

### 5.1 Spelling

| | Form | For | Against |
|---|---|---|---|
| I1 | `{port: int, lines: list[str]}` | short, known (TS, Flow) | `{…}` is a dict in valo and `d.port` works on dicts (S14): everybody would expect dicts to fit. Free today (E0101) |
| I2 | `(port: int)` (used in P1) | like a constructor | `(port: int) -> str` reads as a function with a named parameter; tuple beside it. **P1's spelling should be dropped** |
| I3 | `has(port: int, on use_port(p: int))` | reads as English after a name: *state: has(port: int)*; line breaks free inside `( )`; free today (E0101), `has` stays an ordinary name elsewhere | a word |
| I4 | block: `def ported as` + fields + body-less `fn`/`on` | like std headers | fields only = an ordinary record, body-less = std native (S26): one block, three meanings. `def x as any` + block is already a class (runs) |
| I5 | `a & b` | Swift, TS | new token (E0001 today) |

PREFERRED I3, for everything: inline, named, combined.
```
def ported as has(port: int, on use_port(p: int))
def clippable as has(clip: clipboard, fn selected() -> str, on insert(t: str))
@needs(state: live has(ported, clippable, lines: list[str]))          # names and members may be mixed: no `&`
```
`has(…)` is an alias-like type: two with the same members are the same. Same member twice with different types: error. `has()` : error, "write `any`". No optional members, no default bodies, no own methods (else it is a class).

### 5.2 Conforming: structural

| | structural | nominal (`is clippable` in the class) |
|---|---|---|
| Class from another module, std class | fits | cannot be changed; needs orphan `impl` rules (Rust, Elixir) |
| Consumer writes what it uses (Go) | yes, inline | must find or make a name, and every class must list it |
| Accidental fit | possible | no |
| Where is the error | at the fill, far from the class | at the class |
| Rename of a field in `board` | errors at every fill | one error in `board` |

Accidental fit (verified: `x->clear()` on `any` takes a `terminal` as well as an `editor`, `u10.vl`) is dangerous where a shape *searches*: by-type context, pattern tests, overloads. Here the name finds the object and the shape only checks it. So structural, and **no searching by shape**: not in patterns, not in overload heads.
Who wants the assertion near the class writes it as a test: `let _: ported = board(path='')`.

### 5.3 What fits, what is seen

- Only records and classes (`def`). Not dicts, lists, functions. A class over another type has its members too.
- Checked on the **declared** types of the class, not on the present value (as S32 does for functions): a field `port: int | none` holding 5 does not fit `has(port: int)`, it could change on the next event. So the answer is fixed per (class, has-type), needs no walk over the value, and can be remembered.
- Inside the function only the listed members exist: `state.lines` is E0703, "`ported` promises no field `lines` (board has one); add it to the need".
- At run time it is **the whole object, not a projection**: `print(state)`, `str`, JSON, `==` are those of the class; `match state: b: board ~> …` works (back to the known class: that is safe in valo, classes are known at run time, unlike OCaml).
  Assigned to `any`, all members are reachable again. So `has` is a compile-time view and a run-time check at the border (R0204 for values of unknown type: "expected has(port: int), got editor: no field `port`"); it hides nothing as a security border would.
- **Constructing is impossible**: `ported(port=1)` and `ported(**s, port=1)` are E0704 "a has-type has no constructor". A changed copy comes from an event: `s->use_port(1)`.

### 5.4 Variance

| Member | Rule | Why |
|---|---|---|
| field `port: T` | covariant, also for `live` | nobody can assign a field; Python and Flow need invariance only because of assignment |
| `fn m(a: A) -> R` | `A` contravariant, `R` covariant; extra parameters with defaults are fine | S32 rule 1 |
| `on e(a: A)` | **`A` the same type**, same required parameters | it is sent (`s->e(x)`: contravariant) and heard (`on s->e(x):`, the arm receives what *anybody* sent: covariant) |
| result of `on` | not written; "the same class". `on e(a: A) ! err` if the class's event can fail; must agree | valo does not wrap plain values in `ok`, so `board` does not fit `board ! err` |
| Host events of std classes | may be heard, never sent: fit only where the function does not send (needs P3's inferred "sends now") | `file->change(1, 2.0)` from user code would be a lie |

The last two rows are the real complexity of events in interfaces. Reason to do fields and `fn` first.

### 5.5 Interaction

| With | Answer |
|---|---|
| by-value need | fields and `fn`. An `on` member may be called too (pure, returns the next value, of unknown class) |
| `live` need | + `->` events, `later`, arms `on state.port`, `on state->use_port(p)`. `on state:` on a has-type: error, "name the fields": hidden ones would wake it |
| marks | `changed(state.port)` listed paths only; the pair (version, previous) travels as before |
| union | `has(…) \| none` fine. `has(a) \| has(b)` : members must be in all (§4) |
| pattern `x: has(…) ~>`, overload heads | not in v2 (E-code with the reason of §5.2). Later possible: the test is reliable |
| generics | a has-typed value forgets its class: `fn touch(s: ported) -> ported = s->use_port(1)`; the caller gets a `ported`. To keep it: `fn touch[T: ported](s: T) -> T` (PEP 695 bound; `[T: int]` is E0101 today). Needs bodies checked against the bound and the rule "`on` returns T". `live` use hardly needs it, the object keeps its own class. v3 |
| `[T: board]` | pointless without inheritance: E |
| `==` | two has-values of different classes: R0201, as records today |
| *same* (P2) | on whole values |
| `@cached` | key = the whole object, **not** the declared members: the function may print, compare or pass it on, so the hidden fields are observable and a projected key would be unsound. Correct but runs at every change. Lint: "take `port: int`". Nothing is lost: P1 already says a cached fn takes values |
| header | `with src? as s:` for `src: has(on line(text: str))` is legal and useful (`fn follow(src: lines)`). Whether opening can fail is unknown, so `?` is always required |
| `pub` | adding a member to a `pub` has-type breaks callers, removing one is safe for callers. Renaming a field of a `pub def` may break fills in other modules, always at compile time. Advice (Go): has-types belong to the module that uses them, seldom `pub` |
| S22 | calls of a `fn` member: "maybe io" unless the class is known at the fill |
| debugging | hover on the need shows which open object fills it |

Errors:
```
error[E07..]: `doc` (editor) does not have what `copy_key` needs
  31 │     on screen->key('ctrl-c'): copy_key(state=doc)
     │ clippable (clips.vl:4):
     │   fn selected() -> str      ok
     │   on insert(t: str)         editor: on insert(t: str, at: int), `at` has no default
     │   clip: clipboard           missing (did you mean `clips: clipboard`?)
     Help: pass the part instead: `clip=doc.clips`
```
Rejected: inferring the members (`@needs(state)`, the body decides; OCaml rows, Elm without annotations): shortest, but the requirement is nowhere in the text and errors point into bodies. As a *tool* it is useful: `valo check --needs` prints "`footer` uses of state: board only `port`, `status`".

## 6. (d, c) Live paths: parts as fields

### 6.1 The case that forces it
```
def input as                                    # a reusable part, 60 lines in real life
    text: str = ''
    cursor: int = 0
    on insert(t: str) = …
    on left() = …                               # … 10 more
    fn selected() -> str = …
def form as
    name: input = input()
    mail: input = input()
    focus: str = 'name'
```
Two parts of one class: a name in the header cannot do it (the form is loaded, saved and undone as one). Without paths `form` forwards: 12 events × 2 fields = 24 lines `on name_insert(t: str) = form(**self, name=self.name->insert(t))` (works today, `a1.vl`, `full.vl`). That is Elm's nested-TEA boilerplate, Scala's "verbose sequence of forwarders".

### 6.2 Rules
```
on screen->key(k): input_key(k, box=state.name)                 # @needs(box: live input)
on screen->key('ctrl-a'): state.mail->left()
on state.name.text from old: …
on state.mail->insert(t): …
```
1. **A live path is an open name (or `live` need) followed by fields whose declared type is exactly a class with `on` lines.** It may stand where an open name may stand: before `->event`, in `on`, in `changed`, as argument of a `live` parameter or need. Anywhere else it is the present value, as `state` is.
2. `state.name->insert('x')` means: compute `state.name->insert('x')`, then `state` becomes `form(**state, name=that)`, one transition, the owner's checks (types, later `assert` lines) run. Returns the new *part* ("returns and stores"). An `err` result or a fault changes nothing.
3. Nothing is opened or stored: a path is (object, fields). `state.name` written twice is one thing; a function cannot tell a path from an object of its own.
4. An equal part is no change (P2 *same*): no version, no arm. Otherwise `state` changed, with one mark per differing path; untouched parts stay pointer-equal.
5. The owner may join in: `on self.name->insert(t) = form(**self, edits=self.edits + 1)` (note §3.4): same transition, part first, then owner (TCA: the child "must be combined before"). `self.name` is already new. Optional, later.
6. Not live: optional (`popup | none`), unions, list and dict elements, `any`, classes without `on`. Help: "`popup` may be none: match it, or open it in an inner `with` (P4 L4)". List elements need identity: P6 (`on each`). Om had exactly these holes.
7. `with state.name as box:` would open a second, independent copy: same compile error as P4's "opened already" ("use `f(box=state.name)`").
8. Inside class `on`/`fn` lines `self.name->insert(t)` stays what it is, a pure call. So a *forwarded* change (`on clear() = form(**self, name=self.name->clear())`) is no event on `state.name`; state arms see it, `on state.name->clear()` does not. Prefer state arms for parts.

What can change a `form`? Its `on` lines and those of its part classes; both stand in the field list. (Note §3.2 rule 4, extended.) If a class wants to be the only door, its part uses `fn` instead of `on`, or wraps the part in a distinct class.

### 6.3 Simulated (`focus.py`)
| | Run | Result |
|---|---|---|
| U1 | clipboard as own object; b, ctrl-c, d, e, undo, undo | text `ab`, clipboard still `ab`; ctrl-c made no version of the document |
| U2 | clipboard as field of the object with history; b, ctrl-c, undo | text unchanged, **clipboard emptied**: ctrl-c was the last undo step; a later undo brings an *older clipboard* back |
| U3 | fields `doc` (with history of its own) and `clip` | undo moves only `doc` |
| U4 | event arm, state arm and owner reaction on the path; same value copied twice | the event arm runs each time, `on state.clip.text` only on a change, `on state.text` only at entry; event arm saw the owner's new count (one transition). Because the owner counts, the second equal copy *is* a new version |
| U5 | send to another object, send through the path, fault; owner's assert | both objects back; assert of the owner refuses the part's change and undoes the other object's as well |
| U6 | `later state.clip->copy('seen')` in a frame | one frame, second pass shows it |

### 6.4 History
`@history` on the class of a *part* gives that part its own: `state.doc->undo()`. Both owner and part with `@history`: compile error where the owner is opened (two answers to one key). (Redux: `undoable` at any level.) So the whole application can be one object, saved as one, with undo on the document only:
```
def desk as
    doc: editor = editor()            # editor has @history(100)
    clip: clipboard = clipboard()
```

### 6.5 Own object or field?
| Ask | own object `clipboard() as clip` | field + path |
|---|---|---|
| undone together with the rest? | no | yes (or history on the other part) |
| saved, restored, compared as one value? | no | yes |
| `assert` over both? | no | yes |
| several of them? | fixed number of names | one per owner, any owner |
| found without passing it (`@needs` by name)? | yes | at the first call: `clip=state.clip`, then by name below |
| shared by two states (copy in board, paste in editor)? | **yes** | no |
For a clipboard the answers say: own object.

### 6.6 (c) Writing when the names differ
| Class calls it `yank` | Form | |
|---|---|---|
| result instead of send | `state->yank(…)` in the arm | first choice, no adapter at all |
| function parameter | `copy_key(put=t => state->yank(t))` | checked (S32); lambda may capture the live name |
| a part with the right class | `clip=state.kept` | if it is data of that kind |
| one more `on` line | `on copy(t: str) = self->yank(t)` | if the class is yours; today's plain form runs |
| wrapper class `def board_clip as board` + methods | runs on values (`u6.vl`: `w->copy('x').kept`); but it is a distinct type (E0404 where `board` is wanted) and a live wrapper would be a second object | not for live |
| renaming in the fill: `state=board with copy=yank` | new syntax | no |

### 6.7 Reuse on the implementing side
| | Example | Judgement |
|---|---|---|
| **part as field** | `clip: clipboard = clipboard()` | methods via `state.clip->…`; nothing to forward |
| forwarding line | `on copy(t: str) = board(**self, clip=self.clip->copy(t))` | when the owner wants the event as its own (guard, name, history) |
| embedding / `export` | `embed clip: clipboard` (Go, Scala, Kotlin) | clashes; "which class?" unclear; events called through the owner return the part, not the owner. No |
| mixin / inheritance | – | S30: no; [16] |

## 7. Options

| | O1 nothing (objects, values, results) | **O2 = O1 + union check + live paths** | O3 = O2 + `has` for reads | O4 = O3 + events, opening, bounds in `has` | O5 nominal interfaces |
|---|---|---|---|---|---|
| Example | `clip: live clipboard` | `clip=state.clip` | `state: has(port: int)` | `state: live has(on copy(t: str))` | `is clippable` |
| Readability | need names one small class | same | members in the `@needs` line | long lines, two directions of events | conformance in two places |
| Composition | parts once per header | parts anywhere, n times | any state, also foreign | any state, writes | only classes that know it |
| Predictability | full | full; a path reads like data and sends like an object | whole object behind a partial view | + "same class" questions | full |
| Errors | E0404, "nothing named `clip` is open" | same + E0703 on unions | list of members at the fill | same | at the class |
| Testing | open a clipboard | same | any record | any class | declare a fake |
| New concepts | 0 | 1 (path), small | 1 type form | variance, host events, bounds | 2–3 |

## 8. RECOMMENDATION: O2 in steps, O3 only on evidence

| Step | Content | When |
|---|---|---|
| A | E0703 on unions (§4) | now, independent |
| B | `@needs` with concrete classes and unions; parts as own objects; guideline "values in, values out, the arm sends" | with P1's first step |
| C | live paths, rules 1–4, 6–8; `@history` on parts | with `live T` (note step 4) |
| D | owner reaction `on self.part->e(…)` | with note §3.4 |
| E | `has(…)` with fields and `fn`, in `@needs` and parameters | when three programs or std modules pass four or more values only because the state's class is unknown |
| F | `on` in `has`, heard and sent; opening has-types; `[T: has(…)]` | after E, for std line sources |
| never | nominal interfaces, mixins, embedding, shape patterns, optional members, dicts as has-values |

### Full example (steps A–C)
```
# clipboard.vl — knows no application
pub def clipboard as
    text: str = ''
    older: list[str] = []
    on copy(t: str) = if t == '' or t == self.text then self else clipboard(text=t, older=[self.text] + self.older)

@needs(clip: clipboard, screen: live tui::screen)
pub fn choose() -> str | none                                       # a popup; waits; gives the choice back
    with menu(rows=clip.older) as m while m.open:
        on screen->key(k): m->key(k)
        on screen->draw(): menu_view()
        m.chosen

@needs(clip: clipboard, screen: live tui::screen)
pub fn clip_line(width: int) -> () = screen->put(fit('clipboard: {clip.text}', width))

# parts.vl
pub def input as …                                                  # text, cursor, on insert/left/…, fn selected
@needs(box: live input)
pub fn input_key(k: str) -> input = …

# main.vl
@history(100)
def board as                                                        # what can be undone
    lines: list[str] = []
    picked: int = 0
    find: parts::input = parts::input()
    fn selected() -> str = self.lines[self.picked]
    on insert(t: str) = …
    on remove() = …

with board() as state, clipboard() as clip, tui::screen()? as screen:
    on screen->key('ctrl-c'): clip->copy(state->selected())
    on screen->key('ctrl-x'):                                       # both or none (P3); undo brings the line back, the clipboard keeps it
        clip->copy(state->selected())
        state->remove()
    on screen->key('ctrl-v'):                                       # (a guard instead of `if` would let the key fall through to `key(k)`)
        if clip.text != '': state->insert(clip.text)
    on screen->key('ctrl-y'):
        match clipboard::choose():
            t: str ~> state->insert(t)
            none ~> ()
    on screen->key('ctrl-z'): state->undo()
    on screen->key(k): parts::input_key(k, box=state.find)          # the part that is a field
    on screen->draw(): app(80)

@needs(state: board, screen: live tui::screen)                      # `clip` passes through by inference, `live` screen is written (P1)
fn app(width: int) -> ()
    body(width)
    clipboard::clip_line(width)
```
`editor` instead of `board`: only the header and, if they differ, the names after `state->` change. If the program keeps the clipboard inside (`def desk as doc: editor … clip: clipboard`): `app(80, clip=state.clip)`, `clipboard::choose(clip=state.clip)`, `state.clip->copy(state.doc->selected())`; `clipboard.vl` is untouched.
One test per module: `with clipboard() as clip: clip->copy('x')` + `assert clip.text == 'x'`; plain: `assert clipboard()->copy('x').text == 'x'`. Plain parts run (`full.vl`).

### Decision table for the programmer
| I need from "any state" | Write |
|---|---|
| a value | parameter: `copy_key(state->selected())` |
| to change something afterwards | return it; the arm sends |
| a part with a class (clipboard, input, log) | `@needs(clip: live clipboard)`; own object, or `clip=state.clip` |
| to call back from deep inside | function parameter `pick: int -> any` |
| one of a few classes I know | union |
| two or three fields of an unknown class | those fields as parameters (later `has`) |
| four or more members of an unknown class | v2 `has(…)` |

## 9. Consequences
- **Note**: §4.5 "live T not in fields" stays; add live paths. §3.2 rule 4 extended (§6.2). §6: `@history` on parts. The user's `state.clipboard` should not sit in an object with history.
- **P1**: drop the spelling `state: (lines: list[str])`; O2b there already lost. The fill `clip=state.clip` is a live path; for a by-value need it is the value with its pair (version, previous). New help: "no `clip` is open; `state.clip` is a clipboard: `app(80, clip=state.clip)`".
- **P2**: marks and *same* work on paths unchanged. Rule for has-types: whole object in keys.
- **P3**: `later PATH->event`. "Versions": root objects only, one per cycle. A send to a path has the depth of its cause like any other.
- **P4**: opening an owner opens nothing extra for pure parts. `with state.part as x` = the "opened already" error.
- **P6**: (1) an event on a plain value whose result is dropped is silent today (`u8.vl`: `c->copy('x')` as a statement does nothing). With `live` and by-value needs looking alike at `->`, this needs a compile error "the new value is not used; `c` is not live".
  (2) can a call in tail position (`choose()`-like function ending in `with`) run beside the parent, or does it always wait? L3 says only a `with` that is *itself* last. (3) keyed children/paths into lists. (4) `with` in reusable functions that need only outer objects has nothing to open: is `with` without objects legal?

## 10. Unsure / open
1. Are live paths too quiet? `state.find->insert(k)` stores, `let f = state.find` + `f->insert(k)` does not. Alternative: a marker on the field (`live find: input`). I think the type in the field list is enough; not tested on users.
2. Does every class with `on` in a field become changeable from outside? Chosen yes; it weakens "only the class's own events change it". The `fn`-only or wrapper escape exists.
3. Broken-up needs: an app with six parts has long `@needs` lists. Then `has` or a bundle record of parts; unknown until programs exist.
4. Union check (A) may break programs that rely on run-time methods of `x | none`; not counted.
5. `has` as word; whether `on` members without results read well; "sends / only hears" is inferred, not written. If F comes, a written mark may be better.
6. Simulation: one level of path, history by hand in U3, no nested blocks.
7. Not read: Elm's records page (needs JS), Feldman's talk, Snoyman's ReaderT article and classy lenses (hosts unreachable; second hand through [26]), GHC `HasField` update proposals, Scala `Selectable` API, Roc change notes, Om Next's later abandonment of cursors, SwiftUI beyond `Binding`.

## 11. Sources
1 https://go.dev/wiki/CodeReviewComments#interfaces · 2 https://go.dev/doc/faq#implements_interface · 3 https://github.com/golang/go/issues/23796, /48522, /51259 (API, maintainers' comments), https://go.dev/doc/go1.18
4 https://github.com/rust-lang/rfcs/pull/1546 (comments by search), https://github.com/nikomatsakis/fields-in-traits-rfc (drawbacks, alternatives) · 5 TypeScript-Website `Type Compatibility.md`, `Object Types.md` (excess checks), `TypeScript 2.4.md` (weak types) · 6 `TypeScript 2.6.md`
7 facebook/flow `website/docs/types/interfaces.md`, `objects.md` (by search) · 8 https://peps.python.org/pep-0544/ (rejected ideas), typing spec `protocol.rst` (runtime part) · 9 swift-book `Protocols.md` (property requirements, composition); `OpaqueTypes.md` skimmed
10 scala3 docs `structural-types.md` · 11 https://docs.scala-lang.org/tour/self-types.html · 12 https://warski.org/blog/2011/04/di-in-scala-cake-pattern-pros-cons · 13 scala3 docs `export.md` (motivation) · 14 https://kotlinlang.org/docs/delegation.html · 15 https://go.dev/doc/effective_go#embedding
16 https://legacy.reactjs.org/blog/2016/07/13/mixins-considered-harmful.html (first three sections) · 17 ocaml manual `objectexamples.etex` (coercions, functional objects) · 18 purescript documentation `Records.md`, `Types.md` (rows)
19 https://discourse.elm-lang.org/t/using-extensible-records-in-type-aliases/5506, /t/understanding-extensible-records/4709 (forum) · 20 https://guide.elm-lang.org/webapps/structure · 21 https://sporto.github.io/elm-patterns/architecture/nested-tea.html
22 https://roc-lang.org/docs/main/langref/types/ (subtyping, part) and /static-dispatch/ (signatures only) · 23 https://gleam.run/frequently-asked-questions/ · 24 elixir `protocols.md` · 25 GHC user guide, `HasField` · 26 https://tweag.io/blog/2018-10-04-capability/ (first half)
27 https://github.com/omcljs/om/wiki/Cursors · 28 xilem_core `views/lens.rs` (docs) · 29 swift-composable-architecture `Scope.swift` (docs) · 30 https://developer.apple.com/documentation/swiftui/binding (JSON) · 31 redux docs `ImplementingUndoHistory.md`, `UsingCombineReducers.md`
32 https://developer.android.com/develop/ui/compose/architecture, /state-hoisting (parts)

---

# Appendix: summary the subagent returned

### P5 interfaces: summary
Full report: reports/05-interfaces.md. Scratch files in `passes/p5/`: `*.vl` was run on the binary, `focus.py` and `focus.txt` simulate on top of P3's cycle. Everything else is design.

**Answer**
1. **v1 needs no interfaces.** What functions share across "any state" is a *part* (it has its own small class), a *value* or an *effect on the caller*. Rule for the docs: "values go in, values come out, the arm sends". Popups need no callbacks, because a waiting block returns a value: `match clipboard::choose(): t: str ~> state->insert(t)`.
2. **The clipboard is its own context object**: `with board() as state, clipboard() as clip`, and functions say `@needs(clip: live clipboard)`. Undo decides it. Simulated: as a field of an object with history, ctrl-c becomes an undo step, ctrl-z empties the clipboard, and a later undo brings back an older one.
3. **The missing feature is the live path, not the interface**: `state.clip->copy(t)`, `app(80, clip=state.clip)`, `on state.name.text`, `on state.name->insert(t)`.
   - Meaning: pure nested copy-update, one transition, owner checks run, nothing opened or stored. A function cannot tell a path from an object.
   - Case that forces it: two `input` parts in one `form`. Without paths that is 24 forwarding lines (Elm nested-TEA boilerplate).
   - Limits: the field's declared type must be exactly a class with `on` lines. Not optional, union, list element or `any`. `with state.part as x` is the same error as P4's reopening.
   - `@history` on a part's class gives that part its own history (`state.doc->undo()`). History on both owner and part is an error.
   - Optional later: owner reaction `on self.part->e()`, part first, then owner, same transition.
   - Simulated and behaved as designed: marks, both-or-none on faults, owner assert, `later` through a path, equal value = no change.
4. **Repair that pays now: check members of unions at compile time.** Verified: `fn f(s: board | editor) -> any = s->copy('a')` compiles although neither class has `copy`; it fails with R0211 only when run. With E0703 on unions, `def clipped as board | editor` is a closed, checked nominal interface without new syntax.
5. **v2, only on evidence: structural `has(…)`**, inline or named, e.g. `@needs(state: has(port: int, lines: list[str]))`, `def ported as has(port: int, on use_port(p: int))`. Combine by listing: `has(ported, lines: list[str])`, no `&`. Never: nominal interfaces, mixins, embedding.

**Seven ways compared** (same copy/paste task, two state classes)

| Way | Verdict |
|---|---|
| concrete class | duplicated per class |
| own object / live path | best: touches only the clipboard, undo-safe, zero code per further class |
| functions | fine, S32 checks them. A record of functions runs as an "interface", but live lambdas may not be stored in fields |
| results | best for popups |
| structural | shortest with four or more members; clipboard lands in undo |
| nominal | two places, foreign classes cannot conform |
| union | good once checked |
| `any` | run-time errors |

**Design of `has` (if it comes)**
- Spelling: `{port: int}` looks like a dict (`.key` sugar); `(port: int)` (P1's provisional form) reads as a function parameter list, so **drop it from P1**. A block `def x as` + fields is an ordinary record, and `def x as any` + methods is already a class (verified).
- Conformance: structural, on *declared* types of `def` classes only; a fixed answer per (class, has-type). P1 binds by name first, so a shape only checks and never selects. Hence no shape patterns and no overload heads.
- At run time it is the whole object, not a projection: print, `==`, JSON and *same* work on the whole. `@cached` key = the whole object (a projected key is unsound); lint "take the fields". Cannot construct or copy-update a has-type.
- Fields are covariant even for `live` (no assignment), `fn` follows S32. **`on` arguments must be the same type**, because an event is both sent (contravariant) and listened to (covariant). This corrects the task's assumption.
- `on` result = "the same class"; `! err` must agree. Host events may be heard, never sent.
- Keeping the class needs `[T: has(…)]` (v3). Opening a has-typed source is allowed, `?` always required. Marks: listed paths only; `on state:` on a has-type is an error.
- Error texts list members one by one (ok / missing / differs) and suggest `clip=doc.clips`.

**Names differ**: return the value; else a function parameter; else a part; else one more `on` line. A wrapper class works on plain values only, not live. No renaming syntax.

**Steps**
- A: union check now.
- B: `@needs` with concrete classes and own objects.
- C: live paths + `@history` on parts, together with `live T`.
- D: owner reactions.
- E: `has` with fields and `fn`, once three programs or std modules pass four or more values only because the state's class is unknown.
- F: `on` in `has`, opening, bounds.

**Evidence** (URLs in report §11)
- Read: Go review comments ("Do not define interfaces before they are used"), Go #23796 fields in interfaces (retracted: "destroys the notion of an interface being an abstract type") and #51259 (on hold), Rust RFC 1546 (postponed, bandwidth and complexity), TypeScript (weak types, method bivariance), Flow (nominal classes + structural interfaces, invariant by default), PEP 544, Swift, Scala structural types / self types / `export`, Warski on the cake pattern, Kotlin `by`, Go embedding, React "mixins considered harmful", OCaml, PureScript, Elm guide and forum (extensible records only in function signatures), Gleam, Elixir, GHC HasField, Om cursors, Xilem `lens`, TCA `Scope`, SwiftUI Binding, Redux undo, Compose.
- Pattern: immutable-state systems use a path to a part, not interfaces.
- Not read: Elm records page, Feldman's talk, Snoyman's ReaderT article (host unreachable), Scala `Selectable` API, Roc change notes. Kotlin context parameters were not reread (P1 covers them).

**Consequences**
- Note: §3.2 rule 4 extends ("its `on` lines and those of its part classes"), §6 gets history per part; `state.clipboard` should not sit in an object with history.
- P1: new help "no `clip` is open; `state.clip` is a clipboard: `app(80, clip=state.clip)`".
- P2: no change. P3: `later PATH->e`; only root objects have versions (parts with `@history` excepted). P4: `with state.part as x` joins the "opened already" error.
- P6:
  1. Verified: an event on a *plain* value whose result is dropped is silent (`c->copy('x')` as a statement). It should be a compile error, since by-value and `live` needs look alike at `->`.
  2. Does a tail call to a function ending in `with` run beside the parent or wait (L3 wording)?
  3. Paths and children for list elements.
  4. Is `with` without objects legal, for reusable arms over outer objects only?
  5. A forwarded change inside a class is no event on the path; only state arms see it.

**Unsure**: are paths too quiet (a field marker `live find: input` is the alternative); every `on` class in a field becomes changeable from outside (escape: `fn` lines or a wrapper class); long `@needs` lists with many parts; the union check may break programs using methods on `x | none`; the word `has`; the simulation has one path level and hand-made history.
