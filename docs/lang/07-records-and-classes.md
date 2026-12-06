# 7. Records, classes and methods

`def` gives a type a name. It makes one of three things: an **alias** (another name
for an existing type), a **record** (a new type with named fields), or a **class**
(a new type that wraps a value and has methods). Records and classes may have
**methods**, some of which the language itself calls (**special methods**), and may
take **type variables**. There is no inheritance and no mutation: methods that
"change" a value return a new one.

## Contents

1. [Aliases](#71-aliases)
2. [Records](#72-records)
3. [Methods](#73-methods)
4. [Classes: a type around a value](#74-classes-a-type-around-a-value)
5. [Special methods](#75-special-methods)
6. [Operator methods](#76-operator-methods)
7. [Generic types](#77-generic-types)
8. [Types in patterns and overloads](#78-types-in-patterns-and-overloads)
9. [State values: `@state`](#79-state-values-state)
10. [Loops: `with` and `defer`](#710-loops-with-and-defer)

A `def` stands at the top level of a file (E0101 inside a block) and is visible in
the whole file. Types are exported from a module with `pub def`
([§8.3](08-modules-and-libraries.md#83-pub-and-what-a-module-exports)).

---

## 7.1 Aliases

`def name as T`, on one line, makes `name` another name for the type `T`. It is not a
new type: values of `T` are values of `name`.

```valo
def maybe_int as int | none
def pair as (str, int)
fn size(p: pair) -> maybe_int = if p[1] > 0 then p[1] else none
print(size(('a', 3)))               # → 3
print(size(('b', 0)))               # → none
```

An alias may contain itself inside a list, dict, tuple, result, function or record,
which describes nested data; bare, it is E0701:

```valo
def value as none | bool | int | float | str | list<value> | dict<str, value>
let v: value = {'a': [1, {'b': none}]}
print(v.a[1].b)                     # → none
let w: value = {'a': [1, print]}    # error[R0204]: binding w: expected value, but element ['a'][1] is function (<native print/2>)
```

---

## 7.2 Records

Indented fields below `def name as` make a **record**: a new type, with a
constructor of the same name.

```valo
def disk as
  host: str
  mount: str = '/'
  used: int

let d = disk(host='nas', used=91)
print(d)                            # → disk(host='nas', mount='/', used=91)
print(d.used)                       # → 91
print(disk(**d, used=95))           # → disk(host='nas', mount='/', used=95)
print(d == disk(**d))               # → true
```

- Fields are passed **by name**, in any order; fields with a default may be left
  out. A default may use the fields above it. A wrong, missing or positional field
  is found at compile time (E0704).
- `**d` takes the fields of another record of the same type; it comes first, and the
  fields after it replace those of `d`. This is how a record is "updated".
- Fields are checked against their types when a record is made (R0204). After that,
  checking a value against the record type is a single comparison.
- `r.field` reads a field; an unknown one is E0703 when the type is known at compile
  time, else R0401.
- Records are immutable. `==` compares two records of one type field by field; two
  different types cannot be compared, even with the same fields.
- A constructor is not a value: write `map(names, n => disk(host=n, used=0))`.
- `##` lines above a field document it.

---

## 7.3 Methods

`fn` lines in a `def` are **methods**. `->` calls them; inside, `self` is the value
before the arrow. It is not declared and not an argument (E0702).

```valo
def task as
  name: str
  done: bool = false
  fn finish() -> task = task(**self, done=true)
  fn label(mark: str = 'x') -> str =
    if self.done then '[{mark}] {self.name}' else '[ ] {self.name}'

let t = task(name='ship')
print(t->label())                   # → [ ] ship
print(t->finish()->label(mark='v')) # → [v] ship
print([t, t->finish()] |> map(x => x->label()))   # → ['[ ] ship', '[x] ship']
```

- `.` reads data, `->` calls methods; a field and a method may share a name.
- A method must be called. For a function value write `x => x->label()`, or a
  partial: `t->label(_)`. Pipes and `_` see only the declared arguments:
  `k |> data->get()` is `data->get(k)`.
- Methods have defaults, decorators (`@acc`, `@tail`), clauses and type variables
  like any `fn`.
- There are no static methods (use a `fn` next to the type), no inheritance, and no
  overloads inside a type.

### Known types

If the compiler knows the type of the value before `->`, the method is found at
compile time: a misspelled method or field is E0703, and the arguments are checked.
Otherwise it is found when the call runs (R0211 if there is none), and keyword
arguments are not possible (E0422).

The type is known from annotations, literals, constructors, declared results, `?`,
fields, indexes, and `n: T` in a `match`. Parameters of lambdas are unknown unless
they are annotated. The same knowledge finds arguments that can never fit (E0404):

```valo
def task as
  name: str
  fn label() -> str = '[ ] {self.name}'

let t = task(name='ship')
print(t->lable())                   # error[E0703]: task has no method `lable`
```

---

## 7.4 Classes: a type around a value

With methods below it, `def name as T` is not an alias but a **class**: a new type
that wraps a value of type `T`. Its constructor takes that value.

```valo
def scores as dict<str, int>
  fn best() -> int = reduce(self->values(), 0, (a, b) => if a > b then a else b)
  fn only(names: list<str>) -> scores = scores({k: self[k] for k in self->keys() if k in names})

let s = scores({'ann': 3, 'bob': 5})
print(s)                            # → scores({'ann': 3, 'bob': 5})
print(s->best())                    # → 5
print(s.ann + s['bob'] + len(s))    # → 10
print('bob' in s)                   # → true
print(s->only(['bob']))             # → scores({'bob': 5})
```

- Indexes, `.key`, `in` and the built-in functions for lists, dicts and strs go to
  the wrapped value, and return plain values. Operators and `<` do not.
- The wrapped value's methods are available too (`self->values()` above); the
  class's own methods come first.
- A class is a distinct type: a `scores` is not accepted as a `dict<str, int>`, and
  `match` tells them apart.
- A class over a record or another class also has its fields and methods.
- Unlike a record constructor, the constructor of a class is a function value:
  `map([{'ann': 1}, {}], scores)` wraps every dict.

---

## 7.5 Special methods

Some methods are also called by the language: the built-in function of the same name
calls them, or an operator does. Calling one yourself (`v->len()`) is the same thing.
This is how a type of your own works with `print`, `len`, `for`, `in`, `x[i]`, the
list functions and `json::encode`.

| Method                        | Called by                                           |
|-------------------------------|-----------------------------------------------------|
| `fn str() -> str`             | `print(x)`, `str(x)`, `'{x}'`, also inside a list, dict, … |
| `fn len() -> int`             | `len(x)`                                            |
| `fn iter() -> list<T>`        | `[… for x in v]`, `map` `filter` `reduce` `flat_map` `each` `dict`, `sort` `min` `max` `head` `last`; and `len`, `in` when there is no `len`, `contains` |
| `fn contains(x: T) -> bool`   | `x in v`, `x not in v`                              |
| `fn [](k: K) -> V`            | `v[k]`                                              |
| `fn slice(a: int \| none, b: int \| none) -> …` | `v[a:b]` (an open end is `none`) |
| `fn get(k: K) -> V \| none`   | `get(v, k)`                                         |
| `fn int() -> int`, `fn float() -> float` | `int(v)`, `float(v)`                     |
| `fn head()`, `fn last()`      | `head(v)`, `last(v)`                                |
| `fn json() -> any`            | `json::encode(x)`, also inside a list, dict, …; must return a JSON value |
| `fn +(other: T) -> U`, `-` `*` `/` `//` `%` `**` | `x + other`, … ([§7.6](#76-operator-methods)) |
| `fn -() -> U`                 | `-x`                                                |
| `fn <(other: T) -> bool`, `fn <=(other: T) -> bool` | `x < other`, `other > x`, `x <= other`, `other >= x`; `sort`, `min`, `max` |

```valo
import json

def playlist as
  name: str
  songs: list<str>
  fn iter() -> list<str> = self.songs
  fn [](i: int) -> str = self.songs[i]
  fn str() -> str = '{self.name} ({len(self.songs)} songs)'
  fn json() -> any = {'name': self.name, 'songs': self.songs}

let p = playlist(name='road', songs=['b-side', 'anthem'])
print(p)                                # → road (2 songs)
print((len(p), p[1], 'anthem' in p))    # → (2, 'anthem', true)
print([s->upper() for s in p])          # → ['B-SIDE', 'ANTHEM']
print(sort(p))                          # → ['anthem', 'b-side']
print(json::encode([p]))                # → [{"name":"road","songs":["b-side","anthem"]}]
```

- A method with one of these names must fit: take those arguments (more with a
  default are fine) and, where the table says, return that type. Otherwise it is
  E0705; give it another name if it means something else.
- `iter` stands in for the others: a type with only `iter` can be counted with `len`,
  searched with `in` and gone through by every list function. Their results are plain
  lists: `map(v, f)` is a list, whatever `v` is.
- The type's own method comes first; without one, a class uses what it wraps, so a
  class over a list needs none of them.
- A result of the wrong type is R0206 when the method runs. Error messages do not call
  `str`; they show the fields.
- Inside `fn str()`, `'{self}'` calls `str` again, without end (R0301); so does
  `int(self)` inside `fn int()`. Show the fields instead.
- Special methods and operators may call each other at most 200 deep (R0301).

---

## 7.6 Operator methods

A method may be named after an operator: `+ - * / // % **` with one parameter,
`fn -()` without one (negation), and `<`, `<=` with one parameter that return a
bool. The operator calls the method of its **left** operand; `a > b` is `b < a`,
and `a >= b` is `b <= a`.

```valo
def vec as
  xs: list<float>
  fn +(other: vec) -> vec = vec(xs=[self.xs[i] + other.xs[i] for i in range(len(self.xs))])
  fn -() -> vec = vec(xs=[-x for x in self.xs])
  fn *(k: float) -> vec = vec(xs=[x * k for x in self.xs])
  fn <(other: vec) -> bool = self->norm2() < other->norm2()
  fn norm2() -> float = reduce(self.xs, 0.0, (a, x) => a + x * x)
  fn iter() -> list<float> = self.xs
  fn str() -> str = '<{[str(x) for x in self.xs] \* ' '}>'

let v = vec(xs=[1.0, 2.0])
print(v + v * 2.0)                  # → <3.0 6.0>
print(-v)                           # → <-1.0 -2.0>
print(v * 3.0 > v)                  # → true
print(max([v, v * 3.0, -v]))        # → <3.0 6.0>
print(2.0 * v)                      # error[R0201]: unsupported operand types for `*`: float (2.0) and vec(xs=[1.0, 2.0])
```

- `2.0 * v` asks the float, which knows no vectors: there are no "reflected"
  operators. Write the operand of your type on the left.
- `==` and `!=` always compare the fields; they cannot be defined.
- An operator method is not found through a wrapped value: a class over a list does
  not get `+` from the list.
- The text operators (`\`, `\*`, …) cannot be defined by a type.

---

## 7.7 Generic types

A `def` may declare type variables, like a `fn`. Its fields, the type it wraps and its
methods use them; a method may add its own.

```valo
def box<T> as
  value: T
  fn map<U>(f: T -> U) -> box<U> = box(value=f(self.value))
def stack<T> as list<T>
  fn push(x: T) -> stack<T> = stack(self->append(x))
def pair<A, B> as (A, B)

let b: box<int> = box(value=20)
print(b->map(x => x + 1).value)     # → 21
let s: stack<str> = stack([])->push('a')
print((s, len(s)))                  # → (stack(['a']), 1)
let p: pair<int, str> = (1, 'one')
print(p[1])                         # → one
```

- Where the type is used it takes its arguments: `box<int>`, also `shapes::box<int>`
  from a module. `box` alone, or with the wrong number of arguments, is E0403. A
  constructor takes none: `box(value=20)`.
- The arguments of a record or class are not checked when the program runs: a
  `box<int>` is checked to be a `box`, and its field `value` (of type `T`) accepts
  anything, as a type variable of a `fn` does. An alias puts its arguments in:
  `pair<int, str>` is checked as `(int, str)`.
- A type variable declared twice, also by a method, is E0207.

---

## 7.8 Types in patterns and overloads

A record or class type is a type test in `match`, and tells the versions of an
overload apart:

```valo
def circle as
  r: float
def rect as
  w: float
  h: float
def shape as circle | rect

fn area(s: circle) -> float = 3.0 * s.r ** 2.0
overload fn area(s: rect) -> float = s.w * s.h

fn describe(s: shape) -> str
  match s:
    c: circle ~> 'circle of {c.r}'
    r: rect ~> 'rect {r.w} × {r.h}'

print(area(rect(w=2.0, h=3.0)))     # → 6.0
print(describe(circle(r=1.5)))      # → circle of 1.5
print(map([circle(r=1.0), rect(w=1.0, h=2.0)], area))   # → [3.0, 2.0]
```

`def shape as circle | rect` is an alias for a union of two record types. Tagged
unions with variants declared inside one `def` are planned
([§1.12](01-core-syntax.md#112-reserved-syntax)).

## 7.9 State values: `@state`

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
([§7.10](#710-loops-with-and-defer)).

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

## 7.10 Loops: `with` and `defer`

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

**Child loops.** A `with` reached while the body of a loop runs, also in a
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

**`on`.** An `on` line runs its block when fields of the states changed in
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
| frame 0 | every field counts as changed: every `on` fires (use a guard on `s.previous` to skip it) |

**`immediate_set`.** `s->immediate_set(f = e)` is a `set` that makes the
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

**Sources.** A source is a state that the host changes, not the program
(S38 §3.8): `tty::keys()` (fields `key`, `count`) and `time::every(s)`
(`count`). A loop with an open source waits for it; it ends when its
`while` says so, or when the input has ended and nothing else is waiting.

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
| pulses | each key or tick changes every field of its source, even to an equal value: two `up`s are two changes |
| one per frame | keys and ticks are never merged: each is applied in its own frame, last in the apply step. One that comes while the loop is busy waits for the next frame |
| `set` on a source | R1003 |
| keys | the loop holds the terminal in raw mode while it runs; `tty::keys()` is an err without a terminal |
| long work | goes to a task: `defer(when=task::spawn(() => find(q)), key='find') r => s->set(hits = r)`. Its result is never dropped by `immediate_set` |

`on` stands directly in the body of a `with` (E0909) and names fields of its
states (E0911). `defer` stands in an `on` block or in deferred work, not
directly in the body, which would defer the work again every frame (E0910).

