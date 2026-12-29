# 2 Source positions and spans

Code: `compiler/src/span.rs`; `SrcSpan`, `FileDesc`, `line_starts` in `vm/src/chunk.rs`.

## 2.1 Representation

`Span { start: u32, end: u32 }`: a half-open byte range, `Copy`. `a.to(b)` covers both. An empty span marks a point (end of file). Lines and columns are computed only for messages.

## 2.2 Multi-file position space

All files of a program lie end to end in one position space (as in Go's `token.FileSet`): `SourceFile::base` is one past the previous file's end, so a span needs no file number. `SourceMap::file_at(pos)` finds the file by binary search; the main file has base 0. `lexer::lex_file` shifts spans by `base`. Standard modules (`add_std`) are named `<std>/NAME.vl`.

## 2.3 Line index

`line_starts(text)` + binary search. `line_col` is 1-based and counts `char`s; it clamps to the text, as the span of the end may lie outside. LSP has its own index in UTF-16 (§12.4).

## 2.4 Spans in bytecode

`Proto::spans[pc]` belongs to `Proto::code[pc]`. `Program::files` holds names, bases and line starts, so the VM reports places without the source.

## 2.5 Span flow

An expression's span covers its parentheses. An arithmetic instruction carries the span of the whole expression, so `7 // (2 - 2)` is underlined from its start; the AST also keeps `op_span`.

## 2.6 Change points

Tab width in columns: `SourceFile::line_col`. Files enter through `Loader` and `SourceMap::add`.
