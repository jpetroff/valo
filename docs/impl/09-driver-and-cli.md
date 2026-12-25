# 9 Driver and command-line interface

**Abstract.** The `valo` binary is a thin driver over the
`valo_compiler` library: it parses arguments with `clap`, reads the main
file, invokes the pipeline, runs the VM on a dedicated large-stack thread
with the real host, renders errors and maps outcomes to distinct exit
codes. All substantive logic is in the library, shared with the language
server and debug adapter.

File: [`compiler/src/main.rs`](../../compiler/src/main.rs).

## 9.1 Synopsis

```text
valo [--lib DIR]… [--deny PARTS] [--echo] [--trace-exec] [--dump tokens|ast|resolved|bytecode] <file> [args]…
valo check <file> [--lib DIR]… [--deny PARTS] [--target native|browser|embedded] [--interface NAME=FILE]… [--dump tokens|ast|resolved|bytecode]
valo fmt   <file|dir>… [--check] [--indent 2|4|tab]     rewrite in place; dir = every .vl below it
valo fmt   --stdin [--check] [--indent 2|4|tab]         stdin → stdout
valo -h|--help | -v|--version                           version, build date (UTC), git branch and commit, capabilities
global: --color auto|always|never                       (default auto)
```

| Flag | Effect |
|------|--------|
| `--echo` | print the value of every top-level expression line (`ECHO` after each; not `let`/`fn`) |
| `--lib DIR` | library search folder for bare `import name`; repeatable, earlier first, before `VALO_PATH` (§4.7) |
| `--deny PARTS` | capabilities the program does without, separated by commas: `net,proc` (§7, *Capabilities*); E0508 where it uses one |
| `check --target T` | check for this `valo` (default), a web page, or an application that allows nothing |
| `check --interface NAME=FILE` | the program runs in a Rust application that offers module NAME, declared in FILE ([ch. 16](16-embedding.md)) |
| `--trace-exec` | one stderr line per executed instruction with the written register (§7.3) |
| `--dump tokens` | token list of the main file (§3) |
| `--dump ast` | S-expression AST of the main file, before desugaring (§4) |
| `--dump resolved` | slots and name uses of the whole program (§6.2) |
| `--dump bytecode` | disassembly of the whole program (§5.4); with `run --echo` includes `ECHO` |
| `fmt --check` | write nothing; list files that would change on stdout; exit 1 if any |
| `fmt --stdin` | format stdin to stdout; diagnostics name `<stdin>` |
| `fmt --indent 2\|4\|tab` | block indentation unit (default 2); other values are usage errors |
| `--color` | colour diagnostics; `auto` = stderr is a terminal and `NO_COLOR` unset |

Output routing: `check --dump` writes to stdout and runs nothing; `run
--dump` writes to stderr before running, so stdout carries only program
output.

Environment: `VALO_PATH` (library folders, `PATH` syntax, after `--lib`),
`NO_COLOR`. Variables read by programs (`env::get`, e.g. `term` reads
`NO_COLOR`, `FORCE_COLOR`, `TERM`) are a library concern
([`libs/README.md`](../../libs/README.md)).

## 9.2 Control flow

```mermaid
flowchart TD
    A["main: Cli::try_parse()"] -->|usage error| X64["exit 64 (help/version: 0)"]
    A --> T["spawn thread with VM_STACK_BYTES (64 MiB)"] --> CMD["command(cli)"]
    CMD -->|no subcommand| RUN["run"]
    RUN --> LD["load(path): read main file"] -->|unreadable| X64b["error: cannot read …; exit 64"]
    LD --> DMP["dump_text (optional) → stderr"]
    DMP --> CP["compile_program"] -->|"Err(diags)"| X2["render → stderr; exit 2"]
    CP --> VM["Vm::new(&mut StdHost, {trace_exec}).run"]
    VM --> FL["host.flush()"]
    FL -->|Ok| X0["exit 0"]
    FL -->|flush failed| X1a["error[R0501]; exit 1"]
    VM -->|"Err(e)"| X1["render_runtime → stderr; exit 1"]
    VM -->|"Err(R0802)"| XC["env::exit(code): flush; exit code"]
```

- `Cli::try_parse()` replaces `Cli::parse()` because clap's default usage
  exit code (2) is reserved for compile errors.
- `clap` derives the parser and `--help` text from `///` comments;
  `trace_exec` becomes `--trace-exec`; a `Vec` field makes `--lib`
  repeatable; `--color` is `global = true`.
- `args` (11.1) is `trailing_var_arg` + `allow_hyphen_values`: everything
  after the file goes to the program (`StdHost::with_program`, read by
  `env::args`/`env::script`); a flag of `valo FILE` right after the file is
  still the driver's, so `--` passes one through.
- `env::exit(code)` is the runtime error R0802 (`ErrorKind::Exit`); `run`
  treats it like a normal end (flush, then that exit code) and never
  prints it. Tasks are joined first, as for any end (`Vm::run`).
- The main file is read by the driver (unreadable → 64); imported files
  are read by the compiler (unreadable → E0501, exit 2).
- Program output is flushed before any error is printed.
- `fmt`: syntax errors → exit 2; unsupported option → 64; formatter
  self-check failure → 70.

## 9.3 Library API

```rust
pub fn parse_source(sm: &SourceMap) -> Result<ast::Program, Vec<Diagnostic>>;
pub fn compile_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader,
                       opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;
pub fn compile_modules(modules: &[Module], sm: &SourceMap, opts: CompileOptions)
    -> Result<Program, Vec<Diagnostic>>;
pub fn compile_source(sm: &SourceMap, opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;
pub fn check_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Checked;
pub struct CompileOptions { pub echo: bool }
```

## 9.4 valo build and valo-vm

```bash
valo build tool.vl          # writes tool.vlc
valo-vm tool.vlc one two    # env::args() is ['one', 'two']
```

`build` compiles as `check` does (`CompileArgs`, `with_loader`) and writes the
file format of [16.3](16-embedding.md) (`artifact::encode`) next to its place,
then renames it. `-o` names the file; the source is never overwritten.
`valo-vm` (`vm/src/bin/valo-vm.rs`) has no compiler: it decodes and verifies
the file and runs it on `StdHost`.

What both commands share is in `vm/src/runner.rs`: the thread with a big stack,
`finish` (flush, error, exit code) and `render_history` (the stack trace).
Without the source an error is one line and a place:

```text
error[R0102]: division by zero: 1 // 0
  at tool.vl:3:7
stack trace (most recent call first):
  0: <main> at tool.vl:3:7
```

A file runs only on a `valo-vm` of the same version, and only if that has the
capabilities the program needs. Library files are named in it by their path on
the machine that built it. `valo-vm` exits with 64 for a file it cannot use.

## 9.5 Compiled programs are kept

`valo FILE` keeps what it compiled (`compiler/src/cache.rs`) and compiles
again only after a change. A hit takes about a third of the time of a miss:

| Program | Without | Miss | Hit |
|---|---|---|---|
| `counter.vl` | 2.6 ms | 2.9 ms | 0.9 ms |
| `search.vl` | 2.9 ms | 3.2 ms | 1.0 ms |
| `chat.vl` | 4.6 ms | 5.1 ms | 1.3 ms |
| `rich.vl` | 9.1 ms | 9.7 ms | 2.7 ms |

(Whole runs, of which starting the process is 0.4 ms.)

The folder is `$XDG_CACHE_HOME/valo` or `~/.cache/valo`, `%LOCALAPPDATA%\valo`
on Windows, or `VALO_CACHE`. `VALO_CACHE=off` and `--no-cache` switch it off.
Deleting it is always safe.

- The **name** of an entry is a hash of the compiler (`build.rs` hashes its
  sources), the main file's name and path, the options, and the folders that are
  searched. A changed program replaces its entry.
- An entry lists its **inputs**: hashes of the files that were read, library
  files that did not exist, and where links led. `find` checks all of them;
  times of files do not count.
- A **damaged** entry fails its checksum. Whatever is wrong, the program is
  compiled again, silently.
- **Errors look the same**: the source map is made from the files just read.
- The VM **trusts** bytecode. The folder is made with mode 0700 and not used if
  it belongs to someone else or others can write to it.
- Above 64 MiB the oldest entries go.

`check`, `build` and programs with errors leave nothing there.

## 9.6 Change points

| Change | Location |
|--------|----------|
| new flag | field (with `///` doc) on the `Command` variant; pass through in `command` |
| new subcommand | `Command` variant + arm in `command` |
| `valo fmt` option | `Command::Fmt` → `fmt_options` → `format::FormatOptions` |
| another `--indent` value | `enum Indent`, `fmt_options`; `IndentUnit::is_supported` (`format.rs`) |
| new dump | `enum Dump` + arm in `dump_text` |
| what decides whether a kept program is used | `Job::entry`, `modules::Input` (`cache.rs`) |
| exit codes | `EXIT_COMPILE`, `EXIT_UNFORMATTED`, `EXIT_INTERNAL`; `EXIT_RUNTIME`, `EXIT_USAGE` in `vm/src/runner.rs` |
