# Considerations: stateful objects and `with` blocks

Status: CONSIDERATION 2026-11-29, revision 4 (rewritten). Nothing here is implemented. Chosen by the user so far: Q9 (§9). All other new syntax is PROVISIONAL.
Consumed by AI agents. Decided syntax goes to `decisions-syntax.md`; S/D/M/E/R/C-codes refer to the files in `.memory/`.
Facts were checked on `main` (9bdc12a). Numbers in `[ ]` are sources (§10). Earlier revisions (`use`, `live` views, `tui::run`, the `while` loop,
cached call trees) are in git: `git show 5affb55:.memory/considerations-reactive-state.md`.

## 1. Short answers

| # | Question | Answer (PREFERRED) |
|---|---|---|
| 1 | How does a class become stateful? | It has `on` lines: the events it accepts. `on` = "state → next state", `fn` = query. The value stays an ordinary immutable record; it becomes **live** only while a `with` block holds it. System objects (file watch, listener, keys) are std classes whose `on` lines have no body: the Host sends those events |
| 2 | How are several reactions described? | `on` arms in the block. Three kinds: value `on file.size:`, event `on term->line(text):`, error `on file ! e:`. A block without `on` runs once (Python's `with`); a block with `on` waits |
| 3 | How drastic for the VM? | Moderate. The dispatch loop, calls, closures and existing opcodes stay. Added: a table of live objects, suspended tasks, a scheduler, about 6 opcodes, events in `Host`. A prototype needed about 75 lines to suspend, resume and survive faults |
| 4 | History? | Yes, cheap: a live object is a list of immutable versions. One version per handled event. `x->before()` always; undo/redo with `@history(n)` |
| 5 | Nested and independent? | Yes. A waiting `with` that ends an arm runs beside its parent; anywhere else the code waits for it. A parent never ends before its children |

Example (PROVISIONAL; a larger one with three sources is in §4.6, nesting in §5.1):
```
@history(100)
def editor as
    text: str = ''
    cursor: int = 0

    on insert(s: str) = editor(**self, text=self.text + s, cursor=self.cursor + len(s))
    on clear() = editor(**self, text='', cursor=0)
    fn words() -> int = len(self.text->split(' '))

with fs::watch('notes.txt')? as file, tui::screen()? as screen, editor() as doc:
    print('editing {file.path}')                    # once, at entry

    on doc, file.size:                              # value arm: at entry and on every change
        screen->show([doc.text, '{doc->words()} words, {file.size} bytes on disk'])
    on screen->key('ctrl-z'): doc->undo()           # event arms: the first that matches
    on screen->key('ctrl-s'): fs::write(file.path, doc.text)?
    on screen->key('ctrl-q'):
        file->close()
        screen->close()
    on screen->key(k): doc->insert(k)
    on screen ! e: screen->show(['not saved: {e}']) # error arm: source errors, `?`, faults

    doc.text                                        # once, at the end: the block's value
```

## 2. Facts in valo that matter

- Values are immutable, closures capture by value (D5). Something with identity must be added once, and in one place only: the `with` binding.
- `with` is free but appears as a method name (`c2/class.vl`: `fn with`, `data->with(…)`): reserve it as a keyword but allow it after `fn` and `->`.
  S17 "no `with` keyword" rejected it for copy-update only; the decision needs a note. `on`, `live`, `while` can be soft keywords (special only where
  shown here): they are ordinary names today. `on x() = 1` in a `def` is E0410 and `@history` is E0803, so no valid program changes meaning.
- Function signatures are strict since S32, so a handler passed to a function is checked when passed. (An open gap in the earlier revision.)
- The only error value is `err` (S10, `?`). There are no exceptions; a fault (R-code, failed `assert`) ends the program. No code can catch it.
- `Value` uses `Rc` and cannot cross threads. `Host` has no clock, events or waiting; `io::read_line` blocks the only thread.
- `NativeDef.effect` is set on io natives but nothing reads it (S22). A run-time guard can.
- `Vm::execute` keeps no state in Rust variables between two instructions: everything is in `stack` and `frames`. So it can stop and continue later.
  Exception: inside `Vm::call_value` (callbacks of `map`, `filter`, hooks) a Rust frame is in between.
- `values_equal` is unusable as a change check: different types raise R0201, functions R0205, NaN differs from itself, and a list compared with ITSELF walks all elements.

## 3. Question 1: stateful classes

### 3.1 Life of an object

```
 plain value ──with──► open ──► idle ⇄ busy ──► closing ──► closed ──► plain value again (the last version)
 fs::watch('a')        Host starts   │ ▲
                       sending      paused
```
- *Plain*: `fs::watch('a')` or `editor()` is data, like a `cmd` value (S23): nothing runs, it can be stored, compared, tested.
- *Open*: `with` gives it an identity and starts its sources. Failing to open is an `err` of the header.
- *Idle*: nothing to do. The VM sleeps in the Host and uses no CPU; a waiting block keeps about 400 B (§5.2). *Busy*: one of its arms runs.
  *Paused*: `x->pause()`; the Host stops reading the source, so the other side feels it (backpressure). `x->resume()` continues.
- *Closing*: by `x->close()`, by the object's own `done` hook, by its source (end of file, connection lost), or because the block ended.
- The same value opened twice gives two independent live objects. Equality, printing and JSON concern values only; identity belongs to the binding.

### 3.2 How to declare it

| Option | Example | For | Against |
|---|---|---|---|
| Hooks only (like `str`, `len`, C3) | `fn open()`, `fn next(e)` | no syntax | nothing shows that the class is stateful; events have no names |
| Keyword on the class | `live def editor as` | visible | says nothing about which events exist |
| Wrapper at use | `live(editor())` | any record | events and rules are spread over the program |
| **`on` lines in the class** | `on insert(s: str) = …` | visible, named, typed; same word as in blocks | one new line kind in `def` |

PREFERRED the last. Precedents: QML types declare `signal name(args)` and users write `on<Signal>` [1]; VB.NET classes declare `Event`, a holder
writes `WithEvents` and `Handles obj.Event` [2]. Rules:
1. `on name(params) = expr` (or a block body). `self` is implicit; the result must be the class itself or `class ! err`. It is checked like a return type.
2. Called on a plain value, `editor()->insert('a')` returns the next value: a pure function, testable without a block.
   Called on a live object it returns the same value **and** the object keeps it. This is the only write in the language.
3. `on` in a class has no effects (R-error through the effect guard). Effects belong to arms (§4), where they run once per event.
   This is what makes undo, rollback and replay possible.
4. `fn` lines stay queries. Reading a method list tells what can change the object.
5. Reserved hooks: `on open()` and `on close()` (state changes at start and end), `fn done() -> bool` (checked after every event; true = close).
6. Built in for every live object: `close pause resume is_open before`, with `@history` also `undo redo versions`. A class cannot redefine them.

### 3.3 System objects

A std header declares them; body-less `on` is legal only there, as body-less `pub fn` is today (S26). The Host sends the event and the new field values.
```
pub def watched as                  # fs.vl
    path: str
    size: int
    modified: float
    on change(size: int, modified: float)
    on remove()
pub fn watch(path: str) -> watched ! err
```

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

Are user events needed, or system events only? **System objects come first** (step 3 of §8); they need no `on` in user code's `def`. User classes with
`on` are step 4: until then an application has no object of its own that can change, only what it reads from the system objects.

### 3.4 Objects made of objects (later)

A user class may hold a system object in a field and react to it: `on self.timer->tick() = …`. When the outer object is opened, the stateful values in its
fields are opened with it. After each event the runtime compares the fields: equal data = keeps running, different = close the old one and open the
new one, `none` = closed. So "a request runs because the state says so" (Elm subscriptions [3], XState `invoke` [4]) needs no extra construct:
`sync(**self, req=http::get(self.url))` starts it, `req=none` cancels it. A repeated request with equal data needs a changed field (`attempt=2`).
Deferred: value arms with a nested block (§5.1) give the same lifetime rule without new rules for fields.

## 4. Question 2: reacting to several things

### 4.1 Block shape

```
with EXPR as NAME, EXPR as NAME while CONDITION:     # `while` is optional
    first lines                                      # once, at entry
    on …: …                                          # arms, together
    last lines                                       # once, after the end; objects are still held
```
- **No `on`, no waiting.** Such a block runs once and closes its objects: the Python form, for files and locks. Whether a block hangs is visible in
  its text, not hidden in the type of the header expression.
- It ends when `CONDITION` (pure, checked after every event) is false, or when all its sources are closed. Resources and user
  objects without sources do not keep it open. A block with arms but no source ends after its value arms ran once (a warning if known at compile time).
- It is an expression: value = the last line (or `()`). On the way out: children first, then the last lines, then objects in reverse order (Python: several
  items are nested `with`s [5]). Closing happens on every exit: end, `?`, an unhandled error, a fault, Ctrl-C. The last lines run only at a normal end.
- PROVISIONAL short form for one reaction, the user's "block that is executed again": `with fs::watch('a')? as f on f:` makes the whole body the arm.
- Open: `as NAME` (Python, PREFERRED) against `NAME = EXPR` (`let` style). `:` as in `if`/`match`.

### 4.2 Three kinds of arms

| Kind | Form | Runs | Sees |
|---|---|---|---|
| Value | `on file.size:`, `on doc:`, `on a.x, b.y:` | at entry, then when a listed value differs from what this arm last saw | the newest values; may skip values in between |
| Event | `on term->line(text):`, `on screen->key('q'):`, `… if guard:` | once per event, never at entry | every event, in order |
| Error | `on file ! e:`, `on ! e:` (any other) | once per error | the `err` |

- `.` is data and `->` is a call (S30), so the two forms cannot be confused: `on f.size` is "this value changed", `on f->change(…)` is "this happened".
- Event arms take patterns (S29). The first matching arm of the block runs, as in `match` and Erlang's `receive` (clauses are tried top to bottom [6]).
  Unlike Erlang an event without arm is dropped; the object's own state has changed already. No arm for `connect` means the connection is refused.
- Value arms are levels: their result should depend only on the values. Use them for output that can be replaced (a screen). For output that
  cannot be taken back (log, `stdout`, sent data) use event arms, because a value arm may skip states; or a value arm that remembers how far it came (§4.7).
- **A value arm may read only the live values it lists** (compile error otherwise; help: "add `doc.cursor` to `on`"). So a forgotten dependency is an
  error, not a stale screen, and the `on` line tells everything. Event arms may read anything. Calls such as `screen->show(…)` are not reads.
- Event and error arms listen only to objects of their own header. Value arms may list any live object in scope (also of an outer block).
- A path is fields only. Comparison: total, pointer first, so an untouched list of any size costs one comparison.
- `io::read_line()` inside an arm: the arm waits, other blocks go on (§5.1). For "react to each line" use `io::lines()`.

### 4.3 What happens on one event

1. The next event is taken. One at a time, in arrival order, never while an arm runs.
2. The class's `on` computes the next state (no effects).
3. The first matching event arm runs. `y->event(…)` inside it changes `y` at once; arms listening to that event are queued behind.
4. When the queue is empty, value arms whose values changed run: outer blocks before inner ones, then in source order. They may cause further events (back to 3).
5. Nothing left: the changes become one new version of each changed object (§6). `done` hooks and `while` conditions are checked. The VM sleeps.

- Céu works the same way: one line of execution at a time, reactions run to completion, input during a reaction is queued for the next one [7].
- Value arms start only when step 3 is complete, so none sees a half-updated mixture.
- A value arm must not send events to an object it lists (compile error). Longer circles: after 100 rounds of 3–4 a run-time error.

### 4.4 Errors that must not end the program

| What fails | Where it arrives |
|---|---|
| Opening (header) | an `err` value: `?` or `match` in the header, as today |
| A source (file removed, connection reset) | `on x ! e:`; the object then closes |
| `?` in an arm | `on x ! e:` of the object whose arm it is; the object stays open |
| `on` of a class returns `err`, or faults | the same; the state stays as it was |
| A fault (R-code, `assert`) in an arm | the same, as an `err` with code and trace |
| An error in a value arm, or in the first lines | `on ! e:`; in the first lines it is unhandled |
| An error nobody handles | the block ends and closes everything, the error goes to the arm that opened the block, then further out; at the top level the program ends as today |

- **An arm is a transaction.** If it fails, every state change made since the arm began is undone, for all objects. This is nearly free: old versions are still there.
  What was printed, written or sent stays. Queued events caused by the failed arm are dropped.
- So `on … ! e` is the only place where a fault can be caught; there is no `try`. Containment is per arm, never per expression.
- Precedent: Python's `__exit__` may suppress an exception, then execution continues *after* the block [5]. Here the block goes on, because the arm, not the block, failed.
- A failed value arm counts as having seen its values: it runs again only after the next change. An error inside an error arm is unhandled.
- Not containable: stack overflow of Rust itself, the process being killed. Ctrl-C ends all blocks unless `os::signals()` is open.

### 4.5 Passing live objects to functions

- Inside the block, `doc` as an expression is its present value, an ordinary `editor`. `f(doc)` passes a snapshot; `let d = doc` keeps one.
- A function that should act on the object says so: `fn note(log: live fs::file, s: str) -> () ! err`. The header shows that it works with something that changes.
- `live T` is legal as a parameter type and inside function types, not in fields, lists or results. `any` receives the snapshot.
  So ordinary data never contains an identity.
- Lambdas and nested fns inside the block capture the binding, not a snapshot, because only they can name it. (Deviation from D5, limited to live names.)
  Returning or storing such a lambda: compile error where visible, otherwise a "closed object" error when it is called after the block.

### 4.6 Worked example: port, file and screen in one app

Task (user, 2026-11-29): keep app state; listen on a port and write what arrives into a file; send new file content out through the port; show all lines on
screen while the user can type. Reading of "change port number or update lines": Enter with a number changes the port, Enter with other text adds a line.

Three suspended states fit in one app, because they have different lifetimes, and the nesting shows them:
```
 app        ├── file watch        as long as the app
            ├── screen            as long as the app
            └── listener          as long as the port number stays the same
                 └── connection   one per peer, as long as it is connected
```
Data goes round in one direction, so no two copies must be merged: **the file is the truth**.
```
 connection, keyboard ──write──► file ──change──► state.lines ──► screen, connections
```
PROVISIONAL (`with`, `on`, `@ref`, and the std objects):
```
def board as                                             # the state: what is true now
    path: str
    port: int = 9000
    lines: list[str] = []
    status: str = ''

    on load(text: str) = board(**self, lines=text->lines(), status='')
    on use_port(p: int) = board(**self, port=p, status='')
    on say(text: str) = board(**self, status=text)

    fn view(typed: str) -> list[str] =
        ['{self.path} on port {self.port}  {self.status}'] + self.lines + ['> {typed}']

fn port_in(text: str) -> int | none =
    match int::parse(text):
        p: int if p > 0 and p < 65536 ~> p
        _ ~> none

fn since(lines: list[str], n: int) -> list[str] = [lines[i] for i in range(n, len(lines))]

let path = 'shared.txt'
with board(path=path) as state, fs::watch(path)? as file, fs::open(path, 'a')? as out, tui::screen()? as screen:

    on file:                                             # file → state
        state->load(fs::read(path)?)

    on state, screen.typed:                              # state → screen
        screen->show(state->view(screen.typed))

    on screen->enter(text):                              # keyboard → port number or file
        match port_in(text):
            p: int ~> state->use_port(p)
            none ~> out->write('{text}\n')?

    on state.port:                                       # another number: close this listener, open the next
        with net::listen(state.port)? as server:
            on server->connect(c):
                @ref(sent: int = len(state.lines))       # how many lines this peer already has
                with c as conn:
                    on conn->line(text):                 # peer → file
                        out->write('{text}\n')?
                    on state.lines:                      # state → peer
                        since(state.lines, sent) |> each(l => conn->send(l))
                        sent->set(len(state.lines))

    on screen->key('ctrl-c'):
        file->close()
        screen->close()
    on ! e: state->say(str(e))                           # port in use, disk full, a fault: show it and go on
```
- Each arm is one arrow of the picture. Reading only the `on` lines gives the whole behaviour.
- Nobody waits for anybody: typing, a file change and a message are three events, handled one after the other in order of arrival.
- **Changing the port** needs no code for closing: the listener is a child of the arm `on state.port`. Its connections close with it. If the new port cannot be
  opened, the old one is closed already, `status` shows why, and the next number tries again.
- `conn->line` does not touch `state.lines`. The line goes to the file, comes back as a change and reaches the screen and every peer by the same path as an
  edit made with another program.
- **Echo**: the sender gets its own line back, as in a chat room. To leave it out, the block remembers what it received:
```
    @ref(sent: int = len(state.lines), own: list[str] = [])
    with c as conn:
        on conn->line(text):
            out->write('{text}\n')?
            own->set(own + [text])
        on state.lines:
            let fresh = since(state.lines, sent)
            [l for l in fresh if l not in own] |> each(l => conn->send(l))
            own->set([l for l in own if l not in fresh])
            sent->set(len(state.lines))
```
- As one object: put the block into a method `fn run() -> board ! err` of `board`, opening itself (`with self as state, fs::watch(self.path)? as file, …`).
  The last line `ok(state)` returns the final state. Use: `board(path='shared.txt')->run()`.
- Limits: only appended lines are sent (a line changed in the middle moves no count; after the file shrinks, later lines must first reach the old
  count, unless `sent` is compared and reset); two equal lines from two peers at the same moment confuse `own`; `watch` may report a half-written line.

Checked: the state, `view`, `port_in` and `since` run as plain valo (with `fn … -> board` for `on`). The block was run in the Python simulation with
two peers, an outside edit, a port change and a port in use: lines, echo, closing order and status came out as described.

### 4.7 What changed? Comparing, caching, remembering

`on state:` is the generic change event. Inside, the code may want to know what changed, skip work, or remember something. Four needs, four tools;
use the first that fits.

| Need | Tool | Hidden memory? |
|---|---|---|
| React to one field only | list it: `on state.port:` | no |
| Know what it was before | `on state from old:` | one value, visible in the `on` line |
| Do not compute again | `@memo` above a pure fn | yes, but nobody can observe it |
| Remember something of your own | `@ref(…)` above an arm, a `with`, or a fn | yes, declared and named |

**`from old`.** The value this arm last saw; at entry the present one. `from` is a keyword already. Functions get both as ordinary parameters and stay pure:
```
fn report(new: board, old: board) -> str
    | n, o if n.port != o.port ~> 'port {o.port} → {n.port}'
    | n, o if len(n.lines) > len(o.lines) ~> '{len(n.lines) - len(o.lines)} new lines'
    | _, _ ~> ''

on state from old: log->write(report(state, old))?
```
It differs from `state->before()` (§6), which is the version before the present *event*; an arm that runs twice in one event would see the same change twice.
Comparing a field costs one pointer comparison if it was not touched (§4.2). No list of changed field names is needed.

**`@memo`.** `@memo` above `fn rows(lines: list[str]) -> list[str]`: if the arguments equal those of the last call, the last result is returned. Because the fn is pure, the program
means the same without it. This covers "recalculate, or return the previous value". Keeps one result; needs the effect check (S22).

**`@ref`: a reference.** A named value that survives from one run to the next and that the code sets itself.
```
@ref(last: list[str] = [], shown: list[str] = [])
fn rows(lines: list[str]) -> list[str]
    if lines == last: shown                      # the stored result
    else:
        last->set(lines)
        shown->set([decorate(l) for l in lines]) # `set` returns the value
```
| | accumulator `@acc` (S31) | reference `@ref` |
|---|---|---|
| Declared | above the fn, with a start value, not in the signature | the same, also above an arm or a `with` |
| Lives | during one outside call | from one run to the next, until the block closes |
| Start value is computed | at every outside call | once |
| Changed | by own calls, `f(x, a=…)` | `name->set(v)` |
| After the call | gone | kept |

Rules:
1. **Who owns it?** An open block. Above an arm: that arm. Above a `with`: shared by all its arms. Above a fn: one for each *place* in an arm where the fn is
   called. Two open connections never share one. Places are fixed in the text, so a call inside an `if` is fine (React counts calls in order and forbids that).
2. A fn with `@ref` may be called by name from an arm or from another such fn. Not from a lambda, a comprehension, itself, or code outside a block: there is
   no single place to keep the value. Compile error, help: "pass the value as a parameter, or use `@memo`".
3. Reading one starts nothing, setting one starts nothing. It may be read in any arm without being listed.
4. It is set for good when the arm ends well. If the arm fails, it keeps the old value, like the state (§4.4). So "sent" is never ahead of what was sent successfully
   by finished arms (a send that fails halfway is repeated from its start).
5. Not part of undo, `versions()`, equality or printing. Not allowed in `on` and `fn` lines of a class: those stay pure.

**Field or reference?** A field says what is true in the app; a reference says what one arm has already done outside.

| Ask | Field | Reference |
|---|---|---|
| Should the screen change when it changes? | yes | no |
| Should undo bring it back? | yes | no |
| May others read it? | yes | no |
| Example | `port`, `lines`, `status` | `sent`, `own`, the last cached result |

Counting what was sent in a reference also answers the warning of §4.2 about value arms that skip states: such an arm does not send "the change" but everything
since `sent`, so a skipped state loses nothing.

Cost for readability: a fn with `@ref` no longer depends on its arguments alone. The decorator shows it above the definition but not at the call. So the PREFERRED
order is: `@ref` on arms and blocks first (the memory is next to the `on` line), on fns only if examples show the need; `@memo` covers caching.

## 5. Questions 5 and 3: nesting and the VM

### 5.1 Nested and independent blocks

The user's case: a log file stays open while connections write into it.
```
with fs::open('net.log', 'a')? as log:            # no `on`: resource, open around everything below
    with net::listen(9000)? as server:            # the program waits here
        on server->connect(c):
            with c as conn:                       # ends the arm: runs beside the server
                on conn->data(text): log->write('{conn.peer}: {text}\n')?
                on conn ! e: log->write('{conn.peer} lost: {e}\n')?
        on server ! e: log->write('server: {e}\n')?
```

| Position of a waiting `with` | Effect |
|---|---|
| Last expression of an event arm | runs **beside** the parent; the arm is finished, the parent takes its next event. One child per event |
| Last expression of a value arm | the same, and when the arm runs again the previous child is closed first. "While this value holds, this block lives" |
| Anywhere else: `let ok = with dialog() as d: …`, a function body, first lines | code waits **here** for its value. Its own block takes no events meanwhile (they queue), all other blocks go on |

- One rule behind it (user, Q9; no keyword): *a block takes its next event when its arm has nothing left to do.* It is the tail-call idea: the last call replaces its caller.
- Value-arm children give keyed lifetimes: `on app.selected:` + `with fs::watch(app.selected)? as f:` always watches exactly the selected file.
- A child cannot outlive its parent: when a block ends, its children are closed first. Céu aborts spawned blocks when the enclosing block ends [7].
  Trio's nursery instead waits for its children [8]. PREFERRED abort; a server that wants to finish its connections stops accepting
  (`server->drain()`, closes itself after the last connection).
- Independent siblings: several objects in one header (events of both, one arm at a time), or children as above.
- Two blocks never run at the same moment. They alternate only between events, or where an arm waits. So shared objects (`log`) need no locks;
  an arm that waits in the middle commits what it changed so far and may find other values afterwards.
- A bounded queue per block: keys and data make the Host stop reading, `tick` and `change` merge into the newest.
- An arm that computes for a second stops everything. There is no preemption. Long work belongs in a process or request.

### 5.2 Mechanism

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
| Compiler: `with`, arms, `on` in `def`, "reads only what it lists", `live T` | arms become code of the surrounding fn, reached by a jump table after the wait; a child is a hidden closure | L |
| Leaving early | `RETURN`, `?` and tail calls inside a block emit `LEAVE` first; a call in a block is no tail call (`@tail` reports it) | M |
| Opcodes | `OPEN`, `WAIT`, `LEAVE`, `SPAWN`, `READ` (live → value or field), `SEND` (`->event`) | M |
| Live table | `Vec<Cell>`: versions, class, block, state. Internal `Value::Live(id)`, hidden like `Missing` | S |
| Tasks, scheduler | swap `stack`/`frames`; event queue; order of §4.3 | M |
| Faults | a mark at each `WAIT` (frame depth, registers, pc); on an error cut back to it instead of `unwind` | S |
| Total comparison | new function, pointer first | S |
| `Host` | `open(desc)`, `close(id)`, `send(id, data)`, `next_event(timeout)`; plain data only. `TestHost` scripts events, `DapHost` too | M |
| Waiting inside a callback of `map`/`filter`/a hook | run-time error (Lua has the same limit at C calls) | S |
| Debugger | one stack per task; "why did this arm run" from §4.3 | M |
| WASM | no threads and no blocking: `Vm` must return to the page when idle. Tasks make that possible; `Vm::run` needs a `poll` form | M |

Threads: `notify` calls its handler on its own thread [9]; `crossterm` has a blocking `read` and `poll(timeout)` [10], so one reader thread; sockets either
a thread each or one `mio::Poll` with a `Waker` [11]. All end in one `std::sync::mpsc` channel of plain data; the VM thread sleeps in `recv`. No async runtime is needed.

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

Not in the prototype: live table, value arms, event queue, `Host`, compiler. In the real design programs without `with` should pay nothing (own
opcode, no flag test per call); that is not measured. The rules of §4.3, §4.4 and §5.1 were also run as a small Python simulation: the net log example,
close order, rollback, undo and the replaced child behaved as described. (Its first rollback went back to the start of the event instead of the arm; corrected, Q19.)

### 5.3 Speed outside the scheduler (main, 9bdc12a, about ±10 %)

| Operation | Time |
|---|---|
| Building 10 / 100 / 1000 rows of text, as a value arm would | 1.6 / 16 / 150 µs |
| Copy-update of a record, 3 scalar fields | 0.2 µs |
| … beside an untouched `list[str]` of 1000 / 10 000 | 2.5 / **24 µs** (with type `any`: 0.16 µs) |
| `q + [x]` on 1000 / 10 000 | 5 / **47 µs** |
| `==` of a list of 10 000 with itself | **18 µs** |

- Re-running a whole value arm is cheap enough: no caching of calls inside it. 100 rows are 0.1 % of a 60 Hz frame. If it ever matters, caching
  pure functions by arguments changes no rule here.
- State updates are the real cost: a copy checks every field again. Worth doing before step 4, useful for all programs: (a) do not check spread fields
  of a value that already has the type; (b) pointer-first equality; (c) persistent lists and dicts (`imbl`), to be measured.

## 6. Question 4: history

- A live object is `{ past, present, future }` (the shape of Redux's undo recipe [12]). Nothing is copied: a version is the record itself, and its unchanged
  parts are shared.
- **One version per handled event**, not per write: step 5 of §4.3. Otherwise undo would restore halves. Equal value = no version.
- Always kept, for every live object: the version before the present event: `x->before()`. For comparison: `on doc: if doc.text != doc->before().text: …`,
  also on system objects (`file.size - file->before().size`). At entry it is the opening value.
- With `@history(n)` above the `def` (S31 style; for `def` it is new): `x->undo() -> bool`, `x->redo() -> bool`, `x->versions() -> list[T]` (oldest first).
  The oldest version falls out after `n`.
- Undo is an ordinary change: value arms run, so the screen follows; event arms do not. A new change clears `future`.
- Not undone: effects (files written, requests), other objects. What belongs together belongs in one object; what should not be undone (selection,
  scroll position) belongs in another.
- `@history` on a class with system objects in its fields is an error: the outside world has no versions. System objects only have `before`.
- The same mechanism gives rollback of failed arms (§4.4). Replay (S22) re-sends recorded events; class `on` lines need no Host, arms still do.
- Open: joining versions (typing a word = one undo step): a hook `fn joins(next: T) -> bool`? Not in v1.

Cost, measured: 176 B per version of a record with 4 scalar fields, including the list that held the versions. But a changed `list[int]` of 10 000 costs
257 KB per version, because lists are copied whole: 100 versions ≈ 25 MB. Persistent lists (§5.3 c) should remove most of this; until then
`@history` on large lists must be documented as expensive. Undo itself moves one pointer.

## 7. Requirements the design keeps

Easy to read: the header lists what is open and the end condition; an `on` line lists why its code runs; no `on` = runs once.
Clear side effects: only arms and first/last lines have effects; class `on` and `fn done` have none; state changes only through `->event`.
Predictable: one event at a time; fixed order; equal values cause nothing; every object is closed by the block that opened it; no identity in ordinary data.
Testable: class `on` are plain functions; `TestHost` scripts events; the list of events and Host answers reproduces a run.

Known weak points:
- `x->m()` looks the same for a query, an event and a built-in; the class decides. Possible: hover and `valo check --effects` mark events.
- Last-expression position decides between "beside" and "wait here" (chosen, Q9). Because it is easy to miss, step 5 includes a hover hint and a warning
  ("the value of this `with` is not used, but it is not last").
- Two objects that must change together are safe inside one arm, but have separate histories.
- Lambdas that capture a live binding are the one exception to capture by value.
- Faults become values in error arms: a bug can be hidden by `on ! e: ()`. The trace is kept in `e`.

## 8. Order of work

| Step | Content | Useful alone |
|---|---|---|
| 1 | `with` without `on`: `fs::open`, close on every exit, `LEAVE` | yes: files |
| 2 | Total comparison; do not re-check spread fields | yes |
| 3 | Tasks, scheduler, `Host` events, arms; `fs::watch`, `io::lines`, `time::every`; fault containment; `TestHost` scripts | yes: scripts that watch |
| 4 | `on` in `def`, `before`, `from old`, `@ref` on arms, `live T` parameters, effect guard | application state |
| 5 | `tui::screen`, `net`, children beside their parent (with hover hint and warning, §7), queues | both examples, except undo |
| 6 | `@history`; then http, processes (M14), composition (§3.4), record/replay, persistent lists | |

Touch points: `token.rs`, `parser.rs`, `resolve.rs` (live names, legal reads), `codegen.rs`, `headers.rs` (body-less `on`), `opcode.rs`, `value.rs`, `vm.rs`, `host.rs`,
`debug.rs`, `tooling/dap/src/host.rs`, LSP hover, `docs/lang/grammar.md`.

Dropped from earlier revisions: `use`, `jobs`, `step.actions`, `tui::run`, event unions, call-tree caching, the loop-owned `s`, and "only one loop waits at a time"
(replaced by tasks). Kept in changed form: the condition in the header (`while`), `live T`, effects only in handlers, one event at a time, work bound to state.

## 9. Open questions (defaults apply)

| Q | Question | Options | Default |
|---|---|---|---|
| 1 | Mark of a stateful class | `on` lines / `live def` / hooks | `on` lines |
| 2 | Who may define events | system only / user classes too | both, system first |
| 3 | Event call on a live object | returns and stores / only stores, returns `()` | returns and stores |
| 4 | Binding | `EXPR as NAME` / `NAME = EXPR` | `as` |
| 5 | Value arm at entry | runs / waits for the first change | runs |
| 6 | Reads in a value arm | only listed / anything | only listed |
| 7 | Event without an arm | dropped / kept (Erlang) / error | dropped |
| 8 | Faults in arms | contained, rolled back / end the program | contained |
| 9 | Beside or wait | by position / keyword (`start with …`) | **by position** (user, 2026-11-29) |
| 10 | Children at the end of the parent | closed / waited for | closed |
| 11 | End of a block | all sources closed, or `while` false / explicit `end` | the first |
| 12 | History | opt-in `@history(n)` / always, unbounded | opt-in; `before` always |
| 13 | Live object in a function | `live T` parameter / any parameter | `live T` |
| 14 | Short form `with … as f on f:` | yes / no | yes, after v1 |
| 15 | Waiting in a `map` callback | error / run callbacks as bytecode loops | error |
| 16 | Previous value in an arm | `on x from old:` / only `x->before()` / `change(old)` event | `from old` |
| 17 | Caching | `@memo` on pure fns / `@ref` by hand / automatic | `@memo` |
| 18 | `@ref` allowed on | arms and `with` / also fns / nothing | arms and `with` first, fns when needed |
| 19 | A failing value arm rolls back | its own changes / the whole event (rejects the change that caused it) | its own changes |
| 20 | New child of a value arm | close old, then open new / open first, keep the old one on failure | close, then open (the same port cannot be open twice) |

## 10. Sources

Read 2026-11-29; "summary" = only a summary of that part was seen.
1 https://doc.qt.io/qt-6/qtqml-syntax-signals.html · 2 https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/modifiers/withevents and …/statements/handles-clause
3 https://guide.elm-lang.org/effects/time · 4 https://stately.ai/docs/invoke (both read for an earlier revision)
5 https://docs.python.org/3/reference/compound_stmts.html#the-with-statement · 6 https://www.erlang.org/doc/system/expressions.html#receive
7 https://ceu-lang.github.io/ceu/out/manual/v0.30/ and …/statements/ (last third: summary). Céu is the nearest whole found: lexical event blocks, one reaction at a time, abortion by scope
8 https://trio.readthedocs.io/en/stable/reference-core.html (nursery section: summary) · 9 https://github.com/notify-rs/notify (`inotify.rs`, `lib.rs`, via Context7)
10 https://github.com/crossterm-rs/crossterm (`event.rs`, via Context7) · 11 https://github.com/tokio-rs/mio (`Waker`, via Context7)
12 https://redux.js.org/usage/implementing-undo-history
Not established by any page read: whether QML emits a change signal for an equal value. The remark on Lua is general knowledge.
