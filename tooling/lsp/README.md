# valo-lsp — language server roadmap

`valo-lsp` is the semantic half of valo's editor support (the syntactic half
is the TextMate grammar in `tooling/vscode`). How it works:
[docs/impl/12-editor-tooling.md](../../docs/impl/12-editor-tooling.md). Build and install:
[tooling/README.md](../README.md).

The server grows in steps. Each step turns on one LSP capability in
`src/server.rs` → `capabilities`, answers its requests in
`Server::handle_request`, and builds on a compiler part that already exists.

## Status

| Step | Feature | LSP | Built on | Status |
|------|---------|-----|----------|--------|
| **L0** | highlighting, comment toggle, brackets, Enter-indent, folding | — (declarative, `tooling/vscode`) | [syntax](../../docs/lang/01-core-syntax.md) | done |
| **L1** | errors as you type | `textDocument/publishDiagnostics`, full text sync | `compile_program`, `Diagnostic` | done |
| **L2** | navigation | `definition`, `references`, `documentHighlight`, `rename` + `prepareRename`, `hover`, `documentSymbol` | `resolve::Resolved` (`uses`, `locals`, `globals` spans), `ast::Item::Fn` for signatures | definition and hover done |
| **L3** | writing help | `completion` (keywords, globals, in-scope locals, keyword args), `signatureHelp` (keyword-only defaults, S19), `semanticTokens` (param / local / global fn / built-in) | resolver must expose the scope at an offset | |
| **L4** | fixes | `codeAction` quick fixes from `help` lines (did-you-mean E0201, "pass by name" E0421), `inlayHint` (param names), `formatting` | `help` kept structured in `Diagnostic`; `valo_compiler::format` | `formatting` done |
| **L5** | workspace and standard library navigation | see [K01–K12](../../notes/phase-8-backlog.md) | incremental indexing | planned |
| **L6** | debugger | Debug Adapter Protocol: a separate binary, `valo-dap` | see [`tooling/dap/README.md`](../dap/README.md) (steps D0–D7) | D0–D4 done, D5 in part |

`hover`, `definition` (L2) and `signatureHelp` (L3) are done (I4,
`src/analysis.rs`), also across files. `formatting` (L4) runs `valo fmt` on
the document (`Server::formatting`; the editor's tab settings map to its
options in `format_options`: 2 or 4 spaces or tabs, other tab sizes → 2 spaces);
`rangeFormatting` is not offered. `completion` (L3) offers keyword arguments
only, so far (A4). The rest of L2 and L3 is open.

`valo/expressionAt` is not part of LSP: the VS Code extension asks it what a
debug hover should evaluate (`Analysis::expression_at`): a variable or a path
(`c.current.n`), else `null`. Requests about a place in a document never
answer with an error, which VS Code would show as a notification.

`textDocument/inlineValue` (`Analysis::inline_values`): while the debugger is
stopped, VS Code writes the values of variables at the end of their lines. The
server says which names stand where, up to the stopped line and only of the
function that runs; VS Code takes the values from the debugger's scopes.

### L2 notes

- A request carries `(uri, position)`. `LineIndex::offset` (already written
  and tested) converts it to a byte offset; the target is the `Use` in
  `Resolved::uses` whose span contains it, or the definition span in
  `locals`/`globals` when the cursor is on a definition.
- The last analysis without syntax errors is kept per document: while the
  user types, the current text is often broken, and stale navigation data
  is more useful than none.
- Built-ins have an empty definition span: hover shows their header, no jump.

## Language milestones → tooling checklist

Every language milestone adds a tooling item:

1. new syntax → grammar rule + an example line in
   `tooling/vscode/samples/showcase.vl`;
2. new error codes → nothing to do (they flow through L1), but add an LSP
   smoke test if the error has secondary spans or help lines;
3. new names/scopes → check L2/L3 still find them.

| Milestone | Tooling work |
|-----------|--------------|
| M6 lambdas, closures, `f(a, _)` | lambda params in hover/rename (resolver ready: lambda params are ordinary locals, a captured use is `Res::Upvalue`/`SelfRef` and `Res::binding()` names its definition; `$` names from `_` partials are never in `Resolved::uses`); `_` placeholder scope — with L2 |
| M7 strings, `none`, `ok/err`, `?` | grammar already covers interpolation (built-in names updated); semantic tokens inside `{…}` — with L3; exercise 2 of chapter 12 |
| ~~A4 accumulators~~ | **done**: not in hover and signature help of the fn; `a=` is completed in own calls only (`enclosing_fns`) |
| ~~C2 methods~~ | **done**: hover, go to definition and signature help on methods of known types |
| ~~C1 types~~ | **done**: hover and go to definition on types and constructors, signature help for fields |
| M8/C0 lists, dicts, comprehensions | comprehension loop variables in scope; completion after `.` for records/dicts (later) |
| M9 diagnostics quality | multi-error recovery shows more errors at once in L1; did-you-mean → L4 quick fixes |
| M10 runtime type checks | types in hover and signature help |
| K05 | Complete constructors and display match coverage diagnostics when available. |
| K02, K04 | Outline entries for `def`, field completion and navigation to field definitions. |
| ~~S26 imports~~ (I3) | **done**: errors go to the file they are in; open files are re-checked when one changes, with unsaved texts (`EditorLoader`). Still open: workspace indexing and incremental recomputation (K10) |
| ~~S35 libraries~~ (L1) | **done**: hover and go to definition through `import term`, also into a library that is open but not saved |
| K08 | Show parameter hints and any effect information supplied by the target. |
| K09 | Format a selected range. |
| K11 | Navigate into standard library sources. |
| K12 | Offer run and debug code lenses when the host supplies test targets. |
