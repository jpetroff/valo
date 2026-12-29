# 4 Syntax analysis, desugaring and module loading

Code: `ast.rs`, `parser.rs`, `desugar.rs`, `modules.rs`. The grammar itself: [lang 02-grammar](../lang/02-grammar.md).

## 4.1 Abstract syntax tree

`Program { imports, items, next_id }`, `Item::{Expr, Let, Fn, Def}`, `Expr { id, span, kind }`. Invariants:

- `NodeId` is unique over all files (one counter, `parse_from`). Later passes never change the tree; they keep tables by `NodeId` or `Span`.
- No node for parentheses (the span grows), none for `elif` (nested `If`). A comparison chain is one `Compare` node, so middle operands run once.
- A method is a `FnDef` whose first parameter `self` the parser inserts. Operator methods are named by `operator_name`.
- Decorators are fields of `FnDef` (`tail`, `accs`), not wrappers.
- `TypeDef`: alias, record (fields are `Param`s, the constructor's parameters) or class (one wrapped value).
- `ExprKind::Builtin(id)` comes only from desugaring, so a user's `map` cannot change a comprehension.

`Display` prints S-expressions (`--dump ast`, before desugaring).

## 4.2 Items: recursive descent

`Parser::program`, `item`, `decorators`, `acc`, `let_binding`, `fn_def`, `params`, `type_expr` → `type_result` → `type_union` → `type_primary`. Missing annotations (E0410) are reported and parsing goes on.

## 4.3 Expressions: Pratt parsing

`Parser::expr(min_bp)`: `lhs = prefix()`, then while the left power of the next operator is ≥ `min_bp`: `lhs = infix(lhs, r_bp)`. The table is in lang §5 of the grammar; in code the rows of `expr` and `PREFIX_NEG_BP`, `PREFIX_NOT_BP`, `CMP_BP`, `CALL_BP`.

- `postfix` is a function of its own to keep the stack frame of `expr_inner` small: 200 levels have to fit on a test thread. `MAX_DEPTH = 200` (E0105) protects this and all later recursive passes.
- `paren_lambda_ahead` scans to the matching `)` for `=>`: no backtracking.
- `string_pattern`, `regex_pattern` make `TextPat` (named groups from the `regex-syntax` tree).

## 4.4 Blocks and layout in the grammar

`branch` reads what follows `:` (inline or block), `block` what follows a header. Layout details that break easily:

1. `skip_newline_before_else`: the `NEWLINE` after an inline branch before `elif`/`else`.
2. `end_of_line` accepts a `DEDENT` just consumed, since `NEWLINE` came before it; `sync_line` skips nothing after one.
3. Indented `elif`/`else`: `continuation_indent`, `lined_up`, `close_continuation`. An expression that ends in a `DEDENT` takes no more operands.

Clauses (`Parser::clauses`) become a `Match` over the parameters.

## 4.5 Desugaring

Right after parsing, on every file: the table of rewrites is lang §6 of the grammar. Rules for new rewrites (`Desugar::expr`, `Desugar::children`):

- Generated names start with `$`; generated nodes take the span of what they replace.
- Keep the order of evaluation: `Call::piped` marks an argument that runs before the callee (Q17); a partial binds its arguments with `let $a0 = …` once.
- Partials are lambdas marked `partial_of`, comprehension lambdas are named `<comprehension@l:c>`; the resolver rejects `?` directly in one (E0208).
- `with`, `defer`, `on`, `set`: §15. Commands: §14.4.

## 4.6 Error recovery

Per line: a parse function records its diagnostic and returns `Err(Failed)`; `Parser::program` calls `sync_line` (and `skip_block`) and goes on with the next item. If the offending token is a layout token, the cursor steps back first, or the next line would be lost. Test: `errors_recover_per_line`.

## 4.7 Modules and libraries

`modules::load` visits depth first (`Active` again: cycle, E0502) and appends a file after its imports, so all later stages see dependencies first and the main file last. A file is identified by its canonical path (`Located::key`).

| `Loader` | Used by |
|---|---|
| `DiskLoader` | command line, debugger |
| `NoLoader` | `compile_source` |
| `EditorLoader` | language server: open buffers, then disk |
| `Recording` | `build.rs` (§16.4) and the cache (§9.5): notes every file looked at |

A bare name (`Walk::import`): an application module (§16.1), a standard module (`Walk::std_module`, embedded by `headers.rs`), then `Loader::library` over `Libraries`: `--lib`, `VALO_PATH`, `libs/` in the main file's folder and above. Searched from the **main** file, also for imports inside libraries.

## 4.8 Change points

| Change | Place |
|---|---|
| binary operator | `BinOp`, row in `Parser::expr`, opcode in `codegen.rs` |
| start of an expression | `ExprKind` + `Parser::prefix` |
| postfix form | row with `CALL_BP` + `Parser::postfix` |
| statement | `Parser::item` |
| decorator | `Parser::decorators`, `decorate`, `FnDef` |
| type syntax | `type_primary` and its callers |
| import, search path | `Parser::import`, `import_path`; `Libraries` |

After a change of syntax: TextMate grammar and `showcase.vl` (§12.8), [lang 02-grammar](../lang/02-grammar.md), goldens (`tests/fmt.rs` runs all of them through the formatter).
