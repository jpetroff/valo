# 2 Source positions and spans

**Abstract.** Every token, AST node and instruction carries a half-open
byte range into a single position space shared by all files of a program.
Line/column are derived only when a message is rendered. The VM crate
carries its own copy of the span type and the line tables, so runtime
errors are locatable without the compiler.

Files: [`compiler/src/span.rs`](../../compiler/src/span.rs),
[`vm/src/chunk.rs`](../../vm/src/chunk.rs) (`SrcSpan`, `FileDesc`,
`line_starts`).

## 2.1 Representation

```rust
pub struct Span { pub start: u32, pub end: u32 }   // [start, end), Copy, 8 bytes
impl Span {
    pub fn new(start: usize, end: usize) -> Span;
    pub fn to(self, other: Span) -> Span;          // smallest span covering both (min/max)
    pub fn shifted(self, by: u32) -> Span;
}

pub struct SourceFile { pub name: String, pub text: String, pub base: u32,
                        pub std: bool, pub line_starts: Vec<u32> }
pub struct SourceMap  { files: Vec<SourceFile> }   // main file first
// new(name, text), add(name, text) -> usize, add_std(name, text), main(),
// files(), file_index(pos), file_at(pos), line_col(pos) -> (line, col), slice(span)
```

Design choices:

| Choice | Rationale |
|--------|-----------|
| byte offsets, not line:col | O(1) copy/compare/merge; direct slicing; line index built once, used only for errors |
| half-open `[start, end)` | length = `end - start`; empty span `n..n` marks a point (EOF) |
| `u32` | 4 GiB source limit; half the size of `usize` on 64-bit |
| one global position space | no file id in `Span`; `to` remains min/max |

Invariant: `start <= end` (`debug_assert!` in `Diagnostic::new`).

## 2.2 Multi-file position space

Files are laid end to end (as Go's `token.FileSet`, rustc's `SourceMap`).
Each file's `base` is one past the previous file's EOF position, so an EOF
span of one file never aliases position 0 of the next.

```text
  file 0 "main.vl"          file 1 "lib/json.vl"
  base 0, 10 bytes          base 11, 20 bytes
  [0 ......... 9] EOF=10    [11 ........ 30] EOF=31
```

`file_at(pos)` is a binary search over bases. The lexer works on plain
offsets of one text; `lexer::lex_file` shifts every span by the file's
`base`. In the main file a position equals the byte offset. Std-module
sources (`SourceFile::std`, added by `add_std`) are named `<std>/NAME.vl`.

## 2.3 Line index

`valo_vm::chunk::line_starts(text)` gives the byte offset of each line
start, e.g. `"ab\ncd\n\nx"` → `[0, 3, 6, 7]`. `line_col(pos)`:

1. subtract the file's `base`, clamp to `text.len()` (EOF spans of empty
   files);
2. `binary_search` in `line_starts`: `Ok(i)` → line `i+1`; `Err(i)` →
   line `i`;
3. column = number of `char`s from the line start + 1 (so `ä` is one
   column).

Both line and column are 1-based. LSP uses a separate UTF-16 index (§12.4).

## 2.4 Spans in bytecode

`SrcSpan { start: u32, end: u32 }` (VM crate) mirrors `Span`; `span.rs`
provides `From` in both directions. Each `Proto` stores
`spans: Vec<SrcSpan>` parallel to `code` (`spans[pc]` is the source of
`code[pc]`) plus `def_span`. `Program::files: Vec<FileDesc { name, base,
std, line_starts }>` lets the VM side (`Program::file_at`,
`Program::line_col`, byte columns) locate positions without source text —
the basis for the planned `valo-vm` runner.

## 2.5 Span flow

```mermaid
flowchart LR
    L["lexer<br/>Token.span = chars"] --> P["parser<br/>Expr.span = lhs.span.to(rhs.span)<br/>(includes parentheses)"]
    P --> C["codegen<br/>emit(instr, span) → Proto.spans"]
    C --> V["VM error at pc-1<br/>→ TraceEntry.span"]
    V --> R["render_runtime<br/>SourceMap::line_col → file:line:col"]
```

Arithmetic instructions carry the span of the whole expression, so
`7 // (2 - 2)` is reported at its first column with the full expression
underlined. AST nodes also keep `op_span` where an error should point at
the operator.

## 2.6 Change points

| Change | Location |
|--------|----------|
| tab width in columns | `SourceFile::line_col` |
| point runtime errors at the operator | `codegen.rs` `FuncState::expr`: pass `op_span` instead of `e.span` to `emit` |
| file loading | `modules.rs` (`Loader`); files enter via `SourceMap::add` |
