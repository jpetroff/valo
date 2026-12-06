# 11 Milestones and roadmap

**Abstract.** The implementation grew by milestones, each widening the
same pipeline without replacing a stage. This section maps each completed
milestone to the components it touched, lists the planned work, and
records the recurring extension recipes. Authoritative plans:
`.memory/plan-stage-1.md` (MVP M0–M10, post-MVP list, open questions §7)
and `.memory/plan-stage-2.md` … `plan-stage-7.md`; syntax:
`.memory/decisions-syntax.md`.

## 11.1 Completed milestones

| Milestone | Feature | Lexer | Parser / AST | Resolve / desugar | Codegen | VM |
|-----------|---------|-------|--------------|-------------------|---------|----|
| M0–M1 | pipeline; integer arithmetic | all tokens, layout | Pratt expressions | — | `LOADI`/`LOADK`, arithmetic | dispatch loop, `int_arith` |
| M2 | `let`, names, blocks | — | `Item::Let`, `Name`, blocks | scopes, locals, globals | `MOVE`, `GETGLOBAL`, `SETGLOBAL` | globals |
| M3 | bool, float, comparisons, `and/or/not`, `if`, `assert` | — | comparisons, logic, `if` | — | `TEST`+`JMP`, backpatching, `DIV` | `Bool`, `Float`, comparisons |
| M4 | `fn`, calls, built-ins, pipes | — | `Item::Fn`, call postfix, annotations | function scopes, arity, pipe rewrite | `FuncState` stack, `CLOSURE`, `CALL` | frames, natives |
| M4b | keyword/default arguments | — | `name=value` | `CallPlan` | `LOADMISSING`, `JMPIFSET` | `Missing` |
| M5 | proper tail calls | — | — | tail position | `TAILCALL` | frame reuse, limits |
| M6 | lambdas, closures, local fns, `_` partials | — | `Lambda`, `paren_lambda_ahead` | captures (`Res::Upvalue`), partial rewrite | `compile_function`, `closure`, `GETUPVAL`, `GETSELF` | capture by copy |
| M7 | strings, `none`, `ok`/`err`, `?`, file/stdin I/O | string mode stack | `Str`, `Interp`, `None`, `Try` | `?` in pipes | `CONCAT`, `LOADNONE`, `TRY` | `Str`, results, `Host` I/O, R0601 |
| M8 | lists, indexing, comprehensions, `in`, higher-order built-ins | — | `List`, `Index`, `Comprehension`, `In` | rewrite to built-ins by id, E0208 | `NEWLIST`, `INDEX` | `List`, `call_value` |
| M9 | diagnostics quality | — | per-line recovery, 20-error cap | did-you-mean | — | rendered runtime errors, `--color` |
| M10 | runtime type checks | — | — | — | `CHECKTYPE`, `ret_type`, E0401 | `find_mismatch`, R0204 |
| I0–I4 | `ok`/`err` lowercase, `::` paths, modules, `import`, built-in headers | `::` | `Import`, `modules.rs`, `parse_std` | exports, privacy, E0501–E0507, `headers.rs` | one proto per file | `Program::inits` |
| O1–O3 | `overload fn`, `match`, clauses | — | `FnDef::overload`, `Match`, `Parser::clauses` | families, `pattern.rs`, E0601–E0605 | dispatcher, `match_expr` | `ISTYPE`, `NOMATCH`, `UNPACK`, R0209, R0210 |
| C0 (was M8b) | tuples, dicts, `.key` | — | `Tuple`, `Dict`, `Field` | dict comprehension | `NEWTUPLE`, `NEWDICT`, `GETFIELD` | `Tuple`, `Dict`, `Key` |
| C1 | `def` aliases and records | — | `TypeDef`, `Arg::Spread` | types per module, E0701, E0704 | `compile_constructor`, `Slot::Spread` | `Program::types`, `Obj`, `NEWOBJ` |
| C2 | methods, `self`, `->`, classes | `self` | `MethodCall`, class bodies | known types (`infer`), E0404, E0702, E0703 | static vs. `METHOD` | `METHOD`, `unwrapped`, R0211 |
| C3 | methods of built-in types, hooks, operator methods | — | `operator_name`, `builtin_type` | `method_of` | — | `native_method`, `Vm::{display, hook, operator}` |
| C4 | std module `json` | — | `FnDef::native` | std modules in valo (`module_text`, `Walk::std_module`) | — | `json.rs` |
| A1–A3 | `@tail`, `@acc`, own-call loops | `@` | `Parser::decorators`, `FnDef::{tail, accs}` | own calls, `Pos`, `Slot::Keep`, E0801–E0804 | `own_tail_call`, `own_loop` | `CALLOWN`, `TAILOWN`, `TAKE`, `LOOP`, `loop_start` |
| F1–F3 | strict function types (S32) | — | — | `expect`, `lambda_types` | `Proto::sigs`, `Program::natives` | `signature.rs` |
| T1–T5 | text operators, regex, slices, text patterns, formats (S34) | `\…`, `Regex`, `Format` | `Text`, `Slice`, `Format`, text patterns | rewrites, `pattern_name` | `text_pattern` | `text.rs`, `format.rs`, `MATCHTEXT`, `Regex` |
| L1–L4, L6 | libraries (`--lib`, `VALO_PATH`, `libs/`), std `env`, `tty`; libraries `term`, `layout`, `prompt` (S35) | — | — | `Libraries`, `Loader::library` | — | `tty.rs`, terminal `Host` methods |
| X1 | special methods `iter contains [] slice get int float head last json`, `fn -()`, E0705 (S36) | — | `INDEX_METHOD`, `NEG_METHOD`, `FnDef::method_key` | `HOOKS`, `hook_shape`, `hooks_of` | — | `hook_with`, `checked_hook`, `less_than`, `list_arg` via `iter` |
| X2 | generic `def name<T> as`, `module::type<…>` | — | `type_params`, `type_vars`, `generic_method` | `type_args` (E0403), `lookup_path_type` | `Types::instance`, `substitute` | type arguments of records/classes erased |
| X3 | `json::encode(sort_keys=, ascii=)`, `json` method, `minify indent escape unescape`, `json->at pointer set remove merge paths` | — | — | — | — | `json::{Style, reformat, escape, unescape}`, `json_ready` |
| X4 | std module `tree` | — | `def_as_follows` | — | — | none (pure valo) |
| X5 | grammar/tooling for S36 | — | — | `Resolved::hooks`, `hook_called` | — | LSP hover on hooks |
| 9.1–9.4 | tasks, `$(…)`, `$&(…)` (S37, §14) | `CmdStart`, `CmdText`, `CmdSep`, `CmdPipe`, `CmdEnd` | `Command`, `CmdArg`; desugar to `proc$::pipe` | — | serde derives on `Program` | `portable.rs`, `task.rs`, `process.rs`, natives `task::* time::* proc::*` |

## 11.2 Planned work

| Item | Content |
|------|---------|
| M11 | bytecode files: serialised `Program` with magic, version, source hash; `valo build`; `valo-vm file.vlc`; load-time verifier (jump targets, registers < `num_regs`, indices) |
| M12 rest | remaining `match` features (exhaustiveness) |
| M13 | tagged unions, `validate` (nested coercion, Q28) |
| phase 9 later | tasks fed by events (S33 `on`), `task::cancel`, `detach=true` for `$&(…)`, effect handler over tasks and commands, Windows (§14.5) |
| M16 | test files, `valo test`, `test`/`mock` blocks |
| effects | effect handler over `Host` (`--dry-run`, `--record`, `--replay`); effect inference (`valo check --effects`) |
| later | persistent lists, sets, triple-quoted strings, static type inference, delta-compressed line info, fused compare-jump, immediate operands |
| tooling | per-milestone checklists in `tooling/lsp/README.md` and `tooling/dap/README.md` (DAP D5 conditional breakpoints/logpoints/evaluate, D6 terminal I/O and `.vlc`, D7 step back) |

Open design questions with defaults: `.memory/plan-stage-1.md` §7.

## 11.3 Extension recipes

| Task | Steps |
|------|-------|
| token | `token.rs` + `Lexer::token` (§3.8) |
| syntax | `ExprKind`/`Item` variant + `Parser::prefix`/`expr`/`item`; exhaustive `match`es list every site to update (§4.8) |
| rewrite | `desugar.rs` (§4.5) |
| instruction | `opcodes!` + `Vm::execute` + `FuncState` (§5.5, §6.15, §7.11) |
| value type | `Value` variant + `type_name` + `Display` + `arith`/`values_equal` + `find_mismatch` |
| error | code, constructor/message, golden test (§8.7, §10.6) |
| feature | golden test with hand-written expected output *before* implementation |
| editor support | rule in `tooling/vscode/syntaxes/valo.tmLanguage.json`, line in `tooling/vscode/samples/showcase.vl`; LSP/DAP checklists |
