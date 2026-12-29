# 1. Core syntax

Lexical rules, literals, operators, commands. Exact grammar: [02-grammar](02-grammar.md).

## 1.1 Files and items

- UTF-8, extension `.vl`. `#` starts a comment. `##` lines directly above a `fn`, `let`, `def`, field or method are its documentation (editor hover).
- A file is a list of **items**, run top to bottom: `import` (first), `let`, `fn`, `def`, expressions. `pub` before a top-level `let`/`fn`/`def` exports it.
- There are no statements. `if`, `match`, `assert`, `with` and blocks are expressions.
- A top-level expression's value is discarded, unless it is an `err`: that stops the program (§6.6).
- No `main`: top-level lines are the program. Top-level `fn`s are visible in the whole file, `let`s from their line on (§5.5).

## 1.3 Lines

One item per line; no `;`. A line continues only

1. inside `( )`, `[ ]`, `{ }`: line breaks and indentation are ignored there;
2. when the **next line starts with `|>`**, at any indentation.

`\` at a line end is not a continuation. A string must close on its own line, even in brackets.
To split a long expression, wrap it in parentheses.

```valo
let total = (1 + 2
  + 3)
let n = [3, 1, 2]
  |> sort
  |> head
print((total, n))          # → (6, 1)
```

## 1.4 Indentation and blocks

- A block is lines indented more than the line before. Its value is its **last line**, which must be an expression (E0104 if it is a `let` or `fn`).
- A block may open only after: a `fn` header (no colon) or a header ending in `=`; `:` ending an `if`/`elif`/`else`/`match`/`with`/`on` line; `=>` or `~>` at a line end; `def … as`. Elsewhere indentation is E0101.
- Blocks cannot stand inside brackets, so a call argument cannot be a multi-line lambda or a `match`: bind it with `let` or a local `fn` first.
- Spaces or tabs, not both in one file (E0006). House style (`valo fmt`): 2 spaces.

## 1.5 Names and reserved words

Letters (any Unicode), digits, `_`. By convention everything is lower case with `_`, types included.

```text
and as assert def defer elif else false fn for from if import in let match mock
none not on or overload pub self test then true with
```

`ok err any acc tail key while` and type names are not reserved. `_` discards (`let _ = …`, `_ => 0`), marks a missing argument
(§5.8) or matches anything; it can never be read (E0206).

## 1.6 Numbers, bool, none, unit

`42` `1_000_000` `0xff` `0o755` `0b1010` · `1.5` `2e3` `1.25e-2` (no `.5`, no `1.`, no `007`) · `true` `false` · `none` (no value) · `()` (unit: the result of `print`, `each`, `assert`).

## 1.7 Strings

Single quotes, one line, always interpolated. A `"` inside is ordinary text.

```valo
let a = 2
print('{a} + 1 = {a + 1}, nested {'in {a}'}')   # → 2 + 1 = 3, nested in 2
print('tab\t| quote \' | brace \{a} | \u{1F600}')   # → tab	| quote ' | brace {a} | 😀
print(r'raw: C:\dir {a}')                        # → raw: C:\dir {a}
print('a1b22' \?? re'\d+')                       # → ['1', '22']
```

- Escapes: `\n \t \r \0 \' \\ \{ \} \u{HEX}`. Others are E0005. A lone `}` needs no escape.
- `r'…'` raw: no escapes, no interpolation. `re'…'` regex literal, raw, checked at compile time (§4.5). Neither can contain `'` (in a regex `\x27`).
- No multi-line strings: `['a', 'b'] \* '\n'`, or `'a\n' + 'b\n'` in parentheses.

### Format specifications

`{expr:[[fill]align][+][0][width][,][.digits][kind]}`, no space after `:`. align `<` `>` `^`; kind `x X b o` (int), `e %` (number). There is no `f`, `d` or `s` kind.
At run time: `str::format(x, '>8.2')`. Malformed: E0012; not fitting the value: R0206.

```valo
print('[{'ab':<5}][{'ab':>5}][{'ab':*^6}]')       # → [ab   ][   ab][**ab**]
print('[{3.14159:.2}][{3.14159:8.2}][{42:05}]')   # → [3.14][    3.14][00042]
print('[{1234567:,}][{0.256:.0%}][{255:x}][{5:+}]')  # → [1,234,567][26%][ff][+5]
print('[{'abcdef':.3}]')                          # → [abc]
```

## 1.8 Collections

```valo
print([1, 2] + [3])                          # → [1, 2, 3]
print((1, 'a'))                              # → (1, 'a')
print((1,))                                  # → (1,)
let host = 'nas'
print({'port': 22, host: 1})                 # → {'port': 22, 'nas': 1}
print([x * x for x in range(5) if x % 2 == 0])   # → [0, 4, 16]
print({k: len(k) for k in ['a', 'bb']})      # → {'a': 1, 'bb': 2}
```

Dict keys are expressions: `{a: 1}` uses the *value* of `a`; write `{'a': 1}`. Trailing commas are allowed.

## 1.9 Operators

| Operators | Meaning |
|---|---|
| `+ - *` | numbers of one type; `+` joins strs and lists; `s * n`, `xs * n` repeat |
| `/` | true division, always float, accepts int and float |
| `// %` | floor division and modulo (sign of the divisor) |
| `**` | power |
| `== != < <= > >=` | same types only (§4.10); chain: `0 < x <= 9` |
| `in`, `not in` | substring, element, dict key |
| `and or not` | bools only, short-circuit |
| `s \ p` split · `xs \* sep` join · `s \? p` matches · `s \?? p` find all · `s \- p` remove · `s \/ (p, to)` replace | text (§4.5) |
| `x \|> f(a)` | `f(x, a)` (§5.9) |
| `x?` | unwrap a result or return its `err` (§6.5) |
| `x.f` · `x->m(…)` · `t::name` · `x[i]` · `x[a:b]` | field or key · method · path · index · slice |

Not in the language: `+=`, `++`, `&&`, `||`, `!`, `??`, `?.`, `=~`, `&`, `^`, `<<`, unary `+`.

## 1.10 Precedence

Loosest first:

| | Operators |
|---|---|
| 1 | `x => …`, `if … then … else …`, `assert …`: extend right as far as possible |
| 2 | `\|>` |
| 3 | `or` |
| 4 | `and` |
| 5 | `not` |
| 6 | comparisons (chain); `in`, `not in`, `\?` (do not chain: parenthesise) |
| 7 | `+ -` |
| 8 | `* / // %` and `\ \* \?? \- \/` |
| 9 | unary `-` |
| 10 | `**` (right) |
| 11 | call, index, `.`, `->`, postfix `?` |

`-2 ** 2` is `-4`; `1 + 2 |> f` is `f(1 + 2)`; `x => x + 1 |> f` is `x => f(x + 1)`; `not a == b` is `not (a == b)`.
To index the result of a text operator use parentheses: `(s \ ',')[0]`.

## 1.12 Reserved syntax

E0009 marks forms the parser knows but does not support: tuple, list and `|` patterns in `match`, `**x` in ordinary calls. `test` and `mock` are reserved words without a meaning.

## 1.13 Commands

`$(…)` runs a program and waits: `proc::out ! err` with `code stdout stderr duration`. `$&(…)` starts it in the background and returns a `proc::proc` (§9.9). No import needed. Unix only.

```valo
let dir = 'my dir'
let files = ['a.txt', 'b c.txt']
let r = $(printf '[%s]' {dir} x{1 + 2}y 'two  words' {*files})?
print(r.stdout)                                  # → [my dir][x3y][two  words][a.txt][b c.txt]
print($(printf 'b\na\n' | sort)?.stdout->lines())   # → ['a', 'b']
print($(sh -c 'exit 3'))                         # → err('`sh -c exit 3` failed with exit code 3')
```

- **No shell.** Arguments split at unquoted spaces at compile time; `{expr}` is always exactly one argument, `{*xs}` one per element of a `list<str>`.
- `|` pipes; the pipeline fails if any part fails. `; & > < * ? ~ $` `` ` `` `"` unquoted are E0014: redirect with `fs::write`, list files with `fs::list`, or run `$(sh -c '…')`.
- An exit code ≠ 0, a failed start or more than 30 s is an `err`. For `timeout`, `stdin`, `env`, `cwd`, or a failing exit code as a value: `proc::run([...], allow_fail=true)`.
