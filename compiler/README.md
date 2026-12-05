# valo-compiler

Compiler for the valo language: a hand-written lexer (emitting
INDENT/DEDENT/NEWLINE tokens for indentation-based syntax), a recursive-descent
and Pratt parser producing a `Box`-tree AST with node ids, name resolution (scopes,
registers, upvalues), code generation into `valo-vm` prototypes, and
diagnostics rendered with source snippets.

The `valo` binary is the main CLI:

- `valo run <file> [--lib DIR]… [--echo] [--trace-exec] [--dump tokens|ast|resolved|bytecode]`
- `valo check <file> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]`
- `valo build <file> [-o out]` (not implemented yet; bytecode files come after the MVP)

Exit codes: 0 ok, 1 runtime error, 2 compile error, 64 usage error or unreadable file.

Tests: unit + `insta` snapshots in `src/`, golden programs in `tests/golden/<area>/<topic>/` (index: `tests/golden/README.md`)
(`VALO_BLESS=1 cargo test --test golden` rewrites expectations; review the diff),
CLI tests in `tests/cli.rs`, tests with a terminal in `tests/{tty,term,prompt}.rs`, and the
programs of `libs/README.md` in `tests/guide.rs`.
