# Chapter 11 — Roadmap: How the Next Milestones Extend Each Part

M0–M1 built the complete pipeline for the smallest useful language: integer
arithmetic. M2–M3 added `let` bindings and blocks (the resolver, globals,
locals in registers), bools, floats, comparisons, `and`/`or`/`not`, `if` and
`assert` (jumps with backpatching). M4 added functions: `fn` definitions,
calls with frames, built-ins and the pipe (a desugaring pass); M4b keyword
arguments and defaults; M5 proper tail calls; M6 lambdas, local fns,
closures that capture by value and `_` partials; M7 strings with
interpolation, `none`, `ok`/`err` with `?` and `context`, and stdin/file
built-ins; M8 lists, indexing, comprehensions, `in`, and higher-order
built-ins (`map`, `filter`, `reduce`, …) that call back into the VM. Every later
milestone widens the same pipeline; no stage is replaced. This chapter maps each planned milestone onto the files you have
now read. The authoritative plan is `.memory/plan-mvp.md`; syntax is in
`.memory/syntax.md`.

| Milestone | Language feature | Lexer | Parser / AST | Resolve | Codegen | VM |
|-----------|------------------|-------|--------------|---------|---------|----|
| ~~M2~~ (done) | `let` bindings, names, indented blocks | — | `Item::Let`, `ExprKind::Name`, blocks from `INDENT…DEDENT` | scopes, locals → registers, globals table | `MOVE`, `GETGLOBAL`, `SETGLOBAL` | globals array |
| ~~M3~~ (done) | `bool`, `float`, `== < …`, `and/or/not`, `if/elif/else`, `assert` | — | comparisons and logic in the Pratt table, `if` expressions | — | `TEST` + `JMP` with backpatching, `DIV` | `Value::Bool/Float`, comparisons, jumps |
| ~~M4~~ (done) | `fn` definitions, calls, `print`, pipes `\|>` | — | `Item::Fn`, call postfix, type annotations parsed | function scopes, arity checks, pipe rewriting (`desugar.rs`) | a stack of `FuncState`s, `CLOSURE`, `CALL` | frames, `RETURN` to caller, native functions in `builtins.rs` |
| ~~M4b~~ (done) | keyword and default arguments | — | `name=value` arguments | normalise to positional | `LOADMISSING`, `JMPIFSET` | missing-argument sentinel |
| ~~M5~~ (done) | recursion without stack growth | — | — | tail position | `TAILCALL` | frame reuse, stack limits |
| ~~M6~~ (done) | lambdas `x => …`, closures, local `fn`s, `f(a, _)` | — | `ExprKind::Lambda`, `paren_lambda_ahead` | function stack, captures (`Res::Upvalue`), `_` rewriting in `desugar.rs` | `compile_function`, `FuncState::closure`, `GETUPVAL`, `GETSELF` | `CLOSURE` copies captures (`Proto::upvals`) |
| ~~M7~~ (done) | strings `'…{x}…'`, file/stdin I/O, `none`, `ok/err`, `?` | string scanner with a mode stack | `Str`/`Interp`, `None`, postfix `Try` | pipe + `?` rewriting | `CONCAT`, `LOADNONE`, `TRY` (lenient after top-level lines) | `Value::{Str, None, ok, err}`, `Host` gains stdin/files, R0601 with the `err`'s history |
| ~~M8~~ (done) | lists, indexing, `map/filter/reduce`, comprehensions, `in` | — | `List`, postfix `Index`, `Comprehension`, `In` | comprehension and `in` rewriting to built-ins by id (`ExprKind::Builtin`), E0208 | `NEWLIST`, `INDEX` | `Value::List`, `Vm::call_value` (nested loop, `<native map>` in traces), R0401 |
| ~~M9~~ (done) | diagnostics quality | — | per-line recovery, 20-error cap | did-you-mean | — | `error[CODE]:` header and source box for runtime errors too, messages in `error.rs` constructors, `--color` |
| ~~M10~~ (done) | runtime type checks for annotations | — | — | — | `lower_type`, `CHECKTYPE` per param/`let`, `Proto::ret_type`, E0401 for literals | `chunk::Type`, `find_mismatch` (deep `list<T>` paths), return checks kept through tail calls, R0204 |
| ~~I0–I3~~ (done) | lowercase `ok`/`err`, `::` paths, modules and `import` (`.memory/plan-post-mvp.md`) | `::` | `Import`, `modules.rs` | exports, short form, privacy, E0501–E0507 | one proto per file | `Program::inits` |
| ~~I4~~ (done) | headers of the built-ins, `int::is` …, E0401 for literal arguments | — | `parse_header` | `Sig` with types, `headers.rs` | — | type-test natives |
| ~~O1~~ (done) | `overload fn` | `overload` | `FnDef::overload` | families, `overload.rs`, E0601–E0603 | `compile_family` (dispatcher) | `ISTYPE`, `NOMATCH`, R0209 |
| ~~O2~~ (done) | core `match` | — | `Match`, `Arm`, `Pattern` | arm scopes, `pattern.rs`, E0604 | `match_expr` | `UNPACK`, R0210 |
| ~~O3~~ (done) | clauses `\| pat, pat ~> expr` | — | `Parser::clauses` (a `Match`) | — | — | R0210 for clauses |
| ~~C0~~ (done; was M8b) | tuples, dicts, `.key`, dict comprehensions | — | `Tuple`, `Dict`, `Field` | dict comprehension rewriting; dict and tuple types | `NEWTUPLE`, `NEWDICT`, `GETFIELD` | `Value::{Tuple, Dict}`, `Key`, `dict`, `keys`, `values` (methods since C3) |
| ~~C1~~ (done) | `def`: aliases and records | — | `TypeDef`, `Arg::Spread` | types per module, constructors, `types.rs`, E0701, E0704 | `compile_constructor`, `Slot::Spread` | `Program::types`, `Type::Named`, `Value::Obj`, `NEWOBJ` |
| ~~C2~~ (done) | methods, `self`, `->`, classes | `self` | `MethodCall`, `DefBody::Class`, `TypeDef::methods` | known types (`infer`), E0404, E0702, E0703 | `Callee::Method` | `METHOD`, `Value::unwrapped`, R0211 |
| ~~C3~~ (done) | methods of built-in types, hooks `str` and `len`, operators | — | `operator_name`, `Parser::builtin_type` (headers) | `method_of` for built-in types | — | `native_method`, `Vm::{display, hook, operator}`, `Value::show` |
| ~~C4~~ (done) | std module `json` | — | `parse_std`, `FnDef::native` | std modules with valo code: `headers::module_text`, `Walk::std_module` | — | `vm/src/json.rs`, `json::parse`, `json::encode` |
| ~~A1~~ (done) | `@tail` | `@` | `FnDef::tail`, `Parser::decorators` | own calls, tail positions (`Pos`), E0801, E0803 | — | — |
| ~~A2~~ (done) | accumulators `@acc` | — | `FnDef::accs` | `Slot::Keep`, E0802, E0804 | `Proto::accs`, `Source` | `CALLOWN`, `TAILOWN` |
| ~~A3~~ (done) | — | — | `Expr::children` | — | `own_tail_call`, `own_loop` | `TAKE`, `LOOP`, `Proto::loop_start` |
| ~~F1–F3~~ (done) | strict function types (S32) | — | — | `expect`, `lambda_types`, calls through function types | `Proto::sigs`, `Program::natives` | `signature.rs` (`fn_fits`) |
| ~~T1–T5~~ (done) | text operators, regex, slices, text patterns, formats (S34) | `\`…, `Regex`, `Format` | `ExprKind::{Text, Slice, Format}`, `PatternKind::Text` | `pattern_name` | `text_pattern` | `text.rs`, `format.rs`, `MATCHTEXT`, `Value::Regex` |
| ~~L1–L4~~ (done) | libraries (`--lib`, `VALO_PATH`, `libs/`), std modules `env` and `tty`, libraries `term`, `layout`, `prompt` (S35) | — | `Libraries`, `Loader::library` | — | — | `tty.rs`, `Host` gains variables and the terminal |
| ~~X1~~ (done) | special methods `iter contains [] slice get int float head last` (`json` is checked; X3 calls it), unary `fn -()`, E0705; `head last sort min max` (S36, `plan-stage-7.md`) | — | `INDEX_METHOD`, `NEG_METHOD`, `FnDef::method_key` | `HOOKS`, `hook_shape`, `hooks_of` | — | `Vm::{hook_with, checked_hook, less_than}`, `list_arg` asks `iter` |
| ~~X2~~ (done) | generic `def name<T> as` for aliases, records, classes; `module::type<…>` (S36) | — | `TypeDef::type_params`, `Parser::type_vars`, `generic_method`, `TypeKind::PathGeneric` | `type_args` (E0403), type variables in `FnCtx`, `lookup_path_type` | `Types::instance`, `substitute` (aliases) | `TypeDesc::params`; arguments of records and classes erased |
| ~~X3~~ (done) | `json::encode(sort_keys=, ascii=)` and the `json` method, `json::minify indent escape unescape`, `json->at pointer set remove merge paths` (S36) | — | — | — | — | `json::{Style, reformat, escape, unescape}`, `json_ready`; class methods in `std/json.vl` |
| ~~X4~~ (done) | std module `tree`: `def tree<T>` rose tree with hooks, walks, search, transforms, edits by path, `unfold`, `from_edges` (S36) | — | `Parser::def_as_follows` (generic defs in std headers) | — | — | none: `std/tree.vl` is valo only (loops over linked records) |
| ~~X5~~ (done) | docs and tooling for S36: grammar of `fn []`, `fn -()`, `def name<T>`; highlighting, Prettier tests, hover on `len(t)` names `tree->len` | — | — | `Resolved::hooks`, `hook_called` | — | none (LSP: `Analysis::hook`, `in_at`) |

After the MVP: bytecode files (`valo build`, `valo-vm`, M11), the rest of `match` (M12),
tagged unions and `validate` (M13), commands and the OS layer (M14), test
files (M16), and the effect handler (`--dry-run`, `--record`, `--replay`) built
on `host.rs`.

Editor tooling grows alongside: each milestone also updates the TextMate
grammar and, where it adds names or scopes, the language server. The plan per
milestone is in `tooling/lsp/README.md`; how it works is chapter 12. The
debugger (`tooling/dap`, chapter 13) follows too: new values need a way to be
shown in the Variables view, new scopes (closures, M6) a scope of their own;
its checklist is in `tooling/dap/README.md`.

## Patterns you will reuse

- **Add a token** → `token.rs` + `Lexer::token` (chapter 3).
- **Add syntax** → `ExprKind`/`Item` variant + `Parser::prefix`/`expr`/`item`
  (chapter 4). The Rust compiler then lists every `match` to update.
- **Add an instruction** → `opcodes!` (already declared for the MVP) +
  `Vm::execute` + `FuncState::expr` (chapters 5–7).
- **Add a value type** → `Value` variant + `type_name` + `Display` + `arith`
  (chapter 7).
- **Add an error** → a code, a message, a golden test (chapters 8, 10).
- **Every feature** → a golden test written *before* the implementation,
  with hand-written expected output.
- **New syntax** → a rule in `tooling/vscode/syntaxes/valo.tmLanguage.json`
  and a line in `tooling/vscode/samples/showcase.vl` (chapter 12).

## The open questions that block upcoming work

`.memory/plan-mvp.md` §7 lists open design questions with default answers.
The ones relevant to the next milestones: Q1 (int overflow: checked — already
implemented), Q6 (program entry: script-style top level), Q17 (pipe
evaluation order), Q19–Q23 (details of `?` and errors). Defaults are used
unless you decide otherwise.
