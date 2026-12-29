# 2. Formal grammar

Normative and complete: EBNF, layout, binding powers, desugaring. For writing programs
[01-core-syntax](01-core-syntax.md) is enough. Code: `compiler/src/lexer.rs`, `parser.rs`, `desugar.rs`, `resolve.rs`.
See what the compiler sees: `valo check --dump tokens|ast|resolved|bytecode FILE`.

Notation: `[ a ]` optional, `{ a }` repeated, `( a )` grouping, `a - b` a but not b, `UPPER` a token class.
Sections: 2 lexical · 3 layout · 4 syntax · 5 binding powers · 6 desugaring · 7 scopes and static rules · 8 reserved.

## 2. Lexical grammar

```ebnf
IDENT        = ( letter | "_" ) { letter | number | "_" } - keyword ;   (* Unicode Alphabetic / Numeric *)
keyword      = "and" | "as" | "assert" | "def" | "defer" | "elif" | "else" | "false" | "fn" | "for"
             | "from" | "if" | "import" | "in" | "let" | "match" | "mock" | "none" | "not" | "on"
             | "or" | "overload" | "pub" | "self" | "test" | "then" | "true" | "with" ;
INT          = "0" { [ "_" ] "0" } | nonzero { [ "_" ] digit }
             | "0" ( "x" | "X" ) hex { [ "_" ] hex } | "0" ( "o" | "O" ) oct { [ "_" ] oct }
             | "0" ( "b" | "B" ) bin { [ "_" ] bin } ;                   (* 0 … 2^63 − 1, else E0002 *)
FLOAT        = digits "." digits [ exponent ] | digits exponent ;
digits       = digit { [ "_" ] digit } ;
exponent     = ( "e" | "E" ) [ "+" | "-" ] digits ;
string       = "'" { char - ( "'" | "\" | "{" | line_break ) | escape | interpolation } "'"
             | "r'" { char - ( "'" | line_break ) } "'" ;
REGEX        = "re'" { char - ( "'" | line_break ) } "'" ;               (* valid for the Rust crate regex *)
escape       = "\" ( "n" | "t" | "r" | "0" | "'" | "\" | "{" | "}" | "u{" hex … "}" ) ;   (* 1–6 hex *)
interpolation= "{" expr [ FORMAT ] "}" ;
FORMAT       = ":" [ [ fill ] align ] [ "+" ] [ "0" ] [ width ] [ "," ] [ "." digits10 ] [ kind ] ;   (* not empty *)
align        = "<" | ">" | "^" ;   kind = "x" | "X" | "b" | "o" | "e" | "%" ;
command      = ( "$(" | "$&(" ) { cmd_char | cmd_escape | quoted | interpolation | "{*" expr "}"
                                 | "(" cmd_nested ")" | "|" | blank } ")" ;
cmd_escape   = "\" ( "(" | ")" | "|" | " " | shell_char ) | escape ;
shell_char   = ";" | "&" | ">" | "<" | "*" | "?" | "~" | "$" | "`" | '"' ;   (* unquoted: E0014 *)
```

- Punctuation: `+ - * ** / // % == != < <= > >= ( ) [ ] { } , . : :: = -> => ~> |> | ! ? @ \ \* \? \?? \- \/` (longest match).
- A number directly followed by a letter, digit or `_` is E0010. `1.` without a digit after it is `1` then `.`.
- `r` and `re` directly before `'` start a raw string and a regex.
- A string and all its interpolations end on one line (E0004, E0007), even in brackets. The `}` that ends an interpolation is the first at its own bracket depth.
- A `:` at an interpolation's own depth starts a `FORMAT` if a complete spec and `}` follow. Width ≤ 10000, digits ≤ 100; `,` only without a kind or with `%`.
- A string reaches the parser as `STR_START { STR_TEXT | INTERP_START expr [ FORMAT ] INTERP_END } STR_END`; a command as `CMD_START … CMD_END` with `CMD_SEP` between arguments and `CMD_PIPE`.

## 3. Layout

The lexer turns indentation into `NEWLINE`, `INDENT`, `DEDENT`, with a stack of widths (start `[0]`) and the bracket depth `d` (interpolations count).

1. A line break with `d > 0` is whitespace. With `d = 0` it makes a `NEWLINE` pending.
2. At the start of a line with `d = 0`: a blank or comment line is ignored. If the first token is `|>`, the pending `NEWLINE` is discarded and the width is not compared. Otherwise emit the `NEWLINE` and compare the width `w` (a tab is one column) with the top `t`:
   `w > t` push, `INDENT`; `w < t` pop with one `DEDENT` each until `w >= t`, then `w ≠ t` is E0003, except on an `elif`/`else` line, which pushes `w` and emits `INDENT`.
3. The first indented line fixes the file's indentation character; another one is E0006.
4. At the end: the pending `NEWLINE`, one `DEDENT` per open level, `EOF`.

So a block is always `NEWLINE INDENT … NEWLINE DEDENT`, and no layout token occurs inside brackets.

## 4. Syntax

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

Side conditions:

- The last item of a `block` is an `expr` (E0104). `pub`, `overload`, `type_def` and `import` are top level only; imports come first.
- The parts of a `module` path touch: `./lib/json`. Its last `seg` is an `IDENT` unless `as` or `from` is used.
- `IDENT "="` in an `arg_list` is a keyword argument; none may be followed by a positional one (E0101). `_` is a placeholder only as a whole argument.
- `IDENT =>` starts a lambda; so does `(` whose matching `)` is followed by `=>`. Lambda parameters have no defaults.
- `elif`/`else` lines stand at the column of the line that holds the `if`, or all one level deeper; they belong to the innermost open `if`.
- After `match`, `with`, a block lambda or an indented chain the expression ends its line: nothing continues it.
- An operator method has exactly one parameter without a default; `fn -()` none (negation); `fn [](k)` one.
- `while` and `key` are keywords only in a `with` header. `on` lines stack; they stand directly in a `with` body (E0909).
- Types: `->` binds loosest and to the right, then `!`, then `|`. In `A -> R`, `()` is no parameter, `(A, B)` two; one tuple parameter is `tuple<A, B> -> R`.

## 5. Binding powers

A Pratt parser: `parse_expr(min)` continues while the operator's left power is ≥ `min`, and parses the right side with the right power.

| Operator | left | right |
|---|---|---|
| `\|>` | 1 | 2 |
| `or` | 3 | 4 |
| `and` | 5 | 6 |
| prefix `not` | | 7 |
| `== != < <= > >=` (one chain node), `in`, `not in`, `\?` (no chain: E0101) | 8 | 9 |
| `+ -` | 10 | 11 |
| `* / // %`, `\ \* \?? \- \/` | 20 | 21 |
| prefix `-` | | 30 |
| `**` | 41 | 40 |
| call, index, `.`, `->`, postfix `?` | 50 | |
| lambda, `if`, `assert` | | 0 (as far right as possible) |

`f()?(1)?` is `((f()?)(1))?`. `s \-n` removes, `s \ -n` splits. An index directly after a string literal on the right of a text operator is E0101. Nesting is limited to 200 levels (E0105).

## 6. Desugaring

| Source | Meaning |
|---|---|
| `if a: x elif b: y else: z` | `if a: x else: (if b: y else: z)` |
| `v \|> f(a, k=c)` | `f(v, a, k=c)`, `v` evaluated first |
| `v \|> f(a, _)` | `f(a, v)`: `v` fills the first `_`, others stay a partial |
| `v \|> e` (not a call) | `e(v)` |
| `v \|> f(a)?` | `f(v, a)?` |
| `v \|> r->m(a)` | `r->m(v, a)` |
| `f(a, _, k=b)` | `p => f(a, p, k=b)`; `a`, `b` and the callee evaluated once, when it is built |
| `e?` | the `v` of `ok(v)`; for `err`, return it from the innermost fn or lambda |
| `x in xs` | `xs->contains(x)`, `x` evaluated first |
| `[e for x in xs if c]` | `map(filter(xs, x => c), x => e)`; a further `for` is a `flat_map` |
| `{k: v for x in xs}` | `dict([(k, v) for x in xs])` |
| `d.name` | `d['name']` for a dict; a field for a record |
| `t(**r, f=e)` | the constructor with the fields of `r`, `f` replaced; `r` must be a `t` |
| `s \ p`, `xs \* p`, `s \? p`, `s \?? p`, `s \- p`, `s \/ r` | `->split`, `->join`, `->matches`, `->find_all`, `->remove`, `->rewrite` |
| `x[a:b]` | `x->slice(a, b)`, a missing bound is `none` |
| `'{x:spec}'` | `str::format(x, 'spec')` |
| `a op b` with `a` a record or class that has the method `op` | that method; `a > b` is `b < a`, `a >= b` is `b <= a` |
| `$(a b \| c)`, `$&(…)` | `proc::pipe([['a', 'b'], ['c']])`, `proc::start_pipe(…)`; no import needed |

A comprehension's parts run in hidden lambdas, so `?` inside is E0208 (allowed in the first `for`'s list).

## 7. Scopes and static rules

- Lookup: locals (innermost first), enclosing functions' locals (captured by value), top-level `let`, top-level `fn`, imported names, prelude. Names before `::` are looked up only among built-in types and modules. Types have their own names.
- Top-level `fn` and `def` are visible in the whole file; a `let` from the next line; a local `fn` from its own line. A local `fn` cannot use a later local `fn` (E0204).
- In a `fn` body a top-level name is the binding in effect where the `fn` is written, else the first later `let` (R0302 if read before it has run).
- A `let`'s right side does not see the new name. A default sees the parameters before it.
- A callee's signature is **known** if it is a `fn`, a built-in, a constructor, or a `let` bound to one, to a lambda or to a partial. Known calls are checked while compiling (E0205, E0401, E0404, E0421, E0424), others when they run; only known callees take keyword arguments (E0422).
- The **known type** of an expression comes from literals, operators, constructors, annotations, declared results, `?`, fields, indexes, `self` and `n: T` patterns. Where it is known, fields and methods are checked while compiling (E0703).
- An **own call** (of a fn inside itself, by name) may set its accumulators; it is a **tail** call if it is the value of the body through `if` branches, `match` arms and last lines.

Every code: [appendix-a-error-codes](appendix-a-error-codes.md).

## 8. Reserved syntax

E0009 "not supported yet": tuple, list and record patterns, `|` between patterns, destructuring in a comprehension, tagged unions (`def shape as circle(r: float) | …`), and the keywords `test` and `mock`. `list[int]` and `fn f[T]` are E0101 with a hint to use `<…>`.
