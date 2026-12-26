# 12 Editor tooling

**Abstract.** Editor support has a syntactic layer (a TextMate grammar
and language configuration, evaluated by the editor without valo code)
and a semantic layer (a Language Server Protocol server that reuses the
compiler library, so editor diagnostics are exactly the compiler's).
A single formatter in Rust re-indents physical lines from the lexer's
layout tokens and verifies its output by re-lexing; the CLI, the language
server and a Prettier plugin are thin routes to it.

## 12.1 Architecture

```mermaid
flowchart LR
    subgraph VSCode["VS Code"]
        TM["TextMate grammar<br/>syntaxes/valo.tmLanguage.json"]
        LC["language-configuration.json"]
        EXT["extension.js<br/>LanguageClient"]
        PR["Prettier extension"]
    end
    EXT -->|"LSP over stdio"| LSP["valo-lsp<br/>tooling/lsp"]
    EXT -->|"DAP over stdio"| DAP["valo-dap (§13)"]
    PR --> PP["prettier-plugin-valo"] -->|"spawn valo fmt --stdin"| CLI["valo"]
    LSP --> LIB["valo_compiler<br/>check_program, format"]
    CLI --> LIB
```

| Layer | Knowledge | Mechanism | Files |
|-------|-----------|-----------|-------|
| syntactic | appearance: highlighting, brackets, comments, auto-indent, folding | declarative JSON + regexes, in the editor | `tooling/vscode/syntaxes/`, `language-configuration.json` |
| semantic | meaning: diagnostics, hover, definition, signature help, completion, formatting | the compiler, in a separate process | `tooling/lsp/` (crate `valo-lsp`) |

## 12.2 VS Code extension

`tooling/vscode/package.json` contributes: language `valo` (`.vl`,
shebang `^#!.*\bvalo\b`), grammar `source.valo`, configuration defaults
for `[valo]` (`editor.tabSize: 2`, `insertSpaces: true`,
`detectIndentation: true`, `defaultFormatter: valo-lang.valo`), settings
(`valo.server.path`, `valo.trace.server`, `valo.debugger.path`,
`valo.trace.debugger`), commands (`valo.restartServer`, `valo.runFile`,
`valo.debugFile`), breakpoints and the `valo` debugger (§13.3).
Activation: `onLanguage:valo`, `onDebugResolve:valo`,
`onDebugDynamicConfigurations:valo`.

**Language configuration.** Line comment `#`; bracket pairs,
auto-closing and surrounding pairs; `onEnterRules` indent after lines
ending in `:`, `=>`, `~>`, `=`, `as`, and after a `fn` header ending in
its return type (block bodies take no `:`); `folding.offSide: true`
(fold by indentation).

**TextMate grammar.** Ordered regex rules assign conventional scope names
(`keyword.control`, `string.quoted.single`, `entity.name.function`,
`constant.numeric`, …); the theme maps scopes to colours.
`begin`/`end` regions nest: a string interpolation region includes
`source.valo`, so code inside `'{…}'` is highlighted. The grammar is a
per-line regex approximation without name resolution. Debug with *Developer: Inspect Editor Tokens and Scopes*.

**Client.** `extension.js` creates a `LanguageClient`
(`vscode-languageclient`) for documents `{ language: "valo" }`. Server
binary (`serverCommand` → `findBinary`): setting `valo.server.path`, else
`target/debug/valo-lsp` of an open valo checkout, else `valo-lsp` on
`PATH`. Protocol tracing: set the *Valo Language Server* output channel
log level to Trace and `valo.trace.server` to `verbose`.

## 12.3 Language server

Protocol essentials: JSON-RPC 2.0 over stdio with `Content-Length`
framing; requests (with `id`, one response) and notifications; feature
negotiation in `initialize`. The client sends full document text on every
change (`TextDocumentSyncKind::FULL`), since the disk copy is stale while
typing.

```text
 client                                         valo-lsp
   ── initialize ─────────────────────────────▶ main.rs (Connection::stdio)
   ◀── capabilities ─────────────────────────── server::capabilities
   ── textDocument/didOpen {uri, text} ───────▶ Server::handle_notification
                                                → check_program (§0.1)
   ◀── textDocument/publishDiagnostics ──────── convert::diagnostic
   ── didChange {full text} ──────────────────▶ re-check all open documents
   ── hover / definition / signatureHelp / completion / formatting / inlineValue ─▶ Server::handle_request
   ── shutdown, exit
```

| File (`tooling/lsp/src/`) | Role |
|---------------------------|------|
| `main.rs` | stdio transport (`lsp_server::Connection::stdio`), handshake |
| `server.rs` | message loop, open documents (`HashMap` by URI), `capabilities`, `handle_request`, `handle_notification`, `publish`, `format_options` |
| `analysis.rs` | `Analysis`: hover, definition, signature help, completion, inline values |
| `convert.rs` | compiler `Diagnostic` → LSP `Diagnostic` |
| `line_index.rs` | byte offset ↔ LSP position |
| `uri.rs` | file URI ↔ path |
| `../tests/smoke.rs` | editor-side protocol against `server::run` over `Connection::memory()` |

Capabilities: full text sync, hover, definition, signature help (triggers
`(`, `,`, `=`), completion, document formatting, inline values. Libraries:
`lsp-server` (rust-analyzer's synchronous transport) and `lsp-types`; a
synchronous loop suffices because the compiler is synchronous and fast.

**Diagnostics.** `server::check` builds a `SourceMap` from the buffer and
calls `check_program` — the same pipeline as `valo check` — inside
`catch_unwind`, so a compiler panic on half-typed code costs one round of
diagnostics, not the server. Every open document is re-checked as a main
file on each change (an edit may break importers); errors are grouped by
the file they are in (possibly an unopened import) and only changed lists
are published. `EditorLoader` prefers open buffers over disk. Library
search is as in §4.7 from the checked document, with the server's
`VALO_PATH` and no `--lib`.

**Analysis.** `check_program` also returns the parsed modules and
`Resolved` (`Checked::resolved`, available despite name errors via
`resolve_all`); the server keeps the last error-free analysis per
document.

| Request | Method | Basis |
|---------|--------|-------|
| hover | `Analysis::hover` | `Resolved::uses` → `Res`; definition spans from `globals`/`locals`; `Sig::label` printed from source text; `##` doc lines above the definition; for built-ins that call a special method of a known-typed first argument (`len str int float get head last`, list built-ins via `iter`, `x in v`), the method from `Resolved::hooks` (`in_at` finds the `in` keyword) |
| definition | `Analysis::definition` | `Use`, `GlobalInfo`, `DefInfo` |
| signature help | `Analysis::signature_help` | token scan before the cursor (`open_call`), no tree needed |
| completion | `Analysis::completion` | same scan: keyword arguments of the open call |
| formatting | `Server::formatting` | `format::format` (§12.5) |
| inline values | `Analysis::inline_values` | while the debugger is stopped: the variables between the start of the running function and the stopped line, from `Resolved::uses` and `locals`; the client fills in the values from the debugger's scopes |
| `valo/expressionAt` | `Analysis::expression_at` | not in LSP: the variable or path (`c.current.n`) at a place, for the extension's debug hovers; `null` for keywords, comments and text |

When the current text differs from the analysed one, spans are stale, so
names are looked up by spelling in `Resolved::scopes`
(`Analysis::by_name`). Built-ins have no source; their docs come from the
std headers (`headers.rs`).

## 12.4 Position encodings

| Text | UTF-8 bytes | chars | UTF-16 units |
|------|------------:|------:|-------------:|
| `a` | 1 | 1 | 1 |
| `ä` | 2 | 1 | 1 |
| `😀` | 4 | 1 | 2 |

Compiler spans are byte offsets (§2); human columns count chars,
1-based; LSP positions are 0-based `(line, UTF-16 units)`. `LineIndex`
stores line starts, binary-searches the line, then sums
`char::len_utf16` (unit test `utf16_columns`). VS Code does not accept
UTF-8 position negotiation (LSP 3.17), hence the conversion.

## 12.5 Formatter

File: [`compiler/src/format.rs`](../../compiler/src/format.rs);
`format(src, &FormatOptions) -> Result<String, FormatError>`.

| Route | Invocation | Indent unit from | Unsupported setting |
|-------|-----------|------------------|---------------------|
| CLI | `valo fmt FILE\|DIR…`, `--check`, `--stdin` | `--indent 2\|4\|tab` (default 2) | usage error, exit 64 |
| LSP | *Format Document* (`textDocument/formatting`) | `FormattingOptions { tabSize, insertSpaces }` via `server::format_options` (`insertSpaces: false` → tab) | falls back to 2 spaces |
| Prettier | `prettier --write` | `tabWidth`/`useTabs` via `fmtArgs` | error naming allowed values |

**Algorithm: re-indentation of physical lines, not tree printing.** The
lexer already encodes layout (`INDENT`/`DEDENT`), so each line's
indentation is recomputed from its block level and its text is copied
verbatim (comments and strings are never touched; long lines are not
wrapped).

- Lines inside brackets or starting with `|>` keep their offset from the
  logical line, split into *levels* (converted to the new unit) and
  *alignment* (spaces): in a space-indented file whole multiples of the old
  unit are levels; in a tab-indented file leading tabs are levels.
- Comment lines move to the open level matching their column.
- Indented `elif`/`else` chains (detected as an `INDENT` whose `DEDENT` is
  followed by `INDENT elif`) are placed one unit deeper than the `if`,
  their bodies two.
- Normalised: block indentation, blank-line runs (to one; none at start or
  end), trailing spaces, `\r\n`, final newline.

**Safety invariant.** The output is re-lexed and its token kinds
(including layout tokens) compared with the input's; equal token streams
parse to the same tree. A mismatch is `FormatError::Internal` (exit 70);
an input with lexical/syntax errors is refused (`FormatError::Syntax`);
an unsupported unit is `FormatError::Unsupported`. Supported units
(`IndentUnit::is_supported`): `Spaces(2)` (default), `Spaces(4)`, `Tab`
(tabs for levels, spaces for alignment). Any accepted input indentation
converts to any supported unit. `compiler/tests/fmt.rs` checks
tree preservation, idempotence and unit round trips over all repository
sources (§10.5).

## 12.6 Prettier plugin

`tooling/prettier-plugin-valo` (Prettier 3): `languages` (`.vl` →
parser `valo`, VS Code id `valo`), an asynchronous `parse` that spawns
`valo fmt --stdin` and returns one node holding the formatted text, and a
printer that emits it. A valo error becomes an error with `loc`, so
Prettier shows a code frame.

| Option considered | Trade-off |
|-------------------|-----------|
| reimplement in JavaScript | no binary needed; two formatters and two layout implementations drift |
| compile `format.rs` to WebAssembly | one source; extra build and wrapper to keep in step |
| **spawn `valo fmt --stdin`** (chosen) | one source, no build; one process per file (ms), `valo` must be on `PATH` |

Setup: `npm install -D prettier ./tooling/prettier-plugin-valo`,
`.prettierrc` `{ "plugins": ["prettier-plugin-valo"] }`, and in VS Code
`"[valo]": { "editor.defaultFormatter": "esbenp.prettier-vscode" }` with
`prettier.documentSelectors: ["**/*.vl"]`.

## 12.7 Planned

The [editor backlog](../../notes/phase-8-backlog.md) covers references, safe rename, outlines, scope-aware completion and field navigation. It also covers semantic tokens inside strings, quick fixes, inlay hints, range formatting, incremental workspace indexing and navigation into standard library sources. Coverage feedback, effect hints and test actions depend on diagnostics, metadata or targets supplied by the host.

## 12.8 Change points

| Change | Location |
|--------|----------|
| highlight new syntax | `tooling/vscode/syntaxes/valo.tmLanguage.json` + `samples/showcase.vl` |
| Enter/indent/bracket behaviour | `tooling/vscode/language-configuration.json` |
| new LSP feature | `server.rs` → `capabilities`, `Server::handle_request`; `analysis.rs` |
| editor rendering of errors | `tooling/lsp/src/convert.rs` |
| server binary discovery | `extension.js` → `serverCommand`, `findBinary` |
| formatter rules | `compiler/src/format.rs` (module docs list the rules) |
| editor tab settings → formatter | `server.rs` → `format_options` |
| Prettier options → flags | `tooling/prettier-plugin-valo/index.mjs` → `fmtArgs` |
| build, install, package | [`tooling/README.md`](../../tooling/README.md) |
