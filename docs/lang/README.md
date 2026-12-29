# valo language: read this first

valo is a small functional scripting language (`.vl` files). **No model was trained on
it.** It looks like Python with Rust-style results, but most Python habits are compile
errors. This page is enough for simple programs; the table at the end says which file to
open for the rest.

Work loop: write the file, run `valo check FILE` (compiles, prints nothing when fine, up to
20 errors at once, each with a fix), then `valo FILE`. Trust the compiler over memory.
Look up an error with `grep E0404 docs/lang/appendix-a-error-codes.md`.

## The language in one program

```valo
import json

# A record. Fields are typed; the constructor takes them by name.
def disk as
  host: str
  used: int
  fn level() -> str          # a method; `self` is implicit
    if self.used > 90: 'crit'
    elif self.used > 80: 'warn'
    else: 'ok'

# `T ! err` is a result: ok(value) or err(anything).
fn parse_line(line: str) -> disk ! err
  match line:
    '{host} {used: int}%' ~> ok(disk(host=host, used=used))   # text pattern
    _ ~> err('cannot read: {line}')

# A loop is a tail call; @acc declares its private loop variables.
@tail
@acc(i = 0, out = [])
fn parse_all(lines: list<str>) -> list<disk> ! err
  if i == len(lines): ok(out)
  else: parse_all(lines, i=i + 1, out=out->append(parse_line(lines[i])?))

let disks = parse_all('nas 93%\npi 41%\nmac 85%'->lines())?
each(disks, d => print('{d.host:<4} {d.used:>3}% {d->level()}'))
let hosts = disks
  |> filter(d => d.used > 80)
  |> map(d => d.host)
print(json::encode({'full': hosts, 'max': max(disks, key=d => d.used).used}))
```
```text
nas   93% crit
pi    41% ok
mac   85% warn
{"full":["nas","mac"],"max":93}
```

## Rules that differ from what you know

1. **No statements, no mutation, no `return`, no `for`/`while`, no exceptions, no classes
   with state.** Every construct is an expression; the last line of a block is its value.
2. `let` for every binding. `let x = …` again shadows; the right side sees the old `x`.
3. `if` always needs `else` (for effects: `else: ()`). Conditions must be `bool`.
4. A `fn` needs types on all parameters and the result, and has no `:` after the header:
   `fn f(x: int) -> int = x + 1`, or an indented block below the header.
5. Strings: single quotes only, one line only, `{expr}` always interpolates; write `\{`
   for a brace, or `r'…'`.
6. `.` reads data (field, dict key), `->` calls a method, `::` names a module or type member.
7. Parameters **with** a default are passed by name only; those **without** by position only.
   Record fields are always passed by name.
8. `int` and `float` never mix, not even in `==`. Only `/` accepts both, and it always gives a float.
9. Functions on lists take the list first: `map(xs, f)`, `xs |> map(f)`. They are functions,
   not methods: `map filter reduce each sort sum min max zip enumerate find any all`.
   Methods are few: `xs->append(x)`, `xs->reverse()`, `s->split(',')`, `d->keys()`.
10. Failure is a value. `f(x)?` unwraps an `ok` or returns the `err` from the nearest `fn` or lambda.
11. **An `err` nobody looks at is dropped silently**, except on a top-level line. Inside a
    function write `fs::write(p, s)?`; in a lambda, `?` returns only from the lambda (§6.5).

## Wrong → right

| Habit | valo | Code if wrong |
|---|---|---|
| `x = 1`, `x += 1` | `let x = 1`, `let x = x + 1` (a new binding, not visible outside its block) | E0101 |
| `"text"`, `f'{x}'`, `'''…'''` | `'text {x}'`; long text: `['line 1', 'line 2'] \* '\n'` | E0001 E0004 |
| `'{"a": 1}'` | `r'{"a": 1}'` or `'\{"a": 1\}'` | E0101 |
| `def f(x): …`, `return x` | `fn f(x: int) -> int = x` (`def` makes types) | E0101 |
| `lambda x: x`, `x -> x` | `x => x`, `(a, b) => a + b` | E0101 |
| `a if c else b` | `if c then a else b` | E0101 |
| `if c: f()` alone | `if c: f()` + next line `else: ()` | E0102 |
| `for x in xs: f(x)` | `each(xs, x => f(x))` | E0101 |
| `while …` | a `@tail` fn that calls itself (§5.10) | E0101 |
| `None`, `null`, `True`, `&&`, `!c` | `none`, `true`, `and`, `not c` | E0201 E0001 E0101 |
| `s.upper()`, `len` as `xs.length` | `s->upper()`, `len(xs)` | E0703 |
| `xs.map(f)`, `xs->sort()` | `map(xs, f)`, `sort(xs)` | E0703 |
| `xs[-1]`, `xs[:-1]`, `xs[::2]` | `last(xs)`, `xs[:len(xs) - 1]`, `[xs[i] for i in range(0, len(xs), step=2)]` | R0401 |
| `let (a, b) = p`, `for k, v in …` | `let a = p[0]`; `kv => kv[0]`. No destructuring anywhere | E0101 |
| `match`: `=>`, `1 \| 2`, `(a, b)`, `[x]` patterns | `~>`; one arm per value; match on `p[0]`, or a clause fn with two parameters (§6.4) | E0101 E0009 |
| `print(a, b)` | `print('{a} {b}')` | E0421 |
| `max(a, b)`, `abs(x)`, `round(x)` | `max([a, b])`, `if x < 0 then -x else x`, `'{x:.2}'` or `int(x + 0.5)` | E0421 E0201 |
| `int('5')` | `int::parse('5')` → `int \| none` | E0401 |
| `1.5 * 2`, `x == 0` for a float | `1.5 * 2.0`, `x == 0.0`, `float(n)` | R0201 |
| `'n: ' + 3` | `'n: {3}'` or `str(3)` | R0201 |
| `d1 + d2`, `d[k] = v`, `{1, 2}` | `d1->merge(d2)`, `d->set(k, v)`, `uniq([1, 2])` (no sets) | R0201 E0101 |
| `for k in d` | `d->keys()`, `d->values()`, `d->items()` | R0206 |
| `sort(xs, reverse=true)` | `sort(xs)->reverse()` or `sort(xs, key=x => -x)` | E0424 |
| sort by `(a, b)` | tuples have no order: sort by `b` first, then by `a` (stable) | R0205 |
| `list[int]`, `int?`, `Option<int>` | `list<int>`, `int \| none` | E0101 E0402 |
| `Ok(x)`, `raise`, `try` | `ok(x)`, `err('why')`, `match` or `or_else` | E0201 E0101 |
| `p(1, 2)` for a record | `p(x=1, y=2)`; a copy with changes: `p(**old, y=3)` | E0704 |
| `x is int`, `isinstance` | `int::is(x)`, or `match x:` with `n: int ~> …` | E0101 |
| `'{x:.2f}'`, `'{x:5d}'` | `'{x:.2}'`, `'{x:5}'` | E0012 |
| `;`, `//`, `/* */` | one item per line; comments start with `#` | E0001 |
| `subprocess`, backticks | `$(ls -l {dir})?.stdout` (no shell inside) | E0001 |

## Core signatures

```text
print(x, end='\n')   str(x)   int(x: int|float)   float(x)   len(x)   range(n) | range(a, b, step=1)
map(xs, f)  filter(xs, p)  reduce(xs, init, (acc, x) => …)  flat_map(xs, f)  each(xs, f)
sort(xs, key=f)  min(xs, key=f)  max(xs, key=f)  sum(xs, key=f)  count(xs, p)  find(xs, p)  any(xs, p)  all(xs, p)
zip(a, b)  enumerate(xs)  uniq(xs)  group_by(xs, f)  chunk(xs, n)  take(xs, n)  drop(xs, n)  compact(xs)  head(xs)  last(xs)
get(xs_or_dict, i) -> T | none   or_else(x, default)   ok(v)  err(e)  is_ok(r)  is_err(r)  unwrap(r)  context(r, msg)
str:  ->trim() ->lines() ->words() ->split(sep) ->upper() ->lower() ->replace(a, b) ->starts_with(x) ->contains(x) ->captures(re)
list: ->append(x) ->reverse() ->join(sep) ->index_of(x) ->set(i, x) ->insert(i, x) ->remove_at(i)
dict: ->keys() ->values() ->items() ->set(k, v) ->remove(k) ->merge(d) ->map_values(f)     x in xs|d|s   xs[a:b]
import io fs env json time task proc random http tree tty      io::read_line()  fs::read(path)  env::args()  json::parse(text)
```

Anything not listed here or in [09](09-standard-library.md) does not exist: do not guess names.

## Which file to open

Sections are numbered `## 9.5 …` across all files: `grep -n '^## ' docs/lang/*.md` is the full index, `§9.5` means that heading.

| Need | File |
|---|---|
| literals, formats `{x:>8.2}`, operators, precedence, `$(…)` commands | [01-core-syntax](01-core-syntax.md) |
| exact grammar (EBNF), layout, desugaring | [02-grammar](02-grammar.md) |
| CLI flags, exit codes, environment, formatter, editor tools | [03-running-and-tooling](03-running-and-tooling.md) |
| each built-in type, text operators, regex, annotations, equality | [04-values-and-types](04-values-and-types.md) |
| `fn`, generics, keyword arguments, scope, closures, `_`, `\|>`, tail calls, `@acc`, `overload` | [05-bindings-and-functions](05-bindings-and-functions.md) |
| `if`, `match` and all patterns, clauses, `ok`/`err`/`?`, `assert` | [06-control-flow-and-errors](06-control-flow-and-errors.md) |
| `def`: aliases, records, classes, special and operator methods | [07-records-and-classes](07-records-and-classes.md) |
| `import`, `pub`, search path, writing a library | [08-modules-and-libraries](08-modules-and-libraries.md) |
| **signature of any function or method** | [09-standard-library](09-standard-library.md) |
| programs called from a Rust application | [10-rust-embedding](10-rust-embedding.md) |
| interactive programs: `@state`, `with`, `on`, `defer`, keys, timers | [11-states-and-loops](11-states-and-loops.md) |
| **how to express X**: loops, state machines, folding, caching, parsing, CLI tools | [12-recipes](12-recipes.md) |
| an error code | [appendix-a-error-codes](appendix-a-error-codes.md) |
