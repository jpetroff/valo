# The valo language manual

valo is a small, functional scripting language: indentation-based, expression-oriented,
with immutable values, strict type annotations that are checked when the program runs,
errors as values, and a compiler and virtual machine written in Rust. This manual
describes the language as it is implemented today. How the compiler and VM are built
is described in the [implementation docs](../impl/README.md).

## Chapters

| # | Chapter | What it covers |
|---|---------|----------------|
| 1 | [Core syntax](01-core-syntax.md) | source text, lines and indentation, comments, names and keywords, literals, string interpolation and formats, operators and precedence |
| 2 | [Formal grammar](02-grammar.md) | the normative specification: lexical grammar, layout algorithm, EBNF, binding powers, desugaring, static rules |
| 3 | [Running and compiling](03-running-and-tooling.md) | `valo run`, `check`, `fmt`; flags, exit codes, environment variables; VS Code, language server, debugger, Prettier |
| 4 | [Values and types](04-values-and-types.md) | int, float, bool, none, str, regex, list, tuple, dict, comprehensions, functions as values, type annotations, equality and order, function types |
| 5 | [Bindings and functions](05-bindings-and-functions.md) | `let`, scope and globals, `fn`, generics, keyword arguments and defaults, lambdas, closures, partials with `_`, the pipe, tail calls, `@acc`, `@tail`, overloads |
| 6 | [Control flow and errors](06-control-flow-and-errors.md) | `if`, blocks, `match` and patterns, clauses, `ok`/`err` and `?`, unhandled errors, `assert`, runtime errors, repetition |
| 7 | [Records, classes and methods](07-records-and-classes.md) | `def`: aliases, records, methods, classes, special methods, operator methods, generic types |
| 8 | [Modules and libraries](08-modules-and-libraries.md) | `import`, `pub`, module paths, the library search path, writing a library |
| 9 | [Standard functions and libraries](09-standard-library.md) | the prelude, methods of the built-in types, `io`, `fs`, `env`, `tty`, `json`, `tree`, `task`, `time`, `proc`; the libraries `term`, `layout`, `prompt` |
| 10 | [Native libraries (future)](10-native-libraries-future.md) | the planned way to add modules written in Rust; **not implemented** |
| 11 | [States and loops](11-states-and-loops.md) | `@state`, `with` loops in frames, `set`, `defer`, `on`, `immediate_set`, keys and clocks as sources, tasks, child loops |
| A | [Error codes](appendix-a-error-codes.md) | every `E` and `R` code with its meaning |

New to valo? Read chapters 1, 4, 5 and 6 in order; chapter 9 is a reference to come
back to. Every program in the manual runs as shown: a comment `# → text` is what the
line prints, and a block after a program without arrows is all that it prints.

## At a glance

```valo
import json

def disk as
  host: str
  used: int
  fn level() -> str
    if self.used > 90: 'crit'
    elif self.used > 80: 'warn'
    else: 'ok'

fn parse_line(line: str) -> disk ! err
  match line:
    '{host} {used: int}%' ~> ok(disk(host=host, used=used))
    _ ~> err('cannot read: {line}')

@acc(i = 0, out = [])
fn parse_all(lines: list<str>) -> list<disk> ! err
  if i == len(lines): ok(out)
  else: parse_all(lines, i=i + 1, out=out->append(parse_line(lines[i])?))

let disks = parse_all('nas 93%\npi 41%\nmac 85%'->lines())?
each(disks, d => print('{d.host:<4} {d.used:>3}% {d->level()}'))
let worst = max(disks, key=d => d.used)
print(json::encode({'worst': worst.host, 'count': len(disks)}))
```
```text
nas   93% crit
pi    41% ok
mac   85% warn
{"worst":"nas","count":3}
```

- Indentation-based blocks, no `;`, no braces; everything is an expression, there is
  no `return` and no `for`/`while` statement.
- `let` bindings are immutable and all values are immutable; rebinding shadows.
- Type annotations are required on `fn` parameters and results, and are checked
  strictly when the program runs; many mistakes are found at compile time.
- Lambdas `x => …`, explicit partials `f(a, _)`, pipes `x |> f(a)`.
- Recursion with proper tail calls replaces loops; `@acc` adds private accumulators,
  `@tail` checks tail calls.
- Errors are values: `ok`/`err`, passed on with `?` and `context`.
- `match` with literal, type, result and text patterns; clauses `| 0 ~> …`.
- Records, classes and methods with `def … as`; special methods let your types work
  with `len`, `for`, `in`, `print` and the operators.
- Modules with `import` and `pub`; libraries by name from `libs/` or `VALO_PATH`.
- Programs that wait for keys, clocks and tasks run `with` loops over states: frames,
  `on` lines, `defer` (chapter 11).

## Not in the language yet

Reserved and planned, but not implemented: tagged unions, destructuring of tuples in
patterns and comprehensions, test files and `valo test`, bytecode
files (`valo build`), program arguments, a REPL, and modules written in Rust
([chapter 10](10-native-libraries-future.md)). Using reserved syntax gives E0009.
