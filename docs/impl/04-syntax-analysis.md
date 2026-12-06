# 4 Syntax analysis, desugaring and module loading

**Abstract.** A hand-written recursive-descent parser handles items,
blocks, types and patterns; expressions use Pratt parsing with a single
binding-power table. The parser never stops at the first error: it
recovers per logical line. A separate desugaring pass rewrites
convenience syntax (pipes, partials, comprehensions, membership, text
operators, slices, formats) into calls, so later passes see a small core.
The module loader parses and desugars every reachable file and returns
them in dependency order.

Files: [`ast.rs`](../../compiler/src/ast.rs),
[`parser.rs`](../../compiler/src/parser.rs),
[`desugar.rs`](../../compiler/src/desugar.rs),
[`modules.rs`](../../compiler/src/modules.rs) (all in `compiler/src/`).

```rust
pub fn parse(tokens: &[Token]) -> (Program, Vec<Diagnostic>);
pub fn parse_std(tokens: &[Token], first_id: u32) -> (Program, Vec<Diagnostic>); // std headers: bodiless fns allowed
pub fn desugar(program: Program) -> Program;
pub fn load(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Result<Vec<Module>, Vec<Diagnostic>>;
```

## 4.1 Abstract syntax tree

```rust
pub struct Program { pub imports: Vec<Import>, pub items: Vec<Item>, pub next_id: u32 }
pub enum Item { Expr(Expr), Let(Binding), Fn(FnDef), Def(TypeDef) }
pub struct Expr { pub id: NodeId, pub span: Span, pub kind: ExprKind }
```

| `ExprKind` group | Variants |
|------------------|----------|
| literals | `Int`, `Float`, `Bool`, `Unit`, `Str`, `Interp(Vec<StrPart>)`, `Regex`, `None` |
| names | `Name`, `Path` (`m::x`), `Builtin(u16)` (desugar only) |
| operators | `Unary`, `Binary {op, op_span, lhs, rhs}`, `Not`, `Logic`, `Compare {first, rest: Vec<CmpLink>}`, `In {negated}`, `Text`, `Pipe`, `Try` |
| control | `If`, `Match(Box<Match>)`, `Block(Vec<Item>)`, `Assert` |
| calls | `Call {callee, args, piped}`, `MethodCall` (`x->f(a)`), `Lambda` |
| collections | `List`, `Tuple`, `Dict`, `Index`, `Slice`, `Field {base, name, name_span}`, `Comprehension` |
| text | `Format` |

`FnDef { id, name, name_span, type_params, params, ret, body, span, public,
overload, tail, accs, acc_span, native, … }`; `TypeDef` holds an alias
(`TypeExpr`), a record (fields as `Param`s — the constructor's parameters)
or a class (one wrapped value), plus methods and type parameters.
`TypeExpr` is a separate small tree (`int`, `list<int>`, `int | none`,
`T ! E`, `(A, B) -> C`, tuples, `()`), printed as S-expressions
(`(! (| int none) error)`).

Structural invariants:

- `NodeId` is unique across all files of a program (one counter,
  `parse_from(tokens, first_id)`); later passes attach data in side tables
  keyed by `NodeId` or `Span` instead of mutating the tree.
- Parentheses produce no node; the inner node's span is widened.
- `elif` has no node: `if a: x elif b: y else: z` ≡ `If(a, x, If(b, y, z))`.
- A comparison chain is one `Compare` node (`a < b <= c` evaluates `b`
  once), not nested binaries.
- Methods are `FnDef`s whose first parameter `self` is inserted by the
  parser; `self` is a keyword, so no other parameter can be named so.
  Operator methods (`fn +(other: vec)`, `fn [](i: int)`, `fn -()`) use
  `operator_name`.
- Decorators (S31) are fields of the `FnDef` (`tail`, `accs` whose
  `default` is the start value), not wrapper functions.

`impl Display for Expr` prints S-expressions (`--dump ast`), e.g.
`[x * 2 for x in xs if x > 0]` → `(comp (* x 2) (for x xs) (if (> x 0)))`,
`cfg.server.port` → `(. (. cfg server) port)`.

## 4.2 Items: recursive descent

```text
program     := import* ( NEWLINE | DEDENT | item )* EOF                     Parser::program
item        := ( let_binding | decorators fn_def | def | expr ) ( NEWLINE | EOF )   Parser::item
decorators  := ( '@' NAME ( '(' acc, … ')' )? NEWLINE )*                     Parser::decorators
acc         := NAME ( ':' type )? '=' expr                                  Parser::acc
let_binding := 'let' NAME ( ':' type )? '=' expr                            Parser::let_binding
fn_def      := 'fn' NAME ( '[' NAME, … ']' )? '(' params ')' ( '->' type )?
               ( '=' expr | '=' NEWLINE INDENT expr DEDENT | NEWLINE INDENT block )   Parser::fn_def
param       := NAME ( ':' type )? ( '=' expr )?                             Parser::params
type        := type_result ( '->' type )?        type_expr (right-assoc)
type_result := type_union ( '!' type_union )?    type_result
type_union  := type_primary ( '|' type_primary )*                           type_union
type_primary:= NAME | NAME '[' type, … ']' | '(' ')' | '(' type ')' | tuple  type_primary
```

Constraints enforced during parsing:

| Rule | Code |
|------|------|
| every parameter and the return type annotated (S13); reported, parsing continues | E0410 |
| defaulted parameters are keyword-only and follow required ones (S19) | E0423 |
| `fn` block body takes no `:` (reported, then skipped) | E0101 |
| `fn` header without `=` or indented body | E0101 |
| `INDENT` not opened by `:`, `=>`, `=` or a `fn` header | E0101 |
| decorator not followed by `fn`; repeated/unknown decorator | E0803 |
| malformed `@acc` | E0804 |
| malformed `@state`, or above an alias / a type with a field `current`, `previous` or `stack` | E0901 |
| option of `defer` other than `after=`/`key=`, repeated or positional | E0908 |

Trailing commas are permitted in parameter and argument lists. Blank lines
and comments between decorator lines produce no tokens; an `INDENT`/
`DEDENT` there means the decorator is at a different indentation level.

## 4.3 Expressions: Pratt parsing

`Parser::expr(min_bp)` (wrapper over `expr_inner` with a depth counter):

```text
expr(min_bp):
    lhs = prefix()
    loop:
        (l_bp, r_bp) = infix_bp(peek()) else break
        if l_bp < min_bp: break
        lhs = infix(lhs, r_bp)        # binary: rhs = expr(r_bp); postfix forms read their own operands
    return lhs
```

`r_bp = l_bp + 1` → left-associative; `r_bp = l_bp − 1` → right-associative.
Precedence follows Python (S11):

| Operator(s) | `l_bp` | `r_bp` | Notes |
|-------------|-------:|-------:|-------|
| `\|>` | 1 | 2 | weakest: `a + 1 \|> f` ≡ `f(a + 1)` |
| `or` | 3 | 4 | |
| `and` | 5 | 6 | |
| prefix `not` | — | 7 | `PREFIX_NOT_BP`: `not a == b` ≡ `not (a == b)` |
| `== != < <= > >=`, `in`, `not in`, `\?` | 8 | 9 | `CMP_BP`; comparisons chain via `compare_chain` (operands at `expr(9)`); `in`/`\?` do not chain (`a < b in c` is E0101) |
| `+ -` | 10 | 11 | |
| `* / // %`, `\ \* \?? \- \/` | 20 | 21 | |
| prefix `-` | — | 30 | `PREFIX_NEG_BP` |
| `**` | 41 | 40 | right-assoc; binds tighter than prefix `-`: `-2 ** 2` ≡ `-(2 ** 2)`; `2 ** -1` parses (prefix allowed on rhs) |
| call `(`, index `[`, field `.`, method `->`, `?` | 50 | — | `CALL_BP`, postfix |

Snapshot `precedence_and_associativity` (`parser.rs`) fixes nine cases,
e.g. `(expr (% (// (neg 7) 2) 3))`, `(expr (* (** 2 (neg 1)) 3))`.

**Prefix forms** (`Parser::prefix`): literals, names/paths, `-`
(`expr(30)`), `not` (`expr(7)`), `(` (group, tuple if followed by `,` —
`(1,)` is a tuple, `(1)` is not — or lambda), `[` (list or comprehension),
`{` (dict or dict comprehension), `if`, `match`, `assert`, string tokens,
lambdas `x => e`.

**Postfix forms** (`Parser::postfix`, a separate function to keep the
stack frame of `expr_inner` small enough for 200 levels on a test
thread):

| Form | Parsing |
|------|---------|
| call `f(…)` | `call_args`: positional, `name=value` (no positional after a keyword), `_` placeholder, `**d` spread (`Arg::Spread`); chains `f(1)(2)` |
| index / slice | `[` then `index_rest`: a `:` makes `ExprKind::Slice` |
| field | `.name`; the name may be a keyword (`field_name`) |
| method call | `x->f(a)` → `MethodCall` |
| `?` | `Try`; `1 + f(x)?` ≡ `1 + (f(x)?)` |

**Lambdas** (S3). `x =>` is detected by one-token lookahead. For `(`,
`paren_lambda_ahead` scans to the matching `)` and tests for `=>` — a
decision made before parsing, so no backtracking. The body is `expr(0)`
(maximal extent); `=>` at end of line opens an indented block. Because
newlines are ignored inside brackets, a block-bodied lambda cannot appear
directly inside a call argument list. Lambda parameters may be annotated
but have no defaults.

**Strings** arrive split (§3.6). `Parser::string` parses each
interpolation with `expr(0)`; no interpolation → `Str`, otherwise
`Interp`. A `Format` token after an interpolated expression makes
`ExprKind::Format` (`formatted`).

**Text patterns** (S34, in `match`): `string_pattern` reads string tokens
with `{…}` as holes; `regex_pattern` extracts named groups (and which may
be absent) from the `regex-syntax` AST. Both produce `TextPat`.

## 4.4 Blocks and layout in the grammar

```text
if_expr := 'if' expr 'then' expr 'else' expr
         | 'if' expr ':' branch ( 'elif' expr ':' branch )* 'else' ':' branch
branch  := NEWLINE INDENT item+ DEDENT | expr                     Parser::branch
```

Layout rules required to parse branch sequences:

1. After an inline branch, `NEWLINE` followed by `elif`/`else` is skipped
   (`skip_newline_before_else`).
2. Because the lexer emits a line's `NEWLINE` before the closing `DEDENT`s
   (§3.3), `end_of_line` also accepts a just-consumed `DEDENT`, and
   `sync_line` skips nothing after one.
3. Indented `elif`/`else` chains: `if_arms` detects the `INDENT` after the
   first arm (`continuation_indent`), `lined_up` checks later arms,
   `close_continuation` consumes the closing `DEDENT`. An expression ending
   in `DEDENT` accepts no further operands.

Semantic constraints: a block's value is its last item, which must be an
expression (E0104); every `if` needs `else` (E0102, D22). `match` arms and
fn clauses (`| a, 0 ~> …`, O3, `Parser::clauses`) produce a `Match` whose
subjects for clauses are the parameter names.

**Nesting limit.** `expr` counts recursion depth; beyond `MAX_DEPTH = 200`
(≈100 nested parentheses) it reports E0105, protecting this and every
later recursive pass from stack overflow.

**Unsupported syntax.** Valid but unimplemented constructs (tagged unions,
`|` in patterns, destructuring in comprehension heads, …) are reported as
E0009 at the point of recognition (`Parser::prefix`, the operator table,
`def`), never as a generic "unexpected token".

## 4.5 Desugaring

`desugar.rs` runs on every file right after parsing; `--dump ast` shows
the tree before it.

| Source | Rewritten to |
|--------|--------------|
| `x \|> f(a, b)` | `f(x, a, b)` with `Call::piped = Some(0)` (x evaluated before the callee, Q17) |
| `x \|> f(a, _)` | `f(a, x)` (no lambda) |
| `x \|> f` | `f(x)` |
| `x \|> f(a)?` | `(? (call f x a))` — `?` ends the whole stage (S10) |
| `f(a, _, k=b)` | block `let $a0 = a; let $a1 = b; ($p0) => f($a0, $p0, k=$a1)`, lambda marked `partial_of` (`<partial f@l:c>`); non-name callee bound to `$c` first |
| `x in xs` / `x not in xs` | `list->contains(xs, x)` (x first) / `not(…)` |
| `[e for x in xs if c]` | `map(filter(xs, x => c), x => e)` |
| `[e for x in a for y in b]` | `flat_map(a, x => map(b, y => e))` |
| `{k: v for x in xs}` | `dict(map(xs, x => (k, v)))` |
| `x[a:b]` | `list->slice(x, a, b)` (`none` for an omitted bound) |
| `s \ p`, `\*`, `\?`, `\??`, `\-`, `\/` | `str->split`, `list->join`, `str->matches`, `str->find_all`, `str->remove`, `str->rewrite` |
| `'{x:>8}'` | `'{str::format(x, '>8')}'` |

Invariants: generated names start with `$` (unspellable in source);
generated nodes take the originating call's span; built-ins used by
rewrites are `ExprKind::Builtin(id)` (a global slot number), so user
rebinding of `map` etc. cannot change their meaning. Generated
comprehension lambdas are named `<comprehension@l:c>`; a `?` directly
inside one is rejected by the resolver (E0208).

## 4.6 Error recovery

Panic-mode recovery at line granularity:

```mermaid
flowchart LR
    A["parse fn detects error"] -->|"push Diagnostic;<br/>return Err(Failed)"| B["? propagates to<br/>Parser::program"]
    B --> C["sync_line(): skip to and including<br/>next NEWLINE; skip_block() for<br/>indented blocks"]
    C --> D["continue with next item"]
```

When the non-expression token found by `prefix` is `NEWLINE`/`INDENT`/
`DEDENT`, the cursor steps back before reporting so `sync_line` does not
consume the following line. `1 +\n2 2\n3\n(1` yields E0101, E0101, E0103
in one run (test `errors_recover_per_line`). The token cursor (`peek`)
returns `EOF` indefinitely past the end.

| Code | Meaning | Example |
|------|---------|---------|
| E0101 | unexpected token / expected X | `1 +`, `1 2`, `let = 1` |
| E0102 | `if` without `else` | `if x > 0: 1` |
| E0103 | unclosed delimiter (label on the opener) | `(4 + 5` at EOF |
| E0104 | block ends with `let`/`fn` | |
| E0105 | nesting too deep | 150 nested `(` |
| E0410, E0423, E0803, E0804 | see §4.2 | |
| E0009 | valid syntax, not supported yet | `` `ls` ``, `\|` in a pattern |

## 4.7 Modules and libraries

`import` lines precede items (`Program::imports`). Paths such as
`./lib/json` have no token of their own; `Parser::import_path` joins
adjacent `.`, `/` and name tokens.

```text
visit(file):  parse + desugar
              mark Active; push on stack
              for each import:  Done → reuse;  Active → E0502 (cycle);
                                new → Loader::load, SourceMap::add, visit
              pop; append to list; mark Done
```

Appending after the imports yields a topological order (dependencies
first, main file last); all later stages iterate the list. File identity
is the canonical path (`Located::key`); `Located::name` is the display
name.

| `Loader` impl | Used by | Source of text |
|---------------|---------|----------------|
| `DiskLoader` | CLI, debugger | file system |
| `NoLoader` | `compile_source` | none (`import ./x` → E0501) |
| `EditorLoader` | language server | open buffers, then disk |

A bare name (`import term`) resolves via `Walk::import`: first standard
modules (`std/*.vl` embedded via `headers.rs`; loaded by `Walk::std_module`
as `<std>/NAME.vl`), then libraries (S35) via `Loader::library`, searched
relative to the **main** file: `--lib` folders, `VALO_PATH` entries, then
`libs/` in the main file's folder and each ancestor (`Libraries`,
`candidates`). A file named like a built-in type is never a library. Not
found → E0501 listing the searched places (`unknown_std`,
`Loader::searched`).

## 4.8 Change points

| Change | Location |
|--------|----------|
| binary operator | `BinOp` + `as_str` (`ast.rs`); row in `Parser::expr`; opcode mapping in `codegen.rs` |
| precedence | numbers in `Parser::expr`, `PREFIX_NEG_BP`, `PREFIX_NOT_BP`, `CMP_BP`, `CALL_BP` |
| new expression start | `ExprKind` variant + arm in `Parser::prefix` |
| new postfix form | row with `CALL_BP` in `Parser::expr` + `Parser::postfix` |
| new statement | dispatch in `Parser::item` |
| decorators | `Parser::decorators`, `decorate`, `FnDef` fields |
| type syntax | `type_expr` → `type_result` → `type_union` → `type_primary` |
| construct with indented body | after `:` call `branch` (cf. `if_block_rest`) or `block` (cf. `fn_def`) |
| new syntax rewrite | `Desugar::expr`; `Desugar::children` for new kinds |
| import syntax / search path | `Parser::import`, `import_path`; `Libraries` in `modules.rs` |
