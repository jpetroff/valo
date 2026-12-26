# Valo for VS Code

Language support for [valo](https://github.com/jpetroff/valo), a functional,
indentation-based scripting language (`.vl` files).

- Syntax highlighting, including string interpolation, regex and commands `$(…)` / `$&(…)`
- Comment toggling (`#`), bracket matching and auto-closing
- Indentation after `:`, `=>`, `~>`, `=`, `as` and after a `fn` header line; folding by indentation
- Errors as you type, from the real compiler, via the `valo-lsp` language server
- **Format Document** (and format on save) with `valo fmt`, via the language server
- Run and debug `.vl` files (F5, or ▷ in the editor title) via the `valo-dap`
  debug adapter: breakpoints, call stack, stepping, variables, hover,
  stopping at runtime errors, pause, stop; output in the Debug Console (`tooling/dap/README.md`)
- While debugging: values at the end of each line (setting `debug.inlineValues`),
  hit counts (`5`, `>= 5`, `% 5`) and logpoints (`n = {n}`), what a function
  captured and a link to where it is defined, the source of standard modules

The language server and debug adapter must be installed separately:

```bash
cargo install --path tooling/lsp
cargo install --path tooling/dap
```

Settings: `valo.server.path` (path to `valo-lsp`), `valo.trace.server`
(detail of the LSP trace, logged while the output channel's log level is
Trace), `valo.debugger.path` (path to `valo-dap`),
`valo.trace.debugger` (log DAP traffic). Commands: **Valo: Restart Language
Server**, **Valo: Run File**, **Valo: Debug File**.

## Formatting

**Format Document** (Shift+Alt+F) re-indents a `.vl` file, collapses blank
lines and removes trailing spaces, exactly like `valo fmt` (comments, strings
and line breaks stay as written). A file with errors is left alone.

The indentation is the editor's (status bar: *Spaces: 2*, *Tab Size: 4*…):
two or four spaces per level, or one tab per level when the editor indents
with tabs (lines inside brackets then align with spaces after the tabs).
Any other tab size formats with two spaces. The extension makes two spaces
the default for valo (`editor.tabSize: 2`, `editor.insertSpaces: true`) and
keeps VS Code's `editor.detectIndentation`, so:

| the file is indented with…       | Format Document gives |
|----------------------------------|-----------------------|
| nothing yet (a new file), 2 spaces | 2 spaces            |
| 4 spaces                         | 4 spaces (detected)   |
| tabs                             | tabs (detected)       |

To convert a file, pick **Indent Using Spaces/Tabs** from the status bar (or
the command palette) and then run Format Document. To always format with
two spaces, whatever a file uses, set
`"[valo]": { "editor.detectIndentation": false }`. A valo file indents its
blocks with spaces or with tabs, never both (error E0006).

To format on every save:

```jsonc
// settings.json
"[valo]": { "editor.formatOnSave": true }
```

The extension is the default formatter for valo. To use Prettier instead (with
`tooling/prettier-plugin-valo`, which runs the same `valo fmt`), install
Prettier and the plugin in the project, add `{ "plugins": ["prettier-plugin-valo"] }`
to `.prettierrc`, and set:

```jsonc
"[valo]": { "editor.defaultFormatter": "esbenp.prettier-vscode" },
"prettier.documentSelectors": ["**/*.vl"]
```

Details: `tooling/prettier-plugin-valo/README.md`.

Build and install instructions: `tooling/README.md` in the valo repository.
