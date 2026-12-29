# 6. Control flow and errors

Sections: 6.1 if · 6.2 blocks · 6.3 match, text patterns · 6.4 clauses · 6.5 ok, err, ? · 6.6 unhandled errors · 6.7 assert · 6.8 runtime errors · 6.9 repetition.

## 6.1 `if`

An expression; `else` is required (E0102): `else: ()` when there is nothing to do. The condition must be a `bool` (R0203).

- Inline: `if c then a else if d then b else e`, on one logical line (brackets allow line breaks). No `elif` inline.
- Block: `if c:` / `elif d:` / `else:`, each with an expression on the same line or an indented block. Not inside brackets.
- After `let x = if c: …`, the `elif`/`else` lines stand at the column of the `let`, or all one level deeper.

```valo
fn size(n: int) -> str
  let s = if n > 100:
      let extra = n - 100
      'too big by {extra}'
    elif n < 0: 'negative'
    else: 'fine'
  s
print(size(130))                               # → too big by 30
```

## 6.2 Blocks are expressions

The value of a block is its last line, which must be an expression (E0104). Values of other lines are dropped, **also an `err`**, except at the top level of the file (§6.6). Names end with the block.

## 6.3 `match`

First arm that fits; none: R0210; an arm that can never run: E0604. Arms are `pattern [if guard] ~> expr`, or `~>` and an indented block. Not inside brackets: bind the result with `let` first.

| Pattern | Fits |
|---|---|
| `1` `-2.5` `'a'` `true` `none` `()` | an equal value of the same type |
| `n` | anything, **always binds** (compare with a guard: `x if x == limit`) |
| `_` | anything |
| `n: int`, `_: int \| none`, `c: circle`, `xs: list<any>` | a value of the type |
| `ok(p)`, `err(p)` | a result whose content fits `p` |
| `'GET {path}'` | a str of this form |
| `re'(?<n>\d+)%'` | a str that contains the regex; named groups are bound |

There are no patterns for tuples, lists, dicts or record fields, and no `a | b` between patterns (E0009): match on one part, use guards, or `if`.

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
    xs: list<any> if len(xs) == 2 ~> 'pair of {xs[0]} and {xs[1]}'
    _ ~> 'something else'
print(map([0, -3, none, ok(1), err(' full '), [1, 2], 1.5], describe))
```
```text
['zero', 'negative', 'text or nothing', 'fine: 1', 'failed: full', 'pair of 1 and 2', 'something else']
```

### Text patterns

A string with holes must fit the **whole** str. Holes: `{name}`, `{_}`, `{n: int}`, `{x: float}`, `{s: str}`. Each takes as little as possible, the last one the rest; two holes need text between them (E0606). A regex is searched anywhere; a group that may be missing is `str | none`.

```valo
fn route(line: str) -> str
  match line:
    'GET {path} HTTP/{v: float}' ~> '{path} ({v})'
    re'^(?<word>\w+)!(?<n>\d)?$' ~> '{word} {or_else(n, '-')}'
    '({_})' ~> 'brackets'
    _ ~> 'other'
print(map(['GET /a b HTTP/1.1', 'hey!', '(x)', 'zzz'], route))   # → ['/a b (1.1)', 'hey -', 'brackets', 'other']
```

## 6.4 Clauses

A fn that only matches its parameters. One pattern for each parameter **without a default** (E0605). This is how to match on two values:

```valo
fn gcd(a: int, b: int) -> int
  | a, 0 ~> a
  | a, b ~> gcd(b, a % b)

fn sign(n: int) -> str
  | 0 ~> 'zero'
  | n if n < 0 ~> 'minus'
  | _ ~> 'plus'
print((gcd(1071, 462), sign(-4)))              # → (21, 'minus')
```

## 6.5 Results: `ok`, `err` and `?`

`T ! err` is `ok(v)` or `err(e)`; `e` is usually a str. No exceptions, no try/catch.

| | |
|---|---|
| `x?` | the value of `ok`; an `err` returns from the innermost **fn or lambda** (R0208 if `x` is no result) |
| `is_ok(r)`, `is_err(r)` | |
| `or_else(x, d)` | the value of an `ok`; `d` for `err` or `none`; else `x`. `d` is always evaluated |
| `unwrap(x)` | the value of an `ok`; `err` is R0403, `none` R0402 |
| `context(r, 'msg')` | adds a line to an `err`; an `ok` unchanged |

- A fn with `?` declares `-> T ! err` and ends with `ok(…)`; plain values are not wrapped (R0204, E0404).
- `?` works on results only; for `none` use `match`, `or_else`, or `if x == none: err('…') else: …`.
- In a lambda, `?` leaves the lambda only: `each(xs, x => f(x)?)` **loses the error**. `?` in a comprehension is E0208. Stop at the first error with `reduce`:

```valo
fn port(s: str) -> int ! err
  let n = int::parse(s)
  if n == none: err('not a number: {s}')
  elif 0 < n <= 65535: ok(n)
  else: err('out of range: {n}')

fn ports(xs: list<str>) -> list<int> ! err
  reduce(xs, ok([]), (acc, s) => ok(acc? + [port(s)?]))

fn load(raw: str) -> str ! err
  let ps = ports(raw \ ',') |> context('reading the ports')?
  ok('{len(ps)} ports')

print(ports(['80', '443']))                    # → ok([80, 443])
print(load('80,x'))                            # → err('not a number: x')
print([p for p in map(['80', 'x'], port) if is_ok(p)] |> map(unwrap))   # → [80]
```

## 6.6 Unhandled errors

At the top level of a file, an expression line whose value is an `err`, or a `?` on one, stops the program with exit code 1 and R0601, showing the message, its `context`, where it was made and each `?` it passed. So `let cfg = load(path)?` is the normal way to give up in a script. Elsewhere nothing happens: `let r = f()` keeps the err, and an `err` in a line of a fn body is dropped silently. The `err` of a task nobody waits for stops the program at its end.

## 6.7 `assert`

`assert cond`: R0701 if false, showing both sides of a comparison. No message argument. It is the tool for tests (§3.6).

## 6.8 Runtime errors

R codes stop the program with a stack trace and **cannot be caught**. Check first, or use what returns `none` or `err`: `get(xs, i)`, `int::parse`, `fs::read`, `json::parse`. In a task, the error is raised at `task::wait`. All codes: [appendix](appendix-a-error-codes.md).

## 6.9 Repetition

| Instead of | Write |
|---|---|
| `for x in xs: f(x)` | `each(xs, f)` |
| `for i in range(n)` | `each(range(n), i => …)`, `[… for i in range(n)]` |
| `for i, x in enumerate(xs)` | `each(enumerate(xs), p => …)` with `p[0]` the index, `p[1]` the element |
| building a list, dict | comprehension, `map`, `filter`, `flat_map`, `dict(pairs)` |
| a running value | `reduce(xs, start, (acc, x) => …)` |
| `while`, `break` | a fn with `@acc` (§5.11) |
| waiting for keys, time, requests | `with` (§11) |

```stdin
alpha
beta
```

```valo
import io

@acc(n = 1)
fn number_lines() -> ()
  match io::read_line():
    none ~> ()
    line ~>
      print('{n}: {line}')
      number_lines(n=n + 1)

number_lines()
```
```text
1: alpha
2: beta
```
