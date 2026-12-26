# 11. States and loops

A **state** is a value together with the values it had before. A **loop** (`with`)
runs code over states in **frames**: each frame sees the states as they are, queues
changes, and the next frame sees them applied. Lines starting with `on` react to
changes; `defer` runs work later, after a time, or when a task has finished; keys
and clocks are **sources** whose events start frames; a `with` inside a loop is a
**child loop** that lives as long as its parent reaches it. This is how a valo
program waits for input and reacts to it without mutation and without callbacks
(S38).

## Contents

1. [State values: `@state`](#111-state-values-state)
2. [Loops: `with` and `defer`](#112-loops-with-and-defer)
3. [`on` lines](#113-on-lines)
4. [`immediate_set`](#114-immediate_set)
5. [Sources and tasks](#115-sources-and-tasks)
6. [Child loops](#116-child-loops)
7. [Programs to read](#117-programs-to-read)

---

## 11.1 State values: `@state`

`@state(keep=N)` above a `def` of a record (or a class) makes its constructor
return a *state*: the value together with up to `N` values it had before
(S38). `N` is an int from 0 to 1024; without `keep`, `N` is 0.

```valo
@state(keep=2)
def config as
    port: int = 8080
    host: str = 'localhost'

let a = config()
print(a)                    # → state(config(port=8080, host='localhost'))
print(a.current.port)       # → 8080
print(a.previous)           # → none
let b = a->set(port=81)
let c = b->set(host='nas')->set(port=83)
print(a.current.port)       # → 8080: a state does not change
print(c.stack)              # newest first, at most keep + 1 values
```

The type of a state is written `state<config>`. It has three fields:

| Field | Type | |
|-------|------|-|
| `current` | `config` | the value now |
| `previous` | `config \| none` | the value before (E0902 when `keep` is 0) |
| `stack` | `list<config>` | the current value, then older ones: at most `keep + 1` |

`s->set(field=value, …)` makes a new state whose current value has the named
fields changed; the field values are checked like constructor arguments
(E0903, R0204). `s->set(**v)` replaces the whole value with `v`. Outside of a
loop the new state is the result of the call: one that is dropped is an error
(E0904). Inside of a `with` loop, `set` changes the loop's state instead
([§11.2](#112-loops-with-and-defer)).

**Transitions.** Inside the methods of a `@state` type, its constructor makes a
plain value, so a method that returns the type is a named transition:

```valo
@state(keep=1)
def counter as
    n: int = 0
    fn add(k: int) -> counter = counter(n = self.n + k)

let a = counter()
let b = a->set(**a.current->add(5))
print([b.current.n, b.previous.n])  # → [5, 0]
```

**`commit`.** A method `fn commit(prev: T | none) -> T ! err` sees every new
value, with the current one before it (`none` for the first). It may return a
changed value, or reject the new one with an `err`: outside of a loop that is
runtime error R1001.

`@state` stands only above a `def` (E0803 above a `fn`); it is not allowed on
an alias, nor on a type with a field named `current`, `previous` or `stack`
(E0901).

## 11.2 Loops: `with` and `defer`

`with a as x, b as y while c: body` runs a **loop** over the states `a` and
`b` (S38). It runs in **frames**: in each, the body runs once and sees `x`
and `y` as they are at the start of the frame; `x->set(…)` does not change
`x` at once but **queues** a change, applied at the end of the frame. The
next frame sees the changes.

```valo
@state(keep=1)
def counter as
    n: int = 0

let last = with counter() as c while c.current.n < 3:
    print('n = {c.current.n}')
    c->set(n = c.current.n + 1)     # applied at the end of the frame
    c.current.n                     # still the same in this frame
print(last)                         # → 2
```

| | |
|-|-|
| frame | `while` is tested; false → the loop ends. The body runs; then the deferred work; then the queued changes are applied, and `commit` runs once per changed state |
| `x->set(f = e)` | queues a change and returns `()`. `e` is evaluated when the change is applied, with `x.current` the value built so far: two `x->set(n = x.current.n + 1)` in one frame add 2 |
| `defer e` | `e` runs at the end of the frame, after the body; it sees the states of the frame start. What it defers runs in the next frame |
| `defer(after=t) e` | at the end of the first frame at least `t` seconds later; the loop sleeps until then |
| `defer(key=k) e` | replaces a pending `defer` with an equal key that has not run (debounce) |
| `defer(when=t) r => e` | when task `t` (`task::spawn`) has ended, at the end of the next frame: `r` is its result. With `key=`, a newer request makes an older result be ignored. Not together with `after=` (E0908) |
| end | after a frame that changed nothing, when nothing is deferred: the value of the `with` is that of the body in the last frame |

An `err` ends the loop, and the `with` evaluates to it: one returned by the
body or by deferred work (also by `?`), by the value of a change, or by
`commit`. A loop that changes its states for more than 100 frames in a row
without a timer is stopped (R1002). The states of a loop exist only while it
runs: a `set` kept in a lambda and called later is R1003.

`defer` stands in a `with` (E0907), not in a fn written inside one.

---

## 11.3 `on` lines

An `on` line runs its block when fields of the states changed in
the last frame (S38 §3.6):

```valo
@state
def pos as
    x: int = 0
    y: int = 0

with pos() as p while p.current.x < 2:
    on p.x, p.y:                  # x AND y changed in the same frame
        print('moved diagonally')
    on p.x:                       # stacked lines: x OR y (once per frame)
    on p.y:
        print('moved')
    on p.x if p.current.x == 0:   # a guard
        defer p->set(x = 1, y = 1)
    on p.x if p.current.x == 1:
        p->set(x = 2)
```

| | |
|-|-|
| `on s.f:` | `s.current.f` differs from the frame before (total equality: an equal value set again is no change) |
| `on s:` | any field of `s` changed |
| `on s.f.g:` | `f` is a record field and its `g` changed |
| `on s.a, t.b:` | all of them changed in the same frame; fields changing in different frames never fire it |
| `on …` stacked | the block runs if any line fires, at most once per frame |
| `on … if g:` | `g` is evaluated only if the fields of its line changed; lines are tried top to bottom until one fires |
| frame 0 | every field counts as changed: every `on` fires (use a guard on `s.previous` to skip it); a server's `request`, `message` and `closed` wait for their first event |

---

## 11.4 `immediate_set`

`s->immediate_set(f = e)` is a `set` that makes the
other work of its frame stale (S38 §3.5): new input that invalidates what
was queued before it.

| where | effect |
|-------|--------|
| body or `on` block | the block goes on; the deferred work that is ready at the end of the frame is dropped |
| deferred work | that function finishes; the rest of the frame's deferred work is dropped |
| at the end of the frame | every plain `set` of the frame, of every state of the loop (before or after the call), is dropped; the `immediate_set`s apply, in the order of the calls |
| kept | timers (`after=`) not yet due, and what deferred work waits for outside the loop |

```valo
with search() as s:
    on s.query if s.current.query == '':
        s->immediate_set(hits = [])   # pending results of the old query go
```

Outside of a loop `immediate_set` is E0903: there is no frame to cut.

---

## 11.5 Sources and tasks

A source is a state that the host changes, not the program
(S38 §3.8): `tty::keys()` (fields `key`, `count`), `time::every(s)`
(`count`) and `http::incoming(port)` (`request`, `message`, `closed`,
`port`, `count`; §9.10). A loop with an open source waits for it; it ends
when its `while` says so, or when the input has ended and nothing else is
waiting (a server waits for ever, until the loop ends).

```valo
import tty

@state
def counter as
    n: int = 0

with tty::keys()? as keys, counter() as c while keys.current.key != 'q':
    on keys.key if keys.current.key == 'up':
        c->set(n = c.current.n + 1)
    print('count: {c.current.n}  (up, q)')
```

| | |
|-|-|
| pulses | each key or tick changes every field of its source, even to an equal value: two `up`s are two changes. A server's event changes `count` and the field of its kind only (`on srv.request` does not run for a message); those fields do not count as changed in frame 0 |
| one per frame | keys and ticks are never merged: each is applied in its own frame, last in the apply step. One that comes while the loop is busy waits for the next frame; nothing is held back by a clock that ticks faster than the frames run, or by a server that is always busy: a waiting key comes after at most one other event, and servers, clocks and tasks take turns |
| `set` on a source | R1003 |
| keys | the loop holds the terminal in raw mode while it runs; `tty::keys()` is an err without a terminal |
| Ctrl+C | closes the loop, restores the terminal and ends the program with exit code 130; what follows the loop does not run. A task still running is waited for; a second Ctrl+C ends the program at once. With `tty::keys(ctrl_c=true)` it is the key `'ctrl-c'`, for a program that must save or ask first: its `while` or an `on` line has to end the loop |
| long work | goes to a task: `defer(when=task::spawn(() => find(q)), key='find') r => s->set(hits = r)`. Its result is never dropped by `immediate_set` |

`on` stands directly in the body of a `with` (E0909) and names fields of its
states (E0911). `defer` stands in an `on` block or in deferred work, not
directly in the body, which would defer the work again every frame (E0910).

---

## 11.6 Child loops

A `with` reached while the body of a loop runs, also in a
fn the body calls, is a **child loop** (S38 §3.9). It shares the frames of
the loop around it: each frame, its `while` and body run where the parent's
body reaches it, and its changes apply with the parent's, at the end of the
frame. Its value is that of its body in this frame.

```valo
with server() as s:
    if s.current.port != none:
        with listen(s.current.port) as l key=s.current.port:   # mounts once the port is known
            on l.conn:
                s->set(log = s.current.log + ['client'])
    else: ()
```

| | |
|-|-|
| mount | the first time it is reached: its header is evaluated then, and only then. Every field counts as changed |
| identity | the `with` and how many times the parent's body reached it before in the frame; with `key=k`, the `with` and the key |
| `key=k` | a new key at the same place closes the child and mounts a fresh one, with its header evaluated again. Items of a list keep their child loops when others come or go |
| not reached | in a frame where the parent's body does not reach it, it closes: its states, timers, deferred work and sources go. Reached again later, it mounts afresh |
| `while` false | it closes, and is not mounted again while its parent reaches it; its value stays that of its last frame |
| order | bodies outer first; at the end of the frame the parent's deferred work runs before its children's |
| errors | an `err` in a child (also `?` in its header) ends the whole loop: the outermost `with` evaluates to it |
| end | the outermost loop ends as before; its children close first, then its states, in reverse |

A `with` in deferred work, in a change, in `commit` or in a `while`
condition of a running loop is R1003.

---

## 11.7 Programs to read

| program | what it shows |
|---------|---------------|
| [`examples/counter.vl`](../../examples/counter.vl) | keys as a source, `on` with guards, a `commit` method that keeps the count in a range |
| [`examples/search.vl`](../../examples/search.vl) | a debounce with `defer(after=…, key=…)`, a lookup in a task with `defer(when=…)`, `immediate_set` to clear |
| [`examples/stopwatch.vl`](../../examples/stopwatch.vl) | a child loop with a clock, mounted while the watch runs; ticks that change the parent's state |

The rules every loop keeps:

1. Within a frame, every `s.current`, `s.previous`, `s.stack` and changed field is
   constant: changes become visible in the next frame.
2. `on s.f` fires exactly when `s.f` differs from the frame before (a key or tick
   counts as a change even when equal).
3. A frame applies all its changes or none; `commit` sees each changed state once.
4. No key or tick is dropped or merged; deferred work is dropped only by
   `immediate_set`, `key=` replacement, or the end of its loop.
5. Every frame has a cause (a change, due work, a key, a tick, a task); with none
   possible, the loop ends.
6. A loop closes its child loops first, then its states in reverse.
