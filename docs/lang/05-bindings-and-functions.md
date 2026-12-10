# 5. Bindings and functions

Names are bound once and never change. Functions are defined with `fn` or written
inline as lambdas, take positional and keyword arguments, and replace loops by
calling themselves. This chapter covers `let`, the scope of names, `fn`, calls,
lambdas, partial application, the pipe, tail calls, accumulators and overloads.

## Contents

1. [Bindings: `let`](#51-bindings-let)
2. [Functions: `fn`](#52-functions-fn)
3. [Generic functions](#53-generic-functions)
4. [Calls and keyword arguments](#54-calls-and-keyword-arguments)
5. [Scope and globals](#55-scope-and-globals)
6. [Lambdas](#56-lambdas)
7. [Local functions and closures](#57-local-functions-and-closures)
8. [Partial application with `_`](#58-partial-application-with-_)
9. [The pipe `|>`](#59-the-pipe-)
10. [Recursion and tail calls](#510-recursion-and-tail-calls)
11. [Accumulators `@acc` and checked tail calls `@tail`](#511-accumulators-acc-and-checked-tail-calls-tail)
12. [Overloads](#512-overloads)

---

## 5.1 Bindings: `let`

```valo
let port = 8080
let host: str = 'nas'                  # an optional type annotation
print('{host}:{port}')                 # → nas:8080
```

- `let` is **required** for every binding; there is no bare `x = 1`.
- Bindings are **immutable**, and so are the values they hold. To "change" a name,
  bind it again: a new `let` of the same name **shadows** the old one, in the same
  scope or a nested one. Its right-hand side still sees the previous binding.
- A `let` is not recursive: its right-hand side cannot use the name being defined
  (E0203); use `fn` for recursion.
- `let _ = expr` evaluates `expr` and discards the value.
- An annotation is checked when the binding is made (R0204,
  [§4.9](04-values-and-types.md#49-type-annotations)); a value whose known type
  can never match it is an error while compiling (E0401 for a literal, E0404).

```valo
let text = '  hello  '
let text = text->trim()                # shadows; the right side reads the old `text`
print('[{text}]')                      # → [hello]
let _ = print('side effect')           # → side effect
```

There are no mutable variables, no assignment and no loops with counters. A value
that "changes" over time is a parameter of a function that calls itself with the
next value ([§5.10](#510-recursion-and-tail-calls)).

---

## 5.2 Functions: `fn`

```valo
# a `=` body: one expression
fn add(x: int, y: int) -> int = x + y

# a block body: the header line, then an indented block; its last line is the result
fn hyp2(a: int, b: int) -> int
  let aa = a * a
  let bb = b * b
  aa + bb

# a `=` body may stand alone on the next, indented line
fn sum_sq(a: int, b: int) -> int =
  a * a + b * b

print(add(1, 2))                               # → 3
print(hyp2(3, 4))                              # → 25
print(sum_sq(1, 2))                            # → 5
```

- **Annotations are required**: every parameter and the result (E0410). A function
  that returns nothing useful declares `-> ()`. They are checked when the function
  runs ([§4.9](04-values-and-types.md#49-type-annotations)).
- There is no `return`: the value of the body is the result.
- A `fn` body never starts with `:`: `fn one() -> int: 1` is E0101; write
  `fn one() -> int = 1`. A header with neither `=` nor an indented body is E0101 too.
- A body that only matches its parameters can be written as **clauses**
  ([§6.4](06-control-flow-and-errors.md#64-clauses)).
- `##` lines above a `fn` are its documentation, shown by the editor.

```valo
## Writes a line with a prefix.
fn log(msg: str) -> ()
  print('[log] {msg}')

log('started')                                 # → [log] started
```

---

## 5.3 Generic functions

A generic function lists its type variables in angle brackets after its name. A
type variable stands for "some type": it accepts every value, and documents that
two places have the same type.

```valo
fn first_or<T>(xs: list<T>, default: T) -> T =
  if len(xs) == 0 then default else xs[0]

fn swap<A, B>(p: (A, B)) -> (B, A) = (p[1], p[0])

print(first_or([], 7))                         # → 7
print(first_or(['a', 'b'], 'z'))               # → a
print(swap((1, 'one')))                        # → ('one', 1)
```

Type variables are not checked against each other when the program runs:
`first_or(['a'], 1)` is accepted. A name in a type that is neither a known type nor
a declared type variable is E0402.

Where the result of a generic call is passed as an argument, the compiler takes its
type variables from the type of that parameter, and checks the arguments of the call
with them: an argument that can never fit is E0404. Only what is known counts:
literals (also the items of list, dict and tuple literals), annotations and declared
results. Callbacks, comprehensions, `any` and type variables of the fn around the
call are not checked.

```valo
fn flags(x: dict<str, bool>) -> int = len(x)
fn wrap<T>(x: T) -> list<T> = [x]
fn total(xs: list<int>) -> int = sum(xs)
flags(dict([('a', true)]))      # K = str, V = bool: fits
flags(dict([('a', 3)]))         # error[E0404]: parameter pairs of dict: expected list<tuple<str, bool>>, got list<tuple<str, int>>
total(wrap('a'))                # error[E0404]: parameter x of wrap: expected int, got str
```

---

## 5.4 Calls and keyword arguments

```text
f()                    no arguments
f(a, b)                positional arguments
f(a, key=v)            keyword arguments come after positional ones
f(a, b,)               a trailing comma is allowed
f(a)(b)                calling the result of a call
```

- Parentheses are required; there is no `f x` and no automatic currying.
- The number of arguments must be right: at compile time when the callee is known
  (E0205), else when the call runs (R0207).
- Arguments are evaluated from left to right, in the order written.

### Defaults are keyword-only

A parameter may have a default value. Such parameters

- come **after** all required parameters (E0423);
- can only be passed **by name** (E0421 if passed by position), while required
  parameters are always passed by position (E0424 if passed by name);
- have their default evaluated **at each call** that leaves them out; a default may
  use the parameters before it.

```valo
fn area(w: int, h: int = 2, scale: int = 1) -> int = w * h * scale
fn span(start: int, stop: int = start + 10) -> int = stop - start

print(area(3))                                 # → 6
print(area(3, h=5))                            # → 15
print(area(3, scale=10, h=5))                  # → 150
print(span(5))                                 # → 10
print('no newline', end='')
print('!')                                     # → no newline!
```

Keyword arguments need a callee known at compile time: a `fn`, a built-in, a
constructor, or a `let` bound to one of these, to a lambda or to a partial. A
keyword argument to a function value whose signature the compiler does not know (a
parameter, an element of a list, a method of an unknown type) is E0422. The same
keyword twice is E0425.

---

## 5.5 Scope and globals

- **Top-level names are global** to the file. A top-level `fn` is visible in the
  **whole file**, so functions can call each other in any order, and a program can
  use a function before the line that defines it. Two top-level `fn`s of one name
  are E0207 (unless they are [overloads](#512-overloads)).
- A top-level `let` is visible from the next line on; using it earlier at the top
  level is E0203. A function may refer to a later top-level `let`, but calling the
  function before that `let` has run is R0302.
- A function sees the binding of a top-level name that is in effect **where the
  function is written**:

```valo
let limit = 1
fn show() -> int = limit
let limit = 2
print(show())                                  # → 1
print(limit)                                   # → 2
```

- Inside a block, names bound by `let` and local `fn`s are visible to the end of the
  block. Parameters are visible in the whole body.
- **Lookup order**: the innermost block first, then the enclosing ones and the
  enclosing functions, then the top level of the file, then imported names, then the
  built-in functions. Any built-in can be shadowed by your own `let` or `fn` of the
  same name.
- Names before `::` (`int::parse`, `json::encode`) are looked up apart from values,
  among the built-in types and the imported modules only: `let int = 5` does not hide
  `int::parse`.

---

## 5.6 Lambdas

A lambda is an anonymous function written with `=>`:

```text
x => x + 1                one parameter, no parentheses
(a, b) => a * b           several parameters
(x: int) => x * 2         optional annotations
() => 42                  no parameters
_ => 0                    an ignored parameter
```

```valo
let inc = x => x + 1
let mul = (a: int, b: int) => a * b
let answer = () => 42
print(inc(1))                                  # → 2
print(mul(6, 7))                               # → 42
print(answer())                                # → 42
print((x => x * x)(9))                         # → 81
print(map([1, 2, 3], x => x * 10))             # → [10, 20, 30]
```

- `=>` at the end of a line opens an indented block:

  ```valo
  let describe = (n: int) =>
    let doubled = n * 2
    let squared = n * n
    doubled + squared
  print(describe(3))                           # → 15
  ```

- Inside brackets line breaks are ignored, so a block-bodied lambda cannot be written
  directly as a call argument; bind it with `let`, or use a local `fn`.
- A lambda body extends **as far to the right as possible**: `x => x + 1 |> f` is
  `x => ((x + 1) |> f)`. Parenthesise the lambda to end it earlier.
- Lambda parameters cannot have defaults (E0101); annotations are optional, and the
  result type cannot be declared on the lambda itself (see
  [§4.11](04-values-and-types.md#411-function-types) for how it gets its types).
- In stack traces a lambda is named `<lambda@line:col>`.

---

## 5.7 Local functions and closures

A `fn` may be defined inside a block. It is visible from its own line to the end of
the block (it is not hoisted), may call itself, and may have defaults, unlike a
lambda. A local `fn` may not call a *later* local `fn` of the same block (E0204);
put functions that call each other at the top level.

Lambdas and local `fn`s are **closures**: they capture the *values* of the
enclosing names they use, when they are created. Since values never change, a
later `let` of the same name does not affect a closure.

```valo
fn make_adder(n: int) -> int -> int
  fn add(x: int) -> int = x + n
  add

let add2 = make_adder(2)
print(add2(40))                                # → 42

let x = 10
let add_x = (y: int) => x + y
let x = 1000                                   # shadows; add_x keeps 10
print(add_x(1))                                # → 11
```

---

## 5.8 Partial application with `_`

`_` in place of an argument makes a call **partial**: instead of calling, it builds a
function that waits for the missing arguments, in left-to-right order.

```valo
fn sub(a: int, b: int) -> int = a - b
let ten_minus = sub(10, _)                     # x => sub(10, x)
let minus_ten = sub(_, 10)                     # x => sub(x, 10)
let two = sub(_, _)                            # (x, y) => sub(x, y)
print(ten_minus(3))                            # → 7
print(minus_ten(3))                            # → -7
print(two(5, 2))                               # → 3
print(map([1, 2], sub(10, _)))                 # → [9, 8]
```

The other arguments (and the callee, if it is an expression) are evaluated **once**,
when the partial is built, not at every call. `_` is only valid as a whole positional
argument; `f(_ + 1)` is E0206. Methods have partials too: `t->label(_)`.

---

## 5.9 The pipe `|>`

`x |> f(a, b)` is `f(x, a, b)`: the value on the left becomes the **first** argument
of the call on the right. If the right side is not a call, it is called with the
value: `x |> f` is `f(x)`.

```valo
fn double(x: int) -> int = x * 2
fn sub(a: int, b: int) -> int = a - b

print(5 |> double)                             # → 10
print(5 |> sub(1))                             # → 4
print(1 |> sub(10, _))                         # → 9
5 |> double |> print                           # → 10
```

- If the call on the right contains `_`, the piped value fills the **first** `_`
  instead of becoming the first argument (above: `sub(10, 1)`). Remaining `_`s keep
  it a partial.
- Keyword arguments stay where they are: `x |> scale(by=10)` is `scale(x, by=10)`.
- `x |> r->m(a)` is `r->m(x, a)`.
- `|>` has the **lowest** precedence of the binary operators: `1 + 2 |> f` is
  `f(1 + 2)`.
- A `?` at the end of a stage applies to the whole stage: `x |> f(a)?` is `f(x, a)?`.
- The piped value is evaluated before the callee and the other arguments.
- A line that starts with `|>` continues the previous one, so long pipelines read
  from top to bottom:

```valo
fn scale(x: int, by: int = 2, offset: int = 0) -> int = x * by + offset

let n = 5
  |> scale(offset=1)
  |> scale(by=10)
print(n)                                       # → 110
```

---

## 5.10 Recursion and tail calls

valo has no loop statements. A function that calls itself takes their place, and
the list functions (`map`, `filter`, `reduce`, `each`, comprehensions) cover most
loops over lists.

A call in **tail position**, whose result is the result of the function, is a
**proper tail call**: it reuses the caller's place on the stack, so such recursion
can run any number of times.

```valo
print(is_even(100001))                         # → false

fn is_even(n: int) -> bool = if n == 0 then true else is_odd(n - 1)
fn is_odd(n: int) -> bool = if n == 0 then false else is_even(n - 1)

fn count_down(n: int) -> ()
  if n == 0: print('lift-off')
  else: count_down(n - 1)

count_down(1000000)                            # → lift-off
```

In tail position are: the body of a `fn` or lambda, the branches of an `if`, the
arms of a `match` and the clauses of a `fn`, and the last line of a block there. Not
in tail position: operands (also of `and`/`or`), arguments, the right side of a
`let`, conditions, guards and `f(…)?`.

Calls that are not tail calls nest; more than 200 000 nested calls end the
program with R0301:

```valo
fn depth(n: int) -> int = if n == 0 then 0 else 1 + depth(n - 1)
print(depth(100000))                           # → 100000
print(depth(1000000))                          # error[R0301]: stack overflow: more than 200000 nested calls
```

A function that calls itself **through a built-in** that calls back, such as
`map(kids, walk)` or a comprehension inside `walk`, or through a special method
([§7.5](07-records-and-classes.md#75-special-methods)), may nest only 200 deep. Walk
deep structures with a tail-recursive function and an explicit list of work instead.

---

## 5.11 Accumulators `@acc` and checked tail calls `@tail`

Making a recursive function tail-recursive usually needs extra parameters that carry
the result so far. `@acc(…)` above a `fn` declares them as **accumulators**: private
values that only the function itself reads and sets. Callers see a function without
them.

```valo
@acc(sum = 0)
fn sum_to(n: int) -> int =
  if n == 0 then sum else sum_to(n - 1, sum=sum + n)

@acc(a = 0, b = 1)
fn fib(n: int) -> int
  | 0 ~> a
  | n ~> fib(n - 1, a=b, b=a + b)

print(sum_to(100000))                          # → 5000050000
print(fib(10))                                 # → 55
print(map([1, 2, 3], sum_to))                  # → [1, 3, 6]
```

- Each accumulator needs a **start value** (E0804). It is not a default computed
  once: it is evaluated on **every call from outside**, after the parameters are
  checked, and may use the parameters, `self` and the accumulators before it. A type
  is optional (`top: int | none = none`) and is then checked on every call.
- An **own call** is a call of the function inside itself, by its name (in a method:
  `x->m(…)` on a value known to be of its type). It sets accumulators by keyword. All
  arguments see the old values, so `a=b, b=a + b` means the same in either order.
- A **tail** own call keeps every accumulator it does not name.
- Any **other** own call must name all of them (E0802), because both carrying on and
  starting over could be meant: `fib(n - 1, a=a, b=b)`.
- Every other call starts over: from outside, through a value (`map(xs, fib)`,
  `let g = fib`), and from another function. Passing an accumulator from outside,
  `fib(10, a=1)`, is E0424. Note the difference between `map(kids, walk)`, where each
  call starts over, and `map(kids, k => walk(k, depth=depth + 1))`, an own call inside
  a lambda, which must name the accumulators.
- Functions that call each other carry no accumulators between them.
- Nothing is returned automatically; for several results return a tuple or a record.

```valo
@acc(i = 0, total = 0, top: int | none = none)
fn stats(xs: list<int>) -> (int, int | none)
  if i == len(xs): (total, top)
  else: stats(xs, i=i + 1, total=total + xs[i], top=larger(top, xs[i]))

fn larger(a: int | none, b: int) -> int
  match a:
    none ~> b
    x: int ~> if x > b then x else b

print(stats([3, 9, 4]))                        # → (16, 9)
```

`@tail` makes the compiler check that **every** own call is a tail call (E0801). It
changes nothing when the program runs, and works with or without `@acc`:

```valo
@tail
@acc(r = 1)
fn fact(n: int) -> int = if n <= 1 then r else fact(n - 1, r=r * n)

print(fact(20))                                # → 2432902008176640000
```

- Decorators stand directly above their `fn`, one per line, in any order, at the
  same indentation; line breaks are free inside the parentheses. `@acc` and `@tail`
  are the only ones (E0803), and you cannot define others.
- They are allowed on top-level functions (also `pub`), local functions and methods,
  not on the members of an overload family: put the loop in a helper function.
- Growing a list with `out=out->append(x)` in a tail call takes constant time per
  element; leave such an accumulator without a type, as a `list<int>` annotation is
  checked element by element on every call. Text grown with `s=s + c` is copied every
  time; collect a list and join it with `\*`.

---

## 5.12 Overloads

`overload fn` gives a function another version for other types. Which one runs is
decided by the values of the arguments, when the call runs:

```valo
fn add(a: int, b: int) -> int = a + b
overload fn add(a: float, b: float) -> float = a + b
overload fn add(a: any, b: any) -> str = '{a}{b}'

print(add(1, 2))                                # → 3
print(add(1.5, 2.0))                            # → 3.5
print(add('x', 2))                              # → x2
print(map([1, 2], add(10, _)))                  # → [11, 12]
```

- The **family** is all versions of one name in one file, at the top level. The
  first is a plain `fn` above the others (E0603); `pub` on it exports the family.
  Other files cannot add versions.
- All versions have the same parameters: the same names, in the same order, the same
  ones with a default (E0601). Their types, and the values of the defaults, may
  differ.
- Only the parameters **without** a default count, and only their outer type:
  `list<int>` stands for every list, `T ! err` for every result. The chosen version
  then checks its annotations as usual.
- The **most specific** version wins, whatever the order they are written in: `int`
  before `int | none`, before `any` or a type variable. Two versions that accept the
  same arguments, or overlap without one being more specific, are a compile error
  (E0602), so a call is never ambiguous.
- If no version accepts the arguments, the program stops with R0209, which lists them.
- The result type plays no part. Records and classes are types like any other, so
  overloads can tell them apart ([§7.8](07-records-and-classes.md#78-types-in-patterns-and-overloads)).
