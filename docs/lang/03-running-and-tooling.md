# 3. Running and compiling

This chapter is about the `valo` command and the tools around it: running and
checking programs, formatting them, the environment variables that matter, and
editor support (VS Code, the language server, the debugger, Prettier). How the
driver is built is in [chapter 9 of the implementation docs](../impl/09-driver-and-cli.md).

## Contents

1. [Getting `valo`](#31-getting-valo)
2. [`valo FILE`](#32-valo-file)
3. [`valo check`](#33-valo-check)
4. [`valo fmt`](#34-valo-fmt)
5. [Exit codes, input and output](#35-exit-codes-input-and-output)
6. [Editor support](#36-editor-support)
7. [What does not exist yet](#37-what-does-not-exist-yet)

---

## 3.1 Getting `valo`

Prebuilt `valo` binaries for Linux (x86-64) and macOS (Apple silicon) are on the
[releases page](https://github.com/jpetroff/valo/releases): unpack the archive
and put `valo` on your `PATH`.

```bash
curl -L https://github.com/jpetroff/valo/releases/latest/download/valo-linux-x64.tar.gz | tar xz
./valo --version
```

`valo -v` (or `--version`) prints the version, when the binary was built (UTC),
and the git branch and commit it was built from.

valo is also built from source with a Rust toolchain:

```bash
cargo build                        # → target/debug/valo (also valo-lsp, valo-dap)
cargo build --release              # → target/release/valo, much faster programs
cargo install --path compiler      # → ~/.cargo/bin/valo
make install                       # valo, valo-vm, valo-lsp and valo-dap into ~/.cargo/bin
```

Without installing anything, `cargo run -q --bin valo -- demo.vl` runs a
program from inside the checkout. `make help` lists the other targets.

| Binary | What it is |
|--------|------------|
| `valo` | the compiler and runner: `valo FILE`, `check`, `fmt`, `build` |
| `valo-lsp` | the language server, for editors ([§3.6](#36-editor-support)) |
| `valo-dap` | the debug adapter, for editors |
| `valo-vm` | a placeholder for running precompiled files; it only prints a message |

valo also runs in a web page or under Node: `tooling/web` builds the compiler
and the VM to WebAssembly with a JavaScript `run(source, options)`; see
`tooling/web/README.md` and [§9.11](09-standard-library.md#911-js-and-dom-in-a-browser).
`cargo build -p valo-compiler --target wasm32-wasip1` builds the `valo` CLI for
WASI runtimes.

---

## 3.2 `valo FILE`

```text
valo [--lib DIR]… [--echo] [--dump tokens|ast|resolved|bytecode] [--trace-exec] <FILE> [ARGS]…
```

`valo FILE` compiles a `.vl` file and the files it imports, and runs it. Nothing is
written to disk: the program is compiled to bytecode in memory every time, which
takes a few milliseconds.

A file that starts with `#!/usr/bin/env valo` runs directly once it is executable
(`chmod +x tool.vl`, then `./tool.vl`).

The first word after the flags is a subcommand when it names one (`check`, `fmt`,
`build`, `help`); to run a file with such a name, give its path: `valo ./check`.
Everything after the file belongs to the program, flags included: `valo tool.vl
--echo` passes `--echo` to `tool.vl`. A `--` right after the file is dropped.

| Flag | Effect |
|------|--------|
| `--lib DIR` | search this folder for libraries (`import term`); may be repeated, the first one given wins ([§8.6](08-modules-and-libraries.md#86-libraries-and-the-search-path)) |
| `--echo` | print the value of every top-level expression line (not of `let`, `fn` or `def` lines) |
| `--dump KIND` | print an intermediate form to **stderr** before running: `tokens`, `ast`, `resolved` (what each name refers to) or `bytecode` |
| `--trace-exec` | print every executed bytecode instruction to stderr |
| `--color auto\|always\|never` | colour error messages (any command); `auto` colours when stderr is a terminal and `NO_COLOR` is not set |

`--echo` turns a file into a quick calculator:

```valo --echo
let r = 2.0
3.0 * r * r
'area of r = {r}'
```
```text
12.0
area of r = 2.0
```

Everything after the file belongs to the program: `env::args()`
([§9.8](09-standard-library.md#98-env-and-tty)) returns it as a list of strs.
The flags above go before the file. When the program's first argument looks like
one of them, put `--` before it: `valo tool.vl -- --echo` gives the program
`['--echo']`.

```valo
# tool.vl, run as: valo tool.vl report.txt -v
import env

let args = env::args()                  # ['report.txt', '-v']
let verbose = '-v' in args
print('{env::script()}: {len(args)} arguments, verbose={verbose}')
if args == []:
    print('usage: valo tool.vl FILE [-v]')
    env::exit(64)
else: ()
```

`env::exit(code)` ends a program with an exit code of its own (0 to 255) instead
of those below.

---

## 3.3 `valo check`

```text
valo check <FILE> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]
```

`valo check` compiles a file and its imports and reports every compile-time error
without running anything. It prints nothing and exits with 0 when the program is
fine. With `--dump`, the intermediate form goes to **stdout**:

```text
$ valo check --dump ast sum.vl
(let x (+ 1 2))
(expr (call print x))
```

The compiler recovers after an error at the end of the line, so one run reports up
to 20 errors. A compile error looks like this:

```valo
let limit = 10
print(limt + 1)
```
```text
error[E0201]: undefined name `limt`
   ╭─[ main.vl:2:7 ]
   │
 2 │ print(limt + 1)
   │       ──┬─  
   │         ╰─── not found in this scope
   │ 
   │ Help: did you mean `limit`?
───╯
```

Every error has a stable code: `E…` for compile time, `R…` for run time. The
[appendix](appendix-a-error-codes.md) lists them all.

---

## 3.4 `valo fmt`

```text
valo fmt <FILE|DIR>… [--check] [--indent 2|4|tab]
valo fmt --stdin [--indent 2|4|tab]
```

The formatter re-indents a file (2 spaces per level by default, or 4 spaces, or a
tab), removes trailing spaces and collapses runs of blank lines. It does not move
tokens: comments, strings, line breaks and the spaces inside a line stay as you
wrote them. A file with errors is left alone.

| Form | Effect |
|------|--------|
| `valo fmt main.vl src/` | rewrite files in place; a folder means every `.vl` file below it |
| `valo fmt --check .` | change nothing; list the files that would change and exit with 1 |
| `valo fmt --stdin < a.vl` | read standard input, write the result to standard output (for editors) |
| `--indent 2`, `4`, `tab` | one level of indentation. With `tab`, lines inside brackets align with spaces after the tabs |

Before and after `valo fmt --indent 2`:

```text
fn f(x: int) -> int            fn f(x: int) -> int
        if x > 0:                if x > 0:
                x                  x
        else: 0                  else: 0
```

---

## 3.5 Exit codes, input and output

| Exit code | Meaning |
|-----------|---------|
| 0 | the program ran to its end |
| 1 | a runtime error, a failed `assert`, or an `err` that reached the top level; `valo fmt --check`: files would change |
| 2 | a compile error |
| 64 | a usage error: unknown flag, a file that cannot be read, `valo build` |

- `print` writes to **standard output**. Error messages go to **standard error**,
  so `valo x.vl > out.txt` keeps them on the screen.
- Output is collected and written in pieces of about 8 KB, when a line or a key is
  read, and when the program ends. A message printed before a long computation
  therefore appears only after it. A program has no way to write to standard error
  except `fs::write('/dev/stderr', text)`.
- Standard input is read line by line with `io::read_line()`
  ([§9.7](09-standard-library.md#97-io-and-fs)).

| Environment variable | Used by | Meaning |
|----------------------|---------|---------|
| `VALO_PATH` | `valo`, `valo-lsp`, `valo-dap` | folders with libraries, separated by `:` (`;` on Windows), searched after those of `--lib` ([§8.6](08-modules-and-libraries.md#86-libraries-and-the-search-path)) |
| `NO_COLOR` | `valo` | when set, error messages have no colour (with `--color auto`) |
| `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR_FORCE`, `TERM`, `COLORTERM`, `LANG`, `LC_ALL`, `LC_CTYPE`, `COLUMNS`, `LINES` | the library `term` | what the program's terminal supports ([libs/README.md](../../libs/README.md#what-is-supported)) |

---

## 3.6 Editor support

The tools live in [`tooling/`](../../tooling/README.md); its README has the
installation steps. All of them use the same compiler, so they report the same
errors as `valo check`.

| Tool | What you get |
|------|--------------|
| **VS Code extension** (`tooling/vscode`) | syntax highlighting, comment toggling, bracket matching, indentation on Enter, folding; it starts the language server and the debugger. ▷ buttons in the editor title run (Ctrl+F5) or debug (F5) the current file |
| **Language server** `valo-lsp` | errors as you type; hover with the signature and the `##` documentation of functions, types, fields, methods and built-ins (also which special method a `len(t)` calls); go to definition, also into other files; signature help; completion of keyword arguments; Format Document. It works with any LSP editor (Neovim, Helix, Zed, …) |
| **Debugger** `valo-dap` | line breakpoints, stepping (over, into, out), the call stack, parameters, locals and globals in the Variables view and on hover, stopping at runtime errors and failed assertions. A program under the debugger has no terminal and no standard input. Any DAP editor can use it |
| **Prettier plugin** (`tooling/prettier-plugin-valo`) | `prettier --write` formats `.vl` files by running `valo fmt --stdin`; `tabWidth` 2 or 4 and `useTabs` map to `--indent` |

Settings of the VS Code extension:

| Setting | Default | Meaning |
|---------|---------|---------|
| `valo.server.path` | `""` | path to `valo-lsp`; empty: `target/debug/valo-lsp` of an open checkout, else `PATH` |
| `valo.debugger.path` | `""` | path to `valo-dap`, found the same way |
| `valo.trace.server` | `"off"` | log the LSP messages (`messages`, `verbose`) |
| `valo.trace.debugger` | `false` | log the DAP messages |

The language server and the debugger find libraries as `valo check` does, but take
`VALO_PATH` from their own environment and have no `--lib`. How they work:
[chapters 12 and 13 of the implementation docs](../impl/12-editor-tooling.md).

---

## 3.7 What does not exist yet

- **`valo build`** and **`valo-vm`**: compiling to a bytecode file (`.vlc`) and running
  it without the compiler is planned; today `valo build` exits with 64.
- **A REPL**: there is no interactive prompt. `valo --echo` on a scratch file is the
  closest thing.
- `valo test` and test files ([§1.12](01-core-syntax.md#112-reserved-syntax)).
- **Conditional breakpoints**, logpoints and standard input in the debugger.
