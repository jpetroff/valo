# Chapter 12 — Editor Tooling: Highlighting and a Language Server

Chapters 2–9 built a program that reads a whole file and prints errors once.
An editor needs the same knowledge **continuously**: colours while you type,
errors before you save, later "go to definition" and completion. This
chapter explains how editors get that knowledge, using VS Code as the
example, and how valo provides it in [`tooling/`](../tooling/README.md).

There are two layers, and they are built completely differently:

| Layer | Knows | Built from | Runs | valo files |
|-------|-------|------------|------|------------|
| **Syntactic** (highlighting, brackets, comments, indentation, folding) | what the text *looks like* | declarative JSON + regular expressions | inside the editor, no code | `tooling/vscode/syntaxes/`, `language-configuration.json` |
| **Semantic** (errors, definitions, hover, completion, rename) | what the program *means* | the real compiler | a separate process, the **language server** | `tooling/lsp/` (crate `valo-lsp`) |

A VS Code **extension** (`tooling/vscode/`) packages both: it declares the
syntactic layer and starts the language server.

## 12.1 How VS Code learns about a language

An extension is a folder with a `package.json` *manifest*. The manifest's
`contributes` section declares what it adds, without any code:

```jsonc
// tooling/vscode/package.json (abridged)
"contributes": {
  "languages": [{
    "id": "valo",                          // the language id everything else refers to
    "extensions": [".vl"],                 // files that get this language
    "firstLine": "^#!.*\\bvalo\\b",        // …or a shebang line
    "configuration": "./language-configuration.json"
  }],
  "grammars": [{
    "language": "valo",
    "scopeName": "source.valo",
    "path": "./syntaxes/valo.tmLanguage.json"
  }]
}
```

### Language configuration

`language-configuration.json` describes editing behaviour that every
language needs in some form:

- `comments.lineComment: "#"` — what **Ctrl+/** inserts;
- `brackets`, `autoClosingPairs`, `surroundingPairs` — bracket matching,
  typing `(` inserts `)`, selecting text and typing `'` quotes it;
- `onEnterRules` — after a line ending in `:` (or `=>`, `~>`, `=`, `as`),
  and after a `fn` header line that ends with its return type
  (`fn fact(n: int) -> int`, whose block body takes no `:`), Enter
  indents the next line. valo is indentation-based (chapter 3), so this
  matters more than in a brace language;
- `folding.offSide: true` — fold by indentation, Python-style ("off-side
  rule" is the textbook name for indentation-defined blocks).

### TextMate grammars: how highlighting works

Highlighting uses **TextMate grammars**, a format from the TextMate editor
(2004) that VS Code, GitHub, Sublime Text and many others adopted. A grammar
is a list of regular-expression rules; each match gives a piece of text a
**scope name**:

```jsonc
{ "match": "\\b(if|elif|else|then|match)\\b", "name": "keyword.control.valo" }
{ "begin": "'", "end": "'", "name": "string.quoted.single.valo",
  "patterns": [ { "begin": "\\{", "end": "\\}", "name": "meta.interpolation.valo",
                  "patterns": [ { "include": "source.valo" } ] } ] }
```

- `match` rules colour one regex match.
- `begin`/`end` rules open a region (a string, a comment) that can contain
  its own `patterns` — this is how `'{x + 1}'` gets valo code highlighted
  *inside* a string: the interpolation region includes the whole grammar
  again.
- **The theme, not the grammar, picks colours.** Scope names are
  hierarchical and conventional (`keyword.control`, `string.quoted`,
  `entity.name.function`, `support.type`, `comment.line`, `constant.numeric`);
  a colour theme maps scope prefixes to colours. Using the conventional names
  makes valo look right in every existing theme.

Command Palette → **Developer: Inspect Editor Tokens and Scopes** shows the
scopes under the cursor; it is the main debugging tool for a grammar.

The limits of this approach follow from the theory of chapter 3: a TextMate
grammar is a set of regular expressions with a stack of open regions, run one
line at a time. It cannot know that `x` in one place is a parameter and in
another a global — that needs name resolution (`compiler/src/resolve.rs`). It
is a *lexer-level* approximation, and that is exactly why it is fast enough
to run on every keystroke. The grammar may also run **ahead of the
compiler**: it already colours syntax that is decided in `.memory/syntax.md`
but not implemented yet (strings, `match`, `def`), so the editor is ready
when the compiler catches up.

(Alternatives: Tree-sitter grammars, used by Neovim, Helix and Zed, are real
incremental parsers; VS Code does not use them for highlighting. Semantic
tokens, §12.7, are VS Code's way to add compiler-accurate colours on top.)

## 12.2 The Language Server Protocol

Before 2016 every editor needed its own plugin for every language, written in
the editor's language: *M editors × N languages* plugins. Microsoft's
**Language Server Protocol (LSP)** cut this to *M + N*: the language side is
one program, the **server**, which any editor's generic **client** talks to.

- **Transport:** the editor starts the server as a child process and talks
  over its stdin/stdout. Each message is a header plus a JSON body:

  ```text
  Content-Length: 85\r\n
  \r\n
  {"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{…}}}
  ```

- **JSON-RPC 2.0** gives three message kinds: *requests* (with an `id`,
  exactly one *response* comes back: "where is the definition of the name at
  line 3, column 7?"), and *notifications* (no `id`, no reply: "file opened",
  "here are the errors in this file").
- **Capabilities:** the first request, `initialize`, exchanges what each side
  supports. The editor only asks for features the server listed, so a server
  can start with almost nothing and grow.

The life of a valo file in the editor:

```text
 VS Code (client)                                   valo-lsp (server)
   │ ── initialize {capabilities: …} ─────────────────▶ │  main.rs
   │ ◀── {capabilities: {textDocumentSync: 1}} ──────── │  server::capabilities
   │ ── initialized ──────────────────────────────────▶ │
   │ ── textDocument/didOpen {uri, version, text} ────▶ │  server::Server::handle_notification
   │                                                    │  → compile_program (chapters 3–6)
   │ ◀── textDocument/publishDiagnostics {uri, […]} ─── │  convert::diagnostic
   │ ── textDocument/didChange {version: 2, text} ────▶ │  (on every edit, again)
   │ ◀── textDocument/publishDiagnostics ───────────── │
   │ ── shutdown ─▶ ◀── null ── exit ─▶                 │  process ends
```

Notice the editor sends the **text**, not just the file name. While the user
types, the file on disk is stale; the server must check what is in the
editor buffer.

## 12.3 valo-lsp: the server

Crate [`tooling/lsp`](../tooling/lsp/src/lib.rs), binary `valo-lsp`. It
depends on `valo-compiler` as a library — the reason the compiler was split
into `lib.rs` + `main.rs` in chapter 9.

| File | Job |
|------|-----|
| `src/main.rs` | stdio transport (`lsp_server::Connection::stdio`), `initialize` handshake |
| `src/server.rs` | main loop: dispatch messages, keep open documents in a `HashMap` by URI, re-check them all on a change |
| `src/convert.rs` | `valo_compiler::diagnostic::Diagnostic` → LSP `Diagnostic` |
| `src/uri.rs` | file URIs ↔ paths |
| `src/analysis.rs` | hover, go to definition, signature help |
| `src/line_index.rs` | byte offsets ↔ LSP positions |
| `tests/smoke.rs` | plays the editor against the real server loop, in memory |

Libraries: [`lsp-server`](https://docs.rs/lsp-server) (the transport and
handshake helpers from rust-analyzer) and
[`lsp-types`](https://docs.rs/lsp-types) (a Rust struct for every LSP
message). `lsp-server` is synchronous: one loop reads one message at a time.
The more popular `tower-lsp-server` is asynchronous (tokio); valo's compiler
is synchronous and fast, so the simple loop is enough and keeps the
mechanics visible.

**Diagnostics are the compiler's diagnostics.** `server::check` builds a
`SourceMap` (chapter 2) from the buffer text and calls the same
`compile_program` that `valo check` uses (chapter 9). Every `E####` error, its
label, its `help:` lines and secondary spans appear in the editor with no
extra code. Improving compiler errors (M9) improves the editor for free.
`check` wraps the compiler call in `catch_unwind`, so a compiler bug on
half-typed code costs one round of diagnostics, not the whole server.

**Imports.** An edit in one file may break the files that import it, so
`Server::publish` checks every open document again, each as a main file, and
collects the errors by the file they are in — which may be an imported file
that is not open. It then sends the lists that differ from what the editor
shows. `EditorLoader` is the compiler's `Loader` here: an open document wins
over the file on disk, because it may have unsaved changes. Libraries (`import term`)
are searched as by `valo check` (chapter 4), from the checked document; `VALO_PATH` is
that of the server's own environment, and there is no `--lib`.

**Hover, go to definition, signature help** (`analysis.rs`). A check also
returns what the compiler knows: the parsed modules and
`resolve::Resolved`. The server keeps it as the document's `Analysis`.

1. The cursor position becomes a byte offset (`LineIndex::offset`), and
   `word_at` finds the name or path there.
2. `Resolved::uses` says what that name refers to (`Res`).
3. `globals` / `locals` give the definition's span; `Resolved::sig` the
   signature, printed by `Sig::label` from the source text, so types look as
   they were written. `##` lines above a definition are its documentation.
4. A built-in that calls a special method of its first argument (S36:
   `len str int float get head last`, the list built-ins through `iter`, and
   `x in v`) adds that method when the argument's type is known at compile
   time: `len(t)` shows `fn len(…)`, then "`len` calls the method
   `tree->len` here". The resolver records these calls in
   `Resolved::hooks` (callee span → method); `x in v` has no name, so it is
   recorded by the text between `x` and `v`, and `in_at` finds the keyword.
   Values whose type is not known (a parameter without annotation, the
   result of most built-ins) show the built-in alone.

While the user types, the text usually does not parse. The analysis then
belongs to an older text whose spans no longer fit, so names are looked up by
spelling in `Resolved::scopes`. Signature help finds the call by walking over
the *tokens* before the cursor (`open_call`), since there is no tree to look
at. Errors in names do not get in the way: `resolve_all` returns what it could
resolve along with the errors.

## 12.4 Positions: bytes, characters and UTF-16

Chapter 2 chose **byte offsets** for spans. LSP positions are `(line,
character)`, both 0-based, where *character* counts **UTF-16 code units** —
the string encoding of JavaScript, inherited from VS Code. The units differ
as soon as a line contains non-ASCII text:

| Text | UTF-8 bytes | chars | UTF-16 units |
|------|-------------|-------|--------------|
| `a`  | 1 | 1 | 1 |
| `ä`  | 2 | 1 | 1 |
| `😀` | 4 | 1 | 2 |

`LineIndex` (`tooling/lsp/src/line_index.rs`) stores each line's start
offset, finds a line by binary search, then walks the characters of that line
adding `char::len_utf16`. It is a separate type from `SourceFile::line_col`
because that one counts characters, 1-based, for humans. (LSP 3.17 lets
client and server negotiate UTF-8 positions instead, but VS Code only
speaks UTF-16.)

## 12.5 The client: `extension.js`

[`tooling/vscode/extension.js`](../tooling/vscode/extension.js) is the only
code in the extension. VS Code loads it the first time a valo file opens
(`activationEvents: ["onLanguage:valo"]`) and calls `activate`, which creates
a `LanguageClient` from the npm package `vscode-languageclient`:

- **server options** — the command to start: the `valo.server.path`
  setting, else `target/debug/valo-lsp` of an open valo checkout, else
  `valo-lsp` from `PATH`;
- **client options** — which documents to send (`{ language: "valo" }`).

The library does all protocol work. When the server gains a feature (say
`definitionProvider`), VS Code's "Go to Definition" starts working without
any change to the client.

To log every message to the **Valo Language Server** output channel — the
best way to watch §12.2 happen — set that channel's log level to *Trace*
(command **Developer: Set Log Level…**) and `"valo.trace.server"` to
`"verbose"`. The log level turns the trace on; the setting adds the message
contents to it.

## 12.6 Formatting

A **formatter** rewrites a file into a canonical layout without changing what
it means. Users reach it from the command line (scripts, CI), from the
editor's *Format Document* and *format on save*, and — in projects with many
languages — through **Prettier**, a formatter host with plugins. valo has one
formatter in Rust, [`compiler/src/format.rs`](../compiler/src/format.rs), and
three thin routes to it:

| Route | Command | How it reaches `format::format` |
|-------|---------|---------------------------------|
| CLI | `valo fmt FILE\|DIR…`, `--check`, `--stdin` | directly (`main.rs`, chapter 9) |
| any LSP editor | *Format Document* | `valo-lsp` answers `textDocument/formatting` |
| Prettier | `prettier --write`, the Prettier VS Code extension | [`tooling/prettier-plugin-valo`](../tooling/prettier-plugin-valo/README.md) runs `valo fmt --stdin` |

### Re-indenting instead of pretty-printing

The textbook formatter parses to a tree and prints the tree (Prettier itself,
`rustfmt`, `gofmt`). The tree has no comments, no blank lines and no line
breaks of the author, so the printer must put them back, and must decide
where to break long lines — most of the work and most of the bugs.

valo's layout is in its tokens already: the lexer turns indentation into
`INDENT`/`DEDENT` (chapter 3). So `valo fmt` works on **physical lines**: each
line gets a new indentation from the block level it is at, and keeps its
text. Comments and strings are never touched because the text of a line is
copied. A line inside brackets or starting with `|>` keeps its offset from its
logical line, split into *levels* (converted to the new unit) and *alignment*
(kept in spaces) — in a space-indented file an offset that is a whole number
of the old unit is levels; in a tab-indented file the extra leading tabs are
levels and the spaces after them alignment. A comment line goes to the open level that matches its column. After
formatting, `format` lexes its own result and compares the token kinds,
layout tokens included, with the input's: equal tokens parse to the same tree,
so a formatter bug is caught before it can change a program
(`FormatError::Internal`). A text with errors is refused
(`FormatError::Syntax`): its tokens cannot be trusted.

What it normalises: block indentation (2 spaces per level by default), runs of blank
lines (to one; none at the start or end), trailing spaces, `\r\n`, the final
newline. What it keeps: everything inside a line, and where lines break —
long lines are not wrapped. A tree printer can come later; this one is small
(a few hundred lines) and cannot lose a comment.

**Indented `elif` chains.** A chain may stand at the `if` line's level or one
level deeper (syntax.md §7). The tree does not record which; the tokens do:
the lexer reads an `elif`/`else` between two open levels as `DEDENT… INDENT`.
The formatter recognises the first arm of such a chain (an `INDENT` whose
`DEDENT` is followed by `INDENT elif`) and puts the chain one unit deeper than
the `if` line and every arm body two units deeper, so the result lexes the
same way:

```text
let top = if a: 1          fn size(n: int) -> str =
  elif b: 2                  if n > 100:
  else: 3                        'big'
                               elif n < 0: 'negative'
                               else:
                                 'fine'
```

### Options

`FormatOptions { indent: IndentUnit }`, with `IndentUnit::Spaces(n)` or
`IndentUnit::Tab`. Supported (`IndentUnit::is_supported`): two spaces (the
default), four spaces, and tabs — one tab per level, then spaces to align
lines inside brackets. The input may be indented any way the lexer accepts
(spaces of any width, or tabs; never both in one file, E0006, chapter 3), so
formatting converts between the three. Each route picks the unit its own way:

| route | where the unit comes from | an unsupported setting |
|-------|---------------------------|------------------------|
| `valo fmt` | `--indent 2\|4\|tab` (default `2`) | usage error, exit 64 |
| language server | the request's `FormattingOptions { tabSize, insertSpaces }`, mapped by `server::format_options` (`insertSpaces: false` → tabs) | falls back to two spaces, so Format Document always works |
| Prettier | `tabWidth` / `useTabs`, mapped by `fmtArgs` in the plugin | refused with a message naming the allowed values |

VS Code's own default tab size is 4, so the valo extension sets
`editor.tabSize: 2` and `editor.insertSpaces: true` for `[valo]`
(`contributes.configurationDefaults` in `package.json`). It leaves
`editor.detectIndentation` on: VS Code then reads each file's indentation
when it opens it, and Format Document keeps a file in tabs or in 4 spaces as
it is, while new files get two spaces. Converting is explicit: change the
indentation in the status bar, then format (or `valo fmt --indent …`).

### The Prettier plugin

A Prettier 3 plugin exports `languages` (file extensions → parser name),
`parsers` (`parse(text, options)` → an AST, plus its `astFormat` and
`locStart`/`locEnd`), and `printers` (keyed by `astFormat`, `print` turns AST
nodes into Prettier's document format). There were three ways to give it a
valo formatter:

| Option | For | Against |
|--------|-----|---------|
| reimplement the formatter in JavaScript | no `valo` binary needed | two formatters that drift apart; the lexer's layout rules written twice |
| compile `format.rs` to WebAssembly | one source, no process | a WASM build and a JS wrapper to ship and keep in step with the compiler crate |
| **run `valo fmt --stdin`** | one source, no build step; `valo` is installed anyway to run programs | one process start per file (milliseconds), `valo` must be on `PATH` |

The plugin takes the third: its `parse` (asynchronous, which Prettier 3
allows) runs `valo fmt --stdin` and returns a single node holding the
formatted text, and its printer prints that text. A valo error becomes an
error with `loc`, so Prettier shows its code frame.

The Prettier VS Code extension (`esbenp.prettier-vscode`) loads the
project's own `prettier` and the `plugins` of its configuration; the plugin
declares the VS Code language id `valo`, and `prettier.documentSelectors:
["**/*.vl"]` registers it for `.vl` files in any case.

### Using it

```bash
valo fmt main.vl lib/          # rewrite in place
valo fmt --check .             # CI: list unformatted files, exit 1
valo fmt --stdin < main.vl     # print the formatted text
```

In VS Code with the valo extension: **Format Document** (Shift+Alt+F); format
on save with `"[valo]": { "editor.formatOnSave": true }`. With Prettier
instead: `npm install -D prettier ./tooling/prettier-plugin-valo`,
`.prettierrc` = `{ "plugins": ["prettier-plugin-valo"] }`, and in the
settings `"[valo]": { "editor.defaultFormatter": "esbenp.prettier-vscode" }`.

## 12.7 What comes next

The roadmap in [`tooling/lsp/README.md`](../tooling/lsp/README.md) adds one
capability at a time, each built on a part of the compiler that already
exists:

- **More navigation** (find references, rename, outline) reads
  `resolve::Resolved` like go to definition: `uses` lists every name with its
  span and its target.
- **Completion** needs to know which names are in scope *at the cursor*, in a
  file that is half-typed and usually broken — the reason parser error
  recovery (chapter 4) matters so much for tooling.
- **Semantic tokens** let the server colour tokens with resolver knowledge
  (parameter vs global vs built-in), layered over the TextMate colours.
- **Many open files** bring incremental recomputation: re-checking
  only what an edit affects. Libraries such as `salsa` (used by
  rust-analyzer) do this by memoising compiler queries.
- **Debugging** uses a sibling protocol, the **Debug Adapter Protocol**
  (DAP): same JSON framing, same client/server split, with requests like
  `setBreakpoints`, `stackTrace`, `next`. A valo debug adapter
  (`tooling/dap`) would drive the VM and needs the bytecode's span
  information (chapter 5), which already maps every instruction to source.

## 12.8 Where to change things

| Task | Where |
|------|-------|
| colour a new keyword or literal | `tooling/vscode/syntaxes/valo.tmLanguage.json` + an example in `samples/showcase.vl` |
| Enter / indentation / bracket behaviour | `tooling/vscode/language-configuration.json` |
| advertise a new LSP feature | `tooling/lsp/src/server.rs` → `capabilities` |
| answer a new request | `server.rs` → `Server::handle_request` |
| change how errors look in the editor | `tooling/lsp/src/convert.rs` |
| how the server binary is found | `tooling/vscode/extension.js` → `serverCommand` |
| what the formatter changes | `compiler/src/format.rs` (module docs list the rules) |
| editor tab settings → formatter options | `tooling/lsp/src/server.rs` → `format_options` |
| Prettier options → `valo fmt` flags | `tooling/prettier-plugin-valo/index.mjs` → `fmtArgs` |
| build, install, package | [`tooling/README.md`](../tooling/README.md) |

## 12.9 Exercises

1. Turn on the verbose trace (§12.5), open a file, type one character
   and find the `didChange` and `publishDiagnostics` messages in the output.
   How big is `didChange` for a 500-line file, and what would
   `TextDocumentSyncKind::INCREMENTAL` change?
2. Once strings exist (M7), write `let s = '😀' + x` (with `x` undefined) and
   check that the squiggle is under `x`, not one column off. Which line of
   `line_index.rs` makes that true? (Until then, the unit test
   `utf16_columns` checks the same thing.)
3. Implement `textDocument/documentSymbol` (the Outline view): advertise
   `document_symbol_provider`, then in `handle_request` parse the document
   (`parse_source`) and return one symbol per top-level `Item::Fn` and
   `Item::Let`.
