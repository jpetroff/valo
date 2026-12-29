# valo implementation

For changing the compiler, the VM or the tools. Holds what the code does not say at a glance: how the parts fit, invariants, reasons, and where to make a change. Read the overview, then the page of the part you touch, then the `//!` guide at the top of its source file.

| § | Page | Covers | Code |
|---|---|---|---|
| 0 | [overview](00-overview.md) | pipeline, crates, folders, design decisions | `compiler/src/lib.rs` |
| 1 | [rust idioms](01-rust-primer.md) | idioms that the `//!` guides refer to | |
| 2 | [spans](02-source-text-and-spans.md) | byte ranges over all files, line index | `span.rs`, `vm/src/chunk.rs` |
| 3 | [lexer](03-lexical-analysis.md) | layout tokens, string and command modes | `lexer.rs`, `token.rs` |
| 4 | [parser, desugaring, modules](04-syntax-analysis.md) | AST, Pratt table, recovery, rewrites, module loading | `parser.rs`, `ast.rs`, `desugar.rs`, `modules.rs` |
| 5 | [bytecode](05-bytecode-format.md) | encoding, instruction set, `Proto`, disassembly | `vm/src/opcode.rs`, `chunk.rs`, `disasm.rs` |
| 6 | [resolver, code generation](06-code-generation.md) | names, known types, registers, calls, loops, closures, overloads, `match` | `resolve.rs`, `codegen.rs`, `types.rs`, `overload.rs`, `pattern.rs` |
| 7 | [virtual machine](07-virtual-machine.md) | frames, values, arithmetic, type checks, hooks, built-ins, host, network, terminal | `vm/src/`: `vm.rs`, `value.rs`, `builtins.rs`, `host.rs` |
| 8 | [errors](08-errors-and-diagnostics.md) | diagnostics, runtime errors, traces, `err` history | `diagnostic.rs`, `vm/src/error.rs` |
| 9 | [command line](09-driver-and-cli.md) | flags, control flow, `valo build`, cache | `main.rs`, `cache.rs`, `vm/src/runner.rs` |
| 10 | [tests](10-testing.md) | which test where, golden files | `compiler/tests/` |
| 11 | [roadmap](11-roadmap.md) | feature → component map, planned work | |
| 12 | [editor tools](12-editor-tooling.md) | language server, formatter, VS Code, Prettier | `tooling/lsp/`, `format.rs` |
| 13 | [debugger](13-debugger.md) | adapter, hook, stepping, variables | `tooling/dap/`, `vm/src/debug.rs` |
| 14 | [tasks, processes](14-concurrency.md) | worker VMs, copies, `$(…)` | `vm/src/`: `task.rs`, `portable.rs`, `process.rs` |
| 15 | [state loops](15-state-loops.md) | frames, sources, child loops | `vm/src/`: `state_loop.rs`, `state.rs` |
| 16 | [embedding](16-embedding.md) | host functions, bytecode files, `build.rs` | `interface.rs`, `embed/` |

A file without a folder is in `compiler/src/`.

## How do I…

| Task | Place | Page |
|---|---|---|
| add an operator token | `TokenKind` (`token.rs`), arm in `Lexer::token` above its prefixes, row in `Parser::expr` | §3.8, §4.8 |
| add a keyword | `Keyword`, `Keyword::lookup`, `Keyword::as_str` | §3.8 |
| change precedence | numbers in `Parser::expr` | §4.3 |
| add an expression form | `ExprKind` → `Parser::prefix` → `FuncState::expr_at`; the exhaustive `match`es list the rest | §4.8, §6.15 |
| rewrite syntax into simpler syntax | `desugar.rs` | §4.5 |
| add an instruction | `opcodes!` → `Vm::execute` → `codegen.rs` | §5.5 |
| change arithmetic | `int_arith`, `float_arith`, `arith` | §7.4 |
| add a kind of value | `Value`, `type_name`, `Display`, `arith`, `values_equal`, `find_mismatch` | §7.2 |
| add a built-in function | function + entry at the end of `NATIVES`; header with types and docs in `compiler/src/std/*.vl`; line in `docs/lang/09-standard-library.md` | §7.8 |
| add an effect | method of `Host` with a default, `StdHost`, `TestHost`, `DapHost`; a `Cap` | §7.9 |
| add or reword an error | compile: grep the code, `E_CODES`; runtime: `ErrorKind`, constructors in `error.rs`; a golden; the appendix of `docs/lang` | §8.7 |
| add a flag | field of a variant of `enum Command` in `main.rs` | §9.6 |
| add a test program | `compiler/tests/golden/<area>/<topic>/<name>.vl` + `.stdout` | §10.4 |
| add or change a library | `libs/NAME.vl`, guide in `libs/README.md` (its programs are tests) | |
| change where `import name` looks | `Libraries` in `modules.rs` | §4.7 |
| name another key | `sequence`, `control` in `vm/src/tty.rs` | §7.9 |
| highlight new syntax | `tooling/vscode/syntaxes/valo.tmLanguage.json`, `samples/showcase.vl` | §12.8 |
| add an editor feature | `capabilities`, `handle_request` in `tooling/lsp/src/server.rs`; `analysis.rs` | §12.3 |
| change the formatter | `format.rs` | §12.5 |
| add a debugger feature | `capabilities`, `Session::handle_request` in `tooling/dap/src/session.rs` | §13.7 |

A change is done when `make ci` passes (format, clippy, tests) and the docs say what is new: `docs/lang` (compact, for models; checked by `compiler/tests/docs.rs`), `web/src/content/docs` (for people), this folder.

## Source conventions

- `//!` at the top of each `.rs` file: purpose, place in the pipeline, *where to change things*, idioms (headings of §1). `// RUST:` explains an idiom at its use. `// EXTEND:` marks an extension point: `grep -rn EXTEND compiler/src vm/src`.
- `D<n>`, `Q<n>`, `S<n>`: decisions; `S<n>` in [notes/decisions.md](../../notes/decisions.md). Numbers like `11.4` are steps of [notes/](../../notes/README.md).
- Comments that cite `syntax.md S<n>` mean that decisions file; `syntax.md §7` is lang §6.1, `§2` lang §1.3.
