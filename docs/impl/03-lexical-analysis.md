# 3 Lexical analysis

Code: `token.rs`, `lexer.rs`. A single pass, hand-written, that never stops at an error and always ends with `Eof`. Rules of the language: [lang 02-grammar](../lang/02-grammar.md) (§2, §3).

`lex(src)`, `lex_file(file)` (shifts spans), `dump(tokens)`, `indent_width(line)` (shared with the formatter).

## 3.1 Tokens

- Literals are decoded here: `0xff` → `Int(255)`. There are no negative literals; `-5` is `Minus Int(5)` and codegen folds it.
- `ok`, `err`, `tail`, `acc`, `state`, `while`, `key` are plain `Ident`s. Keywords are looked up after an identifier is scanned.
- Strings are several tokens: `StrStart`, `StrText`, `InterpStart`, `Format`, `InterpEnd`, `StrEnd`. Commands: `CmdStart`, `CmdText`, `CmdSep`, `CmdPipe`, `CmdEnd`.

## 3.2 Scanner state and main loop

State: cursor `pos`; `indents` (stack, starts `[0]`); `indent_style` (fixed by the first indented line); `depth` (open brackets: no layout while > 0); `pending_newline`; `interps` (mode stack for strings and commands). `Lexer::token` is one `match` whose guards try longer spellings first: a new operator goes above its prefixes.

## 3.3 Layout (offside rule)

`Lexer::line_start`: Python's algorithm. Invariant that the parser needs: the `NEWLINE` of a line comes **before** the `DEDENT`s that close blocks after it.

- `elif`/`else` strictly between two open levels: pop, then push that level with an `INDENT` (`at_else_keyword`).
- Indentation characters are checked only on lines that start a logical line (`indent_chars`, E0006), so the formatter may align continuation lines with spaces after tabs.

## 3.4 Deferred NEWLINE and implicit joining

`\n` only stores `pending_newline`. If the next line that is not blank starts with `|>`, it is dropped and the indentation of that line ignored.

## 3.5 Numbers

`1.x` is `Int(1) Dot Ident(x)`: a fraction needs a digit. Helpers: `check_underscores`, `bad_suffix`, `out_of_range`.

## 3.6 Strings: a moded lexer

`{` pushes an `Interp` with the bracket depth and lexes ordinary tokens; only the `}` at that depth goes back to `string_body` (as PEP 701), so nested strings and dicts work. `format_spec` looks ahead after `:` for a complete spec followed by `}`; the `:` of an `if` inside an interpolation is told apart by the tokens before it. `raw_body` for `r'…'`. Commands use the same stack (§14.4).

## 3.7 Errors

A diagnostic is pushed, the characters are skipped, lexing goes on. If there are any, the pipeline stops before parsing, and `--dump tokens` prints them instead. Codes E0001–E0015: grep the code in `lexer.rs`; E0012 and E0015 also in `parser.rs`.

## 3.8 Change points

| Change | Place |
|---|---|
| operator | `TokenKind` + `Display`; arm in `Lexer::token`; snapshot `operators_maximal_munch` |
| keyword | `Keyword`, `lookup`, `as_str` |
| escape | `Lexer::escape`, and `value::quote` in the VM, which writes strings back |
| tab width | `indent_width` |
