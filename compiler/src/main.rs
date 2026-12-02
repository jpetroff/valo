//! # `valo` — the command-line driver (`main.rs`)
//!
//! **What this file is:** the program you run. It parses command-line
//! arguments (with the `clap` crate), reads the source file, calls the
//! compiler pipeline (`valo_compiler::compile_source`), runs the result on the
//! VM (`valo_vm::vm::Vm`) and turns the outcome into output and an exit code.
//!
//! **Built as:** `target/debug/valo` (`[[bin]]` in `compiler/Cargo.toml`).
//! Run without installing: `cargo run -q --bin valo -- run file.vl`.
//!
//! **Textbook chapter:** `docs/09-driver-and-cli.md`.
//!
//! ## Commands
//!
//! ```text
//! valo run   <file> [--lib DIR]… [--echo] [--trace-exec] [--dump tokens|ast|resolved|bytecode]
//! valo check <file> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]
//! valo build <file> [-o out]          (not implemented yet)
//! ```
//!
//! Every command takes `--color auto|always|never` (default `auto`: colour
//! when stderr is a terminal and `NO_COLOR` is unset).
//!
//! Exit codes (plan D16): 0 ok, 1 runtime error, 2 compile error,
//! 64 usage error or unreadable source file.
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                                              |
//! |------------------------------------|------------------------------------------------------|
//! | add a command-line flag            | the `Command` enum (clap reads the field names and `///` comments) and the matching function (`run`, `check`) |
//! | add a subcommand                   | new variant in `Command` + an arm in `main`          |
//! | add a new `--dump` format          | `enum Dump` + `dump_text`                            |
//! | change exit codes                  | the `EXIT_*` constants                               |
//!
//! ## Rust features used here (see `docs/01-rust-primer.md`)
//!
//! - `#[derive(Parser)]`, `#[arg(long)]` — clap generates the argument parser
//!   from the struct definition (*Traits, impl and derive*).
//! - `fn main() -> ExitCode` — the return value is the process exit status.
//! - `Result<SourceMap, ExitCode>` — using the error side to carry "stop with
//!   this exit code" (*Option and Result*).
//! - `eprint!` / `eprintln!` write to stderr, `print!` to stdout (*Macros*).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::error::ErrorKind as ClapErrorKind;
use clap::{Parser, Subcommand, ValueEnum};
use valo_compiler::diagnostic::{self, ColorChoice, Diagnostic};
use valo_compiler::modules::{self, DiskLoader};
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, ast, compile_program, lexer, parse_source, resolve};
use valo_vm::host::{Host, StdHost};
use valo_vm::vm::{Options as VmOptions, Vm};

const EXIT_RUNTIME: u8 = 1;
const EXIT_COMPILE: u8 = 2;
const EXIT_USAGE: u8 = 64;

/// The valo language: compile and run `.vl` source files.
// RUST: `#[derive(Parser)]` (from clap) generates `Cli::try_parse()`, which
// reads `std::env::args()`. The `///` comments become `--help` text.
#[derive(Debug, Parser)]
#[command(name = "valo", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    /// When to colour error messages.
    #[arg(long, value_enum, global = true, default_value = "auto")]
    color: Color,
}

/// `--color` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Color {
    /// Colour when stderr is a terminal and `NO_COLOR` is unset.
    Auto,
    /// Always colour.
    Always,
    /// Never colour.
    Never,
}

/// Subcommands. EXTEND: a new subcommand is a new variant here.
#[derive(Debug, Subcommand)]
enum Command {
    /// Compile and run a source file.
    Run {
        /// Source file (`.vl`).
        file: PathBuf,
        /// Print the value of every top-level expression.
        #[arg(long)]
        echo: bool,
        /// Search this folder for imported libraries (may be repeated; comes
        /// before the folders of `VALO_PATH`).
        #[arg(long, value_name = "DIR")]
        lib: Vec<PathBuf>,
        /// Trace every executed instruction to stderr (debugging aid).
        #[arg(long)]
        trace_exec: bool,
        /// Print an intermediate representation to stderr before running.
        #[arg(long, value_enum)]
        dump: Option<Dump>,
    },
    /// Compile a source file to bytecode (not implemented yet).
    Build {
        /// Source file (`.vl`).
        file: PathBuf,
        /// Output bytecode file (defaults to the input with a `.vlc` extension).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Check a source file for errors without running it.
    Check {
        /// Source file (`.vl`).
        file: PathBuf,
        /// Search this folder for imported libraries (may be repeated; comes
        /// before the folders of `VALO_PATH`).
        #[arg(long, value_name = "DIR")]
        lib: Vec<PathBuf>,
        /// Print an intermediate representation to stdout.
        #[arg(long, value_enum)]
        dump: Option<Dump>,
    },
}

/// Intermediate representations that can be printed (`--dump`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Dump {
    /// Token stream, including NEWLINE/INDENT/DEDENT.
    Tokens,
    /// Syntax tree as S-expressions.
    Ast,
    /// Name resolution: global/local slots and what each name refers to.
    Resolved,
    /// Disassembled bytecode.
    Bytecode,
}

fn main() -> ExitCode {
    // Parse arguments ourselves (instead of `Cli::parse()`) so that usage
    // errors exit with 64 rather than clap's default 2, which we reserve for
    // compile errors.
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return match e.kind() {
                ClapErrorKind::DisplayHelp | ClapErrorKind::DisplayVersion => ExitCode::SUCCESS,
                _ => ExitCode::from(EXIT_USAGE),
            };
        }
    };
    // The VM nests its dispatch loop when built-ins call back into valo
    // (`map`, …), so it gets a big stack of its own (M8).
    let worker = std::thread::Builder::new()
        .stack_size(valo_vm::vm::VM_STACK_BYTES)
        .spawn(move || command(cli));
    match worker.map(|h| h.join()) {
        Ok(Ok(code)) => code,
        // A panic was already printed by the panic hook.
        Ok(Err(_)) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: cannot start the interpreter thread: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Run one CLI command.
fn command(cli: Cli) -> ExitCode {
    let color = match cli.color {
        Color::Auto => ColorChoice::Auto,
        Color::Always => ColorChoice::Always,
        Color::Never => ColorChoice::Never,
    }
    .stderr();
    match cli.command {
        Command::Run {
            file,
            echo,
            lib,
            trace_exec,
            dump,
        } => run(&file, &DiskLoader::new(lib), echo, trace_exec, dump, color),
        Command::Check { file, lib, dump } => check(&file, &DiskLoader::new(lib), dump, color),
        Command::Build { .. } => {
            eprintln!(
                "error: `valo build` is not implemented yet (bytecode files are planned after the MVP)"
            );
            ExitCode::from(EXIT_USAGE)
        }
    }
}

/// Read the main file and identify it (`Located::key`); on failure print an
/// error and return exit code 64. Imported files are read by the compiler.
fn load(path: &Path) -> Result<(SourceMap, String), ExitCode> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let at = DiskLoader::locate(path);
            Ok((SourceMap::new(at.name, text), at.key))
        }
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", path.display());
            Err(ExitCode::from(EXIT_USAGE))
        }
    }
}

/// Print compile errors and return exit code 2.
fn report(sm: &SourceMap, diags: &[Diagnostic], color: bool) -> ExitCode {
    eprint!("{}", diagnostic::render(sm, diags, color));
    ExitCode::from(EXIT_COMPILE)
}

/// Render a dump; `Err` carries the exit code for compile errors. `tokens`
/// and `ast` show the main file, the others the whole program.
fn dump_text(
    sm: &mut SourceMap,
    key: &str,
    loader: &DiskLoader,
    dump: Dump,
    echo: bool,
    color: bool,
) -> Result<String, ExitCode> {
    let result = match dump {
        Dump::Tokens => {
            let lexed = lexer::lex_file(sm.main());
            if lexed.diags.is_empty() {
                Ok(lexer::dump(&lexed.tokens))
            } else {
                Err(lexed.diags)
            }
        }
        Dump::Ast => parse_source(sm).map(|p| ast::dump(&p)),
        Dump::Resolved => modules::load(sm, key, loader)
            .and_then(|m| resolve::resolve(&m))
            .map(|r| resolve::dump(&r, sm)),
        Dump::Bytecode => compile(sm, key, loader, CompileOptions { echo })
            .map(|p| valo_vm::disasm::disassemble(&p)),
    };
    result.map_err(|d| report(sm, &d, color))
}

/// The whole program at `key`: the main file of `sm` and what it imports.
fn compile(
    sm: &mut SourceMap,
    key: &str,
    loader: &DiskLoader,
    opts: CompileOptions,
) -> Result<valo_vm::chunk::Program, Vec<Diagnostic>> {
    compile_program(sm, key, loader, opts)
}

/// `valo check`: compile only (or print a dump to stdout).
fn check(path: &Path, loader: &DiskLoader, dump: Option<Dump>, color: bool) -> ExitCode {
    let (mut sm, key) = match load(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    if let Some(d) = dump {
        return match dump_text(&mut sm, &key, loader, d, false, color) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(code) => code,
        };
    }
    match compile(&mut sm, &key, loader, CompileOptions::default()) {
        Ok(_) => ExitCode::SUCCESS,
        Err(diags) => report(&sm, &diags, color),
    }
}

/// `valo run`: compile, then execute on the VM. Dumps go to stderr so that
/// stdout contains only the program's own output.
fn run(
    path: &Path,
    loader: &DiskLoader,
    echo: bool,
    trace_exec: bool,
    dump: Option<Dump>,
    color: bool,
) -> ExitCode {
    let (mut sm, key) = match load(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    if let Some(d) = dump {
        // A copy: compiling below adds the imported files again.
        match dump_text(&mut sm.clone(), &key, loader, d, echo, color) {
            Ok(text) => eprint!("{text}"),
            Err(code) => return code,
        }
    }
    let program = match compile(&mut sm, &key, loader, CompileOptions { echo }) {
        Ok(p) => p,
        Err(diags) => return report(&sm, &diags, color),
    };
    // The real host: the program's output goes to this process's stdout.
    let mut host = StdHost::new();
    let result = Vm::new(&mut host, VmOptions { trace_exec }).run(&program);
    // Buffered program output goes out before any error message.
    let flushed = host.flush();
    match result {
        Ok(_) => match flushed {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error[R0501]: cannot write output: {e}");
                ExitCode::from(EXIT_RUNTIME)
            }
        },
        Err(err) => {
            eprint!("{}", diagnostic::render_runtime(&sm, &err, color));
            ExitCode::from(EXIT_RUNTIME)
        }
    }
}
