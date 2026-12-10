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
9. [State values: `@state`](#79-state-values-state) (in chapter 11)
10. [Loops: `with` and `defer`](#710-loops-with-and-defer) (in chapter 11)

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

### Calling an alias

An alias can be called: the result is checked against the alias when the call runs
(R0204), and the compiler knows it is one, for later checks and `->` methods.

- An alias of `dict`, `int`, `float` or `str` (also through another alias) calls that
  built-in with the same arguments, which are checked as for the built-in.
- Any other alias takes exactly one value, by position, and returns it unchanged: a
  **checked cast**. A lambda passed to it takes its types from the alias, as with an
  annotation. Other arguments are E0205 or E0424.

```valo
def arg_struct as dict<str, bool>
def num as int | float
def handler as int -> int
let a = arg_struct([('one', true), ('--two', false)])
print(a)                            # → {'one': true, '--two': false}
print(num(2.5))                     # → 2.5
print(handler(x => x * 2)(4))       # → 8
print(arg_struct([(k, true) for k in ['a', 'b']])->keys())   # → ['a', 'b']
let values: list<any> = [1, 'x']
print(num(values[1]))               # error[R0204]: value of num(…): expected num, got str ('x')
```

- `module::alias(x)` and an imported `alias(x)` work the same way. A type variable
  of a generic alias (`def items<T> as list<T>`) accepts any value here.
- A value of the same name comes first: with `fn size(…)` next to `def size as int`,
  `size(x)` calls the fn.
- Without a call, an alias is not a value (E0201): write `x => num(x)` for a
  function.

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

A record or class with `@state(keep=N)` above its `def` makes states: values that
remember what they were. They are described in
[chapter 11](11-states-and-loops.md#111-state-values-state).

---

## 7.10 Loops: `with` and `defer`

Loops over states (`with`, `on`, `defer`, `immediate_set`, sources, child loops)
have their own [chapter 11](11-states-and-loops.md).
