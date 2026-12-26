# 0 Overview

**Abstract.** valo is a strict, immutable, expression-oriented scripting
language with Python-like layout and Rust-like error values. It is
implemented as a single-pass compiler from source to 32-bit register
bytecode (after Lua 5) and an interpreter over a reference-counted value
stack. This section fixes the architecture, crate boundaries and the
global design decisions; §2–§9 follow one program through the pipeline,
§10–§13 cover verification and tooling.

The language itself is specified in [`../lang/README.md`](../lang/README.md).
See the [architecture notes](../../notes/architecture.md), [syntax decisions](../../notes/decisions.md) and [roadmap](11-roadmap.md).

## 0.1 Pipeline

```mermaid
flowchart LR
    src["source text<br/>(SourceMap)"] --> lex["lexer<br/>lexer.rs"]
    lex -->|"Vec#lt;Token#gt;"| parse["parser<br/>parser.rs"]
    parse -->|"ast::Program"| des["desugar<br/>desugar.rs"]
    des --> mods["module loader<br/>modules.rs"]
    mods -->|"Vec#lt;Module#gt;<br/>(dependency order)"| res["resolver<br/>resolve.rs"]
    res -->|"Resolved<br/>(side tables by NodeId)"| cg["codegen<br/>codegen.rs"]
    cg -->|"chunk::Program"| vm["VM<br/>vm.rs"]
    vm --> host["Host<br/>host.rs"]
    lex & parse & mods & res & cg -.->|"Vec#lt;Diagnostic#gt;"| diag["diagnostic.rs<br/>render"]
    vm -.->|"RuntimeError"| diag
```

| Stage | Input → output | Entry point | Section |
|-------|----------------|-------------|---------|
| lex | `&SourceFile` → `Lexed { tokens, diags }` | `lexer::lex_file` | §3 |
| parse | `&[Token]` → `(ast::Program, diags)` | `parser::parse` | §4 |
| desugar | `ast::Program` → `ast::Program` (pipes, partials, comprehensions, `in`, text ops, slices, formats) | `desugar::desugar` | §4.5 |
| load | main key + `Loader` → `Vec<Module>` (topologically sorted) | `modules::load` | §4.7 |
| resolve | `&[Module]` → `Resolved` | `resolve::resolve` / `resolve_all` | §6.2 |
| codegen | modules + `Resolved` → `chunk::Program` | `codegen::compile` | §6 |
| execute | `&Program` → `Result<Value, RuntimeError>` | `Vm::run` | §7 |

The pipeline (`compiler/src/lib.rs`) is staged: each stage processes all
files and collects all diagnostics; the pipeline stops after the first
stage that produced any (§8.3).

```rust
pub fn parse_source(sm: &SourceMap) -> Result<ast::Program, Vec<Diagnostic>>;          // main file only
pub fn compile_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader,
                       opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;        // + imports
pub fn compile_modules(modules: &[Module], sm: &SourceMap,
                       opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;        // pre-loaded
pub fn compile_source(sm: &SourceMap, opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>; // single file, NoLoader
pub fn check_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Checked; // LSP: keeps Resolved despite errors
```

### Worked example

Source `ex.vl`:

```text
(1 + 2) * 3
-2 ** 2
```

| Stage | Output (real, `valo check ex.vl --dump …`) |
|-------|-------------------------------------------|
| tokens | `0..1 (`, `1..2 1`, `3..4 +`, `5..6 2`, `6..7 )`, `8..9 *`, `10..11 3`, `11..12 NEWLINE`, `12..13 -`, `13..14 2`, `15..17 **`, `18..19 2`, `19..20 NEWLINE`, `20..20 EOF` |
| ast | `(expr (* (+ 1 2) 3))`, `(expr (neg (** 2 2)))` |

```text
function <main> arity=0 regs=2 consts=0 protos=0   ; ex.vl:1:1
  0000  [1:2]   LOADI     0 1
  0001  [1:6]   LOADI     1 2
  0002  [1:1]   ADD       0 0 1
  0003  [1:11]  LOADI     1 3
  0004  [1:1]   MUL       0 0 1
  0005  [1:1]   TRY       0 0 1        lenient TRY after every top-level line (§6.9)
  0006  [2:2]   LOADI     0 2
  0007  [2:7]   LOADI     1 2
  0008  [2:2]   POW       0 0 1
  0009  [2:1]   NEG       0 0
  0010  [2:1]   TRY       0 0 1
  0011  [3:1]   LOADUNIT  0
  0012  [3:1]   RETURN    0
constants: (none)
```

`valo ex.vl --echo` additionally emits `ECHO 0` after each expression
line; `--trace-exec` prints one line per executed instruction to stderr
(`[<main>] 0002 ADD 0 0 1 | R[0]=3`).

## 0.2 Workspace layout

```text
valo/
├── Cargo.toml          workspace: 4 crates, shared [workspace.dependencies], unsafe_code = "forbid"
├── compiler/           valo-compiler: library valo_compiler + binary `valo`
│   ├── src/
│   │   ├── lib.rs        pipeline (parse_source, compile_program, check_program, …)
│   │   ├── main.rs       CLI (§9)
│   │   ├── span.rs       Span, SourceFile, SourceMap (§2)
│   │   ├── token.rs      TokenKind, Keyword (§3)
│   │   ├── lexer.rs      lex, lex_file, dump (§3)
│   │   ├── ast.rs        Program, Item, Expr/ExprKind, TypeExpr, Pattern (§4)
│   │   ├── parser.rs     parse, parse_std (§4)
│   │   ├── desugar.rs    syntax rewrites (§4.5)
│   │   ├── modules.rs    load, Loader, DiskLoader, Libraries (§4.7)
│   │   ├── headers.rs    std/*.vl: built-in and std-module headers (§7.8)
│   │   ├── std/          bool dict env float fs int io json list prelude regex str tree tty tuple .vl
│   │   ├── resolve.rs    names, captures, call plans, known types (§6.2)
│   │   ├── types.rs      TypeExpr → chunk::Type lowering (§6.10)
│   │   ├── overload.rs   overload families, Kinds (§6.11)
│   │   ├── pattern.rs    match reachability (§6.12)
│   │   ├── codegen.rs    compile, FuncState (§6)
│   │   ├── interface.rs  modules that an application declares (§16.1)
│   │   ├── embed.rs      Builder for build scripts (§16.4)
│   │   ├── cache.rs      compiled programs kept between runs (§9.5)
│   │   ├── capabilities.rs  what a program needs of its target, E0508 (§7)
│   │   ├── diagnostic.rs Diagnostic, E_CODES, render, render_runtime (§8)
│   │   ├── format.rs     source formatter (§12.5)
│   │   └── snapshots/    insta snapshots (§10.2)
│   └── tests/          golden.rs + golden/, cli.rs, codes.rs, fmt.rs, host.rs, tty.rs, term.rs, prompt.rs, guide.rs, smoke.rs, common/
├── vm/                 valo-vm: library valo_vm + binary `valo-vm`
│   └── src/
│       ├── opcode.rs     OpCode (opcodes! macro), Instr (§5.1)
│       ├── chunk.rs      Proto, Program, Const, Type, TypeDesc, ProtoBuilder (§5.3)
│       ├── disasm.rs     disassemble (§5.5)
│       ├── value.rs      Value, Closure, ErrVal, Obj, Dict, Key (§7.2)
│       ├── vm.rs         Vm, Frame, execute, arith, find_mismatch (§7)
│       ├── signature.rs  fn_fits, TypeEnv (§7.5)
│       ├── builtins.rs   NATIVES table (§7.8)
│       ├── text.rs       text operators, text patterns; format.rs: format specs
│       ├── json.rs       std module json natives
│       ├── host.rs       Host, StdHost, TestHost (§7.9)
│       ├── tty.rs        key decoding, raw mode, text width
│       ├── capability.rs Cap, Caps; restricted.rs: RestrictedHost
│       ├── artifact.rs   bytecode files (§16.3); verify.rs: checks them
│       ├── link.rs       functions of the application (§16.2)
│       ├── runner.rs     what `valo FILE` and `valo-vm` share (§9.4)
│       ├── debug.rs      DebugHook, VmView, LineTable (§13)
│       ├── error.rs      RuntimeError, ErrorKind (§8.4); suggest.rs: did-you-mean
│       └── bin/valo-vm.rs runs `.vlc` files without the compiler
├── embed/              valo-embed: the Rust interface (§16.5), tests/consumer/: an application
├── tooling/            lsp/ (valo-lsp), dap/ (valo-dap), vscode/, prettier-plugin-valo/ (§12, §13)
├── libs/               extension libraries in valo: term, layout, prompt (guide: libs/README.md)
├── examples/           sample programs
└── docs/               impl/ (this paper), lang/ (language manual)
```

## 0.3 Crate dependencies

```mermaid
flowchart BT
    compiler["valo-compiler"] --> vm["valo-vm"]
    lsp["valo-lsp"] --> compiler
    dap["valo-dap"] --> compiler
    dap --> vm
```

The VM crate has no dependency on the compiler. Consequently the bytecode
format (`opcode.rs`, `chunk.rs`) lives in the VM crate and the compiler
imports it; `Span` (compiler) and `SrcSpan` (VM) are distinct types with
`From` conversions. This lets the VM build independently of the compiler.

Third-party crates: `thiserror`, `ariadne` (diagnostic rendering), `clap`
(CLI), `indexmap` (ordered dicts), `regex`/`regex-syntax`, `serde`/
`serde_json` (std `json`, LSP/DAP messages), `rustix` (termios),
`signal-hook` (signals in raw mode),
`unicode-width`, `lsp-server`/`lsp-types`; tests: `insta`, `proptest`,
`pretty_assertions`. MSRV 1.85, edition 2024.

## 0.4 Global design decisions

| Decision | Rejected alternative | Rationale (plan ref.) |
|----------|---------------------|-----------------------|
| hand-written lexer with layout tokens | generator (`logos`) | INDENT/DEDENT and string modes need custom state; error quality |
| recursive descent + Pratt expressions | LR generator (`lalrpop`, `pest`) | error messages and recovery; precedence as a table |
| AST → bytecode in one pass, no IR | ANF/SSA IR | Direct code generation keeps the pipeline short (D1). See I09 for the optimization study. |
| register VM (Lua 5) | stack VM | fewer instructions and copies |
| fixed 32-bit instructions, byte-aligned fields | variable-length encoding; Lua's 7/8/9-bit fields | trivial decode, readable hex (D2) |
| `Rc` + immutable values, no tracing GC | tracing GC | immutable values in a strict language cannot form cycles (D3) |
| closures capture by copy | Lua open upvalues | bindings are immutable; no `CLOSE`, no `RefCell` (D5) |
| checked integer arithmetic | wrapping | silent overflow is a bug source (D8) |
| Python `//`, `%` floor semantics; no implicit int/float mixing except `/` | C/Rust truncation; implicit promotion | target users; explicitness (D9, D10) |
| Runtime I/O through `Host` | Direct `std::io` calls | Tests, the browser and the debugger supply their own hosts. |
| errors as values (`ok`/`err`, `?`) with origin and propagation sites | exceptions | Zig-style error return traces (Q21) |
| annotations checked at run time (`CHECKTYPE`) plus compile-time checks of literals and known types | runtime checks alone | Known mismatches can be caught before execution. Runtime checks handle values whose types depend on the input. |

## 0.5 Implementation status

All MVP milestones (M0–M10) and the post-MVP stages I0–I4 (modules),
O1–O3 (overloads, `match`, clauses), C0–C4 (tuples, dicts, records,
classes, methods, std `json`), A1–A3 (`@tail`, `@acc`, own-call loops),
F1–F3 (function types), T1–T5 (text operators, regex, slices, text
patterns, formats), L1–L4/L6 (libraries, `env`, `tty`) and X1–X5 (special
methods, generic `def`, std `tree`) are implemented. Milestone-to-component
mapping and open work: §11.
