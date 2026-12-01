# Considerations: stateful context objects and `with` blocks

Status: revision 5, 2026-11-30. Locked by the user: §1 (also S33 in `decisions-syntax.md`). Everything else is a PROPOSAL for the decisions in §11. Nothing is implemented.
Consumed by AI agents and by the user for the final decisions. S/D/M/E/R/C-codes refer to `.memory/`. Facts and runs: `main` (9bdc12a). Numbers in `[ ]`: §12.
Made in six research passes, one after another (context, caching, recalculation, initialization, interfaces, adversarial review). Where the review disagreed, §11 says so.
Evidence marks: **run** = executed on the valo binary · **simulated** = Python model of the rules · everything else is design only.

## 1. Locked

| | |
|---|---|
| L1 | `with EXPR as NAME, … [while COND]:` blocks with `on` arms. Without `on` a block runs once, with `on` it waits |
| L2 | **Stateful context objects**: a class with `on name(args) = …` lines (pure: state → next state). An ordinary immutable value until a `with` opens it |
| L3 | A waiting `with` that ends an arm runs beside its parent; anywhere else the code waits. A parent closes its children first |
| L4 | Context objects stay accessible to nested functions and objects |
| L5 | A context object marks every field that changed from the previous to the new state |
| L6 | Functions can be marked as cached. Rendering runs on every change cycle and is never cached. Calculations and io do not waste work when nothing changed |
| L7 | `@ref` is removed. (`@memo`, `before()`, `live` views, hooks and the old `@ref` example are gone with it) |

Words: *class with `on` lines* · *open object* (held by a block) · *transition* (one `on` line applied) · *run* (one arm body) · *cycle* (one outside event and all it causes)
· *frame* (one drawing) · *need* (context a function uses).

## 2. The whole model on one page

```
CLASS    on say(t: str) = board(**self, status=t)     pure; next value or `class ! err`. On a plain value it just returns it
OPEN     with board::open(p)? as state, tui::screen()? as screen while COND:
         left to right: evaluate, open, bind; `?` covers both. Sources are plain values until opened. Opening changes no field.
         Closed on every exit: children first, then objects in reverse order
WRITE    x->e(a) on an open object is a transition, the only write. As a value, `x` is the present value
ARMS     on a.x, b.y:             keep in step: at entry and when a listed value changed
         on a.x from old:         when it changes: not at entry; old = what this arm last handled successfully
         on x->e(pattern) if g:   an event
         on x ! e:   on ! e:      an error
         on screen->draw():       std event: the cycle is settled and something changed; may only draw
RUN      one arm body up to its end or a wait. Inside it `->` has happened when the line is done.
         It succeeds whole or not at all: on `?`, an err line or a fault its transitions are undone, then `on ! e`
CYCLE    one event from outside and all it causes; then one frame. The outside never interrupts.
         At most one new version per object = one undo step. 100 causes in a row: error, undone
FRAME    nothing moves; `->` that changes state is an error; `later x->e(a)` is taken after the frame, then it is drawn again
NEEDS    @needs(state: board, state->say)  above a fn or method: open objects it uses. Not in the signature, fn type or cache key
CACHED   @cached  above a pure fn without needs: equal arguments → the stored result
CHANGED  changed(state.port): differs from the start of this cycle
HISTORY  @history(n) above a class: x->undo() x->redo() x->versions()
```
```
                    ┌──────────────────────────── one cycle ───────────────────────────────┐
 outside event ───► │ transition ─► event arms ─► state arms ─► (repeat until nothing due) │ ─► frame ─► versions ─► sleep
 (key, file, port)  │              runs: whole or not at all, outer block first            │    draw      undo step
   next ones queue  └──────────────────────────────▲───────────────────────────────────────┘     │
                                                   └──────── later x->e(a) ──────────────────────┘
```

## 3. Context passing (question A)

### 3.1 The finding
*A cached function that reads context outside its arguments shows old results.* `@cached fn header(width)` reading `state.port`: the port goes 9000 → 9001,
`width` is still 80, the header shows 9000 forever. Both of the user's alternatives are right, for different functions:

| Kind of function | Cached? | Context |
|---|---|---|
| calculation, formatting, parsing | may be `@cached` | parameters only |
| drawing, handlers, anything several levels below the block | never | declared with `@needs`, outside the signature |

React gives the same advice: read context outside, pass it to the memoized child as a prop [1].

### 3.2 The same program three ways
```
# A explicit (run)
fn app(state: board, look: look, w: int) -> list[str] = [header(state, w)] + body(state, look, w)
fn header(state: board, w: int) -> str = fit('port {state.port}', w)
fn body(state: board, look: look, w: int) -> list[str] = map(state.lines, l => row(l, look, w))
fn row(l: str, look: look, w: int) -> str = fit('{look.mark}{l}', w)

# B declared context (PREFERRED)
fn app(w: int) -> list[str] = [header(w)] + body(w)
@needs(state.port: int)
fn header(w: int) -> str = fit('port {state.port}', w)
@needs(state.lines: list[str])
fn body(w: int) -> list[str] = map(state.lines, l => row(l, w))
@needs(look.mark: str)
fn row(l: str, w: int) -> str = fit('{look.mark}{l}', w)

# C inferred: B without the @needs lines
```
| (with `footer`, 5 fns) | A explicit | **B declared** | C inferred |
|---|---|---|---|
| Mentions that only transport | 15 | 5 | 0 |
| A new context at the leaf | 6 places | 1 line | 0 |
| What does `row` depend on? | its signature | signature + line above | read all bodies below |
| What does the call `body(80)` depend on? | visible | hover only | nowhere |
| Typing error `statee.port` | E0201 | E0201 | "needs `statee`", far away |
| A library between two layers of yours | must carry your types | unchanged | unchanged |
| Test | `header(b, 80)` | `with b as state: header(80)` | the same |

### 3.3 Heap or registers?
Measured (run): a 4-level chain costs 414–421 ns passing a typed record down, 369–377 ns when only the leaf reads a global (stand-in for heap context). The difference is too
small to decide anything. For the reader three other things matter: *can it change while I look?* (§5: not in a frame, not from outside, only through `->`),
*where is it visible?* (line above the function; not at calls in between: the real price), *who chooses the object?* (the name, findable in the text).
Composition: A couples all layers, B leaves middle functions and libraries alone. For one level use a parameter; data of this call (`w`, the row) is always a parameter.

### 3.4 Rules (PREFERRED)
1. **Parameters are values, needs are open objects.** `@needs(…)` stands above a fn or method like `@acc`: not in the signature, arity, `_`, fn type or cache key.
2. Items are the *partial interface* the user asked for:
   `state: board` (read all) · `state.port: int` (read only this path) · `state->say` (may send this event; with argument types if the class is not listed: `state->say(str)`).
   Nothing else of `state` can be used. `out: fs::file` with `out->write(…)` is io, not a transition, so no item for `write`.
3. Filled at the call, at compile time, **by name first, then the type must fit**: nearest block or the caller's own need. A misfit is an error, never skipped.
   Other object: `header(80, state=left)` (an open name or path). Two of a kind: `@needs(src: conn, dst: conn)`, `copy(src=a, dst=b)`.
   By type alone is rejected: `with board() as a, board() as b` would be ambiguous, and an inner object that happens to fit would be taken silently.
4. A function writes what it uses **itself**. Passing on is inferred in private fns; `pub fn` writes everything (its callers cannot see the body).
5. A function value is filled where it is written: `map(xs, row)` stays `str -> str`, S32 is unchanged. (Kotlin resolves references "eagerly" for the same reason [2].)
   Price: a library cannot put its own context into your callback.
6. Not for class `on` lines, hooks, operators, `@cached`. "Nested **objects**" of L4 = `fn` methods, which may have needs.
7. Lambdas may use open names but not leave the block (the one exception to D5).
8. No defaults: a missing context is a compile error ("no `clip` is open here").

Side effects stay visible: `state->say` in a need says "this function can change `state`". The review would drop this and infer sends (S22 "no marker"); the
user's first requirement ("clear side effects, predictable from the description") speaks for writing it. → Decision 1. Not prototyped in either form.

## 4. Cached functions, io and "what changed" (question B)

### 4.1 `@cached`
```
@cached
fn numbered(lines: list[str], height: int) -> list[str] = last_rows(['{i + 1} {lines[i]}' for i in range(len(lines))], height)
```
- Pure top-level fns and methods without needs. An effect is a compile error; an unknown function value that turns out to do io faults at run time. Key = arguments (after defaults) and `self`.
- **`==` is the wrong test** (run): `{'x': 1, 'y': 2} == {'y': 2, 'x': 1}` is true, but `keys()` differ; `0.0 == -0.0` is true but `str` differs; it also fails on
  functions and different types. Rule: equal = *no expression can tell them apart* (same object first; floats by bits; dict order counts; functions by code and captures).
  The same relation decides `on` lines, marks and "no new version".
- `err` results are kept, faults not. Entries used in the last cycle stay (one entry per fn gave 0 % hits with 200 rows or two boards, simulated). Nobody can observe the cache, except by time.

### 4.2 Rendering
```
on screen->draw(): app()                 # every cycle in which something changed, after all other arms, outer blocks first
```
A value arm per part (`on state.lines: draw_list()`) would redraw only that part and paint over a popup. So drawing is one event that std sends when the cycle is
settled; the whole frame is drawn into a buffer, in order, and the difference is written. `put` anywhere else is an error, except in a block without `on` (one frame, for tests).
No marker is needed on functions: drawing is an effect, so `@cached` on it does not compile. Expensive *text* is cached (`numbered`), putting it on screen is not.

### 4.3 Io: "if nothing changed in the arguments, do not waste resources"
The same arguments do not mean the same file content, so caching io by arguments alone is wrong. Of the systems looked at, none does: Nix needs the output hash, HTTP
a validator, Shake asks again, TanStack's `staleTime` is a bet. The `on` line of an arm already *is* the argument list of its io:

| Io | valo | Runs when |
|---|---|---|
| read a file | `on file->change(_, _): state->load(fs::read(path)?)` | the file changed |
| HTTP GET | `on state.query:` + `with http::get(url(state.query))? as req: on req->response(r): state->got(r)` | another query; the old request is closed |
| poll | `on state.query, clock.count:` | query or timer |
| write | `on doc.text from old: fs::write(path, doc.text)?` | text changed, never at start |
| send new lines | `on state.lines from old: diff(old, state.lines).added \|> each(l => conn->send(l))` | lines changed |
| expensive parse of the result | `@cached fn parse(text: str)` | other text |

Results go into an object; an equal result is no change and stops there. An honest alternative for later: `@cached(io)` = "I promise that equal arguments mean an equal answer".
It is observable when an entry is dropped, so it must never be dropped. → Decision 7.

`from old` replaces `@ref`: `old` is the value at this arm's **last successful run**. Simulated with 5 % failing runs: nothing lost, 5 % repeated (at least once). "Since the last
event" lost 50–75 %. `diff` and the echo filter run as plain valo.

### 4.4 Marks (L5)
`changed(state.port)` in an arm or in a function with that need. Two readings of "reliably":

| | **M1 per cycle** (PREFERRED) | M2 per arm |
|---|---|---|
| Meaning | differs from the start of this cycle | differs from what *this arm* last handled |
| Same answer everywhere | yes: a fact about the object | no: depends on which arm called the function |
| Lost reports, simulated: drawing / drawing with 5 % failures / blocks that wait / 10 % failures | 0 / 4.2 / 12.9 / 8.1 % | 0 / 0 / 0 / 0 % |
| Lives in | the object (present and start-of-cycle version) | the arm |

M1 is literally L5 and simple; `from old` does the reliable work. Opened in this cycle: everything is marked. Equal value assigned: not marked. Undo marks like any transition.
A failed run marks nothing. Nested path `changed(state.user.name)` is fine; a list is marked as a whole (elements: `diff`).
Use marks to *show*, `from old` to *act*, `@cached` to *save work*. A warning for `changed` outside drawing.

## 5. Recalculation (question C)

### 5.1 `app->render()` where body and footer change state
Four answers, all simulated with `a=0, b=0`; body sets `a=1`, footer sets `b=1`:

| | Drawn | Drawings | Problem |
|---|---|---|---|
| 1 Abandon at the first change | `head a0 b0 ✗` · `head a1 b0, body ✗` · `head a1 b1, body, foot` | 3 | a hidden jump in a language without exceptions; footer may never run |
| 2 Apply at once | `head a0 b0, body a1 b0, foot a1 b1` · then all `a1 b1` | 2 | the first picture shows three states |
| 3 Bundle silently | `head/body/foot a0 b0` · then all `a1 b1` | 2 | `->` would mean "now" in handlers and "later" in frames |
| **4 Bundle, written `later`** | (first not shown) · all `a1 b1` | 2 | one more word |

**Answer: finish the frame, then apply all changes as a bundle. Never abandon.** In a frame `->` is an error and `later state->measured(n)` says that it happens afterwards.
Flutter, Svelte and Solid 2 forbid the immediate change too [3][4][5]; a hardware model with the same two-step meaning is the delta cycle [6].
```
time ─────────────────────────────────────────────────────────────────────►
frame 1 (never shown)            after it             frame 2 (shown)
header   body      footer        a and b applied      header   body    footer
a0 b0    a0 b0     a0 b0         as one bundle        a1 b1    a1 b1   a1 b1
         └ later a ─┴ later b ────────►┘
```
```
def view as                                              # `app` of the question: a plain class whose methods draw
    mark: str = '* '
    @needs(screen: tui::screen)
    fn render() -> ()
        self->header()
        self->body()
        self->footer()
    @needs(state.lines: list[str], state->measured(int), screen: tui::screen)
    fn body() -> ()
        numbered(state.lines, screen.rows - 2) |> each(l => screen->put('{self.mark}{l}'))
        later state->measured(len(state.lines))          # equal value = no change, so the second frame settles

with board(path='a.txt') as state, tui::screen()? as screen:
    let app = view(mark='> ')
    on screen->draw(): app->render()
```
First step of the implementation: forbid only; `later` can be added without changing a program.

### 5.2 In handlers `->` is immediate
```
on screen->key('enter'):
    let text = line.text
    line->clear()                  # has happened: line.text == ''
    conf->use_port(p)              # second object; everybody else sees both changes or none
```
Two `inc()` add 2. Bundling here too (React) would make `doc->clear()` followed by `save()` write the old text. Arms that react to these sends run **after** this run, never nested.
If the run fails, its transitions are undone; io already done stays.

### 5.3 Changes from outside while `app` runs
| Time | What happens | Seen by the running code |
|---|---|---|
| t0 | key event; cycle 1 starts | version 1 |
| t1 | frame: header reads `file.size` = 10 | 10 |
| t2 | **the file changes on disk**; the Host queues it | – |
| t3 | footer reads `file.size` | 10 (simulated: `head 10, foot 10`) |
| t4 | cycle 1 ends; cycle 2 = the file change; then state that listens by itself makes its `on` transition together with the new source value | – |
| t5 | frame 2 | 99, 99 |

So a context object that listens to a file or port changes **only between cycles**. In order per source, sources take turns (simulated: a key behind a flood waits 0 ms instead of 1043 ms).
A wait inside an arm (`let ok = with dialog() as d: …`) ends the run: what was done so far is committed, and afterwards the values may be others.

### 5.4 Due, loops, failures
- A state arm is due when its values differ from its last **attempt**; `old` is from its last **success**. (With "last success" for both, *port 9001 refused → undo to 9000* leaves
  nothing listening; simulated, found by the review.)
- An arm may send to what it lists: `on state.port from old: if state.port > 65535: state->use_port(old)` settles (simulated). A loop stops after 100 causes in a row, the state
  goes back to just after the outside event, and the error names the chain.
- A failed frame shows nothing new and is reported once. A line whose value is an `err` fails the run (as at top level today).

## 6. Initialization (question D)

**No constructor, no hooks.** The header holds a complete, checked value; opening only gives it identity. `on open`, `on close`, `fn done` are dropped.
Initialization is an ordinary function, as in Rust ("constructors are just a convention" [7]):
```
pub fn open(path: str) -> board ! err = ok(board(path=path)->load(fs::read(path)?))

with (fs::watch(path)? as file,            # 1 sources first: a change during loading is queued, not lost
      board::open(path)? as state,         # 2 state; may use earlier names
      tui::screen()? as screen):           # 3 outputs last: a failed load leaves the terminal alone
```
| "Init" means | Mechanism |
|---|---|
| default values | field defaults |
| computed value | a method. (A computed default goes stale, run: `b(**b(path='a'), path='z')` keeps `title='board a'`) |
| load, can fail | function in the header, `?` |
| load again on change | `on file->change(_, _): state->load(…)` |
| load slowly | field `waiting \| list[str] \| err` + `http` child block; the first frame shows "loading" |
| undoable document | inner `with editor(lines=xs) as doc:` once data is there, so undo cannot go before the loading |
| per connection | `with c as conn, peer(name=conn.peer) as me:` |
| restore | the saved value in the header; state arms open what it says, `from` arms stay silent |
| read-only context | a plain record in a header: `with dark as look:` |

```
 eval A│open a│eval B│open b│first lines│their reactions│state arms, children│baseline of `from` arms│while│draw│version 0│ cycle 1 …
         └─ events of a queue from here ──────────────────────────────────────────────────────────────┘
```
Failure in header or first lines: what is open is closed in reverse, the error goes outwards. In a state arm: `on ! e`, the program lives. Undo ends at version 0. The baseline at that place
matters (simulated): earlier, an autosave arm would write back the file just loaded. `fs::watch(p)` is a pure value (`-> watched`); that repairs the old text "data" against `! err`.
Opening an open name again, `with state as s`, is an error. Invariants: the function or `on` line that takes the input returns `T ! err`; later perhaps `assert` lines in `def`.

## 7. Interfaces (question E)

`app()` needs a clipboard on whatever state there is. Seven ways were compared; the useful ones:
```
# 1 own context object (PREFERRED for the clipboard)
with board() as state, clipboard() as clip, …
@needs(clip: clipboard, clip->copy, line: prompt, line->put)
fn copy_paste(k: str) -> ()
    match k:
        'ctrl-c' ~> clip->copy(line.text)
        'ctrl-v' ~> line->put(clip.text)
        _ ~> ()

# 2 partial interface of a broader object = path needs, no new declaration
@needs(state.clipboard: str, state->copy(str))
fn copy(text: str) -> () = if text != state.clipboard then state->copy(text) else ()

# 3 part inside the state, reached by a path (after v1)
def board as
    clip: clipboard = clipboard()
state.clip->copy(t)                      # pure nested update, one transition of `state`
copy_paste('ctrl-c', clip=state.clip)    # a function cannot tell a part from an own object

# 4 named interface (v2, only on evidence)
def has_clip as has(clipboard: str, on copy(t: str))
```
| | One more class costs | Undo | Missing member found | New concepts |
|---|---|---|---|---|
| 1 own object | nothing | clipboard untouched | compile time, by name | none |
| 2 path needs | a field + an `on` line per class | clipboard is part of the undo step | compile time, at the call | path in `@needs` |
| 3 part | one field | history per part class possible | compile time | path sends |
| 4 `has(…)` | a field + an `on` line | as 2 | compile time | interface types |
| concrete class / `any` | a copy / nothing | – | compile / **run** time | none |

- Undo decides for 1: with the clipboard inside an object with `@history`, ctrl-c is an undo step and ctrl-z empties the clipboard (simulated).
- **No interfaces in v1.** A path need *is* a small structural interface, written where it is used (Go's advice: defined by the consumer, not before use [8]).
- **Fix now, independent of this:** members of unions are not checked. `fn f(s: board | editor) -> any = s->copy('a')` compiles although neither has `copy` and fails with R0211 (run).
  With that check `def clipped as board | editor` is a closed interface without new syntax.
- If `has(…)` comes: only as a parameter or need type; fields covariant; arguments of `on` must be the same type (events are sent and heard); the key of a cached fn is the whole object;
  never for patterns, overloads or construction.

## 8. Example programs

### 8.1 First program
```
import tui

def counter as
    n: int = 0
    on add(k: int) = counter(n=self.n + k)

with counter() as count, tui::screen()? as screen:
    on screen->key('+'): count->add(1)
    on screen->key('-'): count->add(-1)
    on screen->key('q'): screen->close()
    on screen->draw(): draw()

@needs(count: counter, screen: tui::screen)
fn draw() -> () = screen->put('{count.n}  (+ - q){if changed(count.n) then ' *' else ''}')
```

### 8.2 Port, file, screen, clipboard, undo
```
 outside            objects                         arms
 peers ─line─┐                         ┌─ on state.lines from old ─► peers
 keyboard ───┼─► file on disk ─change─►│ state ─┐
             │                         └────────┼─ on screen->draw() ─► header, body (@cached numbered), footer
 number ─────┴─► conf.port ─ on conf.port ─► listener (child, replaced) ─► one child per peer
 ctrl-c/v ─────► clip ⇄ line
```
Plain parts run (`fn … -> class` for `on`); the arms were simulated over 16 frames, except peers. The `@needs` lines here use §3.4 and were not simulated. Helpers not shown: `last_rows`, `news`, `diff` (all run).
```
# parts.vl
import fs
pub def board as                                     # what is true outside: the file, the last message
    lines: list[str] = []
    status: str = ''
    on load(text: str) = board(**self, lines=text->lines())
    on say(text: str) = board(**self, status=text)

@history(20)
pub def config as                                    # what ctrl-z takes back
    port: int = 9000
    on use_port(p: int) =
        if p > 0 and p < 65536 then ok(config(**self, port=p)) else err('port must be 1..65535, got {p}')

pub def clipboard as
    text: str = ''
    on copy(t: str) = if t == '' then self else clipboard(text=t)

pub def prompt as
    text: str = ''
    on put(t: str) = prompt(text=self.text + t)
    on clear() = prompt()

pub fn open(path: str) -> board ! err = ok(board()->load(fs::read(path)?))

pub fn port_in(text: str) -> int | none
    match int::parse(text):
        p: int ~> p
        _ ~> none

@cached
pub fn numbered(lines: list[str], height: int) -> list[str] =
    last_rows(['{i + 1} {lines[i]}' for i in range(len(lines))], height)

# app.vl
pub fn run(path: str, term: tui::screen) -> parts::config ! err
    with (fs::watch(path)? as file,
          parts::open(path)? as state, parts::config() as conf, parts::clipboard() as clip, parts::prompt() as line,
          fs::open(path, 'a')? as out, term? as screen) while screen->is_open():

        on file->change(_, _): state->load(fs::read(path)?)          # file → state

        on conf.port:                                                # new port: old listener closed, new one opened
            state->say('')
            with net::listen(conf.port)? as server:
                on server->connect(c): serve(c)                      # ends the arm: runs beside

        on screen->key('ctrl-c'): clip->copy(line.text)
        on screen->key('ctrl-v'): line->put(clip.text)
        on screen->key('ctrl-z'): conf->undo()
        on screen->key('ctrl-q'): screen->close()
        on screen->key('enter'): enter()
        on screen->key(k) if len(k) == 1: line->put(k)

        on screen->draw(): app()
        on ! e: state->say(str(e))

        ok(conf)                                                     # the final value

@needs(line: parts::prompt, line->clear, conf->use_port(int), out: fs::file)
fn enter() -> () ! err
    let text = line.text
    line->clear()
    match parts::port_in(text):
        p: int ~> conf->use_port(p)?                                 # refused: the whole run is undone, the text stays
        none ~> out->write('{text}\n')?                              # to the file; comes back as a change
    ok(())

@needs(state.lines: list[str], out: fs::file)
fn serve(c: net::conn) -> ()
    with c as conn:
        on conn->line(text): out->write('{text}\n')                  # peer → file
        on state.lines from old: parts::diff(old, state.lines).added |> each(l => conn->send(l))     # state → peer

@needs(screen: tui::screen)
fn app() -> ()
    header()
    body(screen.rows - 2)
    footer()

@needs(state.status: str, conf.port: int, screen: tui::screen)
fn header() -> () = screen->put('port {conf.port}  {state.status}')

@needs(state.lines: list[str], screen: tui::screen)
fn body(height: int) -> () = parts::numbered(state.lines, height) |> each(l => screen->put(l))

@needs(state.lines: list[str], conf.port: int, clip.text: str, line.text: str, screen: tui::screen)
fn footer() -> ()
    let seen = parts::news(changed(conf.port), changed(state.lines), changed(clip.text))      # 'port, lines' or 'nothing'
    screen->put('> {line.text}   changed: {seen}')

# main.vl: app::run('shared.txt', tui::screen())?
# test:    assert app::run('t.txt', tui::script(['8', '0', 'enter', 'ctrl-q']))?.port == 80
```
| Cycle | Event | What runs | Frame | Undo steps |
|---|---|---|---|---|
| 0 | start | all opened; `on conf.port` opens 9000; `numbered` computed (1) | `port 9000`, everything marked | 0 |
| 1–2 | keys h, i | `line->put` | `> hi  changed: nothing`; `numbered` from the cache | 0 |
| 3 | ctrl-c | `clip->copy('hi')` | `changed: clipboard` | 0 |
| 4 | key `!`; **the file changes during its frame** | the change waits | old lines | 0 |
| 5 | file change | `state->load`; `numbered` (2) | new line, `changed: lines` | 0 |
| 6–7 | enter with text | cleared and written; comes back as a change; `numbered` (3) | `changed: lines` | 0 |
| 9 | 8080, enter | `use_port`; child 9000 and its peers closed, 8080 opened | `port 8080`, `changed: port` | 1 |
| 11 | 9001, enter: in use | child 8080 closed, opening fails, `on ! e` | `port 9001  port 9001 in use` | 2 |
| 12 | ctrl-z | 8080 again, due because the last *attempt* was 9001 | `port 8080` | 1 |
| 14 | 0, enter | `use_port` → err, run undone, the text `0` stays | `port must be 1..65535, got 0` | 1 |
| 15 | ctrl-q | `while` false: peers, listener, last line, then objects in reverse | terminal restored | – |

Weak spot: after cycle 11 the header shows a port on which nothing listens; `conf.port` is the wish, the status line is the truth.

## 9. Contradictions found and removed

| Was | Now |
|---|---|
| Context outside the signature **and** cached by the signature (unsound) | cached = no needs |
| Rendering as value arms (redraws parts) against L6 | draw event, whole frame |
| `@ref` for "since last time" | `from old`, last successful run |
| "A value arm must not send to what it lists" against body/footer changing state | dropped; loop limit; `later` in frames |
| `fs::watch(p)` "is data" but returns `! err` | pure value; `?` in the header covers opening |
| A popup without a source ended at once, so dialogs could not exist | ends by `while`, or when the outer objects its arms name are closed |
| Moving `with c as conn: …` into `serve(c)` stopped the server | "last" = tail position, also through tail calls; `serve(c)?` waits (warning) |
| `hosts \|> map(run)` in an arm was a fault (waiting natives) | only `with` waits, natives block |
| An `err` from a send, or from `each(f)`, vanished (run: `each` drops errs today) | an err line fails the run; dropped err or next value = compile error; std needs `try_each` |
| `x->add(5)` on a *plain* value as a statement silently does nothing (run) | compile error: dropped next value |
| Drawing only in draw arms made drawing untestable | also in blocks without `on`; sources passed as parameters (`tui::script`) |
| "Reads only what it lists" as error had a hole (a send returns the whole object) | warning |
| Redo died at once when an arm reacted to undo | changes made in an undo cycle belong to that step |
| S22 "not a restriction" | needs an amendment: `on` lines, `@cached`, `COND`, frames *are* restricted by inferred effects |
| Example block at top level of an importable file (E0506) | main `with` in a `pub fn run` |
| Two needs rules (by value / `live`) and pairs of versions | one: needs are open objects |

## 10. Questions nobody had asked

**Before code:** tail position through calls · who gets input (innermost block with an arm, then stop; broadcast typed `axyqb` into the text behind a help popup, simulated) · other events go to
all blocks, outer first · end of blocks without source · natives never wait · dropped values · several header lines (`with (A as a, B as b):`) · `let`s of first lines are visible in arms · closing a
block whose arm waits closes the inner one and skips the rest · Ctrl-C is a key event in a raw terminal; a second one after 1 s without taking events interrupts; exit 130, unhandled err or fault 1.
**Can wait (default):** resize = a changed field · time `clock.now`, same within a cycle · randomness only in arms, as event argument · one child per list element `on each t in state.tabs:` (reserve `each`) ·
same port/file twice: the OS decides; second screen = err · writes are atomic (rename) · an arm that never ends: trace after 1 s, no preemption · memory: now + start of cycle + history + `old` per arm; a changed
list of 10 000 ints costs 257 KB per version, so persistent lists before advertising `@history` · replay = outside events in order + Host answers · `os::args`/`os::env` missing · `print` while debugging cached fns and frames.
**Weak points that stay:** what a call depends on is not visible at the call · "beside or wait" through calls needs hover · catch-all key arms in popups swallow app keys · names are a contract between
libraries · the inferred call-graph facts (needs, sends, draws, waits, io) carry about 10 rules and nobody has prototyped them: **do that first**.

VM side: §13 (kept from revision 4). New on top: call-graph fixpoint, cache tables, draw phase, per-arm `old`.

Order: 0 union check, dropped values, `try_each` · 1 `with` without `on` · 2 call-graph facts + `@needs` + `@cached` · 3 tasks, arms, `fs::watch`, `io::lines`, `time::every`, `tui::script` · 4 `on` in `def`, `from old`, `changed` ·
5 screen, draw, net, children · 6 `@history`, path sends, `later` · 7 http, processes, replay.

## 11. Decisions (most important first; * = the review disagreed with an earlier pass)

| # | Decision | Options | Pick and reason |
|---|---|---|---|
| 1* | Is sending visible in a function's needs? | a) `state->say` listed where it is sent · b) inferred (review) · c) `live` along the whole chain | **a**: visible where it happens, no chain. b is the smaller language and fits S22 better |
| 2* | Partial interface | whole classes · **path needs** · `has(…)` | path needs: what was asked for, no new type |
| 3* | Marks (L5) | **per cycle** · per arm · none, `old` as parameter | one fact for everybody; per arm if "reliably" weighs more than "simple" |
| 4 | State change while rendering | forbid · **bundle with `later`** · silent bundle | your example works and the delay is visible; forbid is the first step |
| 5* | "Ends the arm" (L3) | in the text only · **tail position through calls** · keyword | moving code into a function must not stop a server |
| 6* | Input with a popup open | all blocks · **innermost that has an arm** · focus object | the only one where popups need no guards |
| 7 | Cached io | **arms only** · `@cached(io)` as a promise · version key | an io cache is observable |
| 8* | Block without a source | ends at once · **outer objects or `while`** · always `while` | else no dialogs |
| 9 | Fault in an arm | ends the program · **contained, undone, `on ! e`** | one bad line must not end an app; the trace is kept |
| 10* | Dropped `err` / next value | silent (today) · **error** · warning | silent data loss today |
| 11* | Blocking natives in arms | wait · **block** | `map(hosts, run)` works; commit points are visible in the text |
| 12 | Rendering | **draw event** · one arm listing everything · returned lines | the only form that is every cycle and in order |
| 13* | State arm due again | last success · **last attempt** | undo after a failed port |
| 14* | Unlisted read in a state arm | error · **warning** · free | the error had a hole |
| 15* | Redo after reactions to undo | cleared · **kept** | else redo never works |
| 16* | Parts by path, `state.clip->copy` | v1 · **after v1, reserved** · never | safe to add; v1 if the clipboard must live in `state` |
| 17 | `?` in a header covers opening | **yes** · no sign | failure stays visible |
| 18 | Tests of apps | **sources as parameters** · script syntax | no new syntax; needs S25 |
| 19 | Long headers | **`with ( … ):`** · nesting | Python |
| 20 | Name | **`@needs`** · `@context` · `@with` | reads as a sentence; `context()` exists |

## 12. Sources

Read by the research passes 2026-11-30 (whole page or the cited part). Not read again for this summary. Reports, analysis per topic and all links: [research-reactive-state/](research-reactive-state/README.md).
1 https://react.dev/reference/react/memo · 2 https://github.com/Kotlin/KEEP/blob/main/proposals/KEEP-0367-context-parameters.md · 3 https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/widgets/framework.dart
4 https://github.com/sveltejs/svelte/blob/main/packages/svelte/messages/client-errors/errors.md · 5 https://github.com/solidjs/solid/blob/next/documentation/solid-2.0/01-reactivity-batching-effects.md
6 https://www.cl.cam.ac.uk/teaching/1415/SysOnChip/SP4-rtl/zhpe7e4493ed.html · 7 https://rust-lang.github.io/api-guidelines/predictability.html · 8 Go wiki, code review comments (interfaces)
Also used: Scala CanThrow https://docs.scala-lang.org/scala3/reference/experimental/canthrow.html · Effekt https://effekt-lang.org/tour/captures · Koka https://koka-lang.github.io/koka/doc/book.html ·
Compose https://developer.android.com/develop/ui/compose/compositionlocal · Swift SE-0311 https://github.com/swiftlang/swift-evolution/blob/main/proposals/0311-task-locals.md · JEP 506 https://openjdk.org/jeps/506 ·
egui https://github.com/emilk/egui/blob/main/crates/egui/src/context.rs · SCXML https://www.w3.org/TR/scxml/ · Céu https://ceu-lang.github.io/ceu/out/manual/v0.30/ · GenServer https://hexdocs.pm/elixir/GenServer.html ·
LiveView https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html · CodeMirror https://discuss.codemirror.net/t/disable-ctrl-z-undo-for-the-very-first-change/4202

## 13. Kept from revision 4

### 13.1 Mechanism

Why tasks: if every wait nested the Rust dispatch loop, blocks could only end in reverse order, and nesting would hit `MAX_REENTRY` (200). Instead each
independent block is a **task** with its own `stack` and `frames`, and waiting leaves the dispatch loop with both in place.
```
 sources (threads: file watch, keys, sockets) ──channel──► scheduler ──► resume one task ──► execute() ──► waits again
                                                              ▲                                 │
                                                              └──── live table ◄── SEND ────────┘
```

| Part | Change | Size |
|---|---|---|
| `execute`, calls, closures, existing opcodes, type checks | stay; `execute` gets one more way to leave (a wait) | S |
| Compiler: `with`, arms, `on` in `def`, `@needs`, effects | arms become code of the surrounding fn, reached by a jump table after the wait; a child is a hidden closure | L |
| Leaving early | `RETURN`, `?` and tail calls inside a block emit `LEAVE` first; a call in a block without arms is no tail call (`@tail` reports it); a call that ends an arm is one, and a waiting `with` it reaches becomes a child | M |
| Opcodes | `OPEN`, `WAIT`, `LEAVE`, `SPAWN`, `READ` (live → value or field), `SEND` (`->event`) | M |
| Live table | `Vec<Cell>`: versions, class, block, state. Internal `Value::Live(id)`, hidden like `Missing` | S |
| Tasks, scheduler | swap `stack`/`frames`; event queue; order of §2 | M |
| Faults | a mark at each `WAIT` (frame depth, registers, pc); on an error cut back to it instead of `unwind` | S |
| Total comparison | new function, pointer first | S |
| `Host` | `open(desc)`, `close(id)`, `send(id, data)`, `next_event(timeout)`; plain data only. `TestHost` scripts events, `DapHost` too | M |
| Waiting inside a callback of `map`/`filter`/a hook | run-time error (Lua has the same limit at C calls) | S |
| Debugger | one stack per task; "why did this arm run" from §2 | M |
| WASM | no threads and no blocking: `Vm` must return to the page when idle. Tasks make that possible; `Vm::run` needs a `poll` form | M |

Threads: `notify` calls its handler on its own thread (github.com/notify-rs/notify); `crossterm` has a blocking `read` and `poll(timeout)` (github.com/crossterm-rs/crossterm), so one reader thread; sockets either
a thread each or one `mio::Poll` with a `Waker` (github.com/tokio-rs/mio). All end in one `std::sync::mpsc` channel of plain data; the VM thread sleeps in `recv`. No async runtime is needed.

**Prototype** (scratch copy of 9bdc12a, release; one native marks "wait", `CALL` leaves the loop, tasks are swapped in and out). Result: two interleaved
blocks; a division by zero inside a `map` callback contained, the block went on with its old state; waiting inside a callback rejected.

| Measured | |
|---|---|
| Handler called directly with `call_value` | 167 ns |
| Small session fn around the same handler: resume → run → wait, 1 / 100 / 10 000 tasks | 246 / 248 / 250 ns |
| … with a mark for faults | 275–280 ns |
| Start and drop a task | 130 ns |
| Event whose fault is contained | 0.5 µs |
| Waiting task, depth 1 / 11 | 400 / 1680 B, so 10 000 connections ≈ 4 MB + their state |

Not in the prototype: live table, state arms, event queue, `Host`, compiler. In the real design programs without `with` should pay nothing (own
opcode, no flag test per call); that is not measured. The prototype itself is no longer kept.

### 13.2 Speed outside the scheduler (main, 9bdc12a, about ±10 %)

| Operation | Time |
|---|---|
| Building 10 / 100 / 1000 rows of text, as a frame would | 1.6 / 16 / 150 µs |
| Copy-update of a record, 3 scalar fields | 0.2 µs |
| … beside an untouched `list[str]` of 1000 / 10 000 | 2.5 / **24 µs** (with type `any`: 0.16 µs) |
| `q + [x]` on 1000 / 10 000 | 5 / **47 µs** |
| `==` of a list of 10 000 with itself | **18 µs** |

- Drawing again every cycle is cheap enough. 100 rows are 0.1 % of a 60 Hz frame. Where text is expensive to build, `@cached`.
- State updates are the real cost: a copy checks every field again. Worth doing before step 4 of the order in §10, useful for all programs: (a) do not check spread fields
  of a value that already has the type; (b) pointer-first equality; (c) persistent lists and dicts (`imbl`), to be measured.

### 13.3 System objects

Std classes; their `on` lines have no body, the Host sends the events with the new field values. All are plain values until opened. `tui::screen` also has `draw`.

| Object | Fields | Events | Closes itself when |
|---|---|---|---|
| `fs::open(path, mode)` | `path` | none: a resource | never |
| `fs::watch(path)` | `path size modified` | `change`, `remove` | removed |
| `io::lines()` | – | `line(text)` | end of input |
| `tui::screen()` | `rows cols typed` (line being typed) | `key(name)`, `enter(text)`, `mouse(kind, row, col)`, `resize` | terminal lost |
| `net::listen(port)` | `port` | `connect(conn)` | – |
| `net::connect(addr)`, `conn` | `peer` | `data(text)`, `line(text)` | other side closes |
| `http::get(url, …)` | `status` | `response(r)` | after the response |
| `time::every(s)`, `time::after(s)` | `count` | `tick` | `after`: after one |
| `os::signals()` | – | `interrupt`, `terminate` | – |
| `proc::start(cmd)` (M14) | `pid` | `line(text)`, `exit(status)` | exit |

### 13.4 History

`{ past, present, future }`, unchanged parts shared. 176 B per version of a record with 4 scalar fields (measured, with the list that held them); a changed `list[int]` of 10 000: 257 KB per
version, because lists are copied whole. Not undone: io, other objects. `@history` is an error on classes with system objects in fields.

### 13.5 Precedents for the block itself

Python `with` (close on every exit, several items = nested) https://docs.python.org/3/reference/compound_stmts.html#the-with-statement · QML `signal` / `on<Signal>` https://doc.qt.io/qt-6/qtqml-syntax-signals.html ·
Erlang `receive` https://www.erlang.org/doc/system/expressions.html#receive · Céu (one reaction at a time, abortion by scope) · Trio nurseries https://trio.readthedocs.io/en/stable/reference-core.html ·
Redux undo https://redux.js.org/usage/implementing-undo-history · notify, crossterm, mio (Context7).
