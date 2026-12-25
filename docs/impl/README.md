# valo implementation

A technical description of how the valo compiler, virtual machine and
editor tooling are built, as implemented on this branch. The language
itself is specified in [`../lang/README.md`](../lang/README.md).
Sections follow one program through the pipeline (§2–§9), then cover
verification, history and tooling.

| § | Section | Abstract | Main code |
|---|---------|----------|-----------|
| 0 | [Overview](00-overview.md) | Pipeline, crate boundaries, workspace layout, global design decisions, implementation status | `compiler/src/lib.rs` |
| 1 | [Appendix: Rust idioms](01-rust-primer.md) | Rust features whose use is a design decision (Rc, trait objects, exhaustive matches, `opcodes!` macro); headings referenced by source-file guides | — |
| 2 | [Source positions and spans](02-source-text-and-spans.md) | Half-open byte spans in one multi-file position space; line index; `SrcSpan` in bytecode | `compiler/src/span.rs`, `vm/src/chunk.rs` |
| 3 | [Lexical analysis](03-lexical-analysis.md) | Hand-written scanner with layout tokens (offside rule), deferred NEWLINE for pipe continuation, moded string lexing, E00xx | `compiler/src/lexer.rs`, `token.rs` |
| 4 | [Syntax analysis, desugaring, modules](04-syntax-analysis.md) | AST; recursive descent + Pratt binding-power table; line-granular recovery; desugaring rewrites; module loading in dependency order; library search | `parser.rs`, `ast.rs`, `desugar.rs`, `modules.rs` |
| 5 | [Bytecode format](05-bytecode-format.md) | 32-bit instruction encoding, the 51-opcode instruction set, `Proto`/`Program` layout, constant pool, disassembly format | `vm/src/opcode.rs`, `chunk.rs`, `disasm.rs` |
| 6 | [Name resolution and code generation](06-code-generation.md) | Resolver side tables; stack register allocation; jumps with backpatching; calls, keywords, tail calls, own-call loops; closures by copy; type checks; overload dispatchers; `match` | `resolve.rs`, `codegen.rs`, `types.rs`, `overload.rs`, `pattern.rs` |
| 7 | [Virtual machine](07-virtual-machine.md) | Frame/stack layout, values, dispatch loop, arithmetic and comparison semantics, type checks, calls and callbacks, special-method hooks, built-ins, std modules, `Host`, terminal | `vm/src/vm.rs`, `value.rs`, `builtins.rs`, `host.rs`, `tty.rs` |
| 8 | [Errors and diagnostics](08-errors-and-diagnostics.md) | Error flow, the full E/R code catalogue, rendering, stack traces, errors as values with origin and `?` trail, exit codes | `compiler/src/diagnostic.rs`, `vm/src/error.rs` |
| 9 | [Driver and CLI](09-driver-and-cli.md) | `valo FILE`, `valo check`, `valo fmt`, `--version`, flags, output routing, control flow, library API | `compiler/src/main.rs` |
| 10 | [Verification](10-testing.md) | Unit, snapshot, property, golden, CLI/formatter, pseudo-terminal tests; error-code coverage | `compiler/tests/`, `#[cfg(test)]` modules |
| 11 | [Milestones and roadmap](11-roadmap.md) | Completed milestones, planned work and extension recipes | [Active backlog](../../notes/phase-8-backlog.md) |
| 12 | [Editor tooling](12-editor-tooling.md) | VS Code extension, TextMate grammar, language server, position encodings, the re-indenting formatter and its routes (CLI, LSP, Prettier) | `tooling/lsp/`, `tooling/vscode/`, `compiler/src/format.rs`, `tooling/prettier-plugin-valo/` |
| 13 | [Debugger](13-debugger.md) | In-process DAP adapter, VM debug hook and view, line starts, stepping, variables from register live ranges, stop on error | `tooling/dap/`, `vm/src/debug.rs` |
| 14 | [Tasks and processes](14-concurrency.md) | Worker VMs on OS threads, portable copies of values and of the program, structured end, shared host, `$(…)`/`$&(…)` from lexer to `process.rs` | `vm/src/task.rs`, `portable.rs`, `process.rs` |
| 15 | [State loops](15-state-loops.md) | `@state` and `state<T>`, frames over a `Driver`, the VM's driver, `on`, sources and tasks, child loops, tooling | `vm/src/state_loop.rs`, `vm/src/state.rs`, `compiler/src/codegen.rs` (`with_loop`) |
| 16 | [Embedding](16-embedding.md) | Declarations of application functions, host imports, linking, the bytecode file, caches | `compiler/src/interface.rs`, `embed/` |

## Source conventions

- Every `.rs` file starts with a `//!` guide: purpose, pipeline position,
  *where to change things* table, Rust idioms used (headings of §1). Its
  "Textbook chapter" line names the section of this paper.
- `// RUST:` explains a Rust idiom at its use; `// EXTEND:` marks an
  extension point (`grep -rn EXTEND compiler/src vm/src`).
- `cargo doc --workspace --no-deps --open` renders `///` and `//!` docs.

## Related documents

- [`../lang/`](../lang/README.md) — language manual and grammar.
- [`../../libs/README.md`](../../libs/README.md) — extension libraries
  (`term`, `layout`, `prompt`).
- [`../../tooling/README.md`](../../tooling/README.md) — build, install and
  package the editor tools.
- [Phase index](../../notes/README.md) and [syntax decisions](../../notes/decisions.md).
