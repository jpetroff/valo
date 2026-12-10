# 2. Formal grammar

This chapter specifies the concrete syntax of valo as the current compiler
implements it. It is normative: where it and the other chapters of this manual
differ, this chapter wins; where it and the compiler differ, it is a bug in one of
them. For an introduction with examples read [chapter 1](01-core-syntax.md) first.

The specification has four layers:

1. [Lexical grammar](#2-lexical-grammar) — characters → tokens.
2. [Layout](#3-layout) — indentation → `NEWLINE`, `INDENT`, `DEDENT` tokens.
3. [Syntactic grammar](#4-syntactic-grammar) — tokens → syntax tree, with
   [operator precedence](#5-expression-structure-precedence-and-associativity)
   fixing the shape of expressions.
4. [Static constraints](#7-static-constraints) — rules the grammar does not
   express, checked after parsing — and the
   [desugaring](#6-desugaring) that defines derived forms.

Implementation: `compiler/src/lexer.rs` (layers 1–2), `compiler/src/parser.rs`
(layer 3), `compiler/src/desugar.rs` and `compiler/src/resolve.rs` (layer 4).
`valo check --dump tokens <file>` prints the token stream (with layout
tokens), `--dump ast` the syntax tree before desugaring, and
`--dump resolved` what each name refers to.

---

## 1. Notation

The grammar uses EBNF:

| Notation        | Meaning                                         |
|-----------------|-------------------------------------------------|
| `rule = … ;`    | definition of a nonterminal                     |
| `"text"`        | terminal: the exact characters / token spelling |
| `UPPER`         | a token class (`IDENT`, `INT`, `NEWLINE`, …)    |
| `a b`           | sequence                                        |
| `a \| b`        | alternative                                     |
| `[ a ]`         | optional (zero or one)                          |
| `{ a }`         | repetition (zero or more)                       |
| `( a )`         | grouping                                        |
| `a - b`         | `a`, but not matching `b`                       |
| `(* … *)`       | comment / side condition in prose               |

In the lexical grammar, terminals are characters. In the syntactic grammar,
terminals are tokens; whitespace and comments have already been removed.

---

## 2. Lexical grammar

### 2.1 Source text

A source file is UTF-8 text. Line breaks are `"\n"`; a `"\r"` is treated as
whitespace, so CRLF files work.

```ebnf
line_break   = "\n" ;
whitespace   = " " | "\t" | "\r" ;          (* between tokens; see §3 for indentation *)
comment      = "#" { char - line_break } ;
```

Comments and whitespace separate tokens and are otherwise discarded. A
shebang line `#!…` is a comment.

The lexer is **maximal munch**: at each position it produces the longest
token that matches (`**` is one token, not two `*`; `->` is one token, not
`-` `>`).

### 2.2 Identifiers and keywords

```ebnf
IDENT        = ident_start { ident_char } - keyword ;
ident_start  = letter | "_" ;
ident_char   = letter | number | "_" ;
letter       = (* any character with the Unicode Alphabetic property *) ;
number       = (* any character with the Unicode Numeric property *) ;
```

Exception: the identifiers `r` and `re` immediately followed by `'` are not
identifiers but the start of a raw string and of a regex literal (§2.4).

```ebnf
keyword      = "and" | "as" | "assert" | "def" | "defer" | "elif" | "else"
             | "false" | "fn" | "for" | "from" | "if" | "import" | "in" | "let"
             | "match" | "mock" | "none" | "not" | "on" | "or" | "overload"
             | "pub" | "self" | "test" | "then" | "true" | "with" ;
```

`_` is lexed as an ordinary `IDENT`; its special roles are syntactic (§4.6)
and static (§7).

### 2.3 Numbers

```ebnf
INT          = dec_int | hex_int | oct_int | bin_int ;
dec_int      = "0" { [ "_" ] "0" }
             | nonzero_digit { [ "_" ] digit } ;
hex_int      = "0" ( "x" | "X" ) hex_digit { [ "_" ] hex_digit } ;
oct_int      = "0" ( "o" | "O" ) oct_digit { [ "_" ] oct_digit } ;
bin_int      = "0" ( "b" | "B" ) bin_digit { [ "_" ] bin_digit } ;

FLOAT        = digits "." digits [ exponent ]
             | digits exponent ;
digits       = digit { [ "_" ] digit } ;
exponent     = ( "e" | "E" ) [ "+" | "-" ] digits ;

digit        = "0" … "9" ;
nonzero_digit= "1" … "9" ;
hex_digit    = digit | "a" … "f" | "A" … "F" ;
oct_digit    = "0" … "7" ;
bin_digit    = "0" | "1" ;
```

Side conditions:

- A number token may not be immediately followed by a letter, digit or `_`
  (`12abc`, `0x1g` are errors, E0010).
- `1.` not followed by a digit is the `INT` `1` followed by the token `.`.
- The value of an `INT` must lie in `0 … 2^63 − 1` (E0002). Negative numbers
  are formed with the prefix operator `-`.
- A decimal `INT` with a leading zero other than all-zeros (`007`) is an
  error (E0010). The rule does not apply to floats (`01.5` is `1.5`).

### 2.4 Strings

```ebnf
string        = "'" { str_char | escape | interpolation } "'"
              | "r'" { raw_char } "'" ;
str_char      = char - ( "'" | "\" | "{" | line_break ) ;
raw_char      = char - ( "'" | line_break ) ;
escape        = "\" ( "n" | "t" | "r" | "0" | "'" | "\" | "{" | "}"
                    | "u{" hex_digit [hex_digit] [hex_digit]
                           [hex_digit] [hex_digit] [hex_digit] "}" ) ;
interpolation = "{" expr_tokens [ FORMAT ] "}" ;
FORMAT        = ":" spec ;                              (* not empty *)
spec          = [ [ fill ] align ] [ "+" ] [ "0" ] [ digits10 ] [ "," ]
                [ "." digits10 ] [ kind ] ;
fill          = char - ( "{" | "}" | "'" | "\" | line_break ) ;
align         = "<" | ">" | "^" ;
kind          = "x" | "X" | "b" | "o" | "e" | "%" ;
digits10      = digit { digit } ;
REGEX         = "re'" { raw_char } "'" ;
```

- `\u{…}` must denote a Unicode scalar value (not a surrogate, ≤ `10FFFF`).
  Any other escape is an error (E0005).
- `expr_tokens` is lexed as ordinary tokens (§2.5), so an interpolation may
  contain any expression, including nested strings. The `}` that ends the
  interpolation is the first `}` at the interpolation's own bracket depth.
  `{` followed only by blanks and `}` is an error (E0008).
- A string, including every interpolation inside it, must end on the line
  where it starts (E0004, E0007) — even inside brackets.
- A `:` starts a `FORMAT` if it stands at the interpolation's own bracket depth, a
  complete `spec` and the `}` follow, and the token before it is not `else`. (The `:` of
  a block-form `if` cannot be read as one: an `else` must follow it.) If instead `< > ^ + . ,`
  follows, up to the `}`, it is a malformed format (E0012). The width is at most 10000, the
  digits after the point at most 100; `,` goes with no kind or `%`.
- A `REGEX` is one token. It must be valid for the Rust crate `regex` (E0011).
- A raw string has no escapes and no interpolation; it cannot contain `'`.
- A `"` does not start a string: `"…"` is an error (E0001). Inside a string
  it is an ordinary character.

The lexer emits a string as a token sequence, so the parser sees the
interpolated expressions:

```ebnf
string_tokens = STR_START { STR_TEXT | INTERP_START expr [ FORMAT ] INTERP_END } STR_END ;
```

`STR_TEXT` carries the decoded text (escapes already applied). For example,
`'a {x + 1}!'` becomes
`STR_START STR_TEXT('a ') INTERP_START IDENT(x) "+" INT(1) INTERP_END STR_TEXT('!') STR_END`.

### 2.4a Commands

```ebnf
command       = ( "$(" | "$&(" ) { cmd_char | cmd_escape | quoted | interpolation
                                 | "{*" expr_tokens "}" | "(" cmd_nested ")"
                                 | "|" | blank } ")" ;
quoted        = "'" { str_char | cmd_escape | interpolation } "'" ;
cmd_char      = char - ( "(" | ")" | "{" | "}" | "'" | "\" | "|" | blank | line_break
                       | shell_char ) ;
shell_char    = ";" | "&" | ">" | "<" | "*" | "?" | "~" | "$" | "`" | '"' ;
cmd_escape    = "\" ( "(" | ")" | "|" | " " | shell_char ) | escape ;
blank         = " " | "\t" ;
```

- The lexer splits a command into arguments: `CMD_SEP` at each run of unquoted
  blanks, `CMD_PIPE` at an unquoted `|`. Text, quoted text and interpolations with
  no blank between them make one argument. `cmd_nested` is any command text with
  balanced brackets; the brackets are part of the text.
- A `shell_char` that is not quoted or escaped is an error (E0014). A command that
  does not end with `)` on its line is an error (E0013).

```ebnf
command_tokens = CMD_START { CMD_TEXT | CMD_SEP | CMD_PIPE
                           | INTERP_START [ "*" ] expr [ FORMAT ] INTERP_END } CMD_END ;
```

`CMD_START` remembers whether the command was `$&(`. For example,
`$(ls -l {d}x | wc)` becomes `CMD_START CMD_TEXT('ls') CMD_SEP CMD_TEXT('-l') CMD_SEP
INTERP_START IDENT(d) INTERP_END CMD_TEXT('x') CMD_PIPE CMD_TEXT('wc') CMD_END`.
The parser rejects an empty command, an empty side of `|` and a `{*xs}` with text
glued to it (E0015).

### 2.5 Operators and punctuation

```text
+    -    *    **   /    //   %
==   !=   <    <=   >    >=
(    )    [    ]    {    }    ,    .    :    ::   =
->   =>   ~>   |>   |    !    ?    @
\    \*   \?   \??  \-   \/
```

Any other character outside a string or comment is an error (E0001); a `` ` `` gets
the hint that commands are written `$(…)` (§2.4a). `=~` and
`!~` are errors (E0101) that name `\?`.

---

## 3. Layout

Layout turns the line structure of the source into three tokens:

| Token     | Meaning                                       |
|-----------|-----------------------------------------------|
| `NEWLINE` | end of a logical line                         |
| `INDENT`  | the next line is indented more: a block opens |
| `DEDENT`  | one block closes (one token per closed level) |

The lexer keeps a stack of indentation widths, initially `[0]`, a bracket
depth `d` (the number of open `(`, `[`, `{` and string interpolations), and
a *pending* `NEWLINE`.

1. **Line breaks.** A line break with `d > 0` is whitespace (implicit line
   joining). A line break inside a string interpolation is an error (E0007).
   A line break with `d = 0` that ends a line which produced tokens makes a
   `NEWLINE` pending; it is emitted only when the next significant line is
   known (rule 2).
2. **Start of a physical line** (only when `d = 0`). Count the leading
   spaces and tabs: that is the line's *width* (a tab counts as one
   column). Then:
   - **blank, comment-only, or end of input:** ignore the line entirely;
   - **first token is `|>`:** a *continuation line* — discard the pending
     `NEWLINE` and do not compare widths; the line continues the previous
     logical line;
   - **otherwise:** check the indentation's characters: the first such
     line with a non-zero width fixes the file's *indentation character*
     (space or tab); an indentation containing the other character is an
     error (E0006). Then emit the pending `NEWLINE` and compare the width `w`
     with the top `t` of the stack:
     - `w > t`: push `w`, emit `INDENT`;
     - `w < t`: pop and emit one `DEDENT` while `w <` top; if `w` is then not
       equal to the top, it is an error (E0003) — unless the line's first
       token is the keyword `elif` or `else`: then push `w` and emit
       `INDENT` (an indented `if` chain, §4.5);
     - `w = t`: nothing.
3. **End of input.** Emit the pending `NEWLINE` (or a `NEWLINE` if the last
   line had tokens but no final line break), one `DEDENT` per stack entry
   above `0`, and `EOF`.

Consequences used by the syntactic grammar:

- Every non-empty logical line ends with exactly one `NEWLINE`.
- A `NEWLINE` always comes **before** the `INDENT`/`DEDENT`s of the next line.
  So an indented block is `NEWLINE INDENT … NEWLINE DEDENT`, and a line that
  ends with a block has consumed its own `NEWLINE` inside the block.
- `INDENT`, `DEDENT` and `NEWLINE` never occur inside brackets.

Example:

```text
fn f(x: int) -> int         fn IDENT ( IDENT : IDENT ) -> IDENT
    let y = x * 2           NEWLINE INDENT let IDENT = IDENT * INT
    y                       NEWLINE IDENT
print(f(1))                 NEWLINE DEDENT IDENT ( IDENT ( INT ) )
                            NEWLINE EOF
```

---

## 4. Syntactic grammar

### 4.1 Programs and items

```ebnf
program      = { import | NEWLINE } { item | NEWLINE } EOF ;

import       = ( "import" module [ "as" IDENT ]
               | "from" module "import" import_name { "," import_name } [ "," ] )
               item_end ;
import_name  = IDENT [ "as" IDENT ] ;
module       = IDENT                          (* a standard module or library *)
             | ( "." | ".." ) "/" { ( "." | ".." ) "/" } { seg "/" } seg ;
seg          = IDENT | keyword ;

item         = ( [ "pub" ] ( binding | type_def ) | decorators [ "pub" ] fn_def
               | "overload" fn_def | expr ) item_end ;
item_end     = NEWLINE | EOF
             | (* nothing, if the item's last token is a DEDENT *) ;

block        = NEWLINE INDENT item { item } DEDENT ;
body         = block | expr ;
```

A `module` that is an `IDENT` names a standard module (`fs`, `io`, `json`, `tree`, `env`, `tty`),
else the first file `IDENT.vl` in the folders of `--lib`, those of `VALO_PATH`, and `libs/`
next to the main file and in the folders above it. One that names a built-in type is E0501.

The tokens of a `module` touch each other (`./lib/json`, no spaces). The last
`seg` must be an `IDENT` unless `as` or `from` is used; `_` is not allowed in
any of these places.

`body` is what follows `:` in `if`/`elif`/`else`, and `=>` in a lambda:
either an indented block or an expression on the same line. When a `NEWLINE`
follows the `:` or `=>` it must be followed by `INDENT`. A `fn` does not use
`:` (§4.3): its block body starts directly after the header line.

The last item of a `block` must be an `expr` (E0104, §7). A `block`'s value
is the value of its last item. `pub` is allowed only on items of `program`,
and not on `let _` (E0101). Items at the top level (`program`) are not
restricted.

### 4.2 Bindings

```ebnf
binding      = "let" IDENT [ ":" type ] "=" expr ;
```

### 4.3 Function definitions

```ebnf
decorators   = { decorator NEWLINE } ;
decorator    = "@" "tail"
             | "@" "acc" "(" acc { "," acc } [ "," ] ")" ;
acc          = IDENT [ ":" type ] "=" expr ;

fn_def       = "fn" IDENT [ type_params ] "(" [ param_list ] ")"
               "->" type fn_body ;

type_params  = "<" IDENT { "," IDENT } [ "," ] ">" ;
param_list   = param { "," param } [ "," ] ;
param        = IDENT ":" type [ "=" expr ] ;

fn_body      = "=" expr
             | "=" NEWLINE INDENT expr NEWLINE DEDENT
             | block
             | NEWLINE INDENT clause { clause } DEDENT ;
clause       = "|" pattern { "," pattern } [ "if" expr ] "~>" body item_end ;
```

The second form of `fn_body` lets a single-expression body start on the next,
indented line. A `"="` body is always exactly one expression. The third form
is a block body: the header line ends, and the body is the indented block
below it. The fourth form is a block whose lines all are clauses; each has one
`pattern` (§4.5) per parameter without a default (E0605), and those parameters
need names other than `_`. It means `match` over those parameters.

```text
fn fact(n: int) -> int
    if n <= 1: 1
    else: n * fact(n - 1)
fn sq(x: int) -> int = x * x
```

A `:` after the header (`fn f() -> int:`) is an error (E0101): it is
reserved for a future meaning. A header followed by neither `=` nor an
indented block is also an error (E0101); this shape is reserved for
declarations.

`tail` and `acc` are no keywords. Each `decorator` may stand once above a `fn_def`,
in any order, at its indentation; anywhere else, and with any other name, it is
E0803. An `acc` without `"=" expr`, named `_`, or an `@acc` without any is E0804.

The parser accepts a parameter without `: type` and a header without
`-> type` to report them precisely, but both are errors (E0410).

### 4.3a Type definitions

```ebnf
type_def     = "def" IDENT [ type_params ] "as" type                             (* alias  *)
             | "def" IDENT [ type_params ] "as" type NEWLINE INDENT method { method } DEDENT   (* class *)
             | "def" IDENT [ type_params ] "as" NEWLINE INDENT member { member } DEDENT ;      (* record *)
member       = field | method ;
method       = decorators method_def item_end ;
method_def   = "fn" method_name [ type_params ] "(" [ param_list ] ")"
               "->" type fn_body ;                  (* fn_def with another name *)
method_name  = IDENT
             | "+" | "-" | "*" | "/" | "//" | "%" | "**" | "<" | "<="   (* operators, C3 *)
             | "[" "]" ;                                                (* v[k], S36 *)
field        = IDENT ":" type [ "=" expr ] NEWLINE ;
```

```text
def tree<T> as
    value: T
    kids: list<tree<T>> = []
    fn [](i: int) -> tree<T> = self.kids[i]
    fn -() -> tree<T> = self
```

The name of a method may also be one of `+ - * / // % ** < <=` (C3); it then has
exactly one parameter, without a default (E0101). `fn -()` without a parameter is unary
minus, and `fn [](k)` the method behind `v[k]` (S36); `[` `]` are two tokens, so `fn [ ](k)`
is the same. Methods named like a built-in they serve (`len`, `iter`, `contains`, `get`,
`slice`, `int`, `float`, `head`, `last`, `json`, `str`) must have that built-in's shape
(E0705, see [§7.5](07-records-and-classes.md#75-special-methods)). The type variables of a `def`
(S36) are also those of its methods, before their own; declaring one twice is E0207. A method gets a hidden first parameter `self`; `pub` (E0101) and `overload` (E0603)
have no place before it. A `type_def` may stand only at the top level of a file (E0101). A field without
`: type` is E0410.

### 4.4 Expressions

```ebnf
expr         = { operand binary_op } last_operand ;

operand      = { prefix_op } postfix_expr ;
last_operand = { prefix_op } ( postfix_expr | open_form ) ;

prefix_op    = "-" | "not" ;
binary_op    = "|>" | "or" | "and"
             | "==" | "!=" | "<" | "<=" | ">" | ">="
             | "in" | "not" "in"
             | "+" | "-" | "*" | "/" | "//" | "%" | "**"
             | "\" | "\*" | "\?" | "\??" | "\-" | "\/" ;

postfix_expr = primary { call_suffix | index_suffix | field_suffix | method_suffix | "?" } ;
call_suffix  = "(" [ arg_list ] ")" ;
index_suffix = "[" expr "]" | "[" [ expr ] ":" [ expr ] "]" ;
field_suffix = "." ( IDENT | KEYWORD ) ;
method_suffix= "->" IDENT call_suffix ;

primary      = INT | FLOAT | "true" | "false" | "none"
             | string_tokens | command_tokens | REGEX
             | IDENT
             | "self"                          (* in a method *)
             | path
             | "(" ")"                         (* unit *)
             | "(" expr ")"                    (* grouping *)
             | tuple | list | dict ;

path         = IDENT "::" IDENT ;              (* int::parse *)

list         = "[" [ expr { "," expr } [ "," ] ] "]"          (* list literal *)
             | "[" expr comp_for { comp_for | comp_if } "]" ;  (* comprehension *)
tuple        = "(" expr "," [ expr { "," expr } [ "," ] ] ")" ;
dict         = "{" [ entry { "," entry } [ "," ] ] "}"         (* dict literal *)
             | "{" entry comp_for { comp_for | comp_if } "}" ; (* dict comprehension *)
entry        = expr ":" expr ;
comp_for     = "for" IDENT "in" expr ;
comp_if      = "if" expr ;

open_form    = lambda | if_expr | match_expr | assert_expr | with_expr | defer_expr | on_expr ;
```

Line breaks inside `[ … ]` and `{ … }` are ignored, like inside `( … )`. The loop
variable of a `comp_for` is a single name (or `_`).

This grammar describes *which token sequences are expressions*. The tree
they denote — which operator applies to which operands — is fixed by the
precedence rules of §5. An `open_form` ends with an `expr` that extends as
far to the right as possible, so it can only be the last operand.

### 4.5 Conditionals

```ebnf
if_expr      = "if" expr "then" expr "else" expr        (* inline form *)
             | "if" expr ":" body if_chain ;            (* block form  *)

if_chain     = if_rest
             | [ NEWLINE ] INDENT if_rest [ NEWLINE ] DEDENT ;
if_rest      = [ NEWLINE ] "elif" expr ":" body if_rest
             | [ NEWLINE ] "else" ":" body ;
```

- The optional `NEWLINE` in `if_rest` is present exactly when the preceding
  `body` was an inline `expr`: `elif`/`else` then start the next line.
  After a `block` body the `NEWLINE` was consumed inside the block.
- The `elif`/`else` lines stand either at the indentation of the line
  holding the `if` (first alternative of `if_chain`), or all one level
  deeper (second alternative: a readability indent). In the second, the
  `INDENT` comes before the first `elif`/`else` and the `DEDENT` after the
  last `body`; after an inline `body` the `NEWLINE` before that `DEDENT`
  belongs to the chain. When a `body` is a block, the deeper level lies
  between the `if` line and the block (the lexer rule for `elif`/`else`
  lines in §3). All the `elif`/`else` lines of one chain line up (E0101
  otherwise), and another line at their indentation is E0101. An
  `INDENT` before an `elif`/`else` belongs to the innermost `if` whose arm
  just ended.
- An expression that ends with a `DEDENT` (a block, or an indented chain)
  ends its line: the next line never continues it as an operand.
- The `else` branch is required in both forms (E0102).
- The condition and the `then` branch are each a full `expr`; they end at
  `then`, `:`, or `else`, which are not operators.

```ebnf
match_expr   = "match" expr ":" NEWLINE INDENT arm { arm } DEDENT ;
arm          = pattern [ "if" expr ] "~>" body item_end ;
pattern      = IDENT                                     (* "_" matches anything *)
             | IDENT ":" type
             | ( "ok" | "err" ) "(" pattern ")"
             | [ "-" ] ( INT | FLOAT ) | text_pattern | REGEX
             | "true" | "false" | "none" | "(" ")" ;
```

- A string pattern (`text_pattern`, Appendix A) has holes `{name}`, `{_}` or `{name: T}`, not interpolated expressions (§6.11).
- An `IDENT` followed by `(` is only `ok` or `err`.
- Because layout needs line breaks, a `match_expr` cannot stand inside brackets.

```ebnf
with_expr    = "with" with_head { "," with_head } [ "key" "=" expr ] [ "while" expr ] ":" body ;
with_head    = expr "as" IDENT ;
defer_expr   = "defer" [ "(" arg_list ")" ] ( NEWLINE INDENT block | expr ) ;
on_expr      = on_line { NEWLINE on_line } body ;
on_line      = "on" expr { "," expr } [ "if" expr ] ":" ;
```

- `on` lines are stacked when a line's `:` ends the line and the next line,
  at the same indentation, is another `on` line; their paths are `s`, `s.f`,
  `s.f.g`. An `on_expr` stands only directly in a `with` body (E0909).
- `while` is not a keyword: it starts the condition only after a `with_head`; neither is `key`, which starts the key of a child loop (10.8) only when `=` follows.
- The options of `defer` are `after = expr`, `key = expr` and `when = expr` (E0908); `after` and `when` exclude each other.
- A loop over states (S38, [§11.2](11-states-and-loops.md#112-loops-with-and-defer)).

### 4.6 Calls and arguments

```ebnf
arg_list     = arg { "," arg } [ "," ] ;
arg          = IDENT "=" expr                (* keyword argument   *)
             | "_"                           (* placeholder        *)
             | "**" expr                     (* fields of a record *)
             | expr ;                        (* positional argument *)
```

- `IDENT "="` is recognised by two-token lookahead: an identifier directly
  followed by `=` (not `==`) starts a keyword argument.
- `"_"` is a placeholder only when it is the whole argument, i.e. followed
  by `,` or `)`. Elsewhere `_` is an `IDENT` (and reading it is E0206).
- A positional `expr` argument may not follow a keyword argument (E0101).
  Placeholders may appear anywhere.

### 4.7 Lambdas

```ebnf
lambda       = IDENT "=>" body
             | "(" [ lparam { "," lparam } [ "," ] ] ")" "=>" body ;
lparam       = IDENT [ ":" type ] ;
```

Disambiguation, without backtracking:

- an `IDENT` directly followed by `=>` starts a lambda;
- a `(` starts a lambda if the matching `)` is directly followed by `=>`
  (found by scanning tokens while counting `( [ {` and `) ] }`); otherwise
  it starts a unit `()` or a grouping.

Lambda parameters cannot have defaults (E0101). Because brackets suppress
layout, a lambda with a `block` body cannot appear inside brackets.

### 4.8 Assertions

```ebnf
assert_expr  = "assert" expr ;
```

### 4.9 Types

```ebnf
type         = result_type [ "->" type ] ;              (* right-associative *)
result_type  = union_type [ "!" union_type ] ;
union_type   = type_atom { "|" type_atom } ;

type_atom    = IDENT [ "<" type_list ">" ]              (* int, list<int> *)
             | path [ "<" type_list ">" ]                (* json::value, shapes::pair<int, str> *)
             | "none"
             | "(" ")"                                  (* unit *)
             | "(" type ")"                             (* grouping *)
             | "(" type "," [ type_list ] ")" ;         (* tuple *)

type_list    = type { "," type } [ "," ] ;
```

In a function type `A -> R`, the left side lists the parameters: `()` means
no parameters, a tuple `(A, B)` means two parameters `A` and `B`, and any
other type is a single parameter. One parameter that is a tuple is written
`tuple<A, B> -> R`.

Type precedence, loosest first: `->` < `!` < `|`. So
`int | none ! err -> str` is `((int | none) ! err) -> str`.

Type arguments use `<` and `>`. Types are only parsed where a type is expected
(after `:` in an annotation, after `->`, after `def … as`, and between `fn NAME`
and its `(`), so these never mean "less than" or "greater than" there, and in
expressions they always do. Two details follow from the lexer knowing nothing
about types:

- nested arguments close with two `>` tokens (`dict<str, list<int>>`): there is
  no `>>` operator, so nothing has to be split;
- a `>=` that ends a type, as in `let xs: list<int>= []`, is read as `>` then
  `=` (the parser splits the token).

The older spelling `list[int]`, `fn f[T]` is E0101 with a hint to write
`list<int>`, `fn f<T>`.

Valid type names (§7): `int`, `float`, `bool`, `str`, `none`, `any`, `err`,
the generic names `list<T>`, `dict<K, V>`, `tuple<T, …>`, the types made by
`def` (with as many type arguments as they have type variables, else E0403),
and the type variables declared by the enclosing `fn` or `def`.

---

## 5. Expression structure: precedence and associativity

The tree shape of an `expr` is defined by **binding powers**. Each binary
operator has a left binding power (lbp) and a right binding power (rbp);
each prefix operator has a single binding power.

| Operator                     | lbp | rbp | Kind / associativity                    |
|------------------------------|-----|-----|-----------------------------------------|
| `|>`                         | 1   | 2   | left                                    |
| `or`                         | 3   | 4   | left                                    |
| `and`                        | 5   | 6   | left                                    |
| prefix `not`                 | —   | 7   | prefix                                  |
| `== != < <= > >=`            | 8   | 9   | chained (one node, §5.2)                |
| `in`, `not in`, `\?`         | 8   | 9   | does not chain (see below)              |
| `+ -`                        | 10  | 11  | left                                    |
| `* / // %`, `\ \* \?? \- \/` | 20  | 21  | left                                    |
| prefix `-`                   | —   | 30  | prefix                                  |
| `**`                         | 41  | 40  | right                                   |
| call `(`, index `[`, field `.`, method `->`, postfix `?` | 50 | —  | postfix                                 |
| lambda, `if`, `assert`       | —   | 0   | open forms: trailing `expr` extends maximally |

### 5.1 Parsing algorithm (normative)

`parse_expr(min)` parses an expression whose infix operators all have
`lbp ≥ min`. A whole `expr` is `parse_expr(0)`.

```text
parse_expr(min):
    lhs := parse_prefix()
    loop:
        op := next token
        if op is not an infix or postfix operator, or lbp(op) < min: return lhs
        if op is "(":            lhs := Call(lhs, parse_args())
        elif op is "[":          lhs := Index(lhs, parse_expr(0)) or, with a ":",
                                 Slice(lhs, from, to); expect "]"
        elif op is ".":          lhs := Field(lhs, name)
        elif op is "->":         lhs := Method(lhs, name, parse_args())
        elif op is "?":          lhs := Try(lhs)
        elif op is "in" / "not" "in":
                                 lhs := In(lhs, parse_expr(9))
                                 if the next token is a comparison, "in" or "\?": E0101
        elif op is "\?":         lhs := Text(op, lhs, parse_expr(9)); as for "in"
        elif op is another text operator:
                                 lhs := Text(op, lhs, parse_expr(21))
        elif op is a comparison: lhs := parse_chain(lhs)            -- §5.2
        else:                    consume op; lhs := Binary(op, lhs, parse_expr(rbp(op)))

parse_prefix():
    "-"       → Neg(parse_expr(30))
    "not"     → Not(parse_expr(7))
    "assert"  → Assert(parse_expr(0))
    "if"      → if_expr (§4.5); its trailing expressions use parse_expr(0)
    lambda    → Lambda(params, body)   (§4.7); an inline body is parse_expr(0)
    "(" expr ")" → the inner expression (parse_expr(0)); with a "," after it, a tuple
    "{"       → a dict literal or comprehension (§4.4)
    "["       → a list literal or comprehension (§4.4); elements parse_expr(0)
    otherwise → a primary (§4.4)
```

Consequences:

- `a - b - c` is `(a - b) - c`; `2 ** 3 ** 2` is `2 ** (3 ** 2)`.
- `-2 ** 2` is `-(2 ** 2)`; `2 ** -1` is `2 ** (-1)`; `-x * y` is `(-x) * y`.
- `not a == b` is `not (a == b)`; `not a and b` is `(not a) and b`.
- `1 + 2 |> f` is `(1 + 2) |> f`.
- `x => x + 1 |> f` is `x => ((x + 1) |> f)`.
- `if c then a else b + 1` is `if c then a else (b + 1)`.
- `f(x)?` is `Try(Call(f, x))`; `1 + f(x)?` is `1 + Try(Call(f, x))`;
  `f()?(1)?` is `Try(Call(Try(Call(f)), 1))`.
- `x |> f(a)?` parses as `x |> Try(Call(f, a))`; desugaring moves the `?`
  outside the pipe (§6.2).
- `x + 1 in xs` is `(x + 1) in xs`; `not x in xs` is `not (x in xs)`;
  `f(x)[0]?` is `Try(Index(Call(f, x), 0))`.
- `a < b in c`, `a in b == c` and `a in b in c` are errors (E0101): unlike
  Python, `in` does not chain; add parentheses.

- `s \ ',' \* ';'` is `(s \ ',') \* ';'`; `'[' + xs \* ', ' + ']'` is
  `('[' + (xs \* ', ')) + ']'`; `s \ p |> f` is `(s \ p) |> f`.
- `s \ ','[0]` would be `s \ (','[0])`: an index or slice of a string literal on the right
  of a text operator is E0101 unless it stands in parentheses.
- After `\`, only `-` could also start an operand: `s \-n` removes, `s \ -n` splits
  (and is an error at run time). `f()?\? p` is `(f()?) \? p`.

### 5.2 Comparison chains

A run of comparisons `e0 op1 e1 op2 e2 … opn en` (each `ei` parsed with
`parse_expr(9)`) forms **one** node, not a nested tree. It means

```text
e0 op1 e1  and  e1 op2 e2  and  …  and  e(n-1) opn en
```

with every `ei` evaluated at most once, left to right, stopping at the first
false link.

### 5.3 Nesting limit

Expressions and types may nest at most 200 levels deep (a parenthesised
expression costs about one level: `print((((…1…))))` with 198 pairs still
compiles); deeper input is E0105.

---

## 6. Desugaring

Some forms are defined by translation into other forms before name
resolution. `$`-names below are compiler-generated and cannot clash with
source names.

### 6.1 `elif`

```text
if c1: b1 elif c2: b2 else: b3   ≡   if c1: b1 else: (if c2: b2 else: b3)
```

### 6.2 Pipe

Let `v` be the left operand of `|>`.

| Source                          | Meaning                                 |
|---------------------------------|-----------------------------------------|
| `v \|> f(a, b, k=c)`            | `f(v, a, b, k=c)` — `v` becomes the first positional argument |
| `v \|> f(a, _, b)`              | `f(a, v, b)` — `v` fills the first `_`  |
| `v \|> f(_, _)`                 | `f(v, _)` — still a partial (§6.3)      |
| `v \|> e` (`e` not a call)      | `e(v)`                                  |
| `v \|> f(a)?`                   | `f(v, a)?` — the `?` applies to the whole stage |
| `v \|> r->m(a)`                 | `r->m(v, a)`                            |

`v` is evaluated before the callee and the other arguments. Only a call
written directly on the right of `|>` receives `v` as an argument:
`v |> (w |> f)` calls the value of `(w |> f)` with `v`.

### 6.3 Partial application

A call whose arguments contain placeholders becomes a lambda with one
parameter per placeholder, in left-to-right order. Every other argument (and
the callee, unless it is a plain name) is evaluated once, in source order,
when the partial is built:

```text
f(a, _, k=b)   ≡   { let $a0 = a
                     let $a1 = b
                     ($p0) => f($a0, $p0, k=$a1) }
```

### 6.4 `?`

```text
e?   ≡   match e:  ok(v) ~> v
                   err(x) ~> return err(x) from the innermost fn or lambda
```

(`return` is not source syntax; this is the meaning.) A value
that is neither `ok` nor `err` is a runtime error. At the top level, the
`err` stops the program (exit code 1). A top-level expression item whose
value is an `err` behaves the same way.

### 6.5 Membership

```text
x in xs        ≡   xs->contains(x)          (x evaluated first)
x not in xs    ≡   not xs->contains(x)
```

`contains` is the method of the built-in types (str, list, tuple, dict). For a record
or class it is its own method `contains`, else that of the value a class wraps, else
a search through the list its method `iter` returns (§6.9).

### 6.6 Comprehensions

The clauses are translated from the last `for` outwards. With `map`,
`filter` and `flat_map` the built-ins (whatever those names are bound to):

```text
[e for x in xs]                   ≡   map(xs, x => e)
[e for x in xs if c1 if c2]       ≡   map(filter(filter(xs, x => c1), x => c2), x => e)
[e for x in xs <clauses>]         ≡   flat_map(xs, x => [e <clauses>])    (when <clauses> has a `for`)
```

A dict comprehension is a list of pairs made into a dict (the built-in `dict`;
the key is evaluated before the value):

```text
{k: v for x in xs …}   ≡   dict([(k, v) for x in xs …])
```

So a later clause may use earlier loop variables, and the list of a later
`for` is evaluated once per element of the earlier one. The generated
lambdas are named `<comprehension@line:col>` in stack traces. A `?` inside
`e`, an `if`, or the list of a later `for` would only return from such a
lambda, so it is an error (E0208); the first `for`'s list is evaluated
outside and may use `?`.

### 6.7 Fields

`d.name` reads the key `'name'` of a dict, as `d['name']` does; on any other
value it is a runtime error (R0201). Names after `.` are data: they are never
looked up as variables or functions.

### 6.8 Records

A record `def` with fields `f1 … fn` means a function with the parameters
`f1 … fn`, all passed by name (a default is computed for each call, and may use
the fields before it). Each field is checked against its type; the result is a
value of a new type. With a spread,

```text
name(**r, fi=e)   ≡   name(f1=r.f1, …, fi=e, …, fn=r.fn)    (r evaluated once, first)
```

`r` must be a record of the same type (R0204). `==` compares two records of one
type field by field.

### 6.9 Methods

`r->m(args)` calls the method `m` of the type of `r`, with `r` as the hidden
first argument `self`. If the type of `r` is a class without `m`, the wrapped
value is tried, which then is `self`; and so on (R0211 if none has it). `str`, `list`,
`tuple` and `dict` values have the methods of their built-in type.

`a op b`, where `a` is a record or class with a method `op`, is a call of that
method (`op`: `+ - * / // % ** < <=`). `a > b` is `b < a`, `a >= b` is `b <= a`. The
result of `<` and `<=` must be a bool (R0206). `==` and `!=` are not methods.

Built-in functions call the **special method** of their own name of a record or
class: `print`, `str` and interpolation call `str`, `len(x)` calls `len`, `x[k]`
calls `[]`, `x[a:b]` `slice`, `get` `get`, `int` `int`, `float` `float`, `head` `head`,
`last` `last`, `json::encode` `json`, and `-x` the method `-` without parameters. The
list built-ins (`map`, `filter`, `reduce`, `flat_map`, `each`, `dict`, `sort`, `min`,
`max`) and comprehensions go through the list its method `iter` returns, which also
stands in for `len`, `contains`, `head` and `last`. Without such a method a class
uses the value it wraps. A special method must have the shape of its built-in
(E0705); a result of the wrong type is R0206. The full table is in
[§7.5](07-records-and-classes.md#75-special-methods).

The **known type** of an expression follows from literals, operators,
constructors, annotations of `let`s and parameters, declared results, `?`,
fields, indices, `self`, and the type in a pattern `n: T` — always forward, from
the parts to the whole. Where it is known, the method is found at compile time
(E0703), and its arguments are checked like those of a fn. Where it is not (`any`,
a type variable, a union, an unannotated lambda parameter), the method is found at
run time and takes no keyword arguments (E0422).

`r->m(a, _)` is `x => r->m(a, x)`, with `r` and `a` evaluated once.

### 6.10 Text operators, slices and formats

With the built-ins of these names (the operands are evaluated from left to right):

```text
s \ p       ≡   str->split(s, p)          s \- p      ≡   str->remove(s, p)
xs \* p     ≡   list->join(xs, p)         s \/ r      ≡   str->rewrite(s, r)
s \? p      ≡   str->matches(s, p)        x[a:b]      ≡   list->slice(x, a, b)
s \?? p     ≡   str->find_all(s, p)       '{x:spec}'  ≡   '{str::format(x, 'spec')}'
```

A bound of a slice that is left out is `none`. An operand of a wrong type is R0201. `\?` and
`\??` also take a list of strs on the left, slices take strs and lists. The operators are
not methods of a type: a `def` cannot define them.

### 6.11 Text patterns

A string pattern with holes, `'t0{h1}t1…{hn}tn'`, fits a str that starts with `t0` and ends with
`tn` (without overlap). In what is between, `t1 … t(n-1)` are found one after the other, each
at its first place; a hole is the text between two of them. Then `{h: int}` must be
text that `int::parse` reads, and is that number (`float` likewise). A regex pattern fits a str
in which it is found; its named groups are bound to their text, or to `none`. No other
value fits a text pattern. Every hole binds a new name (E0207 if twice), `_` none.

### 6.12 String interpolation

`'t0{e1}t1…{en}tn'` evaluates `e1 … en` left to right, converts each value to
text as `str(ei)` does, and concatenates the pieces.

### 6.13 Commands

`$(a1 … an)` becomes `proc$::pipe([[a1, …, an]])` and `$&(…)` becomes
`proc$::start_pipe([…])`, one inner list per side of `|`. An argument made of text
and interpolations becomes a string, as in §6.12; `{*xs}` becomes the list `xs`
itself, concatenated with `+` to the arguments around it. `proc$` is the standard
module `proc`, imported under a name no program can write, so `$(…)` needs no
`import proc` and does not take the name `proc`.

---

## 7. Static constraints

Rules checked after parsing. The parser recovers line by line, so one run
reports several errors.

### 7.1 Structure

| Code  | Rule |
|-------|------|
| E0101 | Unexpected token (any violation of §4), including an indented line where no block is open, a positional argument after a keyword argument, a lambda parameter with a default, a `:` after a `fn` header, and a `fn` header with no body. |
| E0102 | `if` without `else`. |
| E0103 | `(` or `[` never closed (line breaks inside brackets are joined, so this is reported at the end of input). |
| E0104 | A block ends with a `let` or `fn` item. |
| E0105 | Expression or type nested too deeply (§5.3). |
| E0410 | A `fn` parameter without a type, or a `fn` without a return type. |
| E0423 | A required parameter after a parameter with a default. |

### 7.2 Names and scopes

- **Global scope.** The built-in functions (the prelude) come first, then
  every top-level `fn` and `let`, in source order. Built-ins can be shadowed.
- **Top-level `fn`s are hoisted**: visible in the whole file. Two top-level
  `fn`s with the same name are E0207. A top-level `let` of the same name
  shadows the `fn` from its own line on.
- **`overload fn`** (top level only) adds a member to the family of the `fn` of
  the same name above it. All members share one name, one slot and one call
  signature.
- **`let`** introduces a new binding, visible from the next item to the end
  of the enclosing block (or file). Its initialiser is resolved *before* the
  name is bound, so `let x = x + 1` reads the previous `x`. Rebinding a name
  in the same scope is allowed (shadowing).
- **Parameters** are bound in the function body. A default expression sees
  only the parameters before it.
- **Accumulators** (`@acc`) are bound after the parameters, in the same scope. A
  start value sees the parameters and the accumulators before it.
- **Arms** of a `match`: a name in a pattern is bound in the guard and the body
  of its arm. A name may be bound once per arm (E0207).
- **Local `fn`s** (a `fn` item inside a block) are visible from their own
  line to the end of the block and inside their own body. A local `fn` may
  not refer to a later local `fn` of the same block (E0204).
- **Inside a `fn` body**, a top-level name resolves to the binding in effect
  where the `fn` is written; failing that, to the first later top-level
  `let` of that name (reading it before it is set is runtime error R0302).
- **Lookup order:** locals (innermost block first, newest first), then the
  locals of enclosing functions (captured by value), then top-level `let`s,
  then top-level `fn`s, then imported names, then the prelude.
- **Imports** bind a module name before `::` (`import`), or values (`from`).
  If a module exports an item with the module's own name, `import` also binds
  that item, under the module's name or its alias (the short form).
- **Paths** (`int::parse`): the part before `::` is looked up among the
  built-in type names and the imported modules only, never among values.
- **Types** have names of their own, apart from values: a type variable of the
  fn, then a `def` of the file (visible in the whole file), then an imported
  type. A record `def` also defines a top-level function, its constructor. The
  names of built-in types are reserved.

| Code  | Rule |
|-------|------|
| E0201 | Undefined name. |
| E0203 | A top-level name used before its `let` at the top level. |
| E0204 | A local `fn` uses a later local `fn` of its block. |
| E0206 | `_` used as a value (`_` may only be a `let` name, a lambda parameter, or a placeholder argument). |
| E0207 | A name defined twice by top-level `fn`s and records, two types or two fields of one name, two parameters or accumulators of a fn, or a type called like a built-in one. |
| E0501 | The module an import names cannot be found or read. |
| E0502 | Files import each other in a circle. |
| E0503 | The part after `::`, or a name after `from … import`, does not exist or is not `pub`. |
| E0504 | Two imported modules of one name, a module named like a built-in type, or an imported name that is already a built-in function, a top-level `fn` or another import. |
| E0505 | A module used as a value. |
| E0506 | An expression line in an imported file. |
| E0507 | The part before `::` is not a built-in type or an imported module. |
| E0601 | A member of a family whose parameters differ from the first member's in name, order or which have a default. |
| E0602 | Two members that accept the same outer types for the required parameters, or that overlap without one being more specific. |
| E0603 | An `overload fn` with no `fn` of its name above it in the file, or inside a block. |
| E0604 | An arm of a `match` whose values an earlier arm without a guard takes. |
| E0605 | The wrong number of patterns in an arm. |
| E0606 | A malformed text pattern: two holes without text between them, or a hole that is not `{name}`, `{_}` or `{name: int \| float \| str}`. |
| E0803 | An unknown, repeated or misplaced decorator; also on a member of an overload family. |
| E0804 | An `@acc` without accumulators; an accumulator without a start value, or named `_`. |
| E0301 | A limit of the bytecode exceeded: a function that captures more than 255 variables, or has too many registers, constants or jumps, or a literal with too many elements. |

### 7.3 Calls

An **own call** is a call inside a fn whose callee resolves to that fn (also from
a lambda or local fn there), or a method call inside the method whose receiver is
known to be of its type. The members of an overload family have none. An own call may name the accumulators of the fn as keyword arguments;
no other call may (E0424). A **tail** own call is the value of the fn's body, through
branches of `if`, arms of `match` and last items of blocks; there an accumulator
that is not named keeps its value.

A callee has a **known signature** when it is a top-level or local `fn`, a
built-in, or a name bound by `let` to one of those, to a lambda, or to a
partial. Calls to known signatures are checked statically; others at runtime.

| Code  | Rule |
|-------|------|
| E0205 | Wrong number of positional arguments. |
| E0421 | A parameter with a default passed by position (defaults are keyword-only). |
| E0422 | Keyword arguments to a callee without a known signature. |
| E0424 | Unknown keyword, or a required parameter passed by name. |
| E0425 | The same keyword or field given twice. |
| E0801 | An own call in a `@tail` fn that is not a tail call. |
| E0802 | An own call that is no tail call and does not name every accumulator of the fn. |
| E0404 | A value whose known type has no value in common with its annotation: an argument and its parameter, a `let` initialiser, a result of a fn or of a lambda with an expected type (each branch of an `if` or `match` on its own), a default; or a known function that does not fit its function type (§7.4). Of a list, tuple or dict literal, each entry is checked the same way against the type of the elements, keys or values; inside a generic call, with the type variables that the expected type gives (§5.3). |
| E0702 | `self` outside of a method, or declared as a parameter. |
| E0703 | A field or method that values of the (known) type never have. |
| E0704 | The constructor of a record: a field passed by position, unknown or missing; `**` not first or twice; the constructor used as a value. |
| E0009 | `**` in any other call. |
| E0208 | `?` directly inside a comprehension (§6.6). |

### 7.4 Types

| Code  | Rule |
|-------|------|
| E0401 | A literal initialiser, default, result, or argument of a call with a known signature that cannot match its annotation (`let x: int = none`, `s->split(5)`, `fn f() -> int = 'a'`). A list, tuple or dict literal whose elements are all literals counts as one (`let d: dict<str, bool> = {'one': 3}`). |
| E0402 | Unknown type name (not built-in and not a declared type variable). |
| E0403 | Wrong number of type arguments (`list<int, int>`). |
| E0701 | A type that is itself, or a union with itself (`def a as a \| int`), not inside a list, dict, tuple, result, function or record. |
| E0705 | A method named like a special method (`len`, `iter`, `contains`, `get`, `slice`, `int`, `float`, `head`, `last`, `json`, `str`, `[]`, `<`, `<=`) whose parameters or result do not fit the built-in that calls it. |

Every other value is checked against its annotation at run time (R0204):
`let` values after their initialiser, parameters on function entry, results
on return (also through tail calls). `list<T>`, `tuple<A, B>` (also its length)
and `dict<K, V>` (keys and values) are checked element by element; a record by
its type alone (its fields were checked when it was made); function types by the declared signature of the function (parameters contravariant, result covariant; what a lambda does not declare or inherit is `any`); type variables, `any` and the `err` of
`T ! err` accept every value.

### 7.5 Lexical errors

| Code  | Rule |
|-------|------|
| E0001 | Unexpected character, also the `"` of a string in double quotes. |
| E0002 | Integer literal out of range. |
| E0003 | Dedent to a width that matches no enclosing block (except on an `elif`/`else` line, §3). |
| E0004 | Unterminated string. |
| E0005 | Invalid escape sequence. |
| E0006 | Tabs and spaces mixed in block indentation: a line indents with the character the file's first indented line does not use (§3, rule 2). |
| E0007 | Unterminated interpolation. |
| E0008 | Empty interpolation `{}`. |
| E0009 | Reserved syntax that is not supported yet (§8). |
| E0010 | Malformed number literal. |
| E0011 | Invalid regex. |
| E0012 | Malformed format spec. |
| E0013 | Unterminated command (§2.4a). |
| E0014 | Shell syntax in a command: an unquoted `; & > < * ? ~ $` `` ` `` `"` (§2.4a). |
| E0015 | Malformed command: empty, an empty side of `\|`, or `{*xs}` glued to text. |

---

## 8. Reserved syntax

These forms are lexed (and reserved) but rejected with E0009 by the current
implementation ([§1.12](01-core-syntax.md#112-reserved-syntax)).

| Form | Where it is rejected |
|------|----------------------|
| keywords `test`, `mock` at the start of an expression | parser |
| in a `def`: tagged unions (lines starting with `\|`) | parser |
| `for (a, b) in …` (destructuring in a comprehension) | parser |
| list, tuple and dict patterns; `\|` between patterns | parser |

The token `|` is used today only in types and before clauses.

---

## Appendix A. Complete syntactic grammar

```ebnf
program      = { import | NEWLINE } { item | NEWLINE } EOF ;
import       = ( "import" module [ "as" IDENT ]
               | "from" module "import" import_name { "," import_name } [ "," ] )
               item_end ;
import_name  = IDENT [ "as" IDENT ] ;
module       = IDENT
             | ( "." | ".." ) "/" { ( "." | ".." ) "/" } { seg "/" } seg ;
seg          = IDENT | keyword ;
item         = ( [ "pub" ] ( binding | type_def ) | decorators [ "pub" ] fn_def
               | "overload" fn_def | expr ) item_end ;
item_end     = NEWLINE | EOF | (* nothing after a DEDENT *) ;
block        = NEWLINE INDENT item { item } DEDENT ;
body         = block | expr ;

binding      = "let" IDENT [ ":" type ] "=" expr ;

decorators   = { decorator NEWLINE } ;
decorator    = "@" "tail"
             | "@" "acc" "(" acc { "," acc } [ "," ] ")" ;
acc          = IDENT [ ":" type ] "=" expr ;

fn_def       = "fn" IDENT [ type_params ] "(" [ param_list ] ")"
               "->" type fn_body ;
type_params  = "<" IDENT { "," IDENT } [ "," ] ">" ;
param_list   = param { "," param } [ "," ] ;
param        = IDENT ":" type [ "=" expr ] ;
fn_body      = "=" expr
             | "=" NEWLINE INDENT expr NEWLINE DEDENT
             | block
             | NEWLINE INDENT clause { clause } DEDENT ;
clause       = "|" pattern { "," pattern } [ "if" expr ] "~>" body item_end ;

type_def     = "def" IDENT [ type_params ] "as" type
             | "def" IDENT [ type_params ] "as" type NEWLINE INDENT method { method } DEDENT
             | "def" IDENT [ type_params ] "as" NEWLINE INDENT member { member } DEDENT ;
member       = field | method ;
method       = decorators method_def item_end ;
method_def   = "fn" method_name [ type_params ] "(" [ param_list ] ")"
               "->" type fn_body ;
method_name  = IDENT | "+" | "-" | "*" | "/" | "//" | "%" | "**" | "<" | "<="
             | "[" "]" ;
field        = IDENT ":" type [ "=" expr ] NEWLINE ;

expr         = { operand binary_op } last_operand ;
operand      = { prefix_op } postfix_expr ;
last_operand = { prefix_op } ( postfix_expr | open_form ) ;
prefix_op    = "-" | "not" ;
binary_op    = "|>" | "or" | "and"
             | "==" | "!=" | "<" | "<=" | ">" | ">="
             | "in" | "not" "in"
             | "+" | "-" | "*" | "/" | "//" | "%" | "**"
             | "\" | "\*" | "\?" | "\??" | "\-" | "\/" ;
postfix_expr = primary { call_suffix | index_suffix | field_suffix | method_suffix | "?" } ;
call_suffix  = "(" [ arg_list ] ")" ;
index_suffix = "[" expr "]" | "[" [ expr ] ":" [ expr ] "]" ;
field_suffix = "." ( IDENT | KEYWORD ) ;
method_suffix= "->" IDENT call_suffix ;
primary      = INT | FLOAT | "true" | "false" | "none"
             | string_tokens | command_tokens | REGEX | IDENT | "self" | path
             | "(" ")" | "(" expr ")" | tuple | list | dict ;
path         = IDENT "::" IDENT ;
list         = "[" [ expr { "," expr } [ "," ] ] "]"
             | "[" expr comp_for { comp_for | comp_if } "]" ;
tuple        = "(" expr "," [ expr { "," expr } [ "," ] ] ")" ;
dict         = "{" [ entry { "," entry } [ "," ] ] "}"
             | "{" entry comp_for { comp_for | comp_if } "}" ;
entry        = expr ":" expr ;
comp_for     = "for" IDENT "in" expr ;
comp_if      = "if" expr ;
string_tokens= STR_START { STR_TEXT | INTERP_START expr [ FORMAT ] INTERP_END } STR_END ;
command_tokens = CMD_START { CMD_TEXT | CMD_SEP | CMD_PIPE
                           | INTERP_START [ "*" ] expr [ FORMAT ] INTERP_END } CMD_END ;
open_form    = lambda | if_expr | match_expr | assert_expr | with_expr | defer_expr | on_expr ;

if_expr      = "if" expr "then" expr "else" expr
             | "if" expr ":" body if_chain ;
if_chain     = if_rest | [ NEWLINE ] INDENT if_rest [ NEWLINE ] DEDENT ;
if_rest      = [ NEWLINE ] "elif" expr ":" body if_rest
             | [ NEWLINE ] "else" ":" body ;
match_expr   = "match" expr ":" NEWLINE INDENT arm { arm } DEDENT ;
with_expr    = "with" with_head { "," with_head } [ "key" "=" expr ] [ "while" expr ] ":" body ;
with_head    = expr "as" IDENT ;
defer_expr   = "defer" [ "(" arg_list ")" ] ( NEWLINE INDENT block | expr ) ;
on_expr      = on_line { NEWLINE on_line } body ;
on_line      = "on" expr { "," expr } [ "if" expr ] ":" ;
arm          = pattern [ "if" expr ] "~>" body item_end ;
pattern      = IDENT | IDENT ":" type
             | ( "ok" | "err" ) "(" pattern ")"
             | [ "-" ] ( INT | FLOAT ) | text_pattern | REGEX
             | "true" | "false" | "none" | "(" ")" ;

text_pattern = STR_START { STR_TEXT | hole } STR_END ;
hole         = INTERP_START IDENT [ ":" ( "int" | "float" | "str" ) ] INTERP_END ;

arg_list     = arg { "," arg } [ "," ] ;
arg          = IDENT "=" expr | "_" | "**" expr | expr ;

lambda       = IDENT "=>" body
             | "(" [ lparam { "," lparam } [ "," ] ] ")" "=>" body ;
lparam       = IDENT [ ":" type ] ;

assert_expr  = "assert" expr ;

type         = result_type [ "->" type ] ;
result_type  = union_type [ "!" union_type ] ;
union_type   = type_atom { "|" type_atom } ;
type_atom    = IDENT [ "<" type_list ">" ] | path [ "<" type_list ">" ] | "none"
             | "(" ")" | "(" type ")" | "(" type "," [ type_list ] ")" ;
type_list    = type { "," type } [ "," ] ;
```
