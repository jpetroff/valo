# 6. Control flow and errors

valo has no statements for control flow: `if` and `match` are expressions with a
value, repetition is recursion or a list function, and failures are values
(`ok`/`err`) that `?` passes on. What remains are runtime errors, which stop the
program with a message and a stack trace.

## Contents

1. [`if`](#61-if)
2. [Blocks are expressions](#62-blocks-are-expressions)
3. [`match`](#63-match)
4. [Clauses](#64-clauses)
5. [Results: `ok`, `err` and `?`](#65-results-ok-err-and-)
6. [Unhandled errors](#66-unhandled-errors)
7. [`assert`](#67-assert)
8. [Runtime errors](#68-runtime-errors)
9. [Repetition](#69-repetition)

---

## 6.1 `if`

`if` is an expression, and **both branches are required** (E0102 for a missing
`else`): its value must exist in every case. The condition must be a `bool`
(R0203 otherwise).

### Inline form: `then` / `else`

```valo
let n = 7
let parity = if n % 2 == 0 then 'even' else 'odd'
print(parity)                                  # → odd
print(if n < 0 then 'neg' else if n == 0 then 'zero' else 'pos')   # → pos
```

The inline form has no `elif`; chain with `else if`. It must fit on one logical line:
wrap it in parentheses to spread it over several lines, or use the block form.

### Block form: `:` / `elif` / `else`

```valo
fn grade(p: int) -> str
  if p > 90: 'crit'
  elif p > 80: 'warn'
  else: 'ok'

fn describe(n: int) -> str
  if n > 100:
    let excess = n - 100
    'too big by {excess}'
  elif n < 0: 'negative'
  else: 'fine'

print(grade(85))                               # → warn
print(describe(130))                           # → too big by 30
print(describe(5))                             # → fine
```

Each branch is either an expression on the same line after `:` or an indented block
on the lines below. `elif` and `else` start their own lines, at the indentation of
the line that holds the `if`, or all of them one level deeper, which sets an `if`
inside a `let` apart from the lines that follow:

```valo
fn label(n: int) -> str
  let kind = if n < 0: 'negative'
    elif n == 0: 'zero'
    else: 'positive'
  '{n} is {kind}'

print(label(-3))                               # → -3 is negative
```

When a branch is an indented block, the indented `elif`/`else` lines stand one level
deeper than the `if` line, and the block two levels:

```valo
fn size(n: int) -> str
  let s = if n > 100:
      let excess = n - 100
      'too big by {excess}'
    elif n < 0: 'negative'
    else: 'fine'
  s

print(size(130))                               # → too big by 30
```

All the `elif`/`else` lines of one `if` have the same indentation (E0101 otherwise),
and only they may stand there. An indented `else` belongs to the innermost `if`
before it.

---

## 6.2 Blocks are expressions

An indented block is a sequence of lines; its value is the value of its **last
line**, which must be an expression: a block cannot end with a `let` or a `fn`
(E0104). Names bound inside a block are visible only until its end.

```valo
let area = if true:
  let w = 3
  let h = 4
  w * h
else: 0
print(area)                                    # → 12
```

At the top level of a file, the last line may be anything, and the values of
expression lines are discarded, except an `err` ([§6.6](#66-unhandled-errors)).

---

## 6.3 `match`

`match` compares a value with **patterns**, from top to bottom, and evaluates the
first **arm** that fits. Like `if`, it is an expression.

```valo
fn describe(x: any) -> str
  match x:
    0 ~> 'zero'
    n: int if n < 0 ~> 'negative'
    n: int ~> 'int {n}'
    s: str | none ~> 'text or nothing'
    ok(v) ~> 'fine: {v}'
    err(e) ~>
      let text = str(e)->trim()
      'failed: {text}'
    _ ~> 'something else'

print(describe(-3))                             # → negative
print(describe(7))                              # → int 7
print(describe(none))                           # → text or nothing
print(describe(ok(1)))                          # → fine: 1
print(describe(err(' disk full ')))             # → failed: disk full
print(describe(1.5))                            # → something else
```

| Pattern                  | Fits                                                   |
|--------------------------|--------------------------------------------------------|
| `1`, `-2.5`, `'a'`, `true`, `none`, `()` | a value of the same type that is equal |
| `n`                      | any value, which `n` then names                        |
| `_`                      | any value                                              |
| `n: int`, `_: int \| none`, `c: circle` | a value of that type ([§4.9](04-values-and-types.md#49-type-annotations)) |
| `ok(p)`, `err(p)`        | an `ok` / `err` whose content fits the pattern `p`     |
| `'GET {path}'`           | a str of this form; the holes are named (below)        |
| `re'(?<n>\d+)%'`         | a str in which the regex is found; its named groups are bound |

- The arms are indented below the `match` line; `~>` separates a pattern from its
  value, which may be an indented block.
- A **guard** `if cond` after the pattern must be true as well. It sees the names
  the pattern binds.
- A **bare name always binds** a new name, even if one like it exists. To compare
  with an existing value, use a guard: `x if x == limit ~> …`.
- Values of different types never fit a literal (`1` does not match `1.0`), and
  that is not an error, unlike `==`.
- After `:` a `|` belongs to the type: `n: int | none`. Several patterns in one arm
  (`1 | 2`), and list, tuple and dict patterns are not supported yet (E0009).
- `err(e)` gives the content of the err. `err(e)` on the right side makes a *new*
  err with a new origin; use `?` to pass one on unchanged.
- An arm that can never run because an earlier one, without a guard, takes all its
  values is an error (E0604). If no arm fits, the program stops with R0210.
- The value of an arm is in tail position, as in `if`.
- A `match` cannot stand inside brackets, as its arms need lines of their own; bind
  its value with `let` first.

### Text patterns

A **string with holes** takes a str apart, and a **regex** pattern finds something
in it:

```valo
fn route(line: str) -> str
  match line:
    'GET {path} HTTP/{v: float}' ~> '{path} ({v})'
    re'^(?<word>\w+)!(?<n>\d)?$' ~> '{word} {or_else(n, '-')}'
    '({_})' ~> 'brackets'
    _ ~> 'other'

print(route('GET /a b HTTP/1.1'))               # → /a b (1.1)
print(route('hey!'))                            # → hey -
print(route('(x)'))                             # → brackets
print(route('nothing'))                         # → other
```

- A string with holes must fit the **whole** str. A hole is `{name}`, `{_}`, or
  `{name: T}` with `int`, `float` (read as `int::parse` reads them) or `str`.
- The text before the first hole and after the last are fixed first; then each hole
  takes as little as possible, and the last one the rest. Two holes need text
  between them (E0606).
- A regex must be found somewhere in the str. Its named groups become names; a group
  that may be missing is `str | none`.

---

## 6.4 Clauses

A function that only matches its parameters can be written as **clauses** under its
header:

```valo
fn fib(n: int) -> int
  | 0 ~> 0
  | 1 ~> 1
  | n ~> fib(n - 1) + fib(n - 2)

fn gcd(a: int, b: int) -> int
  | a, 0 ~> a
  | a, b ~> gcd(b, a % b)

fn sign(n: int) -> str
  | 0 ~> 'zero'
  | n if n < 0 ~> 'minus'
  | _ ~> 'plus'

print(fib(10))                                  # → 55
print(gcd(1071, 462))                           # → 21
print(sign(-4))                                 # → minus
```

- Every line of the body starts with `|`, then one pattern for each parameter
  **without a default**, in order (E0605), an optional guard, and `~>`.
- It means the same as a `match` over those parameters: the first fit wins, E0604
  for a clause that can never run, R0210 if none fits. The header stays the
  signature: annotations are checked before the clauses.
- Parameters, also those with a default, can be used by name in guards and bodies.
  A pattern may give a parameter another name.
- Local functions, methods and the versions of an overload may have clauses too.

---

## 6.5 Results: `ok`, `err` and `?`

Operations that can fail return a **result**: `ok(value)` or `err(e)`. Its type is
written `T ! err`. An `err` usually holds a str, but may hold any value.

```valo
fn parse_port(s: str) -> int ! err
  let n = int::parse(s)
  if n == none: err('not a number: {s}')
  elif 0 < n <= 65535: ok(n)
  else: err('out of range: {n}')

print(parse_port('8080'))                      # → ok(8080)
print(parse_port('x'))                         # → err('not a number: x')
print(is_ok(parse_port('99999')))              # → false
print(or_else(parse_port('x'), 80))            # → 80
```

| Function | Result |
|----------|--------|
| `ok(v)`, `err(e)` | a result |
| `is_ok(r)`, `is_err(r)` | whether it is one or the other |
| `or_else(x, default)` | the value of an `ok`; `default` for an `err` or `none`; any other `x` as it is |
| `unwrap(x)` | the value of an `ok`; R0403 for an `err`, R0402 for `none`; any other `x` as it is |
| `context(r, msg)` | an `err` with `msg` added to its chain of context; an `ok` as it is |

### Passing errors on with `?`

Postfix `?` unwraps a result: on `ok(v)` the expression's value is `v`; on `err(e)`
the enclosing function (the nearest `fn` or lambda) returns that `err` at once. `?`
on a value that is not a result is R0208.

`context(result, 'message')` adds a message to the err and passes an `ok` through.
It reads well in a pipe: in `x |> f(a)?`, the `?` applies to the whole stage.

```valo
fn parse_port(s: str) -> int ! err
  match int::parse(s):
    none ~> err('not a number: {s}')
    n ~> ok(n)

fn load(raw: str) -> int ! err
  let port = parse_port(raw) |> context('reading the port')?
  ok(port + 1)

print(load('8080'))                            # → ok(8081)
print(load('http'))                            # → err('not a number: http')
```

- `?` binds as tightly as a call: `1 + f(x)?` is `1 + (f(x)?)`.
- `?` cannot be used directly inside a comprehension (E0208).
- A function that uses `?` must itself return a result: declare `-> T ! err` and
  end with `ok(…)`. A plain value is *not* wrapped in `ok` for you (R0204 when the
  function returns; E0404 while compiling if the value is known not to be a result,
  as `x?` or `len(s)` is).
- An err remembers where it was made and every `?` that passed it on; this is shown
  when it reaches the top level.

---

## 6.6 Unhandled errors

A top-level line whose value is an `err`, and a `?` at the top level, stop the
program with exit code 1. The message shows the err, its context chain, where it was
made and which `?`s passed it on:

```valo
fn parse_port(s: str) -> int ! err
  match int::parse(s):
    none ~> err('not a number: {s}')
    n ~> ok(n)

fn load(raw: str) -> int ! err
  let port = parse_port(raw) |> context('reading the port')?
  ok(port + 1)

load('http')?
print('never')
```
```text
error[R0601]: unhandled err: 'not a number: http'
    ╭─[ main.vl:10:1 ]
    │
 10 │ load('http')?
    │ ──────┬──────  
    │       ╰──────── err not handled
────╯
  context (outermost first):
    reading the port
  origin: parse_port at main.vl:3:13
  propagated by `?` in:
    load at main.vl:7:14
    <main> at main.vl:10:1
stack trace (most recent call first):
  0: <main> at main.vl:10:1
```

So `let cfg = load(path)?` at the top level is the simplest way to stop a script
when something it needs is missing. An `err` in a `let` without `?`
(`let r = load('x')`) is just a value and does not stop anything.

A task ([§9.9](09-standard-library.md#99-task-time-and-proc)) whose result is an
`err` that nobody waits for counts as a top-level line: when the program ends, that
`err` stops it with R0601. A command `$(…)` that fails is an `err` like any other, so
`$(make)?` stops a script whose build fails.

---

## 6.7 `assert`

`assert expr` checks that a `bool` is `true`, and otherwise stops the program with
R0701, showing the expression and, for a comparison, both sides. It is an
expression of type `()` and extends as far to the right as possible.

```valo
fn fact(n: int) -> int = if n <= 1 then 1 else n * fact(n - 1)
assert fact(5) == 120
assert 0 < fact(3) <= 6
print('ok')                                    # → ok
assert fact(3) == 7
```
```text
ok
error[R0701]: assertion failed: fact(3) == 7
   ╭─[ main.vl:5:8 ]
   │
 5 │ assert fact(3) == 7
   │        ──────┬─────  
   │              ╰─────── this is false
───╯
  left: 6
  right: 7
stack trace (most recent call first):
  0: <main> at main.vl:5:8
```

---

## 6.8 Runtime errors

Everything that is not an `err` value is a **runtime error**: it stops the program at
once with exit code 1. There is no way to catch one; check the input first, or use
the functions that return `none` or an `err` (`get`, `int::parse`, `fs::read`, …).

A runtime error shows the code, the place, and a stack trace, most recent call first.
Built-ins that call your functions appear in it as `<native map>`:

```valo
fn tenths(xs: list<int>) -> list<int>
  map(xs, x => 10 // x)

print(tenths([1, 2]))
print(tenths([1, 0]))
```
```text
[10, 5]
error[R0102]: division by zero: 10 // 0
   ╭─[ main.vl:2:16 ]
   │
 2 │   map(xs, x => 10 // x)
   │                ───┬───  
   │                   ╰───── divisor is zero
───╯
stack trace (most recent call first):
  0: <lambda@2:11> at main.vl:2:16
  1: <native map>
  2: tenths        at main.vl:2:3
  3: <main>        at main.vl:5:7
```

The most common ones:

| Code | When |
|------|------|
| R0101 | integer overflow |
| R0102 | division or modulo by zero |
| R0201 | an operator on values of the wrong types (`1 + 2.0`, `'a' + 1`) |
| R0203 | a condition that is not a bool |
| R0204 | a value that does not fit its annotation |
| R0206 | a built-in function got an argument of the wrong kind |
| R0210 | no arm of a `match` fits |
| R0301 | calls nested too deeply |
| R0401 | an index out of range, a missing dict key or field |
| R0601 | an `err` reached the top level |
| R0701 | a failed `assert` |

A runtime error in a task ([§9.9](09-standard-library.md#99-task-time-and-proc)) is
raised again where the task is waited for: the trace shows the task's calls, a line
`<task>`, and then the calls that led to `task::wait`. In a task that nobody waits
for, it stops the program when the program ends.

All codes are listed in the [appendix](appendix-a-error-codes.md#runtime-errors).

---

## 6.9 Repetition

There are no `for` or `while` statements. Use:

| To… | Use |
|-----|-----|
| make a list from a list | a comprehension, `map`, `filter`, `flat_map` |
| combine the elements of a list | `reduce`, or `len`, `min`, `max`, `sort`, `\*` |
| do something for each element | `each(xs, f)` |
| count | `range(n)` with one of the above |
| repeat until something happens | a function that calls itself in tail position ([§5.10](05-bindings-and-functions.md#510-recursion-and-tail-calls)) |

```valo
each(range(3), i => print('line {i}'))
print(reduce([3, 1, 4], 0, (a, b) => a + b))      # → 8
```
```text
line 0
line 1
line 2
8
```

Reading standard input to its end is a function that calls itself until
`io::read_line()` returns `none`. With the input

```stdin
alpha
beta
```

```valo
import io

@tail
fn number_lines(n: int) -> ()
  match io::read_line():
    none ~> ()
    line ~>
      print('{n}: {line}')
      number_lines(n + 1)

number_lines(1)
```
```text
1: alpha
2: beta
```
