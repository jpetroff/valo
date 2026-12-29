# 4. Values and types

All values are immutable; an operation returns a new value. Nothing converts implicitly.
Sections: 4.2 int · 4.3 float · 4.4 bool none unit · 4.5 str, text operators, regex · 4.6 list tuple dict · 4.7 comprehensions · 4.9 annotations · 4.10 equality and order · 4.11 function types.

## 4.1 Overview

| Type | Literal | Printed |
|---|---|---|
| `int` 64-bit, overflow is R0101 | `42` | `42` |
| `float` | `1.5` | `1.5`, `2000.0`, `1e100`, `inf`, `NaN` |
| `bool` | `true` | `true` |
| `none` | `none` | `none` |
| `()` unit | `()` | `()` |
| `str` Unicode | `'a'` | `a`, and `'a'` inside a collection |
| `regex` | `re'\d+'` | `re'\d+'` |
| `list<T>` | `[1, 2]` | `[1, 2]` |
| `(A, B)` = `tuple<A, B>` | `(1, 'a')`, `(1,)` | `(1, 'a')` |
| `dict<K, V>` insertion order | `{'a': 1}` | `{'a': 1}` |
| `T ! err` | `ok(1)`, `err('why')` | `ok(1)`, `err('why')` |
| `A -> R` | `x => x + 1` | `<fn f/1>` |
| record, class (§7) | `disk(used=1)` | `disk(used=1)` |

There are no sets, chars, bytes, dates or big ints. Test a type with `int::is(x)` (also `float bool str regex list tuple dict`) or `match`.

## 4.2 int

`//` and `%` floor; division by zero is R0102; `2 ** -1` on ints is R0104.

```valo
print([7 // 2, -7 // 2, -7 % 3, 7 % -3, 2 ** 10])   # → [3, -4, 2, -2, 1024]
print(7 / 2)                                    # → 3.5
print(int::parse(' 42 '))                       # → 42
print(int::parse('4.2'))                        # → none
```

## 4.3 float

- `1 + 2.0`, `1.5 * 2`, `1 == 1.0` are R0201; passing an int literal for a `float` is E0401. Convert with `float(i)`; `int(f)` truncates toward zero.
- No `abs`, `round`, `floor`, `sqrt`, `pi`: use the forms below.

```valo
let x = -7.6
print(if x < 0.0 then -x else x)                # → 7.6
print(int(7.6 + 0.5))                           # → 8
print(x // 1.0)                                 # → -8.0
print(2.0 ** 0.5)                               # → 1.4142135623730951
print(float(3) * 1.5)                           # → 4.5
print('{x:.0}')                                 # → -8
```

## 4.4 bool, none, unit

- No truthiness: `if xs:` is R0203; write `if len(xs) > 0:` or `if xs != []:`.
- `T | none` is an optional, without a wrapper. `x == none` works for every `x`. `or_else(x, d)` replaces `none` (and an `err`). There is no `?.` or `??`.
- `()` is the type and value of "nothing useful": `-> ()`.

## 4.5 str

`s[i]` is a one-character str, `s[a:b]` a slice (`b` exclusive, may exceed the end); no negative indexes (R0401). `len(s)` counts characters. Characters as a list: `s \ 1`.

| Operator | Method | Result |
|---|---|---|
| `s \ p` | `s->split(p)` | pieces between matches; with an int `n`, pieces of `n` characters |
| `xs \* sep` | `xs->join(sep)` | join a `list<str>` |
| `s \? p` | `s->matches(p)` | whether `p` is found |
| `s \?? p` | `s->find_all(p)` | all whole matches; on a list, the elements that match |
| `s \- p` | `s->remove(p)` | without the matches |
| `s \/ (p, to)` | `s->replace(p, to)` | replaced by a str, or by `f(match)` |
| `s \/ {a: b, …}` | `s->rewrite(d)` | all keys at once, longest first |

`p` is a str or a regex.

```valo
let s = 'a1, b22;c333'
print(s \ re'[,;]\s*')                          # → ['a1', 'b22', 'c333']
print(s \?? re'\d+' |> map(int::parse))         # → [1, 22, 333]
print(s \/ (re'(\w)(\d+)', '$2$1'))             # → 1a, 22b;333c
print(s \/ (re'\d+', d => '<{len(d)}>'))        # → a<1>, b<2>;c<3>
print(('k=v' \ '=')[1])                         # → v
print('k=v'->captures(re'(\w)=(\w)'))           # → ['k=v', 'k', 'v']
print(['x', 'y', 'z'][1:] \* '-')               # → y-z
print('naïve'[2] + 'abc'[:2] + '|' + '-' * 3)   # → ïab|---
```

Regexes are those of the Rust `regex` crate: linear time, no lookaround, no backreferences; flags inside: `re'(?i)err'`. `$1` and `$name` in a replacement are groups, `$$` a dollar. At run time: `regex::new(s)` → `regex ! err`. Taking text apart is often shorter with a text pattern (§6.3).

## 4.6 list, tuple, dict

```valo
let xs = [10, 20, 30]
print([xs[0], len(xs), xs[1:], xs + [40]])      # → [10, 3, [20, 30], [10, 20, 30, 40]]
print([get(xs, 9), last(xs), head([])])         # → [none, 30, none]
let p = ('nas', 22)
print(p[0] + str(p[1]))                         # → nas22
let d = {'a': 1, 'b': {'c': 2}}
print([d['a'], d.b.c, get(d, 'z'), 'a' in d])   # → [1, 2, none, true]
print(d->set('a', 5)->remove('b'))              # → {'a': 5}
print(['{kv[0]}={kv[1]}' for kv in {'x': 1, 'y': 2}->items()])   # → ['x=1', 'y=2']
```

- `xs[i]` out of range and `d[k]` for a missing key are R0401; `get` returns `none` instead.
- `d.key` is `d['key']`. Dict keys: str, int, bool or tuples of these (R0206).
- A dict is not a list (R0206): use `d->keys()`, `->values()`, `->items()`. A str is not a list either: `s \ 1`.
- `xs->append(x)` in a loop copies (quadratic); as an `@acc` accumulator in a tail call it is constant time (§5.11).
- Nested data: `get_in(x, ['a', 0], default=…)`, `set_in`, `update_in` (§9.1).

## 4.7 Comprehensions

`[e for x in xs if c for y in f(x)]` and `{k: v for x in xs}`. The loop variable is **one** name: `[p[0] for p in pairs]`. The source is a list or a value with a method `iter`. `?` inside is E0208 (see §6.5 for collecting results).

## 4.8 Functions as values

`fn`s, lambdas, partials and built-ins are values: `map(xs, int::parse)`, `{'inc': x => x + 1}`. Methods and record constructors are not: write `x => x->trim()`, `n => disk(host=n)`. Functions cannot be compared (R0205).

## 4.9 Type annotations

`int float bool str regex none () any err`, `list<T>`, `dict<K, V>`, `(A, B)`, `A | B`, `T | none`, `T ! err`, `A -> R`, `(A, B) -> R`, `() -> R`, type variables, `def` types (`shapes::disk`, `box<int>`), `state<T>`.

- Loosest to tightest: `->`, `!`, `|`: `int | none ! err` is a result of an optional int.
- Required on `fn` parameters and results and on fields; optional on `let` and lambda parameters.
- Checked strictly **at run time** (R0204), element by element for collections, nothing converted. What the compiler can already tell is an error while compiling: a literal E0401, a known type E0404.
- A plain value is never wrapped: a fn `-> T ! err` must end in `ok(…)`/`err(…)`.
- No literal types (`'a' | 'b'`), no optional fields other than a default. After `if x != none` you just use `x`.

```valo
fn mean(xs: list<float>) -> float = sum(xs) / len(xs)
print(mean([1.0, 2.0]))                         # → 1.5
let mixed: list<any> = [1, 2]
print(mean(mixed))                              # error[R0204]
```

## 4.10 Equality and order

- `==` compares values of the **same type**, deeply; `1 == 1.0` and `'1' == 1` are R0201. Only `== none` crosses types. Dicts ignore order.
- `<` and `sort`/`min`/`max` work on `int`, `float`, `str`, and types with a method `<`. **Lists, tuples and bools have no order** (R0205), so a `key=` must return one number or str.
- `sort` is stable: for several keys sort by the least important first.

```valo
let xs = [('b', 1), ('a', 2), ('a', 1)]
print(sort(xs, key=p => p[1]) |> sort(key=p => p[0]))   # → [('a', 1), ('a', 2), ('b', 1)]
```

## 4.11 Function types

A function value fits `A -> R` by its declared signature (parameters contravariant, result covariant).

```valo
fn app(f: int -> int, n: int) -> int = f(n)
print(app(x => x + 1, 3))                       # → 4
let h: int -> int = x => x * 2
print(app(h, 3))                                # → 6
let g = x => x + 1
print(app(g, 3))                                # error[R0204]
```

A lambda takes its types from where it is written: an argument, an annotated `let`, a default, a field, a result. Bound by a bare `let`, its result is unknown and fits only `any` or a type variable: **annotate the `let`**. A parameter that takes "some type" needs a type variable, not `any`: `fn app<T>(f: T -> int, x: T) -> int`.
