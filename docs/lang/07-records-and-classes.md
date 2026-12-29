# 7. Records, classes and methods

`def` stands at the top level and is visible in the whole file. No inheritance, no static methods, no mutation.
Sections: 7.1 aliases · 7.2 records · 7.3 methods · 7.4 classes · 7.5 special methods · 7.6 operators · 7.7 generic types · 7.8 unions of types · states: [11](11-states-and-loops.md).

| Form | Makes |
|---|---|
| `def id as int` | an **alias**: the same type |
| `def disk as` + indented fields (and methods) | a **record** |
| `def scores as dict<str, int>` + indented methods | a **class**: a new type around a value |

## 7.1 Aliases

May refer to itself inside a list, dict, tuple, … (bare: E0701). Calling an alias is a checked cast (R0204 if it does not fit); for `dict int float str` it also converts.

```valo
def value as none | bool | int | float | str | list<value> | dict<str, value>
def handler as int -> int
let v: value = {'a': [1, {'b': none}]}
print(v.a[1].b)                                # → none
print(handler(x => x * 2)(4))                  # → 8
let any_v: any = 'x'
print(handler(any_v))                          # error[R0204]
```

### Calling an alias

As above. One value, by position (E0205, E0424). An alias is no function value: write `x => id(x)`.

## 7.2 Records

```valo
def disk as
  host: str
  mount: str = '/'                             # a default may use the fields above
  used: int

let d = disk(host='nas', used=91)              # always by name, any order
print(d)                                       # → disk(host='nas', mount='/', used=91)
print(disk(**d, used=95).used)                 # → 95
print(d == disk(**d))                          # → true
print(map(['a', 'b'], h => disk(host=h, used=0))->len())   # → 2
```

- Wrong, missing or positional fields: E0704; wrong types: R0204 or E0401/E0404. `**r` comes first and must be of the same record type.
- `.field` reads (E0703 if unknown). The constructor is not a value (E0704): use a lambda.
- A field's type may be the record itself: `next: node | none = none`, `kids: list<node> = []`.

## 7.3 Methods

`fn` lines in a `def`. `self` is not declared (E0702). Call with `->`; `.` is only for fields.

```valo
def task as
  name: str
  done: bool = false
  fn finish() -> task = task(**self, done=true)
  fn label(mark: str = 'x') -> str = '[{if self.done then mark else ' '}] {self.name}'

let t = task(name='ship')
print(t->finish()->label(mark='v'))            # → [v] ship
print(map([t], x => x->label()))               # → ['[ ] ship']
```

A method must be called (as a value: `x => x->label()`). `@acc`, clauses, defaults and `<T>` work as in any fn; overloads do not.

### Known types

If the compiler knows the type before `->`, wrong names and arguments are errors while compiling (E0703). If not (an unannotated lambda parameter, `any`), the method is looked up at run time (R0211) and **keyword arguments are E0422**: annotate, `(t: task) => t->label(mark='v')`.

## 7.4 Classes: a type around a value

```valo
def scores as dict<str, int>
  fn best() -> int = max(self->values())
  fn only(names: list<str>) -> scores = scores({k: self[k] for k in self->keys() if k in names})

let s = scores({'ann': 3, 'bob': 5})
print(s)                                       # → scores({'ann': 3, 'bob': 5})
print((s->best(), s.ann, s['bob'], len(s), 'bob' in s))   # → (5, 3, 5, 2, true)
print(s->only(['bob']))                        # → scores({'bob': 5})
```

Indexes, `.key`, `in`, built-in functions and methods reach the wrapped value and return **plain** values (wrap again yourself). Operators and `<` do not. A `scores` is not accepted as a `dict<str, int>`. Unlike a record's, the constructor is a function value: `map(ds, scores)`.

## 7.5 Special methods

Defined in a type, called by the language. The shape must fit (E0705).

| Method | Called by |
|---|---|
| `fn str() -> str` | `print`, `str(x)`, `'{x}'`, also inside collections (not in error messages) |
| `fn len() -> int` | `len(x)` |
| `fn iter() -> list<T>` | comprehensions, `map filter reduce flat_map each dict sort min max head last`; and `len`, `in` if not defined. Results are plain lists |
| `fn contains(x: T) -> bool` | `x in v` |
| `fn [](k: K) -> V` | `v[k]` |
| `fn slice(a: int \| none, b: int \| none) -> …` | `v[a:b]` |
| `fn get(k: K) -> V \| none` | `get(v, k)` |
| `fn int() -> int`, `fn float() -> float` | `int(v)`, `float(v)` |
| `fn head()`, `fn last()` | `head(v)`, `last(v)` |
| `fn json() -> any` | `json::encode(x)` |
| `fn +(other: T) -> U`, `- * / // % **`; `fn -() -> U` | operators, §7.6 |
| `fn <(other: T) -> bool`, `fn <=(…) -> bool` | `< > <= >=`, `sort min max` |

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
print(p)                                       # → road (2 songs)
print((len(p), p[1], 'anthem' in p, sort(p)))  # → (2, 'anthem', true, ['anthem', 'b-side'])
print(json::encode([p]))                       # → [{"name":"road","songs":["b-side","anthem"]}]
```

`'{self}'` inside `fn str()` recurses for ever (R0301). Special methods nest at most 200 deep, so deep trees need an iterative `str`.

## 7.6 Operator methods

The **left** operand's method is called: `v * 2.0` works, `2.0 * v` is R0201. `a > b` is `b < a`. `==` cannot be defined; it compares fields. Not inherited from a wrapped value.

```valo
def vec as
  x: float
  y: float
  fn +(o: vec) -> vec = vec(x=self.x + o.x, y=self.y + o.y)
  fn *(k: float) -> vec = vec(x=self.x * k, y=self.y * k)
  fn -() -> vec = self * -1.0
  fn <(o: vec) -> bool = self->norm2() < o->norm2()
  fn norm2() -> float = self.x * self.x + self.y * self.y

let v = vec(x=1.0, y=2.0)
print(v + v * 2.0)                             # → vec(x=3.0, y=6.0)
print(max([v, v * 3.0, -v]))                   # → vec(x=3.0, y=6.0)
```

## 7.7 Generic types

```valo
def box<T> as
  value: T
  fn map<U>(f: T -> U) -> box<U> = box(value=f(self.value))
def stack<T> as list<T>
  fn push(x: T) -> stack<T> = stack(self->append(x))

let b: box<int> = box(value=20)
print(b->map(x => x + 1).value)                # → 21
print(stack([])->push('a'))                    # → stack(['a'])
```

In types write the arguments (`box<int>`; `box` alone is E0403), in constructors none. `T` is not checked at run time for records and classes; for aliases it is.

## 7.8 Types in patterns and overloads

There are no enums: a sum type is an alias of a union of records, taken apart by `match` on the type. A case without data is a record with no required field, or a str.

```valo
def num as
  v: float
def bin as
  op: str
  l: expr
  r: expr
def expr as num | bin

fn eval(e: expr) -> float ! err
  match e:
    n: num ~> ok(n.v)
    b: bin ~>
      let l = eval(b.l)?
      let r = eval(b.r)?
      match b.op:
        '+' ~> ok(l + r)
        '/' if r == 0.0 ~> err('division by zero')
        '/' ~> ok(l / r)
        op ~> err('unknown operator {op}')

print(eval(bin(op='+', l=num(v=1.0), r=bin(op='/', l=num(v=1.0), r=num(v=4.0)))))   # → ok(1.25)
print(eval(bin(op='/', l=num(v=1.0), r=num(v=0.0))))   # → err('division by zero')
```

`match` is not checked for missing cases (R0210 at run time).
