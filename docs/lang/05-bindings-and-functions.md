# 5. Bindings and functions

Sections: 5.1 let · 5.2 fn · 5.3 generics · 5.4 calls, keyword arguments · 5.5 scope · 5.6 lambdas · 5.7 closures · 5.8 partials `_` · 5.9 pipe · 5.10 recursion · 5.11 `@acc`, `@tail` · 5.12 overloads.

## 5.1 Bindings: `let`

- `let name = e`, `let name: T = e`, `let _ = e`. One name only: no destructuring.
- No assignment. A second `let` of the same name **shadows**, also in the same scope; its right side sees the old value. A `let` cannot refer to itself (E0203): recursion needs `fn`.

```valo
let text = '  hi  '
let text = text->trim()
print('[{text}]')                              # → [hi]
```

## 5.2 Functions: `fn`

```valo
## Doc comment, shown by the editor.
fn add(x: int, y: int) -> int = x + y          # `=` body: one expression, may stand on the next line indented

fn hyp2(a: int, b: int) -> int                 # block body: no `=`, no `:`
  let aa = a * a
  aa + b * b                                   # the last line is the result; there is no `return`

fn log(msg: str) -> () = print('[log] {msg}')

print(add(1, hyp2(3, 4)))                      # → 26
log('x')                                       # → [log] x
```

Every parameter and the result need a type (E0410); a fn with no useful result is `-> ()`. Types are checked at run time (§4.9).

## 5.3 Generic functions

`fn first_or<T>(xs: list<T>, d: T) -> T = …`. A type variable accepts every value, and variables are **not** compared with each other at run time. An unknown type name is E0402: declare `<T>` first. There are no bounds. When the result is passed to a parameter of known type, literals and declared types that cannot fit are E0404.

## 5.4 Calls and keyword arguments

A parameter **without** a default is always positional (E0424 by name); one **with** a default is always by name (E0421 by position), and comes after the others (E0423). This holds for built-ins too: `sort(xs, key=f)`, `print(x, end='')`.

```valo
fn area(w: int, h: int = 2, scale: int = 1) -> int = w * h * scale
fn span(a: int, b: int = a + 10) -> int = b - a
print([area(3), area(3, h=5), area(3, scale=10, h=5), span(5)])   # → [6, 15, 150, 10]
```

- Defaults are evaluated at each call and may use earlier parameters.
- Keyword arguments need a callee known to the compiler (§7 of the grammar), else E0422: a function received as a parameter takes positional arguments only.
- Wrong number: E0205, or R0207 at run time. No currying, no varargs, no `*xs`.

## 5.5 Scope and globals

- Top-level `fn` and `def` are visible in the whole file, in any order. A top-level `let` is visible from the next line (E0203 before it); a fn may use a later one if it is called after it ran (R0302).
- A fn sees the binding of a top-level name in effect **where the fn is written**.
- Lookup: blocks from the inside out, file, imports, built-ins. Your own names may shadow built-ins: `let max = 3` hides `max(…)`. Two top-level `fn`s with one name: E0207.

## 5.6 Lambdas

`x => e`, `(a, b) => e`, `(x: int) => e`, `() => e`, `_ => e`. The body extends as far right as possible. No defaults, no declared result type (annotate the `let`: `let f: int -> int = x => x + 1`).

`=>` at the end of a line opens a block, only outside brackets. As an argument, a body of several lines needs a name:

```valo
let show = (n: int) =>
  let sq = n * n
  '{n}² = {sq}'
print(map([2, 3], show))                       # → ['2² = 4', '3² = 9']
```

## 5.7 Local functions and closures

A `fn` inside a block is visible from its own line on; it may call itself but no later local fn (E0204). Closures capture values when created; a later shadowing `let` does not affect them.

```valo
fn adder(n: int) -> int -> int = x => x + n
print(adder(2)(40))                            # → 42
```

## 5.8 Partial application with `_`

`f(a, _)` is `x => f(a, x)`; several `_` make several parameters. `_` must be a whole positional argument (`f(_ + 1)` is E0206: use a lambda). `t->label(_)` works.

## 5.9 The pipe `|>`

`x |> f(a, k=1)` is `f(x, a, k=1)`; `x |> f` is `f(x)`; with `_`, the value goes there: `x |> f(a, _)`. Lowest precedence; a line may start with `|>`. `x |> f(a)?` applies `?` to the whole stage. To call a method, use `->` before the pipe, or `|> (s => s->trim())`.

```valo
[5, 3, 8, 1]
  |> filter(x => x > 2)
  |> sort(key=x => -x)
  |> map(str)
  |> (xs => xs \* ', ')
  |> print                                     # → 8, 5, 3
```

## 5.10 Recursion and tail calls

There are no loops: use list functions, or a fn that calls itself. A call in **tail position** (the value of the body, through `if` branches, `match` arms, last lines) runs in constant stack, also between fns. Not in tail position: operands, arguments, the right side of a `let`, `f(…)?`.

Other calls nest at most 200 000 deep (R0301); through a built-in (`map(kids, walk)`, comprehensions, special methods) at most **200**.

## 5.11 Accumulators `@acc` and checked tail calls `@tail`

`@acc(name = start, …)` above a `fn` declares loop variables that callers do not see. This is the `while` loop of valo:

```valo
@tail                                          # optional: error E0801 if an own call is not a tail call
@acc(a = 0, b = 1)
fn fib(n: int) -> int = if n == 0 then a else fib(n - 1, a=b, b=a + b)

@acc(i = 0, sum = 0, big: list<int> = [])
fn scan(xs: list<int>) -> (int, list<int>)
  if i == len(xs): (sum, big)
  elif xs[i] > 5: scan(xs, i=i + 1, sum=sum + xs[i], big=big->append(xs[i]))
  else: scan(xs, i=i + 1, sum=sum + xs[i])     # `big` keeps its value

print(fib(50))                                 # → 12586269025
print(scan([3, 9, 7]))                         # → (19, [9, 7])
```

- Start values are evaluated at each call from outside; they may use the parameters (`@acc(best = xs[0])`) and need no type.
- The function's **own** calls set accumulators by name; all right sides see the old values. In a tail call an accumulator that is not named keeps its value; an own call that is not a tail call must name all (E0802).
- Any other call starts over, also `map(xs, f)`. Setting one from outside is E0424.
- `out->append(x)` on an accumulator is constant time if it has no `list<…>` annotation (one is checked element by element at each call). Collect strings in a list and join with `\*`.
- Allowed on top-level fns, local fns and methods; not on overloads (E0803). There are no other decorators for fns.

## 5.12 Overloads

```valo
fn show(x: int) -> str = 'int {x}'
overload fn show(x: list<any>) -> str = 'list of {len(x)}'
overload fn show(x: any) -> str = 'other'
print(map([1, [2, 3], 'a'], show))             # → ['int 1', 'list of 2', 'other']
```

Chosen at run time by the outer types of the parameters without a default; the most specific wins, whatever the order. All versions: one file, top level, same parameter names and defaults (E0601), the first a plain `fn` (E0603), no ambiguity (E0602). Nothing fits: R0209. `pub` goes on the first.
