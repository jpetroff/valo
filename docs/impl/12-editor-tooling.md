# 12 Editor tooling

All tools use the compiler library, so an editor shows exactly the errors of `valo check`. Build and install: [tooling/README](../../tooling/README.md).

## 12.1 Architecture

VS Code: TextMate grammar and language configuration (looks, no valo code) · `extension.js` starts `valo-lsp` and `valo-dap` over stdio · Prettier → `prettier-plugin-valo` → `valo fmt --stdin`.

## 12.2 VS Code extension

`tooling/vscode/package.json`: language, settings `valo.server.path`, `valo.debugger.path`, `valo.trace.server`, `valo.trace.debugger`, commands. Binaries (`findBinary`): the setting, `target/debug/` of an open checkout, `PATH`. The grammar works line by line with regexes; interpolations include `source.valo`; `while` and `key` are coloured only in the `with-header` region. `onEnterRules` indent after `:`, `=>`, `~>`, `=`, `as` and a `fn` header.

## 12.3 Language server

`tooling/lsp/src/`: `main.rs` (stdio), `server.rs` (documents, `capabilities`, `handle_request`, `handle_notification`), `analysis.rs` (answers), `convert.rs`, `line_index.rs`, `uri.rs`. Synchronous, full text on every change.

- `server::check` runs `check_program` in `catch_unwind`. Every open document is checked again on each change, as a main file, since an edit may break importers; errors go to the file they are in.
- The last analysis without errors is kept per document. When the text differs from it, spans are stale and names are looked up by spelling (`Analysis::by_name`).

| Request | Basis |
|---|---|
| hover | `Resolved::uses`, `Sig::label`, `##` lines; the special method a built-in will call (`Resolved::hooks`); states (`state_keep`, `open_states`) |
| definition | `Use`, `GlobalInfo`, `DefInfo` |
| signature help, completion | a token scan backwards (`open_call`); completion offers keyword arguments only |
| formatting | `format::format` |
| inline values | variables between the start of the fn and the stopped line |
| `valo/expressionAt` | not in LSP: the path under the mouse, for debug hovers |

## 12.4 Position encodings

Compiler: bytes. People: `char`s from 1. LSP: line from 0 and UTF-16 units (`😀` is 2), converted by `LineIndex`; VS Code does not negotiate UTF-8.

## 12.5 Formatting

`compiler/src/format.rs`, for `valo fmt`, the language server and Prettier. It moves **physical lines**, it does not print the tree: indentation is computed from the lexer's layout tokens, the text of a line is copied. So comments and strings are safe and long lines stay long.

- Lines in brackets or after `|>` keep their offset, split into levels (converted) and alignment (spaces).
- Comments move to the open level of their column. Indented `elif`/`else` chains stand one unit deeper.
- Also: runs of blank lines to one, trailing spaces, `\r\n`, final newline.
- **Safety**: the output is lexed again and must give the same kinds of tokens, else `FormatError::Internal` (exit 70). Files with errors are refused.
- Units: 2 spaces (default), 4, tab (`IndentUnit::is_supported`).

## 12.6 Prettier plugin

`tooling/prettier-plugin-valo/index.mjs`: `parse` runs `valo fmt --stdin`, the printer emits the text. One formatter instead of two; `valo` must be on `PATH`.

## 12.7 Planned

§11.2.

## 12.8 Change points

| Change | Place |
|---|---|
| highlighting | `syntaxes/valo.tmLanguage.json` + `samples/showcase.vl` |
| Enter, brackets | `language-configuration.json` |
| language server feature | `capabilities`, `Server::handle_request`, `analysis.rs`, `tests/smoke.rs` |
| errors in the editor | `convert.rs` |
| formatting rules | `format.rs` |
| Prettier options | `fmtArgs` |
