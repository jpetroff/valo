# valo

valo is a functional, indentation-based scripting language. Source is compiled
to bytecode and executed by a register-based virtual machine; Lua 5.x is the
guiding model for the VM and runtime.

Save programs as `.vl` files. Run one with `valo FILE`, check it with `valo check FILE`, or format it with `valo fmt FILE`.

## Workspace layout

```text
valo/                      Cargo workspace
├── compiler/  valo-compiler   lexer, parser, resolver, codegen
│   └── bin: valo              CLI for running, checking and formatting source
│        │
│        │ depends on (bytecode types)
│        ▼
├── vm/        valo-vm         bytecode format, values, interpreter
├── embed/     valo-embed      valo programs inside Rust applications
├── libs/                      extension libraries in valo: colours, tables, prompts (see libs/README.md)
├── examples/                  programs to try
├── docs/                      reference for language models and contributors: the language, the implementation
├── web/                       the site: the Valo book for people, how it is built, a playground
└── tooling/                   developer tools (see tooling/README.md)
    ├── lsp/   valo-lsp        language server: errors as you type in any LSP editor
    ├── dap/   valo-dap        debug adapter: run/debug .vl files from VS Code (DAP)
    └── vscode/                VS Code extension: highlighting, LSP client, debugger
```

`valo-compiler` depends on `valo-vm` for the bytecode format. The VM can be built independently.

## What works today

- Write functions with typed parameters, closures, partial application, pipelines and checked tail recursion.
- Work with immutable lists, dictionaries, records and classes. Use `match` for patterns and `ok`/`err` with `?` for error handling.
- Import modules, process text and JSON, read files, run commands, and start tasks on worker VMs.
- Use `with` loops to respond to keys, timers and HTTP requests.

## Try it

```sh
printf 'fn fact(n: int) -> int\n    if n <= 1: 1\n    else: n * fact(n - 1)\n\n20 |> fact |> print\n' > demo.vl
cargo run -q --bin valo -- demo.vl                     # 2432902008176640000
cargo run -q --bin valo -- check demo.vl --dump bytecode
cargo run -q --bin valo -- examples/rich.vl            # colours, tables and prompts
```

## Documentation

[libs/README.md](libs/README.md) is the guide to the extension libraries `term` (colours),
`layout` (boxes, tables, columns) and `prompt` (choosing from a list).

To learn Valo, read the book in [`web/`](web/README.md) (`cd web && npm run dev`). `docs/` holds
compact references, made for language models and for people who change the code: the
language and how this compiler and VM are built. Start at [docs/README.md](docs/README.md).
Every source file opens with a guide comment (what it does, where to change things, Rust features used).

## Download

Prebuilt `valo` binaries for Linux x86-64 and macOS on Apple silicon are on the
[releases page](https://github.com/jpetroff/valo/releases). `valo --version`
shows the version, build date, branch and commit. Releases are built by
[.github/workflows/release.yml](.github/workflows/release.yml) when a `v*` tag is pushed.

## Building and testing

```sh
cargo build --workspace                # debug build
cargo build --workspace --release      # small, stripped binaries in target/release/
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --check
```

## Crates

- `valo-compiler` (`compiler/`): turns `.vl` source into bytecode, and provides the `valo` CLI.
- `valo-vm` (`vm/`) owns the bytecode format and runtime
  (uses `indexmap` for dicts, `serde` and `serde_json` for the std module `json`,
  `regex`, and for the std module `tty` `rustix`, `signal-hook` (Unix) and `unicode-width`).
- `valo-embed` (`embed/`): runs compiled programs inside a Rust application
  ([guide](embed/README.md), [language side](docs/lang/10-rust-embedding.md)).
- `valo-lsp` (`tooling/lsp/`): language server built on `valo-compiler`
  (uses `lsp-server`, `lsp-types`, `serde_json`).
- `valo-dap` (`tooling/dap/`): debug adapter built on `valo-compiler` and
  `valo-vm` (uses `serde_json`; the protocol framing is hand-written).

## Editor support

`tooling/` holds a VS Code extension (syntax highlighting, indentation), the
`valo-lsp` language server (compile errors as you type) and the `valo-dap`
debug adapter (F5 runs a `.vl` file under the debugger, with breakpoints,
the call stack, stepping, variables, and stopping at runtime errors). Install steps: [tooling/README.md](tooling/README.md); how
they work: [docs/impl/12-editor-tooling.md](docs/impl/12-editor-tooling.md) and
[docs/impl/13-debugger.md](docs/impl/13-debugger.md).

## Roadmap

The [active backlog](notes/phase-8-backlog.md) groups planned work.

- [Performance work](docs/impl/11-roadmap.md#112-planned-work) targets collection costs, bytecode size, native callbacks and startup time.
- [Editor support](tooling/lsp/README.md) includes safe rename, completion, quick fixes and workspace indexing.
- [Debugging](tooling/dap/README.md) includes expression evaluation, conditional breakpoints, terminal input and worker inspection.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
