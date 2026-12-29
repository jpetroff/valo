# valo tooling

Developer tools around the language: editor support and a debugger. How they
work is explained in [docs/impl/12-editor-tooling.md](../docs/impl/12-editor-tooling.md)
(highlighting, language server) and [docs/impl/13-debugger.md](../docs/impl/13-debugger.md)
(debugger).

```text
tooling/
├── lsp/      valo-lsp: language server (Rust, workspace member). Editor-neutral:
│             VS Code, Neovim, Helix, Zed… Roadmap: lsp/README.md
├── dap/      valo-dap: debug adapter (Rust, workspace member). Debug Adapter
│             Protocol, editor-neutral. Roadmap D0–D7: dap/README.md
├── web/      valo-web: the compiler and VM as WebAssembly for a web page or
│             Node, with JavaScript glue (Rust, workspace member): web/README.md
├── docs-eval/ tasks that measure whether a model can write valo from
│             docs/lang alone: docs-eval/README.md
├── vscode/   VS Code extension: syntax highlighting, editing rules, the
│             client that starts valo-lsp, and the debugger that starts valo-dap
└── prettier-plugin-valo/
              Prettier 3 plugin: formats .vl files by running `valo fmt --stdin`
```

| Tool | What | Formats `.vl` files how |
|------|------|-------------------------|
| `valo fmt` (compiler/src/format.rs) | the formatter | CLI: `valo fmt FILE|DIR…`, `--check`, `--stdin` |
| `valo-lsp` | language server | `textDocument/formatting` → Format Document in any LSP editor |
| `vscode/` | VS Code extension | Format Document / format on save, through `valo-lsp` |
| `prettier-plugin-valo/` | Prettier plugin | `prettier --write`, or the Prettier VS Code extension |

## Requirements

- Rust toolchain (as for the rest of the workspace).
- Node.js with npm, only for the VS Code extension (`brew install node`).

## Build and test the language server and debug adapter

```bash
cargo build -p valo-lsp -p valo-dap   # → target/debug/valo-lsp, target/debug/valo-dap
cargo test -p valo-lsp -p valo-dap
```

## Install in VS Code

### 1. Put the server and the debug adapter on PATH

```bash
cargo install --path tooling/lsp
```

```bash
cargo install --path tooling/dap
```

This builds release binaries into `~/.cargo/bin/valo-lsp` and
`~/.cargo/bin/valo-dap`. Repeat after changing the compiler, VM or tools.
(Inside a valo checkout the extension prefers `target/debug/valo-lsp` and
`target/debug/valo-dap` when they exist, so during development a plain
`cargo build` plus **Valo: Restart Language Server** is enough; the debug
adapter is started fresh for every debug session.)

### 2. Install the extension

Package it as a `.vsix` file and install that:

```bash
cd tooling/vscode && npm install && npm run package
```

```bash
code --install-extension tooling/vscode/valo-0.1.0.vsix
```

(or Extensions view → `…` menu → **Install from VSIX…**). With VS Code
Remote-SSH, install it in the remote window: extensions with a language
server run on the remote machine, next to `valo-lsp`.

Then **Developer: Reload Window** and open a `.vl` file.

### Development loop (no packaging)

- Open `tooling/vscode` in VS Code and press **F5**: a second window, the
  *Extension Development Host*, opens the valo repository with the extension
  loaded from source. Edit the grammar or `extension.js`, then reload that
  window (Ctrl+R).
- Or link the folder into the extensions directory once and reload:

  ```bash
  ln -s "$PWD/tooling/vscode" ~/.vscode-server/extensions/valo-lang.valo-0.1.0
  ```

  (`~/.vscode/extensions/` for a local, non-remote VS Code.)

### Checking that it works

- Bottom-right status bar shows **Valo** as the language of a `.vl` file.
- **Developer: Inspect Editor Tokens and Scopes** shows `source.valo` scopes.
- Type `3 *` on a line: a red squiggle with `E0101` appears. Fix it and it
  disappears.
- Output panel → **Valo Language Server** shows the server log. Set
  `"valo.trace.server": "verbose"` to see every LSP message.

## Formatting

One formatter, `valo fmt` (`compiler/src/format.rs`), reached three ways; all
give the same result. It re-indents (2 spaces per level by default; 4
spaces or tabs on request), collapses blank
lines and removes trailing spaces; comments, strings and line breaks stay as
written, and a file with errors is left alone. Design and the reasons for it:
[docs/impl/12-editor-tooling.md](../docs/impl/12-editor-tooling.md) §12.6.

```bash
valo fmt src/ main.vl          # rewrite files in place (a folder: every .vl below it)
valo fmt --check .             # list files that would change; exit 1 if any
valo fmt --stdin < a.vl        # stdin → stdout (editors, Prettier)
valo fmt --indent tab main.vl  # indent with tabs (or --indent 4; default 2)
```

Which unit each route uses: the CLI its `--indent` flag; VS Code and other
LSP editors their indentation setting (2 or 4 spaces, or tabs; any other
tab size → 2 spaces); Prettier its `tabWidth`/`useTabs` (other widths are
refused). The valo VS Code extension makes 2 spaces the default for `.vl`
and keeps VS Code's indentation detection, so a file indented with tabs or 4
spaces keeps them (details: [vscode/README.md](vscode/README.md)).

- **VS Code, built in:** Format Document (Shift+Alt+F) in a `.vl` file; the
  valo extension is the default formatter for `[valo]`. Format on save:
  `"[valo]": { "editor.formatOnSave": true }`. Needs `valo-lsp` (step 1 below).
- **VS Code with Prettier:** install `prettier` and the plugin in the project
  (`npm install -D prettier ./tooling/prettier-plugin-valo`), add
  `{ "plugins": ["prettier-plugin-valo"] }` to `.prettierrc`, and set
  `"[valo]": { "editor.defaultFormatter": "esbenp.prettier-vscode" }` and
  `"prettier.documentSelectors": ["**/*.vl"]`. Needs `valo` on `PATH`
  (`cargo install --path compiler`). See
  [prettier-plugin-valo/README.md](prettier-plugin-valo/README.md).
- **Other editors:** any LSP client's format command (Helix `:format`, Neovim
  `vim.lsp.buf.format()`), or run `valo fmt --stdin` as an external formatter.

## Debugger

`valo-dap` runs a `.vl` file under VS Code's debugger. Steps **D0–D4** are
done: `print` output, compile errors and runtime errors in the Debug
Console; line breakpoints, the call stack, continue, pause, stop, stop on
entry, step over / into / out, and the Variables view (locals, parameters,
globals; hover a name to see its value), and stopping at runtime errors
and failed asserts. Conditional breakpoints and logpoints come in step D5
([dap/README.md](dap/README.md)).

- **Quick start:** open a `.vl` file and press **F5**, or use the ▷ buttons
  in the editor title (*Valo: Run File* = Ctrl+F5 without debugging,
  *Valo: Debug File*). No `launch.json` is needed.
- **launch.json** (Run and Debug view → *create a launch.json file* →
  *Valo*), for a fixed entry file:

  ```jsonc
  {
    "version": "0.2.0",
    "configurations": [
      { "type": "valo", "request": "launch", "name": "Debug main", "program": "${workspaceFolder}/main.vl" }
    ]
  }
  ```

  | Attribute | Meaning |
  |-----------|---------|
  | `program` | the `.vl` file to run (required; `${file}` = the active editor) |
  | `stopOnEntry` | pause before the first line runs |

- **Checking that it works:** click the gutter left of a line number to set
  a breakpoint (a red dot), press F5: the line is highlighted and **Call
  Stack** lists the active calls, innermost first. Continue (F5), Pause
  (F6) and Stop (Shift+F5) work. A breakpoint on a blank line jumps to the
  next line with code; one after the last line stays grey (hover it for the
  reason). Step Over (F10), Step Into (F11) and Step Out (Shift+F11) move
  one line at a time; stepping over a tail call enters the callee, because
  the tail call replaced the caller's frame. While stopped, the
  **Variables** view lists the frame's parameters and `let`s (*Locals*) and
  the top-level bindings (*Globals*); click another frame in the Call Stack
  to see its variables, or hover a name in the editor. With *Runtime
  errors* or *Failed assertions* ticked under **Breakpoints**, the program
  stops on the line that fails, with the error shown under it and all
  frames and values still there; Continue then ends it with the error. A program with a
  compile error fails to launch with a dialog, and
  the error text is in the Debug Console. *Run Without Debugging* (Ctrl+F5)
  ignores breakpoints.
- **Libraries and the terminal:** `import term` is found in `libs/` and in the folders of
  `VALO_PATH`, as `valo-dap` finds it in its own environment. There is no `--lib`. A
  program has no terminal and no input, so prompts end with `err('input ended')`.
- **Troubleshooting:** *Couldn't spawn debug adapter* → `valo-dap` was not
  found: install it (step 1) or set `valo.debugger.path`. To see the
  protocol, set `"valo.trace.debugger": true` and open Output →
  **Valo Debug Adapter**.
- **Other editors:** any DAP client can start `valo-dap` (stdio, no
  arguments) with launch arguments `{ "program": "/path/file.vl" }`. For
  example, Neovim with nvim-dap:

  ```lua
  local dap = require('dap')
  dap.adapters.valo = { type = 'executable', command = 'valo-dap' }
  dap.configurations.valo = {
    { type = 'valo', request = 'launch', name = 'Debug file', program = '${file}' },
  }
  ```

## Settings

| Setting | Default | Meaning |
|---------|---------|---------|
| `valo.server.path` | `""` | path to `valo-lsp`; empty = `target/debug/valo-lsp` of an open checkout, else `PATH` |
| `valo.trace.server` | `"off"` | log LSP traffic (`messages`, `verbose`) |
| `valo.debugger.path` | `""` | path to `valo-dap`; empty = `target/debug/valo-dap` of an open checkout, else `PATH` |
| `valo.trace.debugger` | `false` | log DAP traffic to the **Valo Debug Adapter** output channel |

## Libraries

`valo-lsp` looks for `import term` as `valo check` does: `VALO_PATH`, then `libs/` next to
the file and in the folders above. It has no `--lib`, and takes `VALO_PATH` from its own
environment: that of the editor, or with Remote-SSH of the server it runs on.

## Other editors

`valo-lsp` speaks plain LSP over stdio. For example, Helix
(`~/.config/helix/languages.toml`):

```toml
[language-server.valo-lsp]
command = "valo-lsp"

[[language]]
name = "valo"
scope = "source.valo"
file-types = ["vl"]
comment-token = "#"
indent = { tab-width = 2, unit = "  " }
language-servers = ["valo-lsp"]
```
