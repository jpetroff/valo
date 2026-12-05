# prettier-plugin-valo

A [Prettier](https://prettier.io) 3 plugin for valo (`.vl` files). It does not
format anything itself: it runs `valo fmt --stdin`, the formatter of the valo
compiler, so Prettier, the `valo` CLI and the language server's *Format
Document* always give the same result. What `valo fmt` changes (indentation,
blank lines, trailing spaces; never line breaks, strings or comments) is
described in `compiler/src/format.rs` and in
[docs/impl/12-editor-tooling.md](../../docs/impl/12-editor-tooling.md) §12.6.

You only need this plugin to format valo **through Prettier** (one tool for a
repository with other languages, `prettier --check` in CI, the Prettier VS Code
extension). The valo VS Code extension formats `.vl` files on its own.

## Requirements

- `valo` on `PATH` (`cargo install --path compiler` in the valo repository),
  or its path in the option `valoPath` or the environment variable `VALO_BIN`;
- Prettier 3 and Node.js 18 or newer.

## Install

The plugin is not on npm; install it from a valo checkout into your project:

```bash
npm install --save-dev prettier /path/to/valo/tooling/prettier-plugin-valo
```

and name it in the Prettier configuration (`.prettierrc`):

```json
{ "plugins": ["prettier-plugin-valo"] }
```

(Without installing, `"plugins": ["/path/to/valo/tooling/prettier-plugin-valo/index.mjs"]`
works too: Prettier loads a plugin from a path.)

## Use

```bash
npx prettier --write "**/*.vl"     # format in place
npx prettier --check "**/*.vl"     # list unformatted files, exit 1
```

### VS Code with the Prettier extension (`esbenp.prettier-vscode`)

The Prettier extension uses the project's own `prettier` from `node_modules`
and the plugins of its configuration. In the workspace settings
(`.vscode/settings.json`):

```jsonc
{
  // Format .vl files with Prettier, not with the valo extension's language server.
  "[valo]": {
    "editor.defaultFormatter": "esbenp.prettier-vscode",
    "editor.formatOnSave": true
  },
  // Usually not needed (the plugin declares the language id `valo`); needed
  // when the valo extension is not installed and .vl files have no language.
  "prettier.documentSelectors": ["**/*.vl"]
}
```

If formatting fails, the **Prettier** output channel shows why (e.g. `valo`
not found: VS Code's `PATH` is that of the shell it was started from; set
`valoPath` to an absolute path).

## Options

| Option | Default | Meaning |
|--------|---------|---------|
| `valoPath` | `""` | the `valo` executable; empty = `$VALO_BIN`, else `valo` from `PATH` |
| `tabWidth`, `useTabs` | `2`, `false` | one level of indentation, passed on as `valo fmt --indent`: `tabWidth` 2 (nothing passed) or 4 (`--indent 4`); `useTabs: true` gives tabs (`--indent tab`) whatever the `tabWidth`. Any other `tabWidth` is refused with a message — `valo fmt` offers 2, 4 and tabs only. Prettier also reads `.editorconfig` (`indent_style`, `indent_size`). In a repository whose other files use, say, 8, add `"overrides": [{ "files": "*.vl", "options": { "tabWidth": 2 } }]` |
| `endOfLine` | `"lf"` | Prettier converts the line breaks of the result |
| `printWidth` | — | ignored: `valo fmt` never re-wraps lines |

A file with errors is not formatted; Prettier shows the first valo error and
its place.

## How it works

`index.mjs` exports what a Prettier plugin consists of:

| Export | Here |
|--------|------|
| `languages` | `Valo`: extension `.vl`, parser `valo`, VS Code language id `valo` |
| `parsers.valo` | `parse(text, options)` (async, allowed since Prettier 3) runs `valo fmt --stdin --color never` and returns one node `{ type: 'valo-text', text, start, end }`; `astFormat: 'valo-text'` |
| `printers['valo-text']` | `print` returns the node's `text` |
| `options` | `valoPath` |
| `fmtArgs`, `INDENTS` | Prettier options → `valo fmt` arguments; the `--indent` values |

## Test

```bash
cargo build                          # target/debug/valo, used by the tests
cd tooling/prettier-plugin-valo && npm install && npm test
```
