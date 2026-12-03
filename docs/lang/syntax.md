# valo syntax guide

This guide shows every syntax pattern the current valo implementation
accepts (milestones M0–M8), with small programs you can run. The precise
rules are in the [formal grammar](grammar.md).

Every block marked `valo` below is a complete program:

```bash
valo run example.vl
```

Lines starting with `# →` show what the program prints.

## Contents

1. [A first program](#1-a-first-program)
2. [Source text, lines and indentation](#2-source-text-lines-and-indentation)
3. [Literals](#3-literals)
4. [Strings](#4-strings)
5. [Bindings: `let`](#5-bindings-let)
6. [Operators](#6-operators)
7. [Conditionals: `if`](#7-conditionals-if)
8. [Blocks are expressions](#8-blocks-are-expressions)
9. [Functions: `fn`](#9-functions-fn)
10. [Calls and keyword arguments](#10-calls-and-keyword-arguments)
11. [Lambdas and closures](#11-lambdas-and-closures)
12. [Partial application with `_`](#12-partial-application-with-_)
13. [The pipe `|>`](#13-the-pipe-)
14. [none, results, `?` and `match`](#14-none-results--and-match)
15. [`assert`](#15-assert)
16. [Type annotations](#16-type-annotations)
17. [Built-in functions](#17-built-in-functions)
18. [Lists, tuples, dicts and comprehensions](#18-lists-tuples-dicts-and-comprehensions)
19. [Types: `def`](#19-types-def)
20. [Modules: `import`](#20-modules-import)
21. [Reserved syntax (not implemented yet)](#21-reserved-syntax-not-implemented-yet)

---

## 1. A first program

```valo
#!/usr/bin/env valo
# Classify a few disk usage percentages.

fn grade(pct: int) -> str
    if pct > 90: 'crit'
    elif pct > 80: 'warn'
    else: 'ok'

let limit = 85
let usages = 40
print('{usages}% is {grade(usages)}')       # → 40% is ok
print('{97}% is {grade(97)}')               # → 97% is crit
print(grade(limit) |> str_len)              # → 4
```

What this shows:

- A program is a sequence of **lines**. Each line is a `let` binding, a `fn`
  definition or an expression. Lines run top to bottom.
- **Indentation** marks blocks, as in Python. There are no braces and no `;`.
- **Everything is an expression.** `if` produces a value; a function's body
  produces its result. There is no `return`.
- Strings **interpolate** `{expr}` automatically.

---

## 2. Source text, lines and indentation

### Comments and shebang

`#` starts a comment that runs to the end of the line. `##` lines right above
a `fn` or `let` are its documentation, which the editor shows. A first line such as
`#!/usr/bin/env valo` is therefore an ordinary comment, and makes a valo file
executable on Unix.

```valo
#!/usr/bin/env valo
# a whole-line comment
let x = 1   # a trailing comment
print(x)    # → 1
```

### Logical lines

A line ends at a line break. Blank lines and comment-only lines are ignored
everywhere, including inside indented blocks.

A line may continue on the next physical line in exactly two cases:

1. **Inside brackets.** Between `(` and its `)` (or `[` and `]`) line
   breaks and indentation are ignored (Python's implicit line joining):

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

There is no `\` line continuation.

### Indentation

- Indent with **spaces** (two per level is the house style, and what
  `valo fmt` writes by default) or with **tabs** (one per level) — but not
  both in one file. The first indented line decides; a block indentation
  that uses the other character, or mixes the two, is an error (E0006):

  ```text
  error[E0006]: tab in indentation; this file indents with spaces
  ```

  Only the indentation that opens and closes blocks counts. Lines inside
  brackets and `|>` lines may line up with spaces after tabs, and comment
  and blank lines are free (so `valo fmt --indent tab` writes tabs for the
  levels and spaces to align).
- Each tab counts as one column. Since a file never mixes the two, this
  compares levels exactly as an editor shows them, whatever its tab size.
- Any width works, as long as it is consistent: a line that is indented more
  than the previous one opens a block; a line that is indented less must
  return to the column of an enclosing block (otherwise E0003). The one
  exception is an indented `elif`/`else` line (see [§7](#7-conditionals-if)).
- Indentation is only allowed where a block is expected: after a `:` that
  ends a line (`if`/`elif`/`else`), after `=>` that ends a line, after a
  `fn` header, and after `=` that ends a `fn` header (see
  [§9](#9-functions-fn)), and before the `elif`/`else` lines of an `if`
  ([§7](#7-conditionals-if)). An unexpected indented line is an error (E0101).

```valo
fn classify(n: int) -> str
    if n < 0:
        'negative'
    else:
        if n == 0: 'zero'
        else: 'positive'

print(classify(-3))                     # → negative
```

### Names

A name starts with a letter or `_` and continues with letters, digits and
`_`. Letters may be any Unicode letters. Names are case-sensitive.

```valo
let user_count = 3
let Δt = 2
let _tmp = 1
print(user_count * Δt + _tmp)           # → 7
```

The following words are **reserved** and cannot be used as names:

```text
and     as      assert  def     elif    else    false   fn
for     from    if      import  in      let     match   mock
none    not     or      overload        pub     test    then
true
```

(`test` and `mock` are reserved for features that are not
implemented yet; see [§21](#21-reserved-syntax-not-implemented-yet). `for` and
`in` are used by lists, [§18](#18-lists-tuples-dicts-and-comprehensions); `import`, `from`,
`as` and `pub` by modules, [§20](#20-modules-import); `def` by types, [§19](#19-types-def).)

The single underscore `_` is special: it discards a value (`let _ = …`),
names an unused lambda parameter, or marks a missing argument
(`f(a, _)`). It can never be read (E0206).

---

## 3. Literals

### Integers

`int` is a 64-bit signed integer.

```valo
print(42)               # → 42
print(1_000_000)        # → 1000000   (underscores between digits)
print(0xff)             # → 255       (hexadecimal)
print(0o755)            # → 493       (octal)
print(0b1010)           # → 10        (binary)
```

Rules:

- `_` may only sit **between two digits**: `1_000` is fine; `_1`, `1_` and
  `1__0` are errors (E0010).
- Decimal integers cannot have **leading zeros**: `007` is an error (write
  `0o7` for octal). `0` and `00` are allowed.
- A literal outside the 64-bit range is an error (E0002). The smallest
  `int` is written `-9223372036854775807 - 1`.
- A number directly followed by letters (`12abc`) is an error.

### Floats

`float` is a 64-bit IEEE 754 number. A float literal has a fraction, an
exponent, or both:

```valo
print(1.5)              # → 1.5
print(2e3)              # → 2000.0
print(1.25e-2)          # → 0.0125
print(3.0)              # → 3.0
```

A fraction needs a digit after the dot: `1.` followed by a non-digit is the
integer `1` followed by `.`. There is no leading-dot form (`.5`).

### Booleans, none and unit

```valo
print(true)             # → true
print(false)            # → false
print(none)             # → none
print(())               # → ()
```

- `none` is the "no value" value (see [§14](#14-none-results--and-match)).
- `()` is the **unit** value: the result of an expression that has nothing
  useful to return, such as `print(…)` or `assert …`. It is also the unit
  type in annotations: `-> ()`.

---

## 4. Strings

A string is written in single quotes: `'text'`. A `"` inside it is an ordinary
character; `"text"` is an error (E0001).

### Interpolation

Every ordinary string literal interpolates: `{` … `}` holds any expression,
whose value is converted to text.

```valo
let a = 2
let b = 3
print('{a} + {b} = {a + b}')            # → 2 + 3 = 5
fn greet(name: str) -> str = 'Hello, {name}!'
print(greet('valo'))                    # → Hello, valo!
print('nested: {'inner {a * 10}'}')     # → nested: inner 20
print('{1.5} {true} {()}')              # → 1.5 true ()
```

An interpolation may contain any expression, including another string
literal. `{}` with nothing inside is an error (E0008).

### Formats

A `:` before the closing `}` starts a **format**:
`[[fill] align] [+] [0] [width] [,] [.digits] [kind]`, without a space after the `:`.

```valo
let name = 'disk'
let pct = 91.256
let n = 1234567
print('[{name:<8}] [{name:>8}] [{name:*^8}]')   # → [disk    ] [    disk] [**disk**]
print('[{pct:.1}] [{pct:8.2}] [{0.256:.0%}]')   # → [91.3] [   91.26] [26%]
print('[{n:,}] [{42:05}] [{255:x}] [{5:+}]')    # → [1,234,567] [00042] [ff] [+5]
```

- `<`, `>`, `^` align left, right and centred, after an optional fill character.
  Numbers stand on the right, everything else on the left. The width counts characters.
- `.2` rounds a float, and cuts a text to two characters. `0` fills with zeros, `,`
  separates thousands, `+` shows the sign of positive numbers.
- Kinds: `x` `X` `b` `o` for ints, `e` (exponent) and `%` for numbers. A format that does
  not fit the value is R0206, a malformed one E0012.
- `str::format(x, '>8')` does the same with a format made at run time.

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

Any other `\x` is an error (E0005). A lone `}` in string text is a literal
`}`; only `{` must be escaped.

```valo
print('tab:\tend')                      # → tab:	end
print('quote: \' backslash: \\')        # → quote: ' backslash: \
print('braces: \{x} and }')             # → braces: {x} and }
print('smile: \u{1F600}')               # → smile: 😀
```

### Raw strings

`r'…'` is a raw string: no escapes and no interpolation. A raw string cannot
contain `'`.

```valo
print(r'C:\temp\{name}')                # → C:\temp\{name}
```

### One line only

A string literal — and every interpolation inside it — must end on the line
where it starts (E0004, E0007). Use `\n` for line breaks inside a string.

### Characters and slices

`s[i]` is a character, as a str. `s[a:b]` is the part from index `a` up to `b`
(exclusive); both may be left out. Slices work on lists too ([§18](#18-lists-tuples-dicts-and-comprehensions)).

```valo
let s = 'naïve'
print(s[2] + s[1:4] + s[:2] + s[3:])    # → ïaïvnave
```

A bound after the end is the end; a negative one, and an index outside of the
string, is R0401. Characters are Unicode scalar values, so finding one takes time in
proportion to its index, unless the string is ASCII.

### Concatenation and repetition

`+` joins two strings. Mixing a string with another type is an error; use
interpolation or `str(x)`:

```valo
let n = 3
print('n = ' + str(n))                  # → n = 3
print('n = {n}')                        # → n = 3
```

`s * n` repeats a string or a list, with the number on the right. Zero and negative
numbers give an empty one, so padding needs no test. A result of more than 1 GiB (or
67 million elements) is R0105.

```valo
print('| ' + '-' * 5)                   # → | -----
print('ab' + '.' * (5 - len('ab')))     # → ab...
print([0] * 3)                          # → [0, 0, 0]
```

### Text operators

The operators that start with `\` work on text. Each is also a method.

| Operator        | Method          | Result                                                      |
|-----------------|-----------------|-------------------------------------------------------------|
| `s \ p`         | `s->split(p)`   | the pieces between the matches of `p`; for an int, pieces of so many characters |
| `xs \* sep`     | `xs->join(sep)` | the strs of `xs` with `sep` between them; a list of separators is used in turn |
| `s \? p`        | `s->matches(p)` | whether `p` is found, in a str or in any str of a list      |
| `s \?? p`       | `s->find_all(p)`| all matches in a str, or the strs of a list in which `p` is found |
| `s \- p`        | `s->remove(p)`  | `s` without the matches of `p`                              |
| `s \/ (p, to)`  | `s->replace(p, to)` | the matches replaced by a str, or by what a function makes of each |
| `s \/ {p: to, …}` | `s->rewrite(d)` | every key replaced by its value, in one pass; the longest key wins |

A pattern `p` is a str or a [regex](#regular-expressions).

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

- They bind like `*`, but `\?` like `in`: `not s \? p` is `not (s \? p)`, and it does not
  chain. `(a + b) \ ' '` needs its parentheses.
- To index a result, put it in parentheses: `(s \ ',')[0]`. `s \ ','[0]` would index the
  literal and is E0101.
- `x |> f \ p` is `x |> (f \ p)`, as for every operator.
- A `\` does not continue a line. Use brackets, or start the next line with `|>`.
- `?` is always the postfix operator of [§14](#14-none-results--and-match).

### Regular expressions

`re'…'` is a regex. It is raw, like `r'…'`, and checked when the program is compiled
(E0011); it cannot contain `'` (write `\x27`). Its type is `regex`. Searches take time
in proportion to the text; there are no backreferences and no lookaround.
`regex::new(s)` makes one at run time (`regex ! err`).

```valo
let text = 'a1, b22;c333'
print(text \ re'[,;]\s*')                # → ['a1', 'b22', 'c333']
print(text \?? re'\d+' |> map(int::parse))    # → [1, 22, 333]
print(text \? re'(?i)^A')                # → true
print('x=1' \/ (re'(\w)=(\w)', '$2=$1'))     # → 1=x
print('a1b2' \/ (re'\d', d => '<{d}>'))       # → a<1>b<2>
print('k=v'->captures(re'(\w)=(\w)'))    # → ['k=v', 'k', 'v']
```

In a str that replaces the match of a regex, `$1` and `$name` are groups and `$$` is a
`$`; `${name}` needs a raw string, as `'{name}'` would interpolate. A group that does
not exist is R0206. `\??` gives whole matches, whatever groups there are.

---

## 5. Bindings: `let`

```valo
let port = 8080
let host: str = 'nas'                  # optional type annotation
print('{host}:{port}')                 # → nas:8080
```

- `let` is **mandatory** for every binding; there is no bare `x = 1`.
- Values are **immutable**. To "change" a name, bind it again: a new `let`
  of the same name **shadows** the old one, in the same scope or a nested
  one. The right-hand side still sees the previous binding.

```valo
let text = '  hello  '
let text = text->trim()                # shadows; RHS reads the old `text`
print('[{text}]')                      # → [hello]
```

- `let _ = expr` evaluates `expr` and discards the value:

```valo
let _ = print('side effect')           # → side effect
```

- A `let` is not recursive: its right-hand side cannot refer to the name
  being defined (use `fn` for recursion).

---

## 6. Operators

### Arithmetic

| Operator | Meaning                         | Example          | Result |
|----------|---------------------------------|------------------|--------|
| `+`      | addition / string concatenation | `7 + 2`          | `9`    |
| `-`      | subtraction, unary negation     | `7 - 2`, `-x`    | `5`    |
| `*`      | multiplication                  | `7 * 2`          | `14`   |
| `/`      | **true division, always float** | `7 / 2`          | `3.5`  |
| `//`     | floor division                  | `-7 // 2`        | `-4`   |
| `%`      | floor modulo (sign of divisor)  | `-7 % 3`         | `2`    |
| `**`     | power, right-associative        | `2 ** 3 ** 2`    | `512`  |

```valo
print(7 / 2)                # → 3.5
print(-7 // 2)              # → -4
print(-7 % 3)               # → 2
print(2 ** 3 ** 2)          # → 512
print(-2 ** 2)              # → -4      (that is -(2 ** 2))
print(2.0 ** -1.0)          # → 0.5
```

`int` and `float` never mix implicitly: `1 + 2.0` is a runtime error. The
one exception is `/`, which always produces a float. Convert explicitly with
`float(x)` or `int(x)` (which truncates toward zero); text becomes a number
with `int::parse` / `float::parse`. Integer overflow, an
integer power with a negative exponent, and division by zero are runtime
errors. There is no unary `+`.

### Comparison

`==  !=  <  <=  >  >=` compare values of the same type and produce a `bool`.
Comparisons **chain** as in Python: `a < b <= c` means
`a < b and b <= c`, with `b` evaluated once.

```valo
let x = 50
print(0 < x <= 100)         # → true
print(1 < 2 > 3)            # → false
print(none == 0)            # → false   (anything can be compared to none with ==/!=)
```

Comparing an `int` with a `float` or a `str`, or ordering values that have no
order (`true < false`), is a runtime error.

### Logic

`and`, `or`, `not` take `bool` operands only (a non-bool operand is a runtime
error). `and` and `or` short-circuit.

```valo
let x = 5
print(x > 0 and x < 10)     # → true
print(not x == 5)           # → false   (not binds looser than ==)
print(false or true)        # → true
```

### Precedence

From **lowest** to **highest** binding:

| Level | Operators                          | Associativity                          |
|-------|------------------------------------|----------------------------------------|
| 1     | `x => …`, `if … then … else …`, `assert …` | prefix forms that extend as far right as possible |
| 2     | `|>`                               | left                                   |
| 3     | `or`                               | left                                   |
| 4     | `and`                              | left                                   |
| 5     | `not`                              | prefix                                 |
| 6     | `==  !=  <  <=  >  >=`             | chained                                |
| 6     | `in`, `not in`, `\?`               | not chained                            |
| 7     | `+  -`                             | left                                   |
| 8     | `*  /  //  %`, `\  \*  \??  \-  \/` | left                                 |
| 9     | unary `-`                          | prefix                                 |
| 10    | `**`                               | right (right operand may be negated: `2 ** -1`) |
| 11    | call `f(…)`, index `xs[i]`, field `d.key`, method `x->f(…)`, postfix `?` | postfix                           |

Parentheses group: `(1 + 2) * 3`.

---

## 7. Conditionals: `if`

`if` is an expression, and **both branches are required** (E0102 for a
missing `else`): its value must exist in every case.

### Inline form: `then` / `else`

```valo
let n = 7
let parity = if n % 2 == 0 then 'even' else 'odd'
print(parity)                                  # → odd
print(if n < 0 then 'neg' else if n == 0 then 'zero' else 'pos')   # → pos
```

The inline form has no `elif`; chain with `else if`. Like any expression it
must fit on one logical line — wrap it in parentheses to spread it over
several lines, or use the block form.

### Block form: `:` / `elif` / `else`

```valo
fn grade(p: int) -> str
    if p > 90: 'crit'
    elif p > 80: 'warn'
    else: 'ok'

print(grade(85))                               # → warn
```

Each branch is either an expression on the same line after `:` or an
indented block on the following lines. The two styles can be mixed:

```valo
fn describe(n: int) -> str
    if n > 100:
        let excess = n - 100
        'too big by {excess}'
    elif n < 0: 'negative'
    else: 'fine'

print(describe(130))                           # → too big by 30
print(describe(5))                             # → fine
```

`elif` and `else` start their own lines, either at the same indentation as
the line holding the `if`, or all of them indented further, to set the `if`
apart from the lines that follow. The indented form means the same; the
chain ends at the first line that is indented less again:

```valo
fn label(n: int) -> str
    let kind = if n < 0: 'negative'
        elif n == 0: 'zero'
        else: 'positive'
    '{n} is {kind}'

print(label(-3))                               # → -3 is negative
```

When a branch is an indented block, indented `elif`/`else` lines stand
between the `if` line and the block:

```valo
fn describe2(n: int) -> str
    let s = if n > 100:
            let excess = n - 100
            'too big by {excess}'
        elif n < 0: 'negative'
        else: 'fine'
    s

print(describe2(130))                          # → too big by 30
```

All the `elif`/`else` lines of one `if` have the same indentation (E0101
otherwise), and only they may stand at it: another line there is an
unexpected indentation (E0101). An indented `else` belongs to the innermost
`if` before it. The inline form (`then`/`else`) does not continue on the
next line. The condition must be a `bool` (runtime error otherwise).

---

## 8. Blocks are expressions

An indented block is a sequence of lines; its value is the value of its
**last line**, which must therefore be an expression — a block cannot end
with a `let` or a `fn` (E0104). Names bound inside a block are visible only
until the end of that block.

```valo
let area = if true:
    let w = 3
    let h = 4
    w * h
else: 0
print(area)                                    # → 12
```

At the top level of a file, the last line may be anything. The values of
top-level expression lines are discarded — except an `err`, which stops the
program (see [§14](#14-none-results--and-match)).

---

## 9. Functions: `fn`

### One-line and block bodies

```valo
# `=` body: a single expression
fn add(x: int, y: int) -> int = x + y

# block body: the header line, then an indented block; the value is its last line
fn hyp2(a: int, b: int) -> int
    let aa = a * a
    let bb = b * b
    aa + bb

# a `=` body may sit alone on the next, indented line
fn sum_sq(a: int, b: int) -> int =
    a * a + b * b

print(add(1, 2))                               # → 3
print(hyp2(3, 4))                              # → 25
print(sum_sq(1, 2))                            # → 5
```

A `fn` body never starts with `:` — `fn one() -> int: 1` is an error
(E0101); write `fn one() -> int = 1`. The `:` after a `fn` header is reserved
for a future meaning. A header with neither `=` nor an indented body below it
is also an error (E0101).

### Annotations are required

Every parameter and the return type of a `fn` **must** be annotated (E0410).
A function that returns nothing useful declares `-> ()`:

```valo
fn log(msg: str) -> ()
    print('[log] {msg}')

log('started')                                 # → [log] started
```

(Annotations are checked for well-formedness today; checking values against
them at runtime is planned for a later milestone.)

### Type parameters

A generic function lists its type variables in angle brackets after the name:

```valo
fn first_or<T>(x: T | none, default: T) -> T =
    if x == none then default else x

print(first_or(none, 7))                       # → 7
print(first_or('a', 'b'))                      # → a
```

### Default parameters are keyword-only

A parameter may have a default value. Such parameters:

- must come **after** all required parameters (E0423);
- can only be passed **by name** (E0421 if passed by position);
- have their default evaluated **at each call** that omits them, and the
  default may use earlier parameters.

```valo
fn area(w: int, h: int = 2, scale: int = 1) -> int = w * h * scale
fn span(start: int, stop: int = start + 10) -> int = stop - start

print(area(3))                                 # → 6
print(area(3, h=5))                            # → 15
print(area(3, scale=10, h=5))                  # → 150
print(span(5))                                 # → 10
```

Required parameters are always passed by position (E0424 if passed by name).

### Recursion, hoisting and tail calls

A top-level `fn` is visible in the **whole file**, so functions can call each
other in any order, and a program may use a function before the line that
defines it. Two top-level `fn`s with the same name are an error (E0207); a
later top-level `let` of the same name shadows the `fn` from that line on.

Calls in tail position are **proper tail calls**: they do not grow the stack,
so recursion can replace loops.

```valo
print(is_even(10))                             # → true

fn is_even(n: int) -> bool = if n == 0 then true else is_odd(n - 1)
fn is_odd(n: int) -> bool = if n == 0 then false else is_even(n - 1)

@acc(sum = 0)
fn sum_to(n: int) -> int =
    if n == 0 then sum else sum_to(n - 1, sum=sum + n)

print(sum_to(100000))                          # → 5000050000
```

In tail position are: the body of the `fn`, the branches of an `if` and the
arms of a `match` or the clauses there, and the last line of a block there.
Not in tail position: operands (of `and`/`or` too), arguments, `let`,
conditions, guards and `f(…)?`.

### Accumulators: `@acc`

`@acc(…)` above a `fn` declares **accumulators**: private values that only the
fn itself reads and sets. Callers see a fn without them.

```valo
@acc(a = 0, b = 1)
fn fib(n: int) -> int
    | 0 ~> a
    | n ~> fib(n - 1, a=b, b=a + b)

print(fib(10))                                 # → 55
```

- Each accumulator needs a **start value** (E0804). It is not a default that is
  computed once, as Python readers may expect from a decorator: it runs on
  **every call from outside**, after the parameters are checked, and may use
  the parameters, `self` and the accumulators before it. A type is optional
  (`top: int | none = none`) and then checked on every call.
- An **own call** is a call of the fn inside itself, by its name; in a method,
  `x->m(…)` on a value known to be of its type. It sets accumulators by keyword
  (E0205, E0424 otherwise). All arguments see the old values, so
  `a=b, b=a + b` means the same in any order.
- A **tail** own call keeps every accumulator it does not name.
- Any **other** own call must name all of them (E0802), because both carrying
  on and starting over would make sense: `fib(n - 1, a=a, b=b)`.
- Every other call starts over, also one through a value: `map(xs, fib)`,
  `let g = fib`. From outside, `fib(10, a=1)` is E0424. Note the difference
  between `map(kids, walk)` (each call starts over) and `map(kids, k => walk(k))`
  (an own call inside a lambda: it must name the accumulators).
- Nothing is returned automatically. For several results return a tuple or a
  record.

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

def node as
    name: str
    kids: list<node> = []

@acc(depth = 0)
fn walk(n: node) -> list<str>
    let below = map(n.kids, k => walk(k, depth=depth + 1))
    ['{depth}{n.name}'] + [s for part in below for s in part]

print(walk(node(name='a', kids=[node(name='b')])))    # → ['0a', '1b']
```

Collecting into a list with `out=out->append(x)` takes time in proportion to
its length. Leave such an accumulator without a type: a type `list<int>` is
checked element by element on every call (the return type checks the result
once). Text grown with `s=s + c` is copied every time; collect a list and
`->join` it.

`fib(92)` overflows (R0101) although its result would fit, because the last step
also computes the number after it; `fib(-1)` never meets `0`, so it needs a guard.
Functions that call each other carry no accumulators.

### Checked tail recursion: `@tail`

`@tail` makes the compiler check that **every** own call is a tail call (E0801).
It changes nothing when the program runs, and works with and without `@acc`:

```valo
@tail
@acc(r = 1)
fn fact(n: int) -> int = if n <= 1 then r else fact(n - 1, r=r * n)

print(fact(20))                                # → 2432902008176640000
```

Decorators stand directly above their fn, one per line, in any order, with the
same indentation; line breaks are free inside the parentheses. `@acc` and `@tail`
are the only ones (E0803), and there is no way to define others. They are allowed
on top-level fns (`pub` too), local fns and methods, not on the members of an
overload family: put the loop in a helper fn. `acc` and `tail` are ordinary names
everywhere else.

### Overloads

`overload fn` gives a function another version for other types. Which one runs
is decided by the values of the arguments, when the call runs:

```valo
fn add(a: int, b: int) -> int = a + b
overload fn add(a: float, b: float) -> float = a + b
overload fn add(a: any, b: any) -> str = '{a}{b}'

print(add(1, 2))                                # → 3
print(add(1.5, 2.0))                            # → 3.5
print(add('x', 2))                              # → x2
print(map([1, 2], add(10, _)))                  # → [11, 12]
```

- The **family** is all members of one name in one file, at the top level. The
  first is a plain `fn` above the others (E0603); `pub` on it exports the
  family. Other files cannot add members.
- All members have the same parameters: same names, same order, same ones with
  a default (E0601). Types, and the values of defaults, may differ.
- Only the parameters **without** a default count, and only their outer type:
  `list<int>` stands for every list, `T ! err` for every result. (The chosen
  member then checks its annotations as usual.)
- The **most specific** member wins, in whatever order they are written: `int`
  before `int | none`, before `any` or a type variable. Two members that accept
  the same arguments, or overlap without one being more specific, are a compile
  error (E0602), so a call is never ambiguous.
- If no member accepts the arguments, the program stops with R0209, which lists
  the candidates.
- The return type plays no part.

### Local functions

A `fn` may be defined inside a block. It is visible from its own line to the
end of the block (not hoisted), may call itself, and captures the values of
enclosing locals (a closure). A local `fn` may not call a *later* local `fn`
of the same block (E0204); put mutually recursive functions at the top level.

```valo
fn make_adder(n: int) -> (int) -> int
    fn add(x: int) -> int = x + n
    add

let add2 = make_adder(2)
print(add2(40))                                # → 42
```

---

## 10. Calls and keyword arguments

```text
f()                    no arguments
f(a, b)                positional arguments
f(a, key=v)            keyword arguments come after positional ones
f(a, b,)               a trailing comma is allowed
f(a)(b)                calling the result of a call
```

- Parentheses are mandatory; there is no juxtaposition (`f x`) and no
  automatic currying. Calling with the wrong number of arguments is an error
  (at compile time when the callee is known, E0205; otherwise at runtime).
- A positional argument after a keyword argument is a syntax error.
- Keyword arguments need a callee known at compile time — a `fn`, a
  built-in, or a `let` bound to one of those (E0422 when calling a computed
  function value with keywords).
- Arguments are evaluated left to right, in the order written.

```valo
fn scale(x: int, by: int = 2, offset: int = 0) -> int = x * by + offset
print(scale(5))                                # → 10
print(scale(5, offset=1, by=10))               # → 51
print('no newline', end='')
print('!')                                     # → no newline!
```

---

## 11. Lambdas and closures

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
```

### Block-bodied lambdas

`=>` at the end of a line opens an indented block:

```valo
let describe = (n: int) =>
    let doubled = n * 2
    let squared = n * n
    doubled + squared
print(describe(3))                             # → 15
```

Inside brackets line breaks are ignored, so a block-bodied lambda cannot be
written directly as a call argument; bind it with `let` first.

### How far a lambda extends

A lambda body extends **as far to the right as possible**:
`x => x + 1 |> f` is `x => ((x + 1) |> f)`. Parenthesise the lambda to end it
earlier: `(x => x + 1) |> f`.

### Rules

- Lambda parameters cannot have defaults (use a named `fn`), and annotations
  are optional.
- Lambdas and local `fn`s are **closures**: they capture the *values* of the
  enclosing locals they use, at the moment they are created. Since values are
  immutable, a later `let` of the same name does not affect a closure.

```valo
fn compose(f: (int) -> int, g: (int) -> int) -> (int) -> int =
    x => g(f(x))

let x = 10
let add_x = y => x + y
let x = 1000                                   # shadows; add_x keeps 10
print(add_x(1))                                # → 11
print(compose(y => y + 1, y => y * 2)(5))      # → 12
```

---

## 12. Partial application with `_`

`_` in place of an argument makes a call **partial**: instead of calling, it
builds a function that waits for the missing arguments, in left-to-right
order.

```valo
fn sub(a: int, b: int) -> int = a - b
let ten_minus = sub(10, _)                     # x => sub(10, x)
let minus_ten = sub(_, 10)                     # x => sub(x, 10)
let swap_sub = sub(_, _)                       # (x, y) => sub(x, y)
print(ten_minus(3))                            # → 7
print(minus_ten(3))                            # → -7
print(swap_sub(5, 2))                          # → 3
```

The other arguments (and the callee, if it is an expression) are evaluated
**once**, when the partial is built, not at every call. `_` is only valid as
a whole positional argument; `f(_ + 1)` is an error (E0206).

---

## 13. The pipe `|>`

`x |> f(a, b)` is `f(x, a, b)`: the value on the left becomes the **first**
argument of the call on the right. If the right side is not a call, it is
called with the value: `x |> f` is `f(x)`.

```valo
fn double(x: int) -> int = x * 2
fn sub(a: int, b: int) -> int = a - b

print(5 |> double)                             # → 10
print(5 |> sub(1))                             # → 4    sub(5, 1)
print(1 |> sub(10, _))                         # → 9    the value fills the first `_`
5 |> double |> print                           # → 10
```

- If the call on the right contains `_`, the piped value fills the **first**
  `_` instead of becoming the first argument. Remaining `_`s keep it a
  partial: `x |> f(_, _)` is `f(x, _)`.
- Keyword arguments stay where they are: `x |> scale(by=10)` is
  `scale(x, by=10)`.
- `|>` has the **lowest** operator precedence: `1 + 2 |> f` is `f(1 + 2)`.
- A line starting with `|>` continues the previous line, so long pipelines
  read top to bottom:

```valo
fn scale(x: int, by: int = 2, offset: int = 0) -> int = x * by + offset

let n = 5
    |> scale(offset=1)
    |> scale(by=10)
print(n)                                       # → 110
```

- The piped value is evaluated before the callee and the other arguments.

---

## 14. none, results, `?` and `match`

### none

`none` stands for "no value". A value annotated `T | none` is either a `T` or
`none` — there is no wrapper. Test it with `==` / `!=`, or use the helpers
`or_else` and `unwrap`:

```valo
let a = int::parse(' 42 ')
let b = int::parse('forty-two')
print(a)                                       # → 42
print(b)                                       # → none
print(b == none)                               # → true
print(or_else(b, 0))                           # → 0
```

### Results: `ok` and `err`

Operations that can fail return a **result**: `ok(value)` or `err(e)`.
Its type is written `T ! E`, e.g. `int ! err`.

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

### Propagating errors with `?`

Postfix `?` unwraps a result: on `ok(v)` the expression's value is `v`; on
`err(e)` the enclosing function (the nearest `fn` or lambda) returns
`err(e)` immediately. `?` on a value that is not a result is a runtime error.

`context(result, 'message')` adds a message to an error chain and passes
`ok` values through. It reads well in a pipe: in `x |> f(a)?`, the `?`
applies to the whole stage `f(x, a)`.

```valo
fn parse_port(s: str) -> int ! err
    let n = int::parse(s)
    if n == none then err('not a number: {s}') else ok(n)

fn load(raw: str) -> int ! err
    let port = parse_port(raw) |> context('reading the port')?
    ok(port + 1)

print(load('8080'))                            # → ok(8081)
print(is_err(load('http')))                    # → true
```

`?` binds as tightly as a call: `1 + f(x)?` is `1 + (f(x)?)`.

### Unhandled errors at the top level

A top-level line whose value is an `err` stops the program with exit code 1,
printing the error and its context chain, as if the line ended with `?`. The
same happens for `?` at the top level.

```text
fn inner() -> int ! err = err("bad port")
fn outer() -> int ! err
    let v = inner() |> context("loading config")?
    ok(v)
outer()?            # stops here with exit code 1
print("never")
```

```text
error[R0601]: unhandled err: 'bad port'
   ╭─[ example.vl:5:1 ]   (source box with line 5 shortened here)
  context (outermost first):
    loading config
  origin: inner at example.vl:1:29
  propagated by `?` in:
    outer at example.vl:3:13
    <main> at example.vl:5:1
```

### Pattern matching: `match`

`match` compares a value with patterns, from top to bottom, and evaluates the
first arm that fits. Like `if`, it is an expression.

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
print(describe(ok(1)))                          # → fine: 1
print(describe(err(' disk full ')))             # → failed: disk full
print(describe(1.5))                            # → something else
```

| Pattern                  | Fits                                                   |
|--------------------------|--------------------------------------------------------|
| `1`, `-2.5`, `'a'`, `true`, `none`, `()` | a value of the same type that is equal |
| `n`                      | any value, which `n` then names                        |
| `_`                      | any value                                              |
| `n: int`, `_: int | none`| a value of that type                                   |
| `ok(p)`, `err(p)`        | an `ok` / `err` whose content fits the pattern `p`     |
| `'GET {path}'`           | a str of this form; the holes are named                |
| `re'(?<n>\d+)%'`         | a str in which the regex is found; its named groups are bound |

A **text pattern** takes a str apart:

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
```

A string with holes must fit the **whole** str. A hole is `{name}`, `{_}`, or `{name: T}`
with `int`, `float` (as `int::parse` reads them) or `str`. The start and the end are fixed first, then each hole takes as
little as possible, and the last one the rest. Two holes need text between them (E0606).
A regex must be found somewhere in the str; a group that may be missing is `str | none`.

- The arms are indented below the `match` line; `~>` separates a pattern from
  its value, which may be an indented block.
- A **guard** `if cond` after the pattern must be true as well. It sees the
  names the pattern binds.
- A **bare name always binds** a new name, even if one like it exists. To
  compare with an existing value, use a guard: `x if x == limit ~> …`.
- Values of different types never fit a literal (`1` does not match `1.0`), and
  comparing them in a pattern is not an error, unlike `==`.
- After `:` a `|` belongs to the type. Several patterns in one arm (`1 | 2`),
  list, tuple and dict patterns are not supported yet (E0009).
- `err(e)` gives the content of the err. `err(e)` on the right makes a *new*
  err, with a new origin; use `?` to pass one on unchanged.
- An arm that can never run because an earlier one takes all its values is an
  error (E0604). If no arm fits, the program stops with R0210.
- The value of an arm is in tail position, as in `if`.
- A `match` cannot stand inside brackets, as its arms need lines of their own.

### Clauses

A function that only matches its parameters can be written as **clauses** under
its header:

```valo
fn fib(n: int) -> int
    | 0 ~> 0
    | 1 ~> 1
    | n ~> fib(n - 1) + fib(n - 2)

fn gcd(a: int, b: int) -> int
    | a, 0 ~> a
    | a, b ~> gcd(b, a % b)

print(fib(10))                                  # → 55
print(gcd(1071, 462))                           # → 21
```

- Every line of the body starts with `|`, then one pattern for each parameter
  **without a default**, in order (E0605), an optional guard, and `~>`.
- It means the same as a `match` over those parameters: first fit wins, E0604
  for a clause that can never run, R0210 if none fits. The header stays the
  signature: annotations are checked before the clauses.
- Parameters, also those with a default, can be used by name in guards and
  bodies. A pattern may give a parameter another name.
- Local fns and the members of an overload family may have clauses too.

---

## 15. `assert`

`assert expr` checks that a `bool` expression is `true` and otherwise stops
the program with a runtime error that shows the expression (and, for a
comparison, both sides). It is an expression of type `()`, usable anywhere.

```valo
fn fact(n: int) -> int = if n <= 1 then 1 else n * fact(n - 1)
assert fact(5) == 120
assert 0 < fact(3) <= 6
print('ok')                                    # → ok
```

`assert` extends as far right as possible: `assert a == b` asserts the whole
comparison.

---

## 16. Type annotations

Annotations appear after `:` on `let` bindings and parameters and after `->`
on `fn` return types. Types live in their own namespace, separate from
values.

| Syntax               | Meaning                                     |
|----------------------|---------------------------------------------|
| `int`, `float`, `bool`, `str` | scalar types                       |
| `none`               | the type of `none`                          |
| `()`                 | the unit type                               |
| `any`                | any value                                   |
| `err`                | the error payload type                      |
| `list<int>`          | list whose elements are all `int`           |
| `dict<str, int>`     | dict whose keys are all `str` and values all `int` |
| `tuple<int, str>`, `(int, str)` | tuple of an `int` and a `str`    |
| `T | none`           | union / optional                            |
| `T ! err`            | result: `ok(T)` or `err(e)`                 |
| `int -> int`         | function type                               |
| `(int, int) -> int`  | function of two parameters                  |
| `() -> str`          | function of no parameters                   |
| `T`                  | a type variable declared in `fn f<T>(…)`    |
| `disk`, `shapes::disk` | a type made by `def` ([§19](#19-types-def)) |

Precedence in types, from loosest to tightest: `->` (right-associative) <
`!` < `|`. So `int | none ! err` is a result of an optional `int`, and
`int -> int -> int` is `int -> (int -> int)`. Parentheses group:
`(int | none) -> str`.

```valo
let r: int | none ! err = ok(none)
let f: (int, int) -> int = (a, b) => a + b
let g: int -> int -> int = a => b => a * b
print(f(2, 3) + g(4)(5))                       # → 25
```

Unknown type names (E0402) and the wrong number of type arguments
(`list<int, int>`, E0403) are compile errors.

**Annotations are checked when the program runs** (strict, like Pydantic's
strict mode): a value that does not match stops the program with R0204.
Nothing is converted — an `int` is not a `float`.

- `let x: T = e` checks the value of `e`; parameters are checked when the
  function starts (also defaults, and also calls through a function value);
  the return type is checked when the function returns, even after tail
  calls.
- `list<T>` checks every element and names the first bad one:
  `binding rows: expected list<list<int>>, but element [2][2] is str ('5')`.
  `tuple<A, B>` checks the length and every element; `dict<K, V>` checks every
  key and value (`but element ['b'][2] is …`, `but a key is …`).
- Before `->`, `(A, B)` lists two parameters. A function of one parameter that
  is a tuple is written `tuple<A, B> -> R`.
- `T | none` accepts `none` or a `T`. `T ! err` accepts any `err` and an
  `ok(v)` whose `v` is a `T` — a plain `T` is *not* wrapped in `ok` for you
  (the message says `wrap the value in ok(...)`).
- A function type checks the *declared* types of the function (below). Type
  variables (`T`) and `any` accept everything.
- A literal that cannot match is found at compile time (E0401), as the value
  of a `let`, as a default, and as an argument of a call to a known function
  (`s->split(5)`, `area('1', _)`):

```valo
let ratio: float = 1          # error[E0401]: binding ratio: expected float, got int (1)
fn mean(xs: list<float>) -> float = reduce(xs, 0.0, (a, x) => a + x) / float(len(xs))
print(mean([1.0, 2.0]))       # → 1.5
print(mean([1, 2]))           # error[R0204]: parameter xs of mean: expected list<float>, but element [0] is int (1)
```

### Function types

`(A, B) -> R` accepts a function that takes an `A` and a `B` and returns an `R`.
It is compared with the function's own signature once, when the value is
checked. After that the function can be called, captured by nested functions
at any depth, or passed on.

```valo
fn app(f: int -> int, n: int) -> int
    fn inner(k: int) -> int = f(k)             # f is captured
    inner(n)
fn bad(n: int) -> str = str(n)
print(app(x => x + 1, 3))                      # → 4
print(app(bad, 3))                             # error[E0404]: parameter f of app: expected int -> int, got int -> str
```

- The function may take more than it must, and return less than it may:
  `int | none -> int` fits `int -> int | none`, not the other way round.
  Function types inside are compared in the same way.
- A parameter `any` means *any value*: `fn sq(x: int) -> int` does not fit
  `any -> int`. For "some type" use a type variable: `fn app<T>(f: T -> int, x: T)`.
- A generic function takes the types that are wanted: `fn id<T>(x: T) -> T`
  fits `int -> int`.
- A **lambda** takes its types from where it is written: the parameter it is
  passed to, a `let x: int -> int = …`, a default, a field, a result type, also
  inside `if`, `match`, a list, tuple or dict, or `ok(…)`. They are checked when it runs.
  In any other place its result is not declared, and it fits only a function
  type with the result `any` (or a type variable):

```valo
let g = x => x + 1
print(app(g, 3))                               # error[R0204]: … help: give it a type: `let g: int -> int = …`
let h: int -> int = x => x + 1
print(app(h, 3))                               # → 4
```

- `add(1, _)` has the types of `add`. A built-in (`map(xs, x => …)`) checks
  what its function returns itself. An overloaded `fn` fits if one member does;
  which member a call reaches depends only on the number of parameters of a
  function argument, so a lambda passed to an overloaded `fn` must be declared first.
- Calls through a function type are checked while compiling, also in nested
  functions: `f(1, 2)` is E0205, `f('a')` E0401.
- The pattern `f: int -> int` matches by the same rules.

---

## 17. Built-in functions

These are always available (the *prelude*). Like any global name, they can
be shadowed by a `let` or `fn` of the same name.

Some belong to a type and are written as a **path**, `type::name`:
`int::parse('42')`. A path is a function like any other (`map(xs, int::parse)`,
`int::parse(_)`). Names before `::` are looked up apart from values, so no
`let` or parameter can hide them: after `let int = 5`, `int::parse` still works.
An unknown name before `::` is E0507, an unknown name after it E0503.

`fs`, `io`, `json`, `tree`, `env` and `tty` are standard modules: `import fs`, …
([§20](#20-modules-import)).

| Function                        | Result                                                    |
|---------------------------------|-----------------------------------------------------------|
| `print(x, end='\n')`            | writes `x` then `end`; strings print without quotes; `()` |
| `int(x)`                        | `float` → `int`, truncating toward 0; an `int` unchanged  |
| `float(x)`                      | `int` → `float`; a `float` unchanged                      |
| `str(x)`                        | text form of any value                                    |
| `int::parse(s)`, `float::parse(s)` | the number in `s` (whitespace ignored), or `none`         |
| `int::is(x)`, `float::is(x)`, `bool::is(x)`, `str::is(x)`, `regex::is(x)`, `list::is(x)`, `dict::is(x)`, `tuple::is(x)` | whether `x` is of that type |
| `ok(v)`, `err(e)`               | build a result                                            |
| `is_ok(r)`, `is_err(r)`         | test a result                                             |
| `context(r, msg)`               | add `msg` to an `err`'s chain; `ok` passes through        |
| `unwrap(x)`                     | value of `ok`; runtime error for `err` or `none`; else `x`|
| `or_else(x, default)`           | `default` for `none` or `err`; value of `ok`; else `x`    |
| `io::read_line()`               | next line of standard input, or `none` at the end         |
| `fs::read(path)`                | `ok(text)` or `err('cannot read …')`                      |
| `fs::write(path, content)`      | `ok(())` or `err('cannot write …')`                       |
| `json::parse(text)`             | `ok(value)` or `err('invalid JSON at 1:5: …')`            |
| `json::encode(x, indent=0)`     | `x` as JSON text; also `sort_keys=`, `ascii=`             |
| `json::minify(t)`, `json::indent(t, width=2)` | JSON text `t` rewritten, or an `err`        |
| `json::escape(s)`, `json::unescape(s)` | the body of a JSON string and back                 |
| `json::new(text)`, `json(d)`    | a JSON object ([§20](#20-modules-import))                 |
| `env::get(name)`                | an environment variable, or `none` if it is not set       |
| `tty::input()`, `tty::output()` | whether standard input / output is a terminal             |
| `tty::size()`                   | `(columns, rows)` of the terminal, or `none`              |
| `tty::width(s)`                 | terminal columns that `s` takes                           |
| `tty::raw(f)`                   | `f()`, in raw mode; `f` returns a result ([§20](#20-modules-import)) |
| `tty::read_key()`               | `ok(name)` of the next key; only inside of `tty::raw`     |
| `len(x)`                        | number of elements of a list, tuple or dict, or characters of a str |
| `get(xs, i)`                    | `xs[i]`, or `none` when `i` is out of range or a missing key |
| `dict(pairs)`                   | a dict from a list of `(key, value)` tuples               |
| `range(n)`, `range(a, b)`       | `[0, …, n-1]`, `[a, …, b-1]`                              |
| `map(xs, f)`                    | `[f(x) for x in xs]`                                      |
| `filter(xs, p)`                 | the elements for which `p` returns `true`                 |
| `reduce(xs, init, f)`           | `f(…f(f(init, x0), x1)…)`                                 |
| `flat_map(xs, f)`               | the lists `f(x)` joined                                   |
| `each(xs, f)`                   | calls `f(x)` for every element; `()`                      |
| `head(xs)`, `last(xs)`          | the first / last element of a list, tuple or str, or `none` |
| `sort(xs, key=none)`            | the elements in ascending order of `<` or of `key(x)`; equal ones keep their order |
| `min(xs, key=none)`, `max(xs, key=none)` | the first least / greatest element, or `none`    |

Given a record or class, `str int float len get head last`, the list functions and `in`
call its [special methods](#special-methods-and-operators) (`len(t)` calls `t->len()`).

The built-in types also have **methods** ([§19](#19-types-def)), called with `->`.
Like all methods, they are not values: write `x => x->trim()`.

| Method                          | Result                                                    |
|---------------------------------|-----------------------------------------------------------|
| `s->trim()`                     | `s` without leading and trailing whitespace               |
| `s->lines()`                    | the lines of `s`, without `\n` / `\r\n`                    |
| `s->words()`                    | the pieces of `s` between whitespace                      |
| `s->upper()`, `s->lower()`      | `s` in upper / lower case                                 |
| `s->starts_with(x)`, `s->ends_with(x)` | whether `s` starts / ends with the str `x`         |
| `s->captures(r)`                | the first match of a regex and its groups, or `none`      |
| `s->slice(a, b)`, `xs->slice(a, b)` | `s[a:b]`; `none` is an open end                       |
| `s->split(p)`, `xs->join(sep)`, … | the [text operators](#text-operators)                   |
| `xs->append(x)`, `xs->reverse()` | a new list with `x` at the end / in reverse order        |
| `d->keys()`, `d->values()`      | the keys / values of a dict, as a list                    |
| `x->len()`                      | like `len(x)`: str, list, tuple, dict                     |
| `xs->get(i)`                    | like `get(xs, i)`: list, tuple, dict                      |
| `xs->contains(x)`               | `x in xs`: str, list, tuple, dict                         |

```valo
# Number the lines of standard input.
import io

fn number_lines(n: int) -> ()
    let line = io::read_line()
    if line == none: ()
    else:
        print('{n}: {line}')
        number_lines(n + 1)

number_lines(1)
```

---

## 18. Lists, tuples, dicts and comprehensions

### List literals and indexing

A list is written in brackets; it may be empty, nest, and span several
lines (line breaks inside brackets are ignored). Lists are immutable values.

```valo
let xs = [10, 20, 30]
let grid = [
    [1, 2],
    [3, 4],
]
print(xs)                           # → [10, 20, 30]
print([])                           # → []
print(['a', 'b'])                   # → ['a', 'b']
print(xs[0] + grid[1][0])           # → 13
print(xs + [40])                    # → [10, 20, 30, 40]
print(xs == [10, 20, 30])           # → true
```

`xs[a:b]` is a list of the elements from index `a` up to `b` (exclusive); both may be
left out, and a bound after the end is the end.

Strings inside a list print with quotes. `xs[i]` needs `0 <= i < len(xs)`;
anything else is a runtime error (R0401) that names the access path:

```text
error[R0401]: grid[1][5]: index out of range (len 2)
```

Negative indices are not supported; use `get(xs, i)`, which returns `none`
instead of failing. `+` builds a new list; `==` compares element by
element; lists cannot be ordered with `<`.

### Tuples

A tuple holds a fixed number of values, usually of different types. The comma
makes the tuple: `(1)` is just `1`, and a tuple of one is `(1,)`.

```valo
let pair = ('nas', 22)
print(pair[0])                      # → nas
print((1,))                         # → (1,)
fn swap<A, B>(p: (A, B)) -> (B, A) = (p[1], p[0])
print(swap(pair))                   # → (22, 'nas')
```

Tuples are indexed like lists and compare element by element; `+` does not
join them. `(a, b) => …` is a lambda with two parameters, not with one tuple.

### Dicts

```valo
let cfg = {
    'name': 'nas',
    'server': {'port': 22, 'tags': ['a', 'b']},
}
print(cfg['name'])                  # → nas
print(cfg.server.port)              # → 22
print(get(cfg, 'user'))             # → none
print({1: 'one', (0, 1): 'cell'})   # → {1: 'one', (0, 1): 'cell'}
print(cfg->keys())                  # → ['name', 'server']
print({'a': 1, 'b': 2} == {'b': 2, 'a': 1})   # → true
```

- Keys and values are expressions: `{host: 1}` uses the value of `host` as the
  key. A key is a str, int, bool, or a tuple of these; anything else is R0206.
- A dict keeps the order in which its keys were added. If a key is written
  twice, the last value wins. `==` ignores the order.
- `d.key` is short for `d['key']`, for keys that look like names (keywords
  included). A `.` only reads data; methods are called with `->`.
- A missing key is a runtime error (R0401) with the path, and a suggestion for
  a typo. Use `get(d, key)` for `none` instead.

```text
error[R0401]: cfg.server.prot: missing key 'prot'
  help: did you mean `port`?
```

Dicts are immutable values. To build one from computed pairs, use
`dict([(k, v), …])` or a comprehension. There are no sets.

### Membership: `in`, `not in`

```valo
let hosts = ['nas', 'pi']
print('pi' in hosts)                # → true
print('mac' not in hosts)           # → true
print('disk' in 'disk full')        # → true
```

On a string, `in` tests for a substring; on a dict, for a key. `in` binds like a comparison
(`x + 1 in xs` is `(x + 1) in xs`) but does not chain: `a < b in c` is an
error (E0101) — add parentheses.

### Comprehensions

`[expr for x in list]` builds a list from another one; `if` clauses keep
only some elements; further `for` clauses nest, and may use the earlier
loop variables:

```valo
print([x ** 2 for x in range(10) if x % 2 == 0])   # → [0, 4, 16, 36, 64]
print([x + y for x in [10, 20] for y in [1, 2]])   # → [11, 12, 21, 22]
print([[x, y] for x in range(3) for y in range(x)])
# → [[1, 0], [2, 0], [2, 1]]
```

`{key: value for …}` builds a dict:

```valo
print({h: len(h) for h in ['nas', 'pi']})          # → {'nas': 3, 'pi': 2}
```

To go through a dict, loop over `d->keys()` or `d->values()`.

A comprehension is shorthand for `map`, `filter`, `flat_map` and `dict` with
lambdas (they appear as `<comprehension@line:col>` in stack traces), and it
keeps working even if your program rebinds those names. The loop variable is
a single name (or `_`).

`?` cannot be used inside a comprehension (E0208): it would only leave the
comprehension's hidden function, not your `fn`. Build the list of results
first and check it, or loop with a recursive `fn`.

### Higher-order built-ins

The list built-ins take the list **first**, so they read well in a pipe:

```valo
let total = range(1, 11)
    |> filter(x => x % 2 == 0)
    |> map(x => x ** 2)
    |> reduce(0, (acc, x) => acc + x)
print(total)                                       # → 220

let words = 'the quick brown fox'->split(' ')
print(len(words))                                  # → 4
print((words |> map(len) |> map(str))->join('+'))   # → 3+5+5+3
each(['a', 'b'], s => print('item {s}'))
# → item a
# → item b
```

An error inside the function you pass shows the built-in in the stack
trace, between your function and its caller:

```text
stack trace (most recent call first):
  0: <lambda@4:13> at err.vl:4:18
  1: <native map>
  2: halve_all     at err.vl:4:5
  3: <main>        at err.vl:6:7
```

---

## 19. Types: `def`

`def` gives a type a name. It stands at the top level and is visible in the
whole file.

### Aliases

```valo
def maybe as int | none
def pair as (str, int)
fn size(p: pair) -> maybe = if p[1] > 0 then p[1] else none
print(size(('a', 3)))               # → 3
```

An alias is another name for a type, no new type. It may contain itself inside
a list, dict, tuple or record — not bare (E0701):

```valo
def value as none | bool | int | float | str | list<value> | dict<str, value>
let v: value = {'a': [1, {'b': none}]}
print(v.a[0])                       # → 1
let w: value = {'a': [1, print]}    # error[R0204]: binding w: expected value, but element ['a'][1] is function (<native print/2>)
```

### Records

Indented fields make a record: a new type, with a constructor of the same name.

```valo
def disk as
    host: str
    mount: str = '/'
    used: int

let d = disk(host='nas', used=91)
print(d)                            # → disk(host='nas', mount='/', used=91)
print(d.used)                       # → 91
print(disk(**d, used=95))           # → disk(host='nas', mount='/', used=95)
print(d == disk(**d))               # → true
```

- Fields are passed **by name**, in any order; those with a default may be left
  out. A default may use the fields above it. A wrong, missing or positional
  field is found at compile time (E0704).
- `**d` takes the fields of another record of the same type; it comes first,
  and the fields after it replace those of `d`.
- Records are immutable. `==` compares two records of one type; two different
  types cannot be compared, even with the same fields.
- Fields are checked when a record is made. After that a check of the type is
  a single comparison. An unknown field is a runtime error (R0401).
- A constructor is not a value: write `map(xs, x => disk(host=x, used=0))`.

### Methods

`fn` lines in a `def` are methods. `->` calls them; inside, `self` is the value
before the arrow. It is not declared and not an argument.

```valo
def task as
    name: str
    done: bool = false
    fn finish() -> task = task(**self, done=true)
    fn label(mark: str = 'x') -> str = if self.done then '[{mark}] {self.name}' else '[ ] {self.name}'

let t = task(name='ship')
print(t->label())                   # → [ ] ship
print(t->finish()->label(mark='v')) # → [v] ship
print([t, t->finish()] |> map(x => x->label()))   # → ['[ ] ship', '[x] ship']
```

- `.` reads data, `->` calls methods; a field and a method may share a name.
- A method must be called. For a function value write `x => x->label()`, or a
  partial: `t->label(_)`. Pipes and `_` see only the declared arguments:
  `k |> data->get()` is `data->get(k)`.
- There are no static methods (use a `fn`), no inheritance, and no overloads
  inside a type. All methods can be called wherever the value is.

If the type of the receiver is known, the method is found at compile time: a
misspelled method or field is E0703, and arguments are checked. Otherwise it is
found when the call runs (R0211), and keyword arguments are not possible (E0422).
The type is known from annotations, literals, constructors, declared results, `?`,
fields, indices, and `n: T` in a `match`. Parameters of lambdas are unknown unless
they are annotated.

The same knowledge finds arguments that can never fit (E0404):

```valo
let name = str(5)
print(range(name))   # error[E0404]: parameter a of range: expected int, got str
```

### Classes: a type around a value

With methods below it, `def name as T` is not an alias but a new type that wraps
a `T`. Its constructor takes the value.

```valo
def scores as dict<str, int>
    fn best() -> int = reduce(self->values(), 0, (a, b) => if a > b then a else b)
    fn only(names: list<str>) -> scores = scores({k: self[k] for k in self->keys() if k in names})

let s = scores({'ann': 3, 'bob': 5})
print(s)                            # → scores({'ann': 3, 'bob': 5})
print(s->best())                    # → 5
print(s.ann + s['bob'] + len(s))    # → 10
print('bob' in s)                   # → true
print(s->only(['bob']))             # → scores({'bob': 5})
```

- Index, `.key`, `in` and the built-ins for lists, dicts and strs go to the
  wrapped value, and return plain values. Operators and `<` do not.
- It is a distinct type: a `scores` is not accepted as `dict<str, int>`, and
  `match` tells them apart.
- A class over a record or another class also has its fields and methods; one over
  a `str`, `list`, `tuple` or `dict` has the methods of that type. Its own methods
  come first.

### Special methods and operators

Some methods are also called by the language: the built-in of the same name
calls them, or an operator does. Calling one yourself (`v->len()`) is the same.

| Method                        | Called by                                           |
|-------------------------------|-----------------------------------------------------|
| `fn str() -> str`             | `print(x)`, `str(x)`, `'{x}'`, also inside a list, dict, … |
| `fn len() -> int`             | `len(x)`                                            |
| `fn iter() -> list<T>`        | `[… for x in v]`, `map` `filter` `reduce` `flat_map` `each` `dict`, `sort` `min` `max` `head` `last` |
| `fn contains(x: T) -> bool`   | `x in v`, `x not in v`                              |
| `fn [](k: K) -> V`            | `v[k]`                                              |
| `fn slice(a: int \| none, b: int \| none) -> …` | `v[a:b]` (an open end is `none`) |
| `fn get(k: K) -> V \| none`   | `get(v, k)`                                         |
| `fn int() -> int`, `fn float() -> float` | `int(v)`, `float(v)`                     |
| `fn head()`, `fn last()`      | `head(v)`, `last(v)`                                |
| `fn json() -> any`            | `json::encode(x)`, also inside a list, dict, …: must return a JSON value |
| `fn +(other: T) -> U`         | `x + other`; also `-` `*` `/` `//` `%` `**`         |
| `fn -() -> U`                 | `-x`                                                |
| `fn <(other: T) -> bool`      | `x < other`, and `other > x`; `sort`, `min`, `max`  |
| `fn <=(other: T) -> bool`     | `x <= other`, and `other >= x`                      |

```valo
def vec as
    xs: list<float>
    fn +(other: vec) -> vec = vec(xs=[self.xs[i] + other.xs[i] for i in range(len(self.xs))])
    fn -() -> vec = vec(xs=[-x for x in self.xs])
    fn *(k: float) -> vec = vec(xs=[x * k for x in self.xs])
    fn [](i: int) -> float = self.xs[i]
    fn iter() -> list<float> = self.xs
    fn str() -> str = '<{[str(x) for x in self.xs] \* ' '}>'

let v = vec(xs=[1.0, 2.0])
print(v + v * 2.0)                  # → <3.0 6.0>
print((-v, v[1], len(v), 2.0 in v)) # → (<-1.0 -2.0>, 2.0, 2, true)
print([x * 10.0 for x in v])        # → [10.0, 20.0]
print((max(v), sort(-v)))           # → (2.0, [-2.0, -1.0])
print(2.0 * v)                      # error[R0201]: unsupported operand types for `*`: float (2.0) and vec(xs=[1.0, 2.0])
```

- A method with one of these names must fit: take those arguments (more with a default
  are fine) and, where the table says, return that type. Otherwise it is E0705: give it
  another name if it means something else.
- `iter` stands in for the others: a type with only `iter` can be counted with `len`,
  searched with `in` and gone through by every list built-in. Their results are plain
  lists: `map(v, f)` is a list, whatever `v` is.
- The type's own method comes first; without one, a class uses what it wraps, so a class
  over a list needs none of them.
- An operator is a method of the **left** operand, with exactly one parameter (`fn -()`
  has none). It is not found through a wrapped value.
- `==` and `!=` always compare the fields.
- A result of the wrong type is R0206 when the method runs. Error messages do not call
  `str`; they show `vec(xs=[1.0, 2.0])`.
- Inside `fn str()`, `'{self}'` calls `str` again, without end (R0301); so does `int(self)`
  inside `fn int()`. Show the fields instead. Without a method `int` or `float`,
  `int(self)` and `float(self)` read a wrapped number.
- Special methods and operators may be nested 200 calls deep (R0301).

### Types with type variables

A `def` may declare type variables, like a `fn`. Its fields, the type it wraps and its
methods use them; a method may add its own.

```valo
def box<T> as
    value: T
    fn map<U>(f: T -> U) -> box<U> = box(value=f(self.value))
def stack<T> as list<T>
    fn push(x: T) -> stack<T> = stack(self->append(x))
def pair<A, B> as (A, B)

let b: box<int> = box(value=20)
print(b->map(x => x + 1).value)     # → 21
let s: stack<str> = stack([])->push('a')
print((s, len(s)))                  # → (stack(['a']), 1)
let p: pair<int, str> = (1, 'one')
print(p[1])                         # → one
```

- Where the type is used it gets its arguments: `box<int>`, also `shapes::box<int>` from a
  module. `box` alone or with the wrong number is E0403. A constructor takes none:
  `box(value=20)`.
- The arguments of a record or class are not checked when the program runs: a `box<int>`
  is checked to be a `box`, and its field `value` (of type `T`) accepts anything, as a
  type variable of a `fn` does. An alias puts its arguments in: `pair<int, str>` is
  checked as `(int, str)`.
- A type variable declared twice, also by a method, is E0207.

### Records as types

A record type is a type test in `match`, and tells overloads apart:

```valo
def circle as
    r: float
def rect as
    w: float
    h: float
def shape as circle | rect

fn area(s: circle) -> float = 3.0 * s.r ** 2.0
overload fn area(s: rect) -> float = s.w * s.h

fn describe(s: shape) -> str
    match s:
        c: circle ~> 'circle of {c.r}'
        _ ~> 'rect'

print(area(rect(w=2.0, h=3.0)))     # → 6.0
print(describe(circle(r=1.5)))      # → circle of 1.5
```

---

## 20. Modules: `import`

A file is a module. Another file reaches what it exports with `pub`:

```valo
# lib/shapes.vl
import ./units                          # relative to this file: lib/units.vl

let scale = 2                           # private
pub let sides = 4
pub fn area(a: int) -> str = units::cm2(a * a * scale)
```

```valo
# main.vl
import ./lib/shapes

print(shapes::sides)                    # → 4
print(shapes::area(3))                  # → 18 cm²
print([1, 2] |> map(shapes::area))      # → ['2 cm²', '8 cm²']
```

| Form                                 | Makes visible                                   |
|--------------------------------------|-------------------------------------------------|
| `import ./lib/shapes`                | `shapes::…`                                     |
| `import ./lib/shapes as s`           | `s::…`                                          |
| `from ./lib/shapes import area`      | `area`                                          |
| `from ./lib/shapes import area as a` | `a`                                             |
| `import fs`                          | `fs::…`, a standard module (`fs`, `io`, `json`, `tree`, `env`, `tty`) |
| `import term`                        | `term::…`, a library (below)                    |

- A path starts with `./` or `../`, is relative to the importing file, and
  leaves out `.vl`. A bare name is a standard module or a library.
- Imports come first in the file. There is no `import *`.
- Names are private unless they are marked `pub` (E0503). An imported name is
  not exported again; write `pub let area = shapes::area` for that.
- A module is not a value: `print(shapes)` is E0505. `shapes::area` is an
  ordinary function, found at compile time, so calling it costs the same as
  calling a function of the file.
- Names before `::` are apart from values: after `let shapes = 1`,
  `shapes::area` still works.

**Short form.** If a module exports its own name, the repetition can be left
out: when `json.vl` has `pub fn json(…)`, then after `import ./json` a bare
`json(…)` means `json::json(…)`. With `import ./json as j` it is `j(…)`. A
`pub def json` works the same way in types: `x: json`.

**Types** are exported with `pub def` and used as `shapes::circle`, or imported
by name. A record brings its constructor along: `shapes::circle(r=1.0)`.

**Collisions** are errors (E0504): two modules of the same name; a module
called like a built-in type; and an imported name (also by the short form)
that is already a built-in function, a `fn` or type of the file or another import. Use
`as`. A `let` may shadow an imported name, as it may shadow any other.

**What runs when.** Each file runs once, however many files import it, and
before the files that import it. An imported file holds only imports, `fn`, `def` and
`let` (E0506 for anything else). Files cannot import each other in a circle
(E0502). An `err` that reaches the top level of a module
(`pub let cfg = load()?`) stops the program, as it does in the main file.

**The standard module `json`** is written in valo, with a type of its own name:

```valo
import json

let data: json = json::new('\{"name": "nas", "limits": \{"cpu": 4\}\}')?
print(data.limits.cpu)                      # → 4
print(data)                                 # → {"name":"nas","limits":{"cpu":4}}
print(data->prune((k, _) => k == 'cpu'))    # → {"name":"nas","limits":{}}
print(json::encode([1, none, {'a': 1.0}]))  # → [1,null,{"a":1.0}]
print(json({'a': 1})->str(indent=2))
```

- `json::value` is any JSON value: `none`, `bool`, `int`, `float`, `str`, or a list
  or dict of them. `json` is a class over `dict<str, json::value>`.
- `json::parse(text)` reads any JSON value; `json::new(text)` only an object. Nested
  objects are plain dicts; wrap one with `json(d)` to use the methods.
- Methods: `->str(indent=0, sort_keys=false)` (also what `print` shows), `->len()`,
  `->get(key)`, and `->prune(drop)`: without the entries for which `drop(key, value)`
  is `true`, also in nested objects.
- Objects keep the order of the text; a later equal key wins. An integer beyond `int`
  becomes a `float`. A text nested more than 127 deep is an `err`.
- `json::encode(x, indent=0, sort_keys=false, ascii=false)`: `sort_keys` writes the keys
  of objects in sorted order, `ascii` every other character as `\uXXXX`. A record or
  class with a method `fn json() -> any` is written as what it returns, also inside
  lists and dicts ([§19](#special-methods-and-operators)); a class without one as what
  it wraps. Other records, tuples, results, functions, `NaN`, infinities and keys that
  are no strs are a runtime error (R0206), and so is a method `json` that returns one.

A **path** leads into an object: keys of objects and indexes of arrays, from the top.

```valo
import json

let doc = json::new('\{"disks": [\{"mount": "/", "used": 91\}], "a/b": 1\}')?
print(doc->at(['disks', 0, 'mount']))           # → /
print((doc->at(['disks', 3]), doc->pointer('/a~1b')))  # → (none, 1)
print(doc->set(['disks', 0, 'used'], 95)?)     # → {"disks":[{"mount":"/","used":95}],"a/b":1}
print(doc->set(['nope', 'x'], 1))              # → err('no value at /nope')
print(doc->remove(['disks', 0]))               # → {"disks":[],"a/b":1}
print(doc->merge({'a/b': none, 'new': true}))  # → {"disks":[{"mount":"/","used":91}],"new":true}
print(doc->paths())                            # → [['disks', 0, 'mount'], ['disks', 0, 'used'], ['a/b']]
```

- `->at(path)` is the value there, or `none`; `->at([])` is the object itself.
  `->pointer(p)` takes a JSON Pointer (RFC 6901): `''` is the object, `'/disks/0'` a
  path, `~1` stands for `/` and `~0` for `~` in a key; `none` when there is nothing.
- `->set(path, value)` is a new `json ! err`: an entry is replaced in its place or
  added at the end, an array element replaced or, one past the end, added. A path
  that leads nowhere else, and `[]`, is an `err`.
- `->remove(path)` is the object without that value, unchanged when there is none.
- `->merge(patch)` applies a JSON merge patch (RFC 7386), a `json` or a dict: objects
  are merged, `none` deletes an entry, any other value replaces it.
- `->paths()` lists the path of every value that is no object or array, or an empty
  one, in the order of the text.

JSON **text** can be rewritten without reading it into values, so key order, repeated
keys and the spelling of numbers (`2.50`, `1e3`) stay as written:

```valo
import json

print(json::minify('\{ "a": [1, 2.50],\n "b": \{\} \}')?)  # → {"a":[1,2.50],"b":{}}
print(json::indent('[1, [2]]', width=1)?)
print(json::minify('[1,'))            # → err('invalid JSON at 1:3: EOF while parsing a value')
print(json::escape('say "hi"\n'))     # → say \"hi\"\n
print(json::unescape('caf\\u00e9')?)  # → café
```

`json::indent(text, width=2)` puts every element on its own line with `width` spaces per
level (an empty `[]` or `{}` stays on one line); `json::minify(text)` drops all space
between tokens. Both are an `err` for text that is no JSON. `json::escape(s)` is the body
of a JSON string for `s` (without quotes); `json::unescape(s)` undoes it, an `err` for an
invalid escape or a bare `"`.

**The standard module `tree`** is written in valo too: an immutable rose tree, a value
with any number of kids.

```valo
import tree

let t = tree(value='a', kids=[tree(value='b', kids=[tree::leaf('d')]), tree::leaf('c')])
print(t)
print((len(t), 'd' in t, t[0][0].value, [v->upper() for v in t]))
print(([n.value for n in t->bfs()], t->paths(), t->levels()))
print(t->add([1], tree::leaf('e'))?->map(v => v + '!')->str(ascii=true))
print(tree::from_edges(1, [(1, 2), (2, 3), (1, 4)])?->fold((v, below) => v + reduce(below, 0, (a, b) => a + b)))
print(tree::from_edges(1, [(1, 2), (3, 2)]))
```

prints

```text
a
├── b
│   └── d
└── c
(4, true, 'd', ['A', 'B', 'D', 'C'])
(['a', 'b', 'c', 'd'], [[], [0], [0, 0], [1]], [['a'], ['b', 'c'], ['d']])
a!
|-- b!
|   `-- d!
`-- c!
    `-- e!
10
err('2 has two parents, 1 and 3')
```

- `tree<T>` is a record `value: T`, `kids: list<tree<T>> = []`; `tree::leaf(v)` has no
  kids. `==` compares the whole tree. Use it with its argument: `t: tree<int>` (E0403
  without).
- Special methods ([§19](#special-methods-and-operators)): `len(t)` counts the nodes, `for v
  in t` and every list built-in go through the values in pre-order (`iter`), `x in t`,
  `t[i]` is kid `i`, `print(t)` draws it (`->str(ascii=true)` without box-drawing
  characters), `json::encode(t)` writes `{"value": …, "kids": […]}`.
- Shape: `->is_leaf()`, `->height()` (edges on the longest way down), `->leaves()` and
  `->levels()` (values).
- Walks give nodes: `->dfs()` (each before its kids), `->dfs_post()` (each after),
  `->bfs()` (level by level). A **path** is the list of kid numbers from the root;
  `->paths()` gives them in the order of `dfs`, `->at(path)` is the node there or `none`.
- Search by value: `->find(p)` (first node in `dfs` order, or `none`), `->find_all(p)`,
  `->path_of(p)`.
- New trees: `->map(f)` (values), `->fold(f)` (`f(value, results of the kids)`, from the
  leaves up), `->prune(drop)` (without the nodes for which `drop(node)` is `true`; the
  root stays), `->sort(key=…)` (the kids of every node).
- Edits by path return `tree<T> ! err`, an `err` when there is no node there:
  `->set(path, sub)`, `->update(path, f)` (the value), `->add(path, kid)` (as the last
  kid), `->remove(path)` (not the root).
- `tree::unfold(seed, f)` grows a tree: `f(seed)` is `(value, seeds of the kids)`.
  `tree::from_edges(root, edges)` builds one from `(parent, kid)` pairs, kids in the
  order of the edges; an `err` for a value with two parents, a cycle, or a value that
  `root` does not reach. Its values must be dict keys.
- Every walk is a loop, so a tree may be thousands of levels deep; the time is in
  proportion to the number of nodes (`->paths()` also to their depth).

**Libraries** are files that are imported by a bare name. `import term` takes the first
of these:

1. a standard module of that name; they, and the names of built-in types, always win;
2. `term.vl` in a folder of `--lib DIR`, in the order given (`valo run --lib vendor main.vl`);
3. `term.vl` in a folder of the environment variable `VALO_PATH`, a list like `PATH`;
4. `libs/term.vl` in the folder of the main file, or in one above it.

The search starts at the main file, also for the imports of other modules. A file is one
module, whether it is imported by name or by path. A name that is not found is E0501, which
lists the places. The libraries of this repository are in `libs/`: `term` (colours),
`layout` (boxes, tables, columns) and `prompt` (choosing from a list). Their guide is
[`libs/README.md`](../../libs/README.md).

```valo
import layout
import term

let rows = [['nas', term::red('full')], ['pi', 'ok']]
print(layout::table(rows, border='ascii'))
```
```text
+-----+------+
| nas | full |
| pi  | ok   |
+-----+------+
```

**The standard modules `env` and `tty`** are about the world around the program: its
environment variables, and the terminal.

```valo
import env
import tty

print(or_else(env::get('NO_SUCH_VARIABLE'), 'default'))     # → default
print(tty::width('日本'))                                   # → 4
print(tty::raw(() => tty::read_key()))                      # e.g. ok('a'), ok('enter')
```

- `tty::raw(f)` calls `f` while keys arrive at once and are not shown, and restores the
  terminal whatever happens. Without a terminal it is
  `err('no raw mode: standard input is not a terminal')`, and `f` is not called.
- In raw mode Ctrl+C is a key, `ctrl-c`: a loop that reads keys must handle it.
- `tty::width` counts columns, not characters, and no escape sequences.
- Names of keys, errors and limits: [`libs/README.md`](../../libs/README.md#tty-the-terminal).

In messages and stack traces a module's functions carry its name; code of a standard
module is in `<std>/json.vl`:

```text
stack trace (most recent call first):
  0: shapes::area at lib/shapes.vl:6:41
  1: <main>       at main.vl:5:7
```

---

## 21. Reserved syntax (not implemented yet)

The lexer already recognises these forms so that existing programs keep
working when they arrive; today they are reported as "not supported yet"
(E0009):

| Syntax                                 | Planned meaning                   |
|----------------------------------------|-----------------------------------|
| `[f(a, b) for (a, b) in pairs]`        | destructuring loop variables      |
| `def name as` + `| a(…)`               | tagged unions                     |
| `` `cmd {arg}` ``                      | command literals                  |
| `test 'name':`, `mock f = …`           | tests                             |

The token `|` (unions, process pipes) exists already; it
is used today only in types and before clauses.
