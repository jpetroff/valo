# 1. Core syntax

This chapter describes how a valo program is written down: source text, lines and
indentation, comments, names, literals and operators. What the values *mean* is in
[chapter 4](04-values-and-types.md); the normative rules are in the
[formal grammar](02-grammar.md).

Every block marked `valo` in this manual is a complete program that you can save
and run with `valo run file.vl` ([chapter 3](03-running-and-tooling.md)). A
comment `# → text` shows what the line prints; a block below a program, without
the arrow, is all that the program prints.

## Contents

1. [A first program](#11-a-first-program)
2. [Source text and comments](#12-source-text-and-comments)
3. [Lines](#13-lines)
4. [Indentation and blocks](#14-indentation-and-blocks)
5. [Names and reserved words](#15-names-and-reserved-words)
6. [Number, bool, none and unit literals](#16-number-bool-none-and-unit-literals)
7. [String literals](#17-string-literals)
8. [Collection literals](#18-collection-literals)
9. [Operators](#19-operators)
10. [Precedence](#110-precedence)
11. [Items and expressions](#111-items-and-expressions)
12. [Reserved syntax](#112-reserved-syntax)
13. [Commands](#113-commands)

---

## 1.1 A first program

```valo
#!/usr/bin/env valo
# Classify a few disk usage percentages.

fn grade(pct: int) -> str
  if pct > 90: 'crit'
  elif pct > 80: 'warn'
  else: 'ok'

let usages = [40, 85, 97]
for_each(usages)

fn for_each(xs: list<int>) -> ()
  each(xs, pct => print('{pct}% is {grade(pct)}'))
```
```text
40% is ok
85% is warn
97% is crit
```

What this shows:

- A program is a sequence of **lines**. Each line is a `let` binding, a `fn`
  definition, a type definition, an import or an expression. Lines run from top
  to bottom; top-level `fn`s are visible in the whole file, so `for_each` may be
  used before the line that defines it.
- **Indentation** marks blocks, as in Python. There are no braces and no `;`.
- **Everything is an expression.** `if` produces a value; a function's body
  produces its result. There is no `return`, and there are no loops: functions
  that call themselves and list functions such as `each` take their place.
- Strings **interpolate** `{expr}` automatically.

---

## 1.2 Source text and comments

A source file is UTF-8 text with the extension `.vl`. Lines end with `\n`; a `\r`
before it is ignored, so files with Windows line endings work.

`#` starts a comment that runs to the end of the line. A first line such as
`#!/usr/bin/env valo` is therefore an ordinary comment, and makes a valo file
executable on Unix.

`##` lines directly above a `fn`, `let`, `def`, field or method are its
**documentation**: the editor shows them on hover
([§3.6](03-running-and-tooling.md#36-editor-support)).

```valo
#!/usr/bin/env valo
# a whole-line comment

## The number of seconds in `n` minutes.
fn seconds(n: int) -> int = n * 60

print(seconds(2))   # → 120
```

---

## 1.3 Lines

A line ends at a line break. Blank lines and lines with only a comment are
ignored everywhere, also inside indented blocks.

A line continues on the next physical line in exactly two cases:

1. **Inside brackets.** Between `(` and `)`, `[` and `]`, or `{` and `}`, line
   breaks and indentation are ignored:

   ```valo
   fn add3(a: int, b: int, c: int) -> int = a + b + c
   print(add3(
     1,
     2,
     3,
   ))                                  # → 6
   ```

2. **Before a `|>`.** A line whose first token is `|>` continues the previous
   line, whatever its indentation:

   ```valo
   fn double(x: int) -> int = x * 2
   let n = 5
     |> double
     |> double
   print(n)                            # → 20
   ```

There is no `\` line continuation: a `\` at the end of a line is a text operator
([§1.9](#19-operators)) that is missing its right operand.

A string literal must end on the line where it starts, even inside brackets
(E0004); write `\n` for a line break inside a string.

---

## 1.4 Indentation and blocks

An indented **block** is a sequence of lines that are indented more than the line
before them. Its value is the value of its last line.

```valo
fn classify(n: int) -> str
  if n < 0:
    'negative'
  else:
    if n == 0: 'zero'
    else: 'positive'

print(classify(-3))                     # → negative
```

- Indent with **spaces** or with **tabs**, but not both in one file. The first
  indented line decides; a block indentation that uses the other character, or
  mixes the two, is an error (E0006). Two spaces per level is the house style, and
  what `valo fmt` writes ([§3.4](03-running-and-tooling.md#34-valo-fmt)).
- Each tab counts as one column. Since a file never mixes the two, levels compare
  exactly as an editor shows them, whatever its tab size. Only the indentation that
  opens and closes blocks counts: lines inside brackets and `|>` lines may align
  with spaces after tabs.
- Any width works, as long as it is consistent: a line indented more than the
  previous one opens a block; a line indented less must return to the column of an
  enclosing block (E0003 otherwise).
- A block may only open where one is expected: after a `:` that ends an
  `if`/`elif`/`else` line, after a `=>` or `~>` that ends a line, after a `fn`
  header, after a `=` that ends a `fn` header, below `match …:` and `def … as`, and
  before the `elif`/`else` lines of an `if`
  ([§6.1](06-control-flow-and-errors.md#61-if)). An indented line anywhere else is
  E0101.
- A block cannot end with a `let` or a `fn` (E0104): its last line is its value.

---

## 1.5 Names and reserved words

A name starts with a letter or `_` and continues with letters, digits and `_`.
Letters may be any Unicode letters. Names are case-sensitive; by convention
everything, also types, is written in lower case.

```valo
let user_count = 3
let Δt = 2
let _tmp = 1
print(user_count * Δt + _tmp)           # → 7
```

These words are **reserved** and cannot be used as names:

```text
and       as        assert    def       elif      else      false
fn        for       from      if        import    in        let
match     mock      none      not       or        overload  pub
self      test      then      true
```

`test` and `mock` are reserved for features that are not implemented yet
([§1.12](#112-reserved-syntax)). Words that look like keywords but are not, and
may be used as names: `ok`, `err`, `any`, `tail`, `acc`, and the names of the
built-in types (`int`, `str`, …), which live in a namespace of their own
([§4.9](04-values-and-types.md#49-type-annotations)).

The single underscore `_` is special: it discards a value (`let _ = …`), names an
unused parameter, marks a missing argument (`f(a, _)`,
[§5.8](05-bindings-and-functions.md#58-partial-application-with-_)), and matches
anything in a pattern. It can never be read (E0206).

---

## 1.6 Number, bool, none and unit literals

### Integers

```valo
print(42)               # → 42
print(1_000_000)        # → 1000000
print(0xff)             # → 255
print(0o755)            # → 493
print(0b1010)           # → 10
```

- `0x`, `0o` and `0b` start hexadecimal, octal and binary numbers.
- `_` may stand **between two digits**: `1_000` is fine; `_1`, `1_` and `1__0` are
  errors (E0010).
- A decimal integer cannot have **leading zeros**: `007` is an error (write `0o7`
  for octal). `0` and `00` are allowed.
- A literal outside the 64-bit range is an error (E0002). A negative number is the
  operator `-` applied to a literal, so the smallest `int` is written
  `-9223372036854775807 - 1`.
- A number directly followed by a letter (`12abc`, `0x1g`) is E0010.

### Floats

A float literal has a fraction, an exponent, or both:

```valo
print(1.5)              # → 1.5
print(2e3)              # → 2000.0
print(1.25e-2)          # → 0.0125
print(1_000.5)          # → 1000.5
```

A fraction needs a digit after the dot: `1.` followed by a non-digit is the
integer `1` followed by `.`. There is no leading-dot form (`.5`). There are no
literals for infinity and NaN; `float::parse('inf')` makes one.

### Booleans, none and unit

```valo
print(true)             # → true
print(false)            # → false
print(none)             # → none
print(())               # → ()
```

`none` is the "no value" value; `()` is the **unit** value, the result of an
expression that has nothing useful to return, such as `print(…)`
([§4.4](04-values-and-types.md#44-bool-none-and-unit)).

---

## 1.7 String literals

A string is written in **single quotes**: `'text'`. A `"` inside it is an ordinary
character; `"text"` is an error (E0001).

### Interpolation

Every ordinary string literal interpolates: `{…}` holds any expression, whose value
is converted to text as `str(x)` does.

```valo
let a = 2
let b = 3
print('{a} + {b} = {a + b}')            # → 2 + 3 = 5
print('nested: {'inner {a * 10}'}')     # → nested: inner 20
print('{1.5} {true} {none} {[1, 'x']}') # → 1.5 true none [1, 'x']
```

`{}` with nothing inside is an error (E0008), and an interpolation must be closed on
its line (E0007).

### Escapes

| Escape      | Meaning                          |
|-------------|----------------------------------|
| `\n`        | line feed                        |
| `\t`        | tab                              |
| `\r`        | carriage return                  |
| `\0`        | NUL character                    |
| `\'`        | `'`                              |
| `\\`        | `\`                              |
| `\{`        | literal `{`                      |
| `\}`        | literal `}`                      |
| `\u{1F600}` | Unicode scalar, 1–6 hex digits   |

Any other `\x` is an error (E0005). A lone `}` in string text is a literal `}`; only
`{` must be escaped.

```valo
print('tab:\tend')                      # → tab:	end
print('quote: \' backslash: \\')        # → quote: ' backslash: \
print('braces: \{x} and }')             # → braces: {x} and }
print('smile: \u{1F600}')               # → smile: 😀
```

### Format specifications

A `:` before the closing `}` of an interpolation starts a **format**:
`[[fill] align] [+] [0] [width] [,] [.digits] [kind]`, with no space after the `:`.

```valo
let name = 'disk'
let pct = 91.256
let n = 1234567
print('[{name:<8}] [{name:>8}] [{name:*^8}]')   # → [disk    ] [    disk] [**disk**]
print('[{pct:.1}] [{pct:8.2}] [{0.256:.0%}]')   # → [91.3] [   91.26] [26%]
print('[{n:,}] [{42:05}] [{255:x}] [{5:+}]')    # → [1,234,567] [00042] [ff] [+5]
print('[{1234.5:e}] [{10:b}] [{8:o}] [{255:X}]') # → [1.2345e3] [1010] [10] [FF]
```

| Part      | Meaning |
|-----------|---------|
| `<` `>` `^` | align left, right or centred, after an optional fill character. Without one, numbers stand on the right and everything else on the left |
| `+`       | show the sign of positive numbers |
| `0`       | fill a number with zeros after its sign |
| width     | at least so many characters (at most 10000) |
| `,`       | separate thousands |
| `.digits` | round a float to so many digits; cut a str to so many characters |
| kind      | `x` `X` `b` `o` for ints; `e` (exponent) and `%` (times 100) for numbers |

A format that does not fit the value (`'{'a':x}'`) is a runtime error R0206, a
malformed one a compile error E0012. `str::format(x, '>8')` applies a format made at
run time ([§9.2](09-standard-library.md#92-paths-of-the-built-in-types)).

### Raw strings and regex literals

`r'…'` is a **raw** string: no escapes and no interpolation. `re'…'` is a
**regular expression**, raw in the same way and checked when the program is
compiled (E0011). Neither can contain `'` (in a regex write `\x27`).

```valo
print(r'C:\temp\{name}')                # → C:\temp\{name}
print(re'\d+')                          # → re'\d+'
print('a1b22' \?? re'\d+')              # → ['1', '22']
```

Regular expressions and the text operators such as `\??` are described in
[§4.5](04-values-and-types.md#45-str).

---

## 1.8 Collection literals

```valo
print([1, 2, 3])                        # → [1, 2, 3]
print((1, 'a'))                         # → (1, 'a')
print((1,))                             # → (1,)
print({'host': 'nas', 'port': 22})      # → {'host': 'nas', 'port': 22}
print([x * x for x in range(4)])        # → [0, 1, 4, 9]
print({k: len(k) for k in ['a', 'bb']}) # → {'a': 1, 'bb': 2}
```

- A **list** is written in brackets, a **tuple** in parentheses with at least one
  comma (`(1)` is just `1`), a **dict** in braces with `key: value` entries.
- A trailing comma is allowed in all of them, and since line breaks inside brackets
  are ignored, they may span several lines.
- **Comprehensions** build a list or a dict from other lists
  ([§4.7](04-values-and-types.md#47-comprehensions)).

---

## 1.9 Operators

| Operator | Meaning | Chapter |
|----------|---------|---------|
| `+  -  *  /  //  %  **` | arithmetic; `+` also joins strs and lists, `*` repeats them | [§4.2](04-values-and-types.md#42-int), [§4.5](04-values-and-types.md#45-str) |
| unary `-` | negation | |
| `==  !=  <  <=  >  >=` | comparison; chains like `a < b <= c` | [§4.10](04-values-and-types.md#410-equality-and-order) |
| `in`, `not in` | membership | [§4.6](04-values-and-types.md#46-list-tuple-and-dict) |
| `and  or  not` | logic, on bools only | [§4.4](04-values-and-types.md#44-bool-none-and-unit) |
| `\  \*  \?  \??  \-  \/` | text operators: split, join, matches, find all, remove, replace | [§4.5](04-values-and-types.md#45-str) |
| `|>` | pipe: `x |> f(a)` is `f(x, a)` | [§5.9](05-bindings-and-functions.md#59-the-pipe-) |
| `f(…)` | call | [§5.4](05-bindings-and-functions.md#54-calls-and-keyword-arguments) |
| `x[i]`, `x[a:b]` | index, slice | [§4.6](04-values-and-types.md#46-list-tuple-and-dict) |
| `d.key` | a dict entry or record field | [§4.6](04-values-and-types.md#46-list-tuple-and-dict), [§7.2](07-records-and-classes.md#72-records) |
| `x->m(…)` | method call | [§7.3](07-records-and-classes.md#73-methods) |
| `x?` | unwrap a result or return its `err` | [§6.5](06-control-flow-and-errors.md#65-results-ok-err-and-) |
| `x => …` | lambda | [§5.6](05-bindings-and-functions.md#56-lambdas) |
| `t::name` | a name of a module or of a built-in type | [§8.2](08-modules-and-libraries.md#82-import) |

Other punctuation: `:` (annotations, block-form `if`, `match`), `->` (result types
and method calls), `~>` (match arms), `=` (bindings, defaults, keyword arguments),
`|` (types and clauses), `!` (result types), `@` (decorators), `**` before a record
(spread).

`=~` and `!~` do not exist (E0101 suggests `\?`), and there is no unary `+`.

---

## 1.10 Precedence

From **lowest** to **highest** binding:

| Level | Operators                          | Associativity                          |
|-------|------------------------------------|----------------------------------------|
| 1     | `x => …`, `if … then … else …`, `assert …` | prefix forms that extend as far right as possible |
| 2     | `|>`                               | left                                   |
| 3     | `or`                               | left                                   |
| 4     | `and`                              | left                                   |
| 5     | `not`                              | prefix                                 |
| 6     | `==  !=  <  <=  >  >=`             | chained                                |
| 6     | `in`, `not in`, `\?`               | do not chain                           |
| 7     | `+  -`                             | left                                   |
| 8     | `*  /  //  %`, `\  \*  \??  \-  \/` | left                                  |
| 9     | unary `-`                          | prefix                                 |
| 10    | `**`                               | right; its right operand may be negated: `2 ** -1` |
| 11    | call `f(…)`, index `x[i]`, field `d.key`, method `x->f(…)`, postfix `?` | postfix |

```valo
print(2 ** 3 ** 2)                      # → 512
print(-2 ** 2)                          # → -4
print(1 + 2 * 3 == 7 and not false)     # → true
print(0 < 5 <= 10)                      # → true
fn inc(x: int) -> int = x + 1
print(1 + 2 |> inc)                     # → 4
```

- `-2 ** 2` is `-(2 ** 2)`, and `not a == b` is `not (a == b)`, as in Python.
- `|>` binds loosest of all binary operators: `1 + 2 |> inc` is `inc(1 + 2)`.
- Comparisons **chain**: `a < b <= c` means `a < b and b <= c`, with `b` evaluated
  once. `in`, `not in` and `\?` do not chain: `a < b in c` is E0101; add
  parentheses.
- A lambda, an inline `if` and `assert` take everything to their right:
  `x => x + 1 |> f` is `x => ((x + 1) |> f)`. Parenthesise to end them earlier.
- Parentheses group: `(1 + 2) * 3`. Expressions may nest at most 200 levels deep
  (E0105).

---

## 1.11 Items and expressions

The lines of a file or a block are **items**:

| Item | Example | Where |
|------|---------|-------|
| binding | `let port = 8080` | anywhere ([§5.1](05-bindings-and-functions.md#51-bindings-let)) |
| function | `fn sq(x: int) -> int = x * x` | anywhere ([§5.2](05-bindings-and-functions.md#52-functions-fn)) |
| type | `def disk as …` | top level ([chapter 7](07-records-and-classes.md)) |
| import | `import json` | top of a file ([chapter 8](08-modules-and-libraries.md)) |
| expression | `print(port)` | anywhere |

`pub` before a top-level `let`, `fn` or `def` exports it from its module, and
`overload fn` adds a version to a function ([§5.12](05-bindings-and-functions.md#512-overloads)).
Decorators `@acc(…)` and `@tail` stand on the lines above a `fn`
([§5.11](05-bindings-and-functions.md#511-accumulators-acc-and-checked-tail-calls-tail)).

There are no statements: `if`, `match`, a block and `assert` are expressions and
have a value. The value of a top-level expression line is discarded, unless it is
an `err`, which stops the program
([§6.6](06-control-flow-and-errors.md#66-unhandled-errors)).

---

## 1.12 Reserved syntax

The lexer already recognises these forms, so that programs written today keep
working when they arrive; for now they are rejected with E0009 ("not supported
yet"):

| Syntax                                 | Planned meaning                   |
|----------------------------------------|-----------------------------------|
| `[f(a, b) for (a, b) in pairs]`        | destructuring loop variables      |
| list, tuple and dict patterns, `1 \| 2` in a pattern | richer `match` patterns |
| `def name as` + lines `\| a(…)`        | tagged unions                     |
| `test 'name':`, `mock f = …`           | tests                             |

A backtick is E0001: commands are written `$(…)` ([§1.13](#113-commands)).

---

## 1.13 Commands

`$(…)` runs a program and waits for it; `$&(…)` starts one in the background
(decision S37). Both run **without a shell**: the text between the brackets is
split into arguments where it has unquoted spaces, at compile time, so a value
with spaces or quotes in it never turns into more arguments.

| In a command | Means |
|--------------|-------|
| `word`, `x{n}y` | one argument; text glued to `{…}` stays one argument |
| `{expr}` | the value of `expr` as **one** argument (any value, shown as `str(x)` would) |
| `{*xs}` | one argument per element of the `list<str>` `xs` (none for an empty list) |
| `'two words'`, `''` | one argument with the spaces kept; `''` is an empty argument |
| `a \| b` | a pipeline: what `a` writes is the input of `b` |
| `( … )` | balanced brackets are text: `$(echo (a))` passes `(a)` |
| `\(` `\)` `\\|` `\ ` `\{` `\}` `\'` `\\` | the character itself; also `\;` `\&` `\>` `\<` `\*` `\?` `\~` `\$` `\"` and the string escapes `\n` `\t` … |

```valo
let dir = 'my dir'
let r = $(printf '[%s]\n' {dir} x{1 + 2}y 'two  words')?
print(r.stdout, end='')
print($(printf 'b\na\n' | sort)?.stdout, end='')
```
```text
[my dir]
[x3y]
[two  words]
a
b
```

`$(…)` is `proc::run(argv)` (or `proc::pipe` for a pipeline): its value is
`proc::out ! err`, with the fields `code`, `stdout`, `stderr` and `duration`. A
program that cannot start, runs longer than 30 seconds, or ends with an exit code
other than 0 gives an `err` that names the command and the last line it wrote to
stderr. A pipeline fails when any of its programs fails (pipefail). For a timeout,
input, environment variables, another folder or a failing command that is not an
error, call `proc::run` with options ([§9.9](09-standard-library.md#99-task-time-and-proc)).

`$&(…)` returns a `proc::proc` at once. `p->status()` shows what it has written so
far and whether it still runs, `p->wait()` waits for it (`proc::out ! err`), and
`p->kill()` ends it. A command still running when the program ends is ended too.

The characters a shell would treat specially (`;` `&` `>` `<` `*` `?` `~` `$` `` ` ``
`"`) are E0014 unless they are quoted or escaped: `$(ls > out.txt)` would not
redirect anything, so it is an error with a hint at what to write instead. A command
without its `)` is E0013; an empty command, an empty side of `|`, or `{*xs}` glued to
other text is E0015.

