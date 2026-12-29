# 1 Rust idioms used in this codebase

The `//!` guides name these headings. Safe Rust 2024 (`unsafe_code = "forbid"`); the minimum version is in `Cargo.toml`.

## Cargo, crates and workspaces

One workspace, versions once in `[workspace.dependencies]`. `cargo run -q --bin valo -- file.vl --echo`; gate: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all`.

## Modules and use

One module per file, private unless `pub`; `pub(crate)` where only a neighbour needs it (`vm::Frame` for `debug.rs`).

## Structs

Newtypes for indexes: `NodeId(u32)`, `TypeId(u32)`, `NativeId(u16)`, `Instr(u32)`. Builders take and return `self`: `Diagnostic::new(..).label(..).help(..)`, `ProtoBuilder`.

## Enums

Every tree and value is a tagged union: `TokenKind`, `ExprKind`, `Value`, `Type`, `Const`. `#[repr(u8)]` on `OpCode` fixes its byte.

## Pattern matching

Exhaustive `match`, no `_` arm over `ExprKind`, `Value`, `OpCode`: a new variant makes rustc list all places to change.

## Option and Result

No panics on user input. Stages return `Result<T, Vec<Diagnostic>>`, the VM `Result<Value, RuntimeError>`. The parser's `Failed` carries nothing: the diagnostic is already recorded. `expect` only for invariants.

## Errors and panics

A panic is a bug. Long-running processes contain it with `catch_unwind` (`server::check` of the language server, the debugger's program thread).

## Collections

`HashMap` for side tables by `NodeId` or `Span`, `IndexMap` for valo dicts (insertion order), `binary_search` over line starts.

## Ownership and borrowing

`FuncState::finish(self)` consumes. `Vm::execute` clones the running `Rc<Proto>` so that `self` can be borrowed mutably.

## Lifetimes

`Lexer<'a> { src: &'a str }`, `Vm<'h> { host: &'h mut dyn Host }`.

## Rc shared ownership

All heap values are `Rc`. `Rc::make_mut` changes a list in place when nobody else holds it: the base of constant-time `append` in own loops (§6.7). `Rc` is not `Send`: tasks get copies (§14.1), the debugger compiles and runs on one thread (§13.4).

## Traits, impl and derive

Trait objects: `Host`, `DebugHook`, `Loader`, `Driver`. `Value` implements `Clone` by hand so that scalars cost a tag test.

## Closures and iterators

Closures build error values lazily: `checked_add(y).ok_or_else(ovf)`.

## Strings and characters

Byte offsets everywhere; slicing inside a character panics, so the lexer advances by `len_utf8()` (property test). Columns count `char`s for people, UTF-16 units for LSP.

## Integer types and casts

`i64` valo int, `u8` registers, `u16`/`i16` `Bx`/`sBx`, `u32` instructions and positions. `as` only where the range is known. Arithmetic of programs only with `checked_*`.

## Macros

`opcodes! { NAME = n, FORMAT; … }` makes `OpCode`, `ALL`, `name`, `format`, `TryFrom<u8>` from one list.

## Tests

`mod tests` in each file, `insta` snapshots, `proptest`, integration tests in `*/tests/` (§10).

## Doc comments and attributes

`//!`, `///`, `// EXTEND:`: see [README](README.md#source-conventions).
