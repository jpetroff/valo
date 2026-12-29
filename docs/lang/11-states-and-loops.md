# 11. States and loops

`with` is the event loop for programs that wait: keys, timers, tasks, HTTP requests. For repetition over data use §6.9 instead. A **state** is a value plus its older values. A loop runs in **frames**: every frame sees the states unchanged, queues changes, and the next frame sees them applied.
Sections: 11.1 `@state` · 11.2 `with`, `defer` · 11.3 `on` · 11.4 `immediate_set` · 11.5 keys, clocks, tasks · 11.6 child loops · 11.7 patterns.

## 11.1 State values: `@state`

`@state(keep=N)` above a record or class `def`: its constructor makes a `state<T>` remembering `N` older values (0–1024, default 0).

```valo
@state(keep=2)
def config as
  port: int = 8080
  host: str = 'nas'
  fn next() -> config = config(**self, port=self.port + 1)     # in methods the constructor makes a plain value

let a = config()
let b = a->set(port=81)
print((a.current.port, a.previous))            # → (8080, none)
print((b.current.port, b.previous.port, len(b.stack)))   # → (81, 8080, 2)
print(b->set(**b.current->next()).current.port)          # → 82
```

- Fields of a state: `current`, `previous` (`T | none`; E0902 with `keep=0`), `stack` (newest first). Read `s.current.f`, never `s.f`.
- `s->set(f=v, …)` or `s->set(**value)`. Outside a loop it **returns** a new state (dropping it is E0904); inside a loop it queues a change and returns `()`.
- `fn commit(prev: T | none) -> T ! err` in the type checks or corrects every new value; an `err` is R1001 outside a loop and ends a loop.

## 11.2 Loops: `with` and `defer`

```valo
@state(keep=1)
def counter as
  n: int = 0

let last = with counter() as c while c.current.n < 3:
  print('n = {c.current.n}')
  c->set(n = c.current.n + 1)                  # applied at the end of the frame
  c.current.n                                  # still the old value
print(last)
```
```text
n = 0
n = 1
n = 2
2
```

`with a() as x, b()? as y while cond:` — a frame: test `while`; run the body; run deferred work; apply changes, `commit` once per changed state.

| | |
|---|---|
| `x->set(f = e)` | `e` is evaluated when applied, with `x.current` the value so far: two `x->set(n = x.current.n + 1)` add 2 |
| `defer e` | runs at the end of the frame, after the body |
| `defer(after=2.0) e` | at least 2 seconds later |
| `defer(key='k') e` | replaces a pending `defer` with the same key (with `after=`: debounce) |
| `defer(when=t) r => e` | when task `t` has ended, with its result; `key=` ignores older requests. Not with `after=` (E0908) |
| the loop ends | `while` is false (the body and its `on` blocks do **not** run in that frame: do last work, such as printing a farewell, in the frame that sets the condition), or a frame changed nothing and nothing is pending. Value: that of the last body that ran |
| an `err` | from the body, `?`, deferred work, a change or `commit` ends the loop, and the `with` evaluates to it: `let r = with …`, or let it stop the script |

More than 100 changing frames in a row without input or timer: R1002. `set` outside its loop: R1003.

## 11.3 `on` lines

`on` runs its block when a field changed in the last frame. Only directly in the `with` body (E0909), not in `if` or fns.

| | |
|---|---|
| `on s.f:` / `on s:` / `on s.f.g:` | this field / any field / a field of a record field changed (an equal value is no change) |
| `on s.a, t.b:` | both in the same frame |
| two `on` lines above one block | either |
| `on s.f if cond:` | with a guard |

In the first frame every field counts as changed, so every `on` fires (except those of server requests): the place for initial work. `defer` must stand in an `on` block or in deferred work (E0910).

```valo
@state
def pos as
  x: int = 0
  y: int = 0

with pos() as p while p.current.x < 2:
  on p.x, p.y:
    print('both')
  on p.x:
  on p.y:
    print('moved to {p.current.x}')
  on p.x if p.current.x == 0:
    defer p->set(x = 1, y = 1)
  on p.x if p.current.x == 1:
    p->set(x = 2)
```
```text
both
moved to 0
both
moved to 1
```

## 11.4 `immediate_set`

`s->immediate_set(f = e)`: a `set` for input that makes earlier work stale. The other `set`s of the frame and the deferred work ready in it are dropped; timers not yet due stay. Outside a loop E0903.

## 11.5 Sources and tasks

A source is a state that the host changes. Setting one is R1003. A loop with an open source waits for it.

| Source | Fields of `.current` |
|---|---|
| `tty::keys()?` | `key` (`'a'`, `'up'`, `'enter'`, …), `count` |
| `time::every(seconds)` | `count` |
| `http::incoming(port)?` | `request`, `message`, `closed`, `port`, `count` ([§9.10](09-standard-library.md#910-http)) |

- Each key or tick is one frame, and counts as a change even if equal (`on keys.key` fires for `up` twice). None is lost or merged.
- `tty::keys()` is an `err` without a terminal. Ctrl+C ends the program with exit code 130; with `tty::keys(ctrl_c=true)` it is the key `'ctrl-c'`.
- Long work goes into a task: `defer(when=task::spawn(() => find(q)), key='find') r => s->set(hits = r)`.

```valo check
import tty

@state
def counter as
  n: int = 0

with tty::keys()? as keys, counter() as c while keys.current.key != 'q':
  on keys.key if keys.current.key == 'up':
    c->set(n = c.current.n + 1)
  on c.n:
    print('count: {c.current.n}  (up, q)')
```

Test without a terminal: `valo --events keys.txt prog.vl` (§3.6).

## 11.6 Child loops

A `with` reached while the body of a loop runs (also in a fn it calls) is a child: it lives as long as the parent's body reaches it each frame.

- Its header is evaluated when it mounts; not reached in a frame: closed with its states and timers; reached again: fresh.
- `with f() as x key=k:` a new `k` mounts a fresh child. In a list, give each item its key.
- An `err` in a child ends the whole loop. The loop ends when the outermost ends.
- A `with` in deferred work, a change, `commit` or a `while` condition is R1003.

```valo
@state
def clock as
  t: int = 0
@state
def step as
  i: int = 0

with clock() as c while c.current.t < 2:
  if c.current.t == 0:
    with step() as s:
      on s.i if s.current.i < 2:
        s->set(i = s.current.i + 1)
      on s.i if s.current.i == 2:
        print('child done')
        c->set(t = 5)
  else: ()
```
```text
child done
```

## 11.7 Programs to read

[examples/counter.vl](../../examples/counter.vl): keys, guards, `commit`. [examples/search.vl](../../examples/search.vl): debounce, lookup in a task, `immediate_set`. [examples/stopwatch.vl](../../examples/stopwatch.vl): a child loop with a clock.
