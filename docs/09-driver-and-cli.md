# Chapter 9 — The Driver and the CLI

## 9.1 Theory: the compiler driver

The **driver** is the program the user runs. It does not compile anything
itself; it reads arguments and files, calls the stages in order, chooses what
to print, and turns the outcome into an exit status. (`gcc` and `rustc` are
drivers around many internal stages.)

## 9.2 valo's commands

File: [`compiler/src/main.rs`](../compiler/src/main.rs), binary `valo`.

```text
valo run   <file> [--lib DIR]… [--echo] [--trace-exec] [--dump tokens|ast|resolved|bytecode]
valo check <file> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]
valo fmt   <file|dir>… [--check] [--indent 2|4|tab]   rewrite in place; a folder: every .vl below it
valo fmt   --stdin [--check] [--indent 2|4|tab]       stdin → stdout (editors, Prettier)
valo build <file> [-o out]           not implemented yet (bytecode files, M11)
valo --help | --version
every command: [--color auto|always|never]
```

| Flag | Effect |
|------|--------|
| `--echo` | print the value of every top-level expression line, not `let` or `fn` lines (debugging aid; programs use `print`) |
| `--lib DIR` | search this folder for libraries (`import term`); may be repeated, the first one wins |
| `--trace-exec` | trace every executed instruction to stderr (chapter 7) |
| `--dump tokens` | token list (chapter 3) |
| `--dump ast` | syntax tree as S-expressions (chapter 4) |
| `--dump resolved` | name resolution: global and local slots, and the slot each name use refers to (chapter 6) |
| `--dump bytecode` | disassembly (chapter 5) |
| `fmt --check` | change nothing; list the files that would change (stdout) and exit with 1 |
| `fmt --stdin` | format stdin to stdout; errors name the file `<stdin>` (chapter 12, §12.6) |
| `fmt --indent 2\|4\|tab` | one level of block indentation: 2 spaces (default), 4 spaces, or a tab (lines in brackets then align with spaces after the tabs). The file's old indentation does not matter, so this also converts a file. Another value is a usage error (exit 64) |
| `--color auto\|always\|never` | colour error messages; `auto` (default) colours when stderr is a terminal and `NO_COLOR` is unset (chapter 8) |

With `check`, dumps go to stdout and nothing runs. With `run`, dumps go to
**stderr** before running, so stdout contains only the program's own output.

Environment variables: `VALO_PATH` is a list of folders with libraries, like `PATH`,
searched after those of `--lib` (chapter 4, *Modules*); `NO_COLOR` see `--color`.
What a program itself asks for with `env::get` is its own affair: the library `term` looks
at `NO_COLOR`, `FORCE_COLOR`, `TERM` and others ([`libs/README.md`](../libs/README.md)).

Without installing anything:

```bash
cargo run -q --bin valo -- run demo.vl --echo
```

or build once and call the binary directly: `target/debug/valo run demo.vl`.

## 9.3 How it works

Arguments are declared as Rust types; the `clap` crate generates the parser,
`--help` text (from the `///` comments) and error messages:

```rust
#[derive(Parser)]
struct Cli { #[command(subcommand)] command: Command }

#[derive(Subcommand)]
enum Command {
    Run { file: PathBuf, #[arg(long)] echo: bool, #[arg(long)] trace_exec: bool,
          #[arg(long, value_name = "DIR")] lib: Vec<PathBuf>,
          #[arg(long, value_enum)] dump: Option<Dump> },
    Build { ... },
    Check { file: PathBuf, #[arg(long, value_enum)] dump: Option<Dump> },
}
```

`trace_exec` becomes `--trace-exec` automatically, and a `Vec` makes `--lib` repeatable.

Control flow of `valo run`:

```text
main
 ├─ Cli::try_parse()          bad arguments → print usage, exit 64 (help/version → 0)
 └─ run(path, loader, echo, trace_exec, dump, color)
     ├─ load(path)            unreadable → "error: cannot read …", exit 64
     ├─ dump_text(...)        optional, to stderr
     ├─ compile_program(...)  Err(diags) → report(): render to stderr, exit 2
     └─ Vm::new(&mut StdHost, ..).run(&program)
                              Err(e) → render_runtime to stderr, exit 1
                              Ok     → exit 0
```

`main` uses `Cli::try_parse()` instead of `Cli::parse()` because clap's default
exit code for usage errors is 2, which valo reserves for compile errors.

## 9.4 The library/binary split

`main.rs` is thin on purpose. The real work is in the library
(`valo_compiler::compile_program`, `parse_source`, `lexer::lex`, …), which
tests and future tools (a REPL, a language server, `valo-vm`) can call
directly.

```rust
// compiler/src/lib.rs
pub fn parse_source(sm: &SourceMap) -> Result<ast::Program, Vec<Diagnostic>>   // the main file
pub fn compile_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader,
                       opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>   // + imports
pub fn compile_modules(modules: &[Module], sm: &SourceMap,
                       opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>   // already loaded
pub fn compile_source(sm: &SourceMap, opts: CompileOptions) -> Result<Program, Vec<Diagnostic>> // one file
```

`main.rs` reads the main file itself (unreadable: exit 64); the compiler reads
the imported ones (unreadable: E0501, exit 2). `--dump tokens` and `ast` show
the main file, `resolved` and `bytecode` the whole program.

## 9.5 valo-vm

`vm/src/bin/valo-vm.rs` is a placeholder for a runner of precompiled `.vlc`
files, which needs bytecode serialisation (M11). It prints a message and
exits with 2.

## 9.6 Where to change things

| Task | Where |
|------|-------|
| new flag | add a field to the `Command` variant (with a `///` doc line), pass it on in `main` |
| new subcommand (e.g. `test`) | new `Command` variant + `match` arm in `main` |
| `valo fmt` option | field of `Command::Fmt` → `fmt_options` → `format::FormatOptions` |
| another `--indent` value | `enum Indent` + `fmt_options` in `main.rs`; `IndentUnit::is_supported` in `format.rs` |
| new dump format | `enum Dump` + arm in `dump_text` |
| exit codes | `EXIT_RUNTIME`, `EXIT_COMPILE`, `EXIT_USAGE`; `valo fmt` also `EXIT_UNFORMATTED` (1), `EXIT_INTERNAL` (70) |

## 9.7 Exercises

1. Add `--dump all` that prints tokens, AST and bytecode in sequence.
2. What happens with `valo run demo.vl > out.txt --echo --trace-exec`? Which
   file receives the trace, and why is that the right design?
