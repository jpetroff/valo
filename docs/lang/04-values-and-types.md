# 4. Values and types

Every value in valo is **immutable**: a list, a dict or a record never changes after
it is made; operations return new values. This chapter describes the built-in types,
how they print and compare, and how type annotations are checked. Types you define
yourself are the subject of [chapter 7](07-records-and-classes.md); the functions and
methods of each type are listed in [chapter 9](09-standard-library.md).

## Contents

1. [Overview](#41-overview)
2. [int](#42-int)
3. [float](#43-float)
4. [bool, none and unit](#44-bool-none-and-unit)
5. [str](#45-str)
6. [list, tuple and dict](#46-list-tuple-and-dict)
7. [Comprehensions](#47-comprehensions)
8. [Functions as values](#48-functions-as-values)
9. [Type annotations](#49-type-annotations)
10. [Equality and order](#410-equality-and-order)
11. [Function types](#411-function-types)

---

## 4.1 Overview

| Type | Values | Literal | `print` shows |
|------|--------|---------|---------------|
| `int` | 64-bit signed integers | `42`, `0xff` | `42` |
| `float` | 64-bit IEEE 754 numbers | `1.5`, `2e3` | `1.5`, `2000.0`, `1e100`, `inf`, `NaN` |
| `bool` | `true`, `false` | `true` | `true` |
| `none` | the value `none` | `none` | `none` |
| `()` | the unit value | `()` | `()` |
| `str` | Unicode text | `'text'` | `text` (quoted inside collections: `'text'`) |
| `regex` | a compiled regular expression | `re'\d+'` | `re'\d+'` |
| `list<T>` | a sequence of values | `[1, 2]` | `[1, 2]` |
| `tuple<A, B>`, `(A, B)` | a fixed number of values | `(1, 'a')` | `(1, 'a')` |
| `dict<K, V>` | keys and values, in insertion order | `{'a': 1}` | `{'a': 1}` |
| `T ! err` | a result: `ok(v)` or `err(e)` | `ok(1)` | `ok(1)`, `err('bad')` |
| `A -> R` | a function | `x => x + 1` | `<fn f/2>`, `<native print/2>` |
| a `def` type | a record or class ([chapter 7](07-records-and-classes.md)) | `disk(used=1)` | `disk(used=1)` |

`str(x)` gives the text that `print(x)` shows. Inside a list, tuple, dict or
record, strs are quoted, so that `['1']` and `[1]` look different:

```valo
print([1, 'a', none, (1.5, true), {'k': ['x']}])   # → [1, 'a', none, (1.5, true), {'k': ['x']}]
print(str(['a']) + '!')                           # → ['a']!
print('{ok('x')} {err(404)}')                     # → ok('x') err(404)
```

There is no implicit conversion between types: `1 + 2.0`, `'n = ' + 3` and `if 1:`
are runtime errors.

---

## 4.2 int

An `int` is a 64-bit signed integer, from `-9223372036854775808` to
`9223372036854775807`. Overflow is an error (R0101), never a silent wrap.

| Operator | Meaning                         | Example          | Result |
|----------|---------------------------------|------------------|--------|
| `+  -  *` | addition, subtraction, multiplication | `7 * 2`  | `14`   |
| `/`      | **true division, always a float** | `7 / 2`        | `3.5`  |
| `//`     | floor division                  | `-7 // 2`        | `-4`   |
| `%`      | floor modulo (sign of the divisor) | `-7 % 3`      | `2`    |
| `**`     | power, right-associative        | `2 ** 10`        | `1024` |
| unary `-` | negation                       | `-x`             |        |

```valo
print(7 / 2)                # → 3.5
print(-7 // 2)              # → -4
print(-7 % 3)               # → 2
print(7 % -3)               # → -2
print(2 ** 62)              # → 4611686018427387904
print(2 ** 63)              # error[R0101]: integer overflow: 2 ** 63
```

Division or modulo by zero (R0102) and an int power with a negative exponent
(R0104) are runtime errors too.

---

## 4.3 float

A `float` is a 64-bit IEEE 754 number. It prints with at least one digit after the
point, or in exponent form when it is very large or small:

```valo
print(2.0 ** 0.5)           # → 1.4142135623730951
print(0.1 + 0.2)            # → 0.30000000000000004
print(7.0 // 2.0)           # → 3.0
print(-7.5 % 2.0)           # → 0.5
print(1e15 + 0.5)           # → 1000000000000000.5
print(1e100)                # → 1e100
print(float::parse('inf'))  # → inf
```

`int` and `float` **never mix**: `1 + 2.0` and `0.1 * 3` are runtime errors (R0201),
and so is `1 == 1.0`. The one exception is `/`, whose result is always a float.
Convert explicitly:

| Conversion | Result |
|------------|--------|
| `float(i)` | the int as a float |
| `int(f)` | the float truncated toward zero; R0103 for `inf`, `NaN` and values beyond the `int` range |
| `int::parse(s)`, `float::parse(s)` | the number written in a str (whitespace around it is ignored), or `none` |
| `str(x)`, `'{x}'` | the number as text; formats such as `'{x:.2}'` round it ([§1.7](01-core-syntax.md#format-specifications)) |

```valo
print(int(2.9))             # → 2
print(int(-2.9))            # → -2
print(float(3) / 2.0)       # → 1.5
print(int::parse(' 42 '))   # → 42
print(int::parse('4.2'))    # → none
print(float::parse('3'))    # → 3.0
```

Division by zero is an error for floats too (R0102). There is no `abs`, `round` or
math library yet; write `if x < 0 then -x else x`, or use a format.

---

## 4.4 bool, none and unit

`true` and `false` are the values of type `bool`. Conditions (`if`, `assert`,
guards) and the operands of `and`, `or` and `not` must be bools: there is no
"truthiness", and `if 1:` is a runtime error (R0203). `and` and `or`
short-circuit.

```valo
let x = 5
print(x > 0 and x < 10)     # → true
print(not x == 5)           # → false
print(false or true)        # → true
```

`none` stands for "no value". A value annotated `T | none` is a `T` or `none`,
without a wrapper. Functions that may find nothing return it: `int::parse`, `get`,
`head`. Test it with `==` or a `match`, and replace it with `or_else`:

```valo
let n = int::parse('forty-two')
print(n)                    # → none
print(n == none)            # → true
print(or_else(n, 0))        # → 0
```

`()` is the **unit** value and type: the result of `print`, `each` and `assert`,
which have nothing to return. A function that is called for its effect declares
`-> ()`.

---

## 4.5 str

A `str` is a sequence of Unicode characters (scalar values). Literals, escapes,
interpolation and formats are described in [§1.7](01-core-syntax.md#17-string-literals).

### Characters and slices

`s[i]` is the character at index `i`, as a str of one character. `s[a:b]` is the
part from index `a` up to `b` (exclusive); either bound may be left out, and a bound
after the end counts as the end.

```valo
let s = 'naïve'
print(len(s))                           # → 5
print(s[2])                             # → ï
print(s[1:4] + '|' + s[:2] + '|' + s[3:])    # → aïv|na|ve
print('abc'[2:1] == '')                 # → true
```

Indexes start at 0. A negative index, and an index outside the string, is R0401;
`get` and `head`/`last` return `none` instead. Finding a character takes time in
proportion to its index, unless the string is ASCII.

### Joining and repeating

`+` joins two strs. Mixing a str with another type is R0201; use interpolation or
`str(x)`. `s * n` repeats a str (and a list) `n` times; zero and negative numbers
give an empty one, so padding needs no test.

```valo
let n = 3
print('n = ' + str(n))                  # → n = 3
print('n = {n}')                        # → n = 3
print('| ' + '-' * 5)                   # → | -----
print('ab' + '.' * (5 - len('ab')))     # → ab...
```

A result of more than 1 GiB (or of more than 67 million list elements) is R0105.

### Comparing

Strs compare with `==` and order with `<`, character by character (by Unicode code
point, so `'B' < 'a'`). `x in s` tests for a substring.

```valo
print('apple' < 'banana')               # → true
print('B' < 'a')                        # → true
print('disk' in 'disk full')            # → true
```

### Methods

Methods are called with `->`. The most used ones:

```valo
let line = '  Disk /dev/sda1 is FULL  '
print(line->trim())                     # → Disk /dev/sda1 is FULL
print(line->trim()->lower())            # → disk /dev/sda1 is full
print(line->words())                    # → ['Disk', '/dev/sda1', 'is', 'FULL']
print('a\nb\r\nc'->lines())             # → ['a', 'b', 'c']
print('main.vl'->ends_with('.vl'))      # → true
```

The full list (`trim lines words upper lower starts_with ends_with split contains
matches find_all remove replace rewrite captures slice len`) is in
[§9.3](09-standard-library.md#93-methods-of-str).

### Text operators

The operators that start with `\` work on text. Each is also a method.

| Operator        | Method          | Result                                                      |
|-----------------|-----------------|-------------------------------------------------------------|
| `s \ p`         | `s->split(p)`   | the pieces between the matches of `p`; for an int `n`, pieces of `n` characters |
| `xs \* sep`     | `xs->join(sep)` | the strs of `xs` with `sep` between them; a list of separators is used in turn |
| `s \? p`        | `s->matches(p)` | whether `p` is found, in a str or in any str of a list      |
| `s \?? p`       | `s->find_all(p)`| all matches in a str, or the strs of a list in which `p` is found |
| `s \- p`        | `s->remove(p)`  | `s` without the matches of `p`                              |
| `s \/ (p, to)`  | `s->replace(p, to)` | the matches replaced by a str, or by what a function makes of each |
| `s \/ {p: to, …}` | `s->rewrite(d)` | every key replaced by its value, in one pass; the longest key wins |

A pattern `p` is a str or a regex (below).

```valo
print('a,b' \ ',' \* ';')                # → a;b
print('abcdef' \ 4)                      # → ['abcd', 'ef']
let xs = ['one', 'two', '2']
print('[' + xs \* ', ' + ']')            # → [one, two, 2]
print(xs \* ['~', ' '])                  # → one~two 2
print(xs \?? 'o')                        # → ['one', 'two']
print('lib.vl' \- '.vl' + '.txt')        # → lib.txt
print('cat dog' \/ {'cat': 'dog', 'dog': 'cat'})   # → dog cat
print('a b' \ ' ' |> map(x => x->upper()))         # → ['A', 'B']
```

- They bind like `*`, but `\?` like `in`: `not s \? p` is `not (s \? p)`, and it
  does not chain. `(a + b) \ ' '` needs its parentheses.
- To index a result, put it in parentheses: `(s \ ',')[0]`. `s \ ','[0]` would
  index the literal and is E0101.
- A `\` at the end of a line does not continue it; use brackets, or start the next
  line with `|>`.

### Regular expressions

`re'…'` is a regex of type `regex`, checked when the program is compiled (E0011).
The syntax is that of the Rust `regex` crate: searches take time in proportion to
the text; there are no backreferences and no lookaround. Flags go inside:
`re'(?i)error'`. `regex::new(s)` makes one at run time and returns `regex ! err`.

```valo
let text = 'a1, b22;c333'
print(text \ re'[,;]\s*')                     # → ['a1', 'b22', 'c333']
print(text \?? re'\d+' |> map(int::parse))    # → [1, 22, 333]
print(text \? re'(?i)^A')                     # → true
print('x=1' \/ (re'(\w)=(\w)', '$2=$1'))      # → 1=x
print('a1b2' \/ (re'\d', d => '<{d}>'))       # → a<1>b<2>
print('k=v'->captures(re'(\w)=(\w)'))         # → ['k=v', 'k', 'v']
print(regex::new('[a-'))                      # → err('invalid regex: unclosed character class')
```

In a str that replaces the match of a regex, `$1` and `$name` are groups and `$$` is
a `$`; `${name}` needs a raw string, as `'{name}'` would interpolate. A group that
does not exist is R0206. `\??` gives whole matches, whatever groups there are.
A regex is also a [pattern of `match`](06-control-flow-and-errors.md#text-patterns).

---

## 4.6 list, tuple and dict

### Lists

A list holds any number of values, usually of one type.

```valo
let xs = [10, 20, 30]
let grid = [
  [1, 2],
  [3, 4],
]
print(xs[0] + grid[1][0])           # → 13
print(xs + [40])                    # → [10, 20, 30, 40]
print(xs[1:])                       # → [20, 30]
print(xs->append(40)->reverse())    # → [40, 30, 20, 10]
print([0] * 3)                      # → [0, 0, 0]
print(len(xs), end=' ')
print(20 in xs)                     # → 3 true
```

- `xs[i]` needs `0 <= i < len(xs)`; anything else is R0401, which names the access
  path: `grid[1][5]: index out of range (len 2)`. There are no negative indexes;
  `get(xs, i)` and `last(xs)` return `none` instead of failing.
- `xs[a:b]` is a new list from index `a` up to `b`, as for strs.
- `+` joins two lists, `==` compares element by element; lists cannot be ordered
  with `<`.
- Lists are values: `xs->append(x)` returns a new list and leaves `xs` as it was.
  Appending copies the list, so a list built one element at a time takes time in
  proportion to the square of its length; build it with a comprehension or `map`
  instead, or with an [accumulator](05-bindings-and-functions.md#511-accumulators-acc-and-checked-tail-calls-tail).

The list functions take the list first, so they read well in a pipe
([§9.1](09-standard-library.md#91-the-prelude)):

```valo
let total = range(1, 11)
  |> filter(x => x % 2 == 0)
  |> map(x => x ** 2)
  |> reduce(0, (acc, x) => acc + x)
print(total)                                       # → 220
print(sort([3, 1, 2]), end=' ')
print(max(['pi', 'nas'], key=len))                 # → [1, 2, 3] nas
```

### Tuples

A tuple holds a fixed number of values, usually of different types. The comma makes
the tuple: `(1)` is just `1`, and a tuple of one is `(1,)`.

```valo
let pair = ('nas', 22)
print(pair[0])                      # → nas
print(len(pair))                    # → 2
print((1,))                         # → (1,)
fn swap<A, B>(p: (A, B)) -> (B, A) = (p[1], p[0])
print(swap(pair))                   # → (22, 'nas')
```

Tuples are indexed like lists and compare element by element; `+` does not join
them, and they cannot be taken apart in a `let` or a pattern yet. `(a, b) => …` is
a lambda with two parameters, not one with a tuple.

### Dicts

A dict maps keys to values and keeps the order in which its keys were added.

```valo
let cfg = {
  'name': 'nas',
  'server': {'port': 22, 'tags': ['a', 'b']},
}
print(cfg['name'])                  # → nas
print(cfg.server.port)              # → 22
print(get(cfg, 'user'))             # → none
print('name' in cfg)                # → true
print(cfg->keys())                  # → ['name', 'server']
print({1: 'one', (0, 1): 'cell'})   # → {1: 'one', (0, 1): 'cell'}
print({'a': 1, 'b': 2} == {'b': 2, 'a': 1})   # → true
```

- Keys and values are expressions: `{host: 1}` uses the value of `host` as the key.
  A key is a str, int, bool, or a tuple of these; anything else is R0206.
- If a key is written twice, the last value wins. `==` ignores the order.
- `d.key` is short for `d['key']`, for keys that look like names (keywords
  included). A `.` only reads data; methods are called with `->`.
- `x in d` tests for a key. A missing key is R0401, with a suggestion for a typo:
  `cfg.server.prot: missing key 'prot'`, `help: did you mean 'port'?`. Use
  `get(d, key)` to receive `none` instead.
- To go through a dict, use `d->keys()` or `d->values()`: a comprehension over the
  dict itself is R0206. To build one from computed pairs, use a dict comprehension
  or `dict([(k, v), …])`. Dicts cannot be joined with `+`. There are no sets.

---

## 4.7 Comprehensions

`[expr for x in list]` builds a list from another one; `if` clauses keep only some
elements; further `for` clauses nest, and may use the earlier loop variables.
`{key: value for …}` builds a dict.

```valo
print([x ** 2 for x in range(10) if x % 2 == 0])   # → [0, 4, 16, 36, 64]
print([x + y for x in [10, 20] for y in [1, 2]])   # → [11, 12, 21, 22]
print([[x, y] for x in range(3) for y in range(x)])   # → [[1, 0], [2, 0], [2, 1]]
print({h: len(h) for h in ['nas', 'pi']})          # → {'nas': 3, 'pi': 2}
print([c->upper() for c in 'abc' \ 1])             # → ['A', 'B', 'C']
```

- The loop variable is a single name (or `_`); `for (a, b) in pairs` is not
  supported yet (E0009). Index a tuple instead: `[p[0] for p in pairs]`.
- A comprehension is shorthand for `map`, `filter`, `flat_map` and `dict` with
  lambdas; they appear as `<comprehension@line:col>` in stack traces.
- A str is not a list: go through its characters with `s \ 1`.
- `?` cannot be used inside a comprehension (E0208): it would only leave the
  comprehension's hidden function, not your `fn`. Build the list of results first and
  check it, or loop with a recursive `fn`.
- A record or class with a method `iter` can stand after `in`
  ([§7.5](07-records-and-classes.md#75-special-methods)).

---

## 4.8 Functions as values

Functions are values: they can be bound with `let`, passed as arguments, returned,
and stored in lists and dicts. A function prints as `<fn name/arity>`.

```valo
fn double(x: int) -> int = x * 2
let ops = {'double': double, 'square': (x: int) => x * x}
print(ops.double(4) + ops['square'](3))     # → 17
print(double)                               # → <fn double/1>
print(map([1, 2], int::is))                 # → [true, true]
```

Functions cannot be compared, also not with `==` (R0205). Lambdas, partials and the
pipe are described in [chapter 5](05-bindings-and-functions.md).

---

## 4.9 Type annotations

Annotations stand after `:` on `let` bindings, parameters and fields, and after `->`
for the result of a `fn`. Types have names of their own, apart from values, so a
variable called `str` does not hide the type `str`.

| Syntax               | Meaning                                     |
|----------------------|---------------------------------------------|
| `int`, `float`, `bool`, `str`, `regex` | the scalar types          |
| `none`               | the type of `none`                          |
| `()`                 | the unit type                               |
| `any`                | any value                                   |
| `err`                | the content of an `err`                     |
| `list<int>`          | a list whose elements are all ints          |
| `dict<str, int>`     | a dict whose keys are all strs and whose values are all ints |
| `tuple<int, str>`, `(int, str)` | a tuple of an int and a str      |
| `T \| none`          | a union: a `T` or `none`                    |
| `T ! err`            | a result: `ok(T)` or `err(…)`               |
| `int -> int`         | a function of one int                       |
| `(int, int) -> int`  | a function of two ints                      |
| `() -> str`          | a function of no parameters                 |
| `T`                  | a type variable of a generic `fn` or `def` ([§5.3](05-bindings-and-functions.md#53-generic-functions)) |
| `disk`, `box<int>`, `shapes::disk` | a type made by `def` ([chapter 7](07-records-and-classes.md)) |

Before `->`, `(A, B)` lists two parameters; a function of one parameter that is a
tuple is written `tuple<A, B> -> R`.

From loosest to tightest: `->` (right-associative), then `!`, then `|`. So
`int | none ! err` is a result of an optional int, and `int -> int -> int` is
`int -> (int -> int)`. Parentheses group: `(int | none) -> str`.

```valo
let r: int | none ! err = ok(none)
let f: (int, int) -> int = (a, b) => a + b
let g: int -> int -> int = a => b => a * b
print(f(2, 3) + g(4)(5))                       # → 25
```

Unknown type names (E0402) and the wrong number of type arguments (`list<int, int>`,
E0403) are compile errors.

### When annotations are checked

Annotations are **checked when the program runs**, strictly: a value that does not
fit stops the program with R0204. Nothing is converted; an `int` is not a `float`.

- `let x: T = e` checks the value of `e`; parameters are checked when the function
  starts (also defaults); the result type when the function returns, also after
  tail calls.
- `list<T>`, `tuple<A, B>` and `dict<K, V>` check every element and name the first
  bad one.
- `T ! err` accepts any `err` and an `ok(v)` whose `v` is a `T`; a plain `T` is
  *not* wrapped in `ok` for you.
- `any` and type variables accept everything.

```valo
fn mean(xs: list<float>) -> float = reduce(xs, 0.0, (a, x) => a + x) / float(len(xs))
print(mean([1.0, 2.0]))       # → 1.5
print(mean([1, 2]))           # error[R0204]: parameter xs of mean: expected list<float>, but element [0] is int (1)
```

Where the compiler can see that a value never fits, it says so before the program
runs: a literal that cannot match (E0401) and a value whose known type has nothing
in common with its annotation (E0404) — an argument and its parameter, a `let`, a
default, and the result of a function (every branch of an `if` or a `match` on its
own). A list, tuple or dict literal whose elements are all literals, at any depth,
is a literal too. Of one with any other expression in it, each entry is checked
against the type of the elements, keys or values (E0404); the rest when it runs.

```valo
let ratio: float = 1          # error[E0401]: binding ratio: expected float, got int (1)
let flags: dict<str, bool> = {'one': 3}
# error[E0401]: binding flags: expected dict<str, bool>, but element ['one'] is int (3)
fn count(flags: dict<str, bool>) -> int = len(flags)
let key = 'verbose'
count({key: 3})               # error[E0404]: parameter flags of count, element [key]: expected bool, got int
fn name() -> str = 'ann'
let n: int = name()           # error[E0404]: binding n: expected int, got str
fn three() -> int ! err = len('abc')   # error[E0404]: return value of three: expected int ! err, got int
```

---

## 4.10 Equality and order

| Operation | Works on | Notes |
|-----------|----------|-------|
| `==`, `!=` | values of the same type | lists, tuples, dicts and records compare element by element (dicts ignore order). `x == none` works for every `x`. Different types, such as `1 == 1.0` or `'1' == 1`, are R0201 |
| `<  <=  >  >=` | `int`, `float`, `str`; records and classes with a method `<` / `<=` | anything else is R0205 (`[1] < [2]`, `true < false`), mixed types R0201 |
| `sort`, `min`, `max` | the same as `<`, or by a `key` | equal elements keep their order |

```valo
print([1, (2, 'a')] == [1, (2, 'a')])   # → true
print(none == 0)                        # → false
print(sort(['pear', 'fig', 'apple'], key=len))    # → ['fig', 'pear', 'apple']
print(1 < 2 > 0)                        # → true
```

In a `match`, a literal pattern of another type simply does not fit, without an
error ([§6.3](06-control-flow-and-errors.md#63-match)).

---

## 4.11 Function types

`(A, B) -> R` accepts a function that takes an `A` and a `B` and returns an `R`. A
function value is compared with it once, by its declared signature, when the value
is checked; after that it can be called and passed on freely.

```valo
fn app(f: int -> int, n: int) -> int = f(n)
print(app(x => x + 1, 3))                      # → 4
```

A function whose declared signature does not fit is found while compiling:

```valo
fn app(f: int -> int, n: int) -> int = f(n)
fn show(n: int) -> str = str(n)
print(app(show, 3))                            # error[E0404]: parameter f of app: expected int -> int, got int -> str
```

- A function may take more than it must, and return less than it may:
  `int | none -> int` fits `int -> int | none`, not the other way round.
- A parameter of type `any` means *any value*: `fn sq(x: int) -> int` does not fit
  `any -> int`. For "some type" use a type variable:
  `fn app<T>(f: T -> int, x: T) -> int`.
- A generic function takes the types that are wanted: `fn id<T>(x: T) -> T` fits
  `int -> int`.
- A **lambda** takes its types from where it is written: the parameter it is passed
  to, a `let x: int -> int = …`, a default, a field, or a result type. Elsewhere its
  result is not declared, and it fits only a function type whose result is `any`
  or a type variable:

```valo
fn app(f: int -> int, n: int) -> int = f(n)
let h: int -> int = x => x + 1
print(app(h, 3))                               # → 4
let g = x => x + 1
print(app(g, 3))                               # error[R0204]: parameter f of app: expected int -> int, got function (<fn g/1>)
```

The message goes on with `its signature is any -> any` and
`help: its result is not declared; give it a type: let g: int -> int = …`.

- `add(1, _)` has the types of `add`. Calls through a parameter of a function type are
  checked while compiling: `f(1, 2)` is E0205, `f('a')` E0401.
- A pattern `f: int -> int` in a `match` matches by the same rules.
