# 1 Appendix: Rust idioms used in this codebase

**Abstract.** The implementation is safe Rust 2024 (`unsafe_code =
"forbid"`, MSRV 1.85). This appendix lists the idioms whose use is a
design decision rather than incidental, with the place they matter. Source
files reference these headings in their `//!` guides (e.g. "*Pattern
matching*"); `// RUST:` comments explain idioms at their point of use.

## Cargo, crates and workspaces

Four crates in one workspace (`compiler`, `vm`, `tooling/lsp`,
`tooling/dap`), one `Cargo.lock`, one `target/`. Dependency versions are
declared once in `[workspace.dependencies]`; crates opt in with
`name.workspace = true`. Package names use `-`, paths use `_`
(`valo-vm` → `valo_vm`).

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo doc --workspace --no-deps --open
cargo run -q --bin valo -- run file.vl --echo
```

## Modules and use

One module per file, declared in `lib.rs` (`pub mod lexer;`). Items are
private unless `pub`/`pub(crate)` (e.g. `vm::Frame` is `pub(crate)` so
`debug.rs` can read it).

## Structs

Newtypes give distinct index types: `NodeId(u32)`, `TypeId(u32)`,
`NativeId(u16)`, `Instr(u32)` (`#[repr(transparent)]`). Builders consume
and return `self`: `Diagnostic::new(..).label(..).help(..)`,
`ProtoBuilder::new(..).op(..).program()`.

## Enums

Tagged unions model every tree and value: `TokenKind`, `ExprKind`,
`Value`, `Type`, `Const`. `#[repr(u8)]` on `OpCode` fixes the opcode byte.

## Pattern matching

`match` must be exhaustive, so adding a variant to `ExprKind`, `Value` or
`OpCode` makes the compiler list every site to update. Guards implement
maximal munch in the lexer (`'*' if two(self, "**") => …`). `let … else`
and `if let`/`while let` are used for cursor loops.

## Option and Result

No exceptions, no panics on user input. Stages return
`Result<T, Vec<Diagnostic>>`; the VM returns `Result<Value, RuntimeError>`
and propagates with `?`. The parser uses `type PResult<T> = Result<T,
Failed>` where `Failed` carries no data (the diagnostic is already
recorded). `expect` is reserved for internal invariants.

## Errors and panics

A panic is a bug, never a user error. Where a bug must not take down a
long-running process, the call is isolated with `std::panic::catch_unwind`
(LSP `server::check`; the DAP program thread, whose panic becomes an exit
code). Library error types implement `Display` + `std::error::Error`
(`FormatError`; `RuntimeError` via `thiserror`).

## Collections

`Vec<T>` (stacks: indent stack, frames, registers), `HashMap` (side tables
keyed by `NodeId`/`Span`), `IndexMap` (valo dicts, insertion-ordered),
`binary_search` on sorted line-start tables, `slice::chunk_by` for runs.

## Ownership and borrowing

`Box<Expr>` for recursive AST nodes. `FuncState::finish(self)` consumes
its state. Borrow-checker constraint visible in `Vm::execute`: the running
`Rc<Proto>` is cloned before `self` is borrowed mutably.

## Lifetimes

Borrowing structs: `Lexer<'a> { src: &'a str }`, `Vm<'h> { host: &'h mut
dyn Host, hook: Option<&'h mut dyn DebugHook> }`. `&'static str` for error
codes and native names baked into the binary.

## Rc shared ownership

All heap values (`Str`, `List`, `Dict`, `Closure`, …) are `Rc`, which is
sound because values are immutable and acyclic (D3). `Rc::make_mut`
implements in-place update of unshared lists and `ErrVal` histories.
`Rc<str>` for names copied into every trace entry. `Rc` is `!Send`: the
debugger compiles and runs the program on one thread (§13.4).

## Traits, impl and derive

`Host` and `DebugHook` are trait objects (`&mut dyn Host`), giving
`StdHost`/`TestHost`/`DapHost` and the DAP hook. `Loader` abstracts file
access (`DiskLoader`, `NoLoader`, the LSP's `EditorLoader`).
`From<Span> for SrcSpan`, `TryFrom<u8> for OpCode`. Derives used:
`Debug, Clone, Copy, PartialEq, Eq, Hash, Default`, plus
`thiserror::Error` and `clap::Parser`/`Subcommand`/`ValueEnum`. `Value`
implements `Clone` by hand so that scalar clones are a tag test and a copy.

## Closures and iterators

Iterator chains for trace construction and table building
(`frames.iter().rev().map(..).collect()`); closures for lazy error
construction (`checked_add(y).ok_or_else(ovf)`).

## Strings and characters

Text is UTF-8; slicing is by byte offset and panics inside a code point,
hence spans store byte offsets and the lexer advances by `len_utf8()`
(guarded by a property test, §10.3). Columns for humans count `char`s;
LSP columns count UTF-16 units (§12.4).

## Integer types and casts

| Type | Used for |
|------|----------|
| `i64` | valo `int` |
| `u8` | opcode, register operands |
| `u16` / `i16` | `Bx` / `sBx` operands, constant and global indices |
| `u32` | instructions, source positions |
| `usize` | indices into `Vec`s and strings |

`as` only where the range is known; `try_from` otherwise. VM integer
arithmetic uses `checked_*` exclusively (debug-build `+` would panic).

## Macros

`opcodes! { NAME = n, FORMAT; … }` (`vm/src/opcode.rs`, `macro_rules!`)
generates `OpCode`, `OpCode::ALL`, `name`, `format` and `TryFrom<u8>` from
one list.

## Tests

`#[cfg(test)] mod tests` per file; integration tests in `*/tests/`;
`insta::assert_snapshot!`; `proptest!`; doctests in `///` blocks (§10).

## Doc comments and attributes

`//!` file guides (purpose, pipeline position, change table, idioms used),
`///` item docs, `// EXTEND:` extension points
(`grep -rn EXTEND compiler/src vm/src`).
