# valo documentation

| Folder | Content |
|--------|---------|
| [`lang/`](lang/README.md) | **Language manual**: syntax, grammar, types, functions, classes, modules, standard library, CLI — all examples runnable |
| [`impl/`](impl/README.md) | **Implementation**: compiler pipeline, bytecode, VM, diagnostics, CLI, testing, editor tooling, debugger |

Further: [`../libs/README.md`](../libs/README.md) (extension libraries),
[`../tooling/README.md`](../tooling/README.md) (building and installing
the editor tools), [roadmap](impl/11-roadmap.md) and [design notes](../notes/README.md).

## "How do I…" — where to look

| Task | File → item | Background |
|------|-------------|------------|
| add an operator token | `compiler/src/token.rs` → `TokenKind`; `compiler/src/lexer.rs` → `Lexer::token` | [impl §3](impl/03-lexical-analysis.md) |
| add a keyword | `compiler/src/token.rs` → `Keyword`, `Keyword::lookup`, `Keyword::as_str` | [impl §3](impl/03-lexical-analysis.md) |
| change operator precedence | `compiler/src/parser.rs` → `Parser::expr` (binding-power table) | [impl §4.3](impl/04-syntax-analysis.md) |
| add an expression form | `compiler/src/ast.rs` → `ExprKind`; `parser.rs` → `Parser::prefix`/`expr`; `codegen.rs` → `FuncState::expr_at` | [impl §4](impl/04-syntax-analysis.md), [§6](impl/06-code-generation.md) |
| rewrite syntax into simpler syntax | `compiler/src/desugar.rs` | [impl §4.5](impl/04-syntax-analysis.md) |
| add a VM instruction | `vm/src/opcode.rs` → `opcodes! { … }`; `vm/src/vm.rs` → `Vm::execute`; `compiler/src/codegen.rs` | [impl §5](impl/05-bytecode-format.md) |
| change arithmetic rules | `vm/src/vm.rs` → `int_arith`, `float_arith`, `arith` | [impl §7.4](impl/07-virtual-machine.md) |
| add a runtime type | `vm/src/value.rs` → `Value` | [impl §7.2](impl/07-virtual-machine.md) |
| add a built-in | `vm/src/builtins.rs` → `NATIVES`; header in `compiler/src/std/*.vl` | [impl §7.8](impl/07-virtual-machine.md) |
| add or reword an error | compile: grep the code (e.g. `"E0101"`), catalogue `E_CODES`; runtime: `vm/src/error.rs` → `ErrorKind` and constructors | [impl §8](impl/08-errors-and-diagnostics.md) |
| change how errors look | `compiler/src/diagnostic.rs` → `render`, `render_runtime` | [impl §8](impl/08-errors-and-diagnostics.md) |
| add a CLI flag | `compiler/src/main.rs` → `enum Command` | [impl §9](impl/09-driver-and-cli.md) |
| add a test program | `compiler/tests/golden/<area>/<topic>/<name>.vl` + `<name>.stdout` | [impl §10.4](impl/10-testing.md) |
| add or change a library | `libs/NAME.vl`; guide and examples in `libs/README.md` | — |
| change where `import name` searches | `compiler/src/modules.rs` → `Libraries` | [impl §4.7](impl/04-syntax-analysis.md) |
| name another key | `vm/src/tty.rs` → `sequence`, `control` | [impl §7.9](impl/07-virtual-machine.md) |
| highlight new syntax in VS Code | `tooling/vscode/syntaxes/valo.tmLanguage.json` | [impl §12](impl/12-editor-tooling.md) |
| add an editor feature (hover, …) | `tooling/lsp/src/server.rs` → `capabilities`, `handle_request`; `analysis.rs` | [impl §12.3](impl/12-editor-tooling.md) |
| change the formatter | `compiler/src/format.rs` | [impl §12.5](impl/12-editor-tooling.md) |
| add a debugger feature | `tooling/dap/src/session.rs` → `capabilities`, `Session::handle_request`; plan in `tooling/dap/README.md` | [impl §13](impl/13-debugger.md) |

Source conventions (`//!` file guides, `// RUST:`, `// EXTEND:`):
[impl/README.md](impl/README.md#source-conventions).
