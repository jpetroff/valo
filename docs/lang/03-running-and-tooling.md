# 3. Running and tooling

## 3.1 Getting `valo`

Releases: `https://github.com/jpetroff/valo/releases` (Linux x86-64, macOS arm64). From source: `make install`, or `cargo build --release` → `target/release/valo`. In a browser or Node: `tooling/web`.

## 3.2 `valo FILE [ARGS]…`

Compiles FILE and its imports, then runs it. Flags go **before** the file; everything after it belongs to the program (`env::args()`).

| Flag | Effect |
|---|---|
| `--echo` | print the value of every top-level expression line (a calculator) |
| `--lib DIR` | search DIR for libraries; repeatable, first wins (§8.6) |
| `--deny net,proc` | run without parts of the library; a use is E0508 |
| `--dump tokens\|ast\|resolved\|bytecode` | print an intermediate form to stderr first |
| `--trace-exec` | print every executed instruction to stderr |
| `--events FILE` | play scripted keys and HTTP requests on a virtual clock (below) |
| `--no-cache` | do not use the compiled copy in `~/.cache/valo` |
| `--color auto\|always\|never` | colour of error messages |
| `--version`, `-v` | version, commit, and the parts this build has |

Unix scripts: first line `#!/usr/bin/env valo`, then `chmod +x`. A file named like a subcommand: `valo ./check`.

## 3.3 `valo check FILE`

Compiles only. Exit 0 and no output when fine, else up to 20 errors. **Run it after every edit.** With `--dump KIND` the form goes to stdout.
`--target browser|embedded` checks for another host; `--interface app=FILE.vla` declares application functions (§10.4).

```valo
let limit = 10
print(limt + 1)     # error[E0201]
```
```text
error[E0201]: undefined name `limt`
   ╭─[ main.vl:2:7 ]
   │ Help: did you mean `limit`?
```

## 3.4 `valo fmt`

`valo fmt FILE|DIR…` re-indents in place (2 spaces), trims trailing spaces and blank runs; it never moves tokens. `--check` lists files that would change (exit 1). `--stdin` filters. `--indent 2|4|tab`. Files with errors are left alone.

## 3.5 Exit codes, streams, environment

| Exit | Meaning |
|---|---|
| 0 | ran to its end |
| 1 | runtime error, failed `assert`, or `err` at the top level; `fmt --check`: would change |
| 2 | compile error |
| 64 | usage error, unreadable file |
| 130 | Ctrl+C in a loop over keys |
| n | `env::exit(n)`, 0–255 |

- `print` → stdout, buffered (written at about 8 KB, before reading input, and at the end). Errors and `io::eprint` → stderr.
- `VALO_PATH`: library folders, separated by `:`. `VALO_CACHE=off|DIR`. `NO_COLOR`: plain errors.

```valo
# A command line tool: valo main.vl [-v] FILE
import env
import io

let args = env::args()
let verbose = '-v' in args
let files = [a for a in args if not a->starts_with('-')]
if files == []:
  io::eprint('usage: main.vl [-v] FILE')
  print('no file')               # → no file
  env::exit(0)
else: ()
```

## 3.6 Testing without a terminal or network

`valo --events FILE prog.vl` replaces keys, window and network. Lines are `<ms> <event>`, in order of time:

```text
0 key a
50 key up
100 resize 80 24
0 request GET /path?q=1 [body]
10 socket /ws
20 message 1 hello
30 close 1
```

`message`/`close` name the number of the request that became the socket. A body starting with `{` or `[` is sent as JSON, one with `=` as a form. Answers print as `[http] …`. There is no unit test framework: write a `.vl` file of `assert`s, and run it.

## 3.7 Editor tools

All use the compiler of `valo check`. `valo-lsp` (any LSP editor): errors, hover, definition, signature help, keyword completion, format, inline values. `valo-dap`: breakpoints, stepping, variables, logpoints, hit counts; no stdin or terminal, and breakpoints in tasks do not stop. `tooling/vscode`: the extension. `tooling/prettier-plugin-valo`: Prettier through `valo fmt`. Install: [tooling/README](../../tooling/README.md).

## 3.8 `valo build` and `valo-vm`

`valo build tool.vl [-o OUT]` writes `tool.vlc`; `valo-vm tool.vlc [ARGS]` runs it without sources or compiler. Same version required; do not run `.vlc` files you do not trust.
