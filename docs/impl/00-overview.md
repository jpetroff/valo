# 0 Overview

Source → tokens → AST → smaller AST → names → register bytecode (as Lua 5) → interpreter over reference-counted immutable values. No IR, no tracing GC, no `unsafe`.

## 0.1 Pipeline

| Stage | From → to | Entry | § |
|---|---|---|---|
| lex | `&SourceFile` → `Lexed { tokens, diags }` | `lexer::lex_file` | 3 |
| parse | `&[Token]` → `(ast::Program, diags)` | `parser::parse` | 4 |
| desugar | AST → AST without pipes, partials, comprehensions, `in`, text operators, slices, formats, `with`, `$(…)` | `desugar::desugar` | 4.5 |
| load | main file + `Loader` → `Vec<Module>`, imports first | `modules::load` | 4.7 |
| resolve | modules → `Resolved` (tables by `NodeId`) | `resolve::resolve`, `resolve_all` | 6.2 |
| generate | modules + `Resolved` → `chunk::Program` | `codegen::compile` | 6 |
| capabilities | what the program can reach, against its `Target` | `capabilities.rs` | 7.9 |
| run | `Program` → `Result<Value, RuntimeError>` | `Vm::run` | 7 |

- Every stage handles all files and collects all its errors; the pipeline stops after the first stage that had any.
- Entry points (`compiler/src/lib.rs`): `compile_program` (with imports), `compile_modules` (already loaded), `compile_source` (one file), `check_program` (language server: keeps `Resolved` in spite of errors), `parse_source`.
- See any form: `valo check FILE --dump tokens|ast|resolved|bytecode`; run with `--trace-exec`.

```text
source      (1 + 2) * 3
ast         (expr (* (+ 1 2) 3))
bytecode    LOADI 0 1; LOADI 1 2; ADD 0 0 1; LOADI 1 3; MUL 0 0 1; TRY 0 0 1 (after each top-level line, §6.9)
```

## 0.2 Workspace layout

| Folder | Crate | Content |
|---|---|---|
| `compiler/` | `valo-compiler`, binary `valo` | the pipeline; `src/std/*.vl`: headers of the built-ins and modules in valo; `tests/` |
| `vm/` | `valo-vm`, binary `valo-vm` | bytecode, interpreter, built-ins, host, tasks, loops |
| `embed/` | `valo-embed` | the interface for Rust applications (§16) |
| `tooling/lsp`, `dap`, `web` | `valo-lsp`, `valo-dap`, `valo-web` | language server, debugger, WebAssembly |
| `tooling/vscode`, `prettier-plugin-valo` | | JavaScript, thin |
| `libs/` | | `term`, `layout`, `prompt` in valo |
| `web/` | | the site: book for people, playground |
| `docs/`, `notes/` | | these pages; plans, decisions, backlog |

## 0.3 Crate dependencies

`valo-compiler` → `valo-vm`; `valo-lsp` → the compiler; `valo-dap`, `valo-web` → both. The VM never depends on the compiler, so the bytecode types live in the VM crate, and `Span` (compiler) and `SrcSpan` (VM) are two types with `From` between them. `valo-embed` needs the compiler only with its feature `compile`.

## 0.4 Global design decisions

| Decision | Instead of | Because |
|---|---|---|
| hand-written lexer with layout tokens | a generator | indentation and string modes need state; better errors |
| recursive descent + Pratt | LR generator | messages, recovery, precedence as a table |
| AST → bytecode, no IR (D1) | ANF, SSA | short pipeline; study in the backlog (I09) |
| register VM, fixed 32-bit instructions (D2) | stack VM, variable length | fewer instructions and copies, trivial decoding |
| `Rc`, immutable values (D3) | tracing GC | immutable values of a strict language cannot form cycles |
| closures copy what they capture (D5) | open upvalues | bindings never change |
| checked int arithmetic (D8), floor `//` `%` (D9), no int/float mixing but for `/` (D10) | wrapping, promotion | silent errors |
| effects through `Host` | direct `std::io` | tests, browser, debugger, embedding |
| `ok`/`err` with origin and `?` trail (Q21) | exceptions | as Zig's error return traces |
| annotations checked at run time, and at compile time where a type is known | a full type checker | values depend on input |

## 0.5 Implementation status

Everything in `docs/lang` is implemented. Per feature: §11.1; open work: §11.2.
