# 11 Milestones and roadmap

History: [notes/](../../notes/README.md). Reasons for the language's rules: [notes/decisions.md](../../notes/decisions.md).

## 11.1 Completed milestones

To see how a feature runs through all stages, follow one row: grep these names.

| Feature | Lexer, parser | Resolver, desugaring | Code generation | VM |
|---|---|---|---|---|
| `let`, names | `Item::Let` | scopes | `MOVE`, `GETGLOBAL` | globals |
| `if`, logic, `assert` | `If`, `Compare` | | `TEST`, `patch_here` | R0203, R0701 |
| `fn`, calls, pipes | `Item::Fn` | arity, pipe rewrite | `compile_function`, `CALL` | frames |
| keyword arguments, defaults | `name=value` | `CallPlan` | `LOADMISSING`, `JMPIFSET` | `Missing` |
| tail calls | | `Pos` | `TAILCALL` | `tail_call` |
| lambdas, closures, `_` | `Lambda`, `paren_lambda_ahead` | captures, `partial_of` | `closure`, `GETUPVAL` | captures |
| strings, `?` | string modes, `Try` | | `CONCAT`, `TRY` | `ErrVal`, R0601 |
| lists, comprehensions | `List`, `Comprehension` | rewrite, E0208 | `NEWLIST`, `INDEX` | `call_value` |
| type checks | `TypeExpr` | `infer` | `CHECKTYPE`, `Types::lower` | `find_mismatch` |
| modules, libraries | `Import` | `modules.rs`, `Libraries` | one prototype per file | `Program::inits` |
| `overload`, `match`, clauses | `Match`, `clauses` | families, `pattern.rs` | `compile_family`, `match_expr` | `ISTYPE`, `UNPACK`, `NOMATCH` |
| tuples, dicts, records | `Tuple`, `Dict`, `TypeDef` | types per module | `compile_constructor` | `Obj`, `NEWOBJ`, `GETFIELD` |
| methods, special methods | `MethodCall`, `operator_name` | `infer`, `HOOKS` | static slot or `METHOD` | `native_method`, `hook_with` |
| `@tail`, `@acc` | `decorators` | own calls | `own_loop`, `own_tail_call` | `LOOP`, `TAKE` |
| function types | | `expect`, `lambda_types` | `Proto::sigs` | `signature.rs` |
| text operators, patterns, formats | `Text`, `Format` | rewrites | `MATCHTEXT` | `text.rs`, `format.rs` |
| tasks, commands | `CmdStart`, `Command` | `proc$::pipe` | | §14 |
| `@state`, `with` | `with_expr`, `on_expr` | §15 | `with_loop` | `state_loop.rs` |
| embedding | | `interface.rs` | `host_imports` | §16 |

## 11.2 Planned work

The [backlog](../../notes/phase-8-backlog.md):

| Area | IDs | Content |
|---|---|---|
| speed | I01–I10 | benchmarks, fewer repeated type checks and callbacks, bytecode optimisation, an IR |
| [editor](../../tooling/lsp/README.md) | K01–K12 | rename, references, outline, completion, semantic tokens, quick fixes, range formatting, workspace index |
| [debugger](../../tooling/dap/README.md) | L01–L11 | conditions, expressions, terminal input, worker VMs, stepping back |

## 11.3 Extension recipes

[README: How do I…](README.md#how-do-i) and the *Change points* at the end of each page.
