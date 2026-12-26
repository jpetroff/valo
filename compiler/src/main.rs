//! # `valo` — the command-line driver (`main.rs`)
//!
//! **What this file is:** the program you run. It parses command-line
//! arguments (with the `clap` crate), reads the source file, calls the
//! compiler pipeline (`valo_compiler::compile_source`), runs the result on the
//! VM (`valo_vm::vm::Vm`) and turns the outcome into output and an exit code.
//!
//! **Built as:** `target/debug/valo` (`[[bin]]` in `compiler/Cargo.toml`).
//! Run without installing: `cargo run -q --bin valo -- file.vl`.
//!
//! **Textbook chapter:** `docs/impl/09-driver-and-cli.md`.
//!
//! ## Commands
//!
//! ```text
//! valo [--lib DIR]… [--echo] [--trace-exec] [--dump tokens|ast|resolved|bytecode] <file> [args]…
//! valo check <file> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]
//! valo fmt   <file|dir>… [--check] [--indent 2|4|tab]   (rewrite in place; `--check` only lists)
//! valo fmt   --stdin [--check] [--indent 2|4|tab]       (stdin → stdout, for editors and Prettier)
//! valo build <file> [-o out]          (bytecode for `valo-vm`, 12.9; takes the flags of `check`)
//! valo -v | --version                 (version, build date, git branch and commit; see build.rs)
//! ```
//!
//! Every command takes `--color auto|always|never` (default `auto`: colour
//! when stderr is a terminal and `NO_COLOR` is unset).
//!
//! Exit codes (plan D16): 0 ok, 1 runtime error, 2 compile error,
//! 64 usage error or unreadable source file; a program may choose its own
//! with `env::exit(code)` (11.1), and Ctrl+C in a loop over `tty::keys()`
//! gives 130. `valo fmt`: 1 when `--check`
//! finds a file that would change, 2 when a file has errors (it is left
//! alone), 70 for a formatter bug (`FormatError::Internal`).
//!
//! `valo fmt` is a thin layer over `valo_compiler::format` (the rules are
//! documented there); a directory argument means every `.vl` file below it.
//! `--indent` picks one level of block indentation: `2` spaces (the
//! default), `4` spaces or `tab`; whatever the file used before is replaced.
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                                              |
//! |------------------------------------|------------------------------------------------------|
//! | add a command-line flag            | the `Command` enum (clap reads the field names and `///` comments) and the matching function (`run`, `check`) |
//! | add a subcommand                   | new variant in `Command` + an arm in `main`          |
//! | add a new `--dump` format          | `enum Dump` + `dump_text`                            |
//! | add a `valo fmt` option            | `Command::Fmt` + `fmt_options` (→ `FormatOptions`)  |
//! | allow another `--indent` value     | `enum Indent` + `fmt_options`; `IndentUnit::is_supported` in `format.rs` |
//! | change exit codes                  | the `EXIT_*` constants, here and in `vm/src/runner.rs` |
//! | change what `check` and `build` share | `CompileArgs`, `with_loader`                      |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `#[derive(Parser)]`, `#[arg(long)]` — clap generates the argument parser
//!   from the struct definition (*Traits, impl and derive*).
//! - `fn main() -> ExitCode` — the return value is the process exit status.
//! - `Result<SourceMap, ExitCode>` — using the error side to carry "stop with
//!   this exit code" (*Option and Result*).
//! - `eprint!` / `eprintln!` write to stderr, `print!` to stdout (*Macros*).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::LazyLock;

use clap::error::ErrorKind as ClapErrorKind;
use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};
#[cfg(feature = "cache")]
use valo_compiler::cache::{Cache, Job};
use valo_compiler::capabilities::Target;
use valo_compiler::diagnostic::{self, ColorChoice, Diagnostic};
use valo_compiler::embed::write_whole;
use valo_compiler::format::{FormatError, FormatOptions, IndentUnit, format};
use valo_compiler::interface::{Interfaces, WithInterfaces};
use valo_compiler::modules::{self, DiskLoader, Loader};
#[cfg(feature = "cache")]
use valo_compiler::modules::{Input, Recording};
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, ast, compile_program, lexer, parse_source, resolve};
use valo_vm::artifact;
use valo_vm::capability::Caps;
use valo_vm::event::Script;
use valo_vm::host::{Host, ScriptHost, StdHost};
use valo_vm::runner::{self, EXIT_USAGE};
use valo_vm::vm::{Options as VmOptions, Vm};

const EXIT_COMPILE: u8 = 2;
/// `valo fmt --check`: a file would change.
const EXIT_UNFORMATTED: u8 = 1;
/// A formatter bug (sysexits `EX_SOFTWARE`).
const EXIT_INTERNAL: u8 = 70;

/// The valo language: compile and run `.vl` source files.
///
/// `valo FILE` runs a program; the subcommands check, format or build one.
// RUST: `#[derive(Parser)]` (from clap) generates `Cli::try_parse()`, which
// reads `std::env::args()`. The `///` comments become `--help` text.
// `subcommand_negates_reqs`: a subcommand, or the flags and the file of a
// run (whose FILE is then required). A first word that names a subcommand
// (`check`, `fmt`, …) is that subcommand: run a file with such a name as
// `valo ./check`.
#[derive(Debug, Parser)]
#[command(
    name = "valo",
    version = version(),
    disable_version_flag = true,
    about,
    subcommand_negates_reqs = true,
    arg_required_else_help = true,
    override_usage = "valo [OPTIONS] <FILE> [ARGS]...\n       valo <COMMAND> [OPTIONS]"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Running a file: what `valo FILE` takes when no subcommand is given.
    #[command(flatten)]
    run: RunArgs,
    /// When to colour error messages.
    #[arg(long, value_enum, global = true, default_value = "auto")]
    color: Color,
    /// Print the version, the date of the build, its branch and commit, and
    /// what this build can do.
    // RUST: `ArgAction::Version` makes clap print `version()` and stop
    // (`ErrorKind::DisplayVersion`); the field itself holds nothing.
    #[arg(short = 'v', long, action = ArgAction::Version, value_parser = clap::value_parser!(bool))]
    version: (),
}

/// `valo --version`: the package version, what `build.rs` found out about
/// the build (UTC date and time, git branch and commit), and what programs
/// can use in it (12.8).
fn version() -> &'static str {
    // RUST: `LazyLock` computes the text on first use and keeps it for the
    // rest of the process, so a `&'static str` to it can be handed out.
    static TEXT: LazyLock<String> = LazyLock::new(|| {
        format!(
            concat!(
                env!("CARGO_PKG_VERSION"),
                "\nbuilt:  ",
                env!("VALO_BUILD_DATE"),
                "\nbranch: ",
                env!("VALO_BUILD_BRANCH"),
                "\ncommit: ",
                env!("VALO_BUILD_COMMIT"),
                "\nhas:    {}",
            ),
            Target::native().available
        )
    });
    &TEXT
}

/// `--deny`: capabilities separated by commas.
fn caps(list: &str) -> Result<Caps, String> {
    Caps::parse(list)
        .map_err(|name| format!("there is no capability `{name}`; there are: {}", Caps::ALL))
}

/// `valo check --target` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CheckTarget {
    /// This `valo` (the default).
    Native,
    /// A web page.
    Browser,
    /// A Rust application that allows its scripts nothing but computing.
    Embedded,
}

impl CheckTarget {
    fn target(self) -> Target {
        match self {
            CheckTarget::Native => Target::native(),
            CheckTarget::Browser => Target::BROWSER,
            CheckTarget::Embedded => Target::embedded(Caps::NONE, Caps::NONE),
        }
    }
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

/// `valo [flags] FILE [args]…`: compile and run a source file.
#[derive(Debug, Args)]
struct RunArgs {
    /// Print the value of every top-level expression.
    #[arg(long)]
    echo: bool,
    /// Search this folder for imported libraries (may be repeated; comes
    /// before the folders of `VALO_PATH`).
    #[arg(long, value_name = "DIR")]
    lib: Vec<PathBuf>,
    /// Run without these parts of the standard library, separated by commas
    /// (`net,proc`; `valo --version` lists all). A program that uses one is
    /// refused (E0508).
    #[arg(long, value_name = "PARTS", value_parser = caps)]
    deny: Option<Caps>,
    /// Trace every executed instruction to stderr (debugging aid).
    #[arg(long)]
    trace_exec: bool,
    /// Print an intermediate representation to stderr before running.
    #[arg(long, value_enum)]
    dump: Option<Dump>,
    /// Compile the program even if it has not changed since the last run,
    /// and keep nothing of it. `VALO_CACHE=off` does the same for all runs,
    /// `VALO_CACHE=DIR` names the folder.
    #[cfg(feature = "cache")]
    #[arg(long)]
    no_cache: bool,
    /// Play keys, window sizes and HTTP clients from FILE on a virtual
    /// clock instead of reading the terminal and the network (tests;
    /// `<ms> key <name>`, `<ms> resize <columns> <rows>`, `<ms> request
    /// <METHOD> <path> [body]`, `socket <path>`, `message <n> <text>`,
    /// `close <n>` per line, 10.1, 11.5).
    #[arg(long, value_name = "FILE", hide = true)]
    events: Option<PathBuf>,
    /// Source file (`.vl`) to run, then arguments for the program
    /// (`env::args()`, 11.1). Flags of valo go before the file; everything
    /// after it belongs to the program.
    // RUST: one list, not `file` + `args`: after its first value clap takes
    // every word as another value, so a program argument that names a
    // subcommand (`valo tool.vl check`) stays an argument. `required` (with
    // `subcommand_negates_reqs` above) demands a file unless a subcommand
    // is given.
    #[arg(
        required = true,
        num_args = 1..,
        trailing_var_arg = true,
        value_names = ["FILE", "ARGS"]
    )]
    program: Vec<String>,
}

impl RunArgs {
    #[cfg(feature = "cache")]
    fn no_cache(&self) -> bool {
        self.no_cache
    }

    #[cfg(not(feature = "cache"))]
    fn no_cache(&self) -> bool {
        false
    }

    /// Whether any flag of a run was given (they mean nothing to a subcommand).
    fn any_flag(&self) -> bool {
        self.echo
            || self.trace_exec
            || !self.lib.is_empty()
            || self.deny.is_some()
            || self.dump.is_some()
            || self.events.is_some()
            || self.no_cache()
    }
}

/// Subcommands. EXTEND: a new subcommand is a new variant here.
#[derive(Debug, Subcommand)]
enum Command {
    /// Compile a source file to bytecode, which `valo-vm` runs without the
    /// compiler.
    Build {
        /// Source file (`.vl`).
        file: PathBuf,
        /// Bytecode file to write (default: the source file with the
        /// extension `.vlc`).
        #[arg(short, long, value_name = "OUT")]
        out: Option<PathBuf>,
        #[command(flatten)]
        compile: CompileArgs,
    },
    /// Format source files: normalise indentation, blank lines and trailing
    /// spaces; keep comments, strings and line breaks.
    Fmt {
        /// Files to rewrite in place; a directory means every `.vl` file below it.
        #[arg(required_unless_present = "stdin", conflicts_with = "stdin")]
        files: Vec<PathBuf>,
        /// Change nothing; list the files that would change and exit with 1.
        #[arg(long)]
        check: bool,
        /// Read the source from stdin and write the result to stdout (for
        /// editors and the Prettier plugin).
        #[arg(long)]
        stdin: bool,
        /// One level of block indentation: 2 spaces, 4 spaces or a tab.
        #[arg(long, value_enum, default_value = "2")]
        indent: Indent,
    },
    /// Check a source file for errors without running it.
    Check {
        /// Source file (`.vl`).
        file: PathBuf,
        /// Print an intermediate representation to stdout.
        #[arg(long, value_enum)]
        dump: Option<Dump>,
        #[command(flatten)]
        compile: CompileArgs,
    },
}

/// What `check` and `build` need to know about the program's surroundings.
#[derive(Debug, Args)]
struct CompileArgs {
    /// Search this folder for imported libraries (may be repeated; comes
    /// before the folders of `VALO_PATH`).
    #[arg(long, value_name = "DIR")]
    lib: Vec<PathBuf>,
    /// Where the program will run: using what is missing there is an
    /// error (E0508).
    #[arg(long, value_enum, default_value = "native")]
    target: CheckTarget,
    /// The target without these parts of the standard library, separated
    /// by commas (`net,proc`).
    #[arg(long, value_name = "PARTS", value_parser = caps)]
    deny: Option<Caps>,
    /// The program runs in an application that offers the module NAME,
    /// declared in FILE (`app=api/app.vla`; may be repeated).
    #[arg(long, value_name = "NAME=FILE")]
    interface: Vec<String>,
}

/// `valo fmt --indent` values.
// RUST: `#[value(name = "2")]` spells a value that is not a valid Rust name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Indent {
    /// Two spaces per level (the default).
    #[value(name = "2")]
    Two,
    /// Four spaces per level.
    #[value(name = "4")]
    Four,
    /// One tab per level (lines inside brackets align with spaces after the tabs).
    Tab,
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
    runner::on_vm_stack(move || command(cli))
}

/// Run one CLI command.
fn command(cli: Cli) -> ExitCode {
    let color = match cli.color {
        Color::Auto => ColorChoice::Auto,
        Color::Always => ColorChoice::Always,
        Color::Never => ColorChoice::Never,
    }
    .stderr();
    let Some(command) = cli.command else {
        let RunArgs {
            echo,
            lib,
            deny,
            trace_exec,
            dump,
            #[cfg(feature = "cache")]
            no_cache,
            events,
            program,
        } = cli.run;
        let mut program = program.into_iter().peekable();
        // `required = true`: clap has already refused a run without a file.
        let Some(file) = program.next() else {
            return ExitCode::from(EXIT_USAGE);
        };
        // `valo file.vl -- --echo`: a `--` right after the file only
        // separates; the program's arguments start after it.
        program.next_if_eq("--");
        if file == "run" && !Path::new(&file).exists() {
            eprintln!("error: there is no `valo run` any more: run a program with `valo FILE`");
            return ExitCode::from(EXIT_USAGE);
        }
        let flags = RunFlags {
            echo,
            deny: deny.unwrap_or_default(),
            trace_exec,
            dump,
            #[cfg(feature = "cache")]
            cache: if no_cache { None } else { Cache::of_user() },
            events,
            args: program.collect(),
        };
        return run(Path::new(&file), &DiskLoader::new(lib), flags, color);
    };
    if cli.run.any_flag() {
        eprintln!(
            "error: --echo, --lib, --deny, --trace-exec and --dump before a subcommand belong to running a file; put the subcommand's own flags after its name"
        );
        return ExitCode::from(EXIT_USAGE);
    }
    match command {
        Command::Check {
            file,
            dump,
            compile,
        } => with_loader(compile, |loader, opts| {
            check(&file, loader, dump, opts, color)
        }),
        Command::Build { file, out, compile } => with_loader(compile, |loader, opts| {
            build(&file, out, loader, opts, color)
        }),
        Command::Fmt {
            files,
            check,
            stdin,
            indent,
        } => {
            let opts = fmt_options(indent);
            if stdin {
                fmt_stdin(&opts, check, color)
            } else {
                fmt_files(&files, &opts, check, color)
            }
        }
    }
}

/// Run `f` with the loader and the options that `args` ask for.
fn with_loader(
    args: CompileArgs,
    f: impl FnOnce(&dyn Loader, CompileOptions) -> ExitCode,
) -> ExitCode {
    let interfaces = match interfaces(&args.interface) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    let opts = CompileOptions {
        target: args.target.target().without(args.deny.unwrap_or_default()),
        ..CompileOptions::default()
    };
    let loader = WithInterfaces {
        loader: &DiskLoader::new(args.lib),
        interfaces: &interfaces,
    };
    f(&loader, opts)
}

/// `--interface NAME=FILE`: the declarations of an application's modules.
fn interfaces(flags: &[String]) -> Result<Interfaces, String> {
    let mut out = Interfaces::new();
    for flag in flags {
        let Some((name, file)) = flag.split_once('=') else {
            return Err(format!("--interface {flag}: expected NAME=FILE"));
        };
        let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        out.add(name, file, &text).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Read the main file and identify it (`Located::key`); on failure print an
/// error and return exit code 64. Imported files are read by the compiler.
fn load(path: &Path) -> Result<(SourceMap, String), ExitCode> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let at = DiskLoader::locate(path);
            Ok((SourceMap::new(at.name, text), at.key))
        }
        Err(_) if path.extension().is_some_and(|e| e == "vlc") && path.is_file() => {
            eprintln!(
                "error: {} is compiled: run it with `valo-vm`",
                path.display()
            );
            Err(ExitCode::from(EXIT_USAGE))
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
    loader: &dyn Loader,
    dump: Dump,
    opts: CompileOptions,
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
        Dump::Bytecode => compile(sm, key, loader, opts).map(|p| valo_vm::disasm::disassemble(&p)),
    };
    result.map_err(|d| report(sm, &d, color))
}

/// The whole program at `key`: the main file of `sm` and what it imports.
fn compile(
    sm: &mut SourceMap,
    key: &str,
    loader: &dyn Loader,
    opts: CompileOptions,
) -> Result<valo_vm::chunk::Program, Vec<Diagnostic>> {
    compile_program(sm, key, loader, opts)
}

/// `valo check`: compile only (or print a dump to stdout).
fn check(
    path: &Path,
    loader: &dyn Loader,
    dump: Option<Dump>,
    opts: CompileOptions,
    color: bool,
) -> ExitCode {
    let (mut sm, key) = match load(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    if let Some(d) = dump {
        return match dump_text(&mut sm, &key, loader, d, opts, color) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(code) => code,
        };
    }
    match compile(&mut sm, &key, loader, opts) {
        Ok(_) => ExitCode::SUCCESS,
        Err(diags) => report(&sm, &diags, color),
    }
}

/// `valo build`: compile to a bytecode file (12.9).
fn build(
    path: &Path,
    out: Option<PathBuf>,
    loader: &dyn Loader,
    opts: CompileOptions,
    color: bool,
) -> ExitCode {
    let out = out.unwrap_or_else(|| path.with_extension("vlc"));
    // Both exist and are one file: the source would be gone.
    if modules::canonical(path) == modules::canonical(&out) {
        eprintln!(
            "error: {} is the source file; choose another with -o",
            out.display()
        );
        return ExitCode::from(EXIT_USAGE);
    }
    let (mut sm, key) = match load(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let program = match compile(&mut sm, &key, loader, opts) {
        Ok(p) => p,
        Err(diags) => return report(&sm, &diags, color),
    };
    let bytes = match artifact::encode(&program) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("error: {}: {e}", path.display());
            return ExitCode::from(EXIT_INTERNAL);
        }
    };
    if let Err(e) = write_whole(&out, &bytes) {
        eprintln!("error: cannot write {}: {e}", out.display());
        return ExitCode::from(EXIT_USAGE);
    }
    ExitCode::SUCCESS
}

/// The flags of `valo FILE`.
struct RunFlags {
    echo: bool,
    /// What the program does without (12.8).
    deny: Caps,
    trace_exec: bool,
    dump: Option<Dump>,
    /// Where compiled programs are kept (12.10).
    #[cfg(feature = "cache")]
    cache: Option<Cache>,
    events: Option<PathBuf>,
    /// The program's arguments (11.1).
    args: Vec<String>,
}

/// The host of `valo FILE`: the real one, or one playing an events file.
/// The program runs `file` with `args` (`env::script`, `env::args`).
fn host_for(
    events: Option<&Path>,
    file: &Path,
    args: Vec<String>,
) -> Result<Box<dyn Host>, ExitCode> {
    let file = file.display().to_string();
    let Some(path) = events else {
        return Ok(Box::new(
            StdHost::new()
                .with_program(file, args)
                .restoring_on_signals(),
        ));
    };
    let text = std::fs::read_to_string(path).map_err(|e| {
        eprintln!("error: cannot read {}: {e}", path.display());
        ExitCode::from(EXIT_USAGE)
    })?;
    match Script::parse(&text) {
        Ok(script) => Ok(Box::new(ScriptHost::new(script).with_program(file, args))),
        Err(e) => {
            eprintln!("error: {}: {e}", path.display());
            Err(ExitCode::from(EXIT_USAGE))
        }
    }
}

/// `valo FILE`: compile, then execute on the VM. Dumps go to stderr so that
/// stdout contains only the program's own output.
fn run(path: &Path, loader: &DiskLoader, flags: RunFlags, color: bool) -> ExitCode {
    let RunFlags {
        echo,
        deny,
        trace_exec,
        dump,
        #[cfg(feature = "cache")]
        cache,
        events,
        args,
    } = flags;
    let (mut sm, key) = match load(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let opts = CompileOptions {
        echo,
        target: Target::native().without(deny),
    };
    if let Some(d) = dump {
        // A copy: compiling below adds the imported files again.
        match dump_text(&mut sm.clone(), &key, loader, d, opts, color) {
            Ok(text) => eprint!("{text}"),
            Err(code) => return code,
        }
    }
    #[cfg(feature = "cache")]
    let compiled = {
        // `--dump` is for looking at the compiler.
        let cache = cache.as_ref().filter(|_| dump.is_none());
        cached(cache, &mut sm, &key, loader, opts)
    };
    #[cfg(not(feature = "cache"))]
    let compiled = compile(&mut sm, &key, loader, opts).map(|p| (p, None));
    let (program, kept) = match compiled {
        Ok(p) => p,
        Err(diags) => return report(&sm, &diags, color),
    };
    // The real host: the program's output goes to this process's stdout.
    let mut host = match host_for(events.as_deref(), path, args) {
        Ok(host) => host,
        Err(code) => return code,
    };
    let result = Vm::new(
        host.as_mut(),
        VmOptions {
            trace_exec,
            deny,
            nesting: None,
        },
    )
    .run(Rc::new(program));
    runner::finish(host.as_mut(), result, |e| {
        let sm = kept.map_or(sm, |sources: Sources| sources());
        diagnostic::render_runtime(&sm, e, color)
    })
}

/// Makes the source map of a program that was not compiled now: only an error
/// needs it.
type Sources = Box<dyn FnOnce() -> SourceMap>;

/// `compile`, unless `cache` has the program (12.10).
#[cfg(feature = "cache")]
fn cached(
    cache: Option<&Cache>,
    sm: &mut SourceMap,
    key: &str,
    loader: &DiskLoader,
    opts: CompileOptions,
) -> Result<(valo_vm::chunk::Program, Option<Sources>), Vec<Diagnostic>> {
    let Some(cache) = cache else {
        return Ok((compile(sm, key, loader, opts)?, None));
    };
    let (name, text) = (sm.main().name.clone(), sm.main().text.clone());
    // Names and folders can be relative to this one.
    let here = std::env::current_dir().unwrap_or_default();
    let search = format!("{} {:?}", here.display(), loader.libraries);
    let interfaces = Interfaces::new();
    let job = Job {
        name: &name,
        key,
        text: &text,
        options: opts,
        interfaces: &interfaces,
        search: &search,
    };
    if let Some(found) = cache.find(&job) {
        let (program, sources) = found.into_parts();
        return Ok((program, Some(Box::new(move || sources.source_map()))));
    }
    let recording = Recording::new(loader);
    let program = compile(sm, key, &recording, opts)?;
    let mut inputs = vec![Input::read(Path::new(key), &text)];
    inputs.extend(recording.into_inputs());
    if let Ok(bytes) = artifact::encode(&program) {
        cache.store(&job, sm, &inputs, &bytes);
    }
    Ok((program, None))
}

/// The `valo fmt` options from its flags.
fn fmt_options(indent: Indent) -> FormatOptions {
    let indent = match indent {
        Indent::Two => IndentUnit::Spaces(2),
        Indent::Four => IndentUnit::Spaces(4),
        Indent::Tab => IndentUnit::Tab,
    };
    FormatOptions { indent }
}

/// Format one text; on errors, print them (as from file `name`) and return
/// the exit code.
fn fmt_text(name: &str, text: &str, opts: &FormatOptions, color: bool) -> Result<String, u8> {
    match format(text, opts) {
        Ok(out) => Ok(out),
        Err(FormatError::Syntax(diags)) => {
            eprint!(
                "{}",
                diagnostic::render(&SourceMap::new(name, text), &diags, color)
            );
            Err(EXIT_COMPILE)
        }
        Err(e @ FormatError::Unsupported(_)) => {
            eprintln!("error: {e}");
            Err(EXIT_USAGE)
        }
        Err(e @ FormatError::Internal(_)) => {
            eprintln!("error: {name}: {e}");
            Err(EXIT_INTERNAL)
        }
    }
}

/// `valo fmt --stdin`: stdin → stdout. With `--check`, prints nothing and
/// exits with 1 if the text would change.
fn fmt_stdin(opts: &FormatOptions, check: bool, color: bool) -> ExitCode {
    let mut text = String::new();
    if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut text) {
        eprintln!("error: cannot read stdin: {e}");
        return ExitCode::from(EXIT_USAGE);
    }
    match fmt_text("<stdin>", &text, opts, color) {
        Ok(out) if check => match out == text {
            true => ExitCode::SUCCESS,
            false => ExitCode::from(EXIT_UNFORMATTED),
        },
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(code) => ExitCode::from(code),
    }
}

/// `valo fmt FILE…`: rewrite each file that changes (or, with `--check`,
/// list it on stdout). Goes on after a file with errors; the exit code is
/// that of the worst problem (64 > 70 > 2 > 1).
fn fmt_files(paths: &[PathBuf], opts: &FormatOptions, check: bool, color: bool) -> ExitCode {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            vl_files(p, &mut files);
        } else {
            files.push(p.clone());
        }
    }
    let order = [0, EXIT_UNFORMATTED, EXIT_COMPILE, EXIT_INTERNAL, EXIT_USAGE];
    let rank = |code: u8| order.iter().position(|c| *c == code);
    let mut worst = 0u8;
    let mut fail = |code: u8| {
        if rank(code) > rank(worst) {
            worst = code;
        }
    };
    for file in &files {
        let name = file.display().to_string();
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("error: cannot read {name}: {e}");
                fail(EXIT_USAGE);
                continue;
            }
        };
        let out = match fmt_text(&name, &text, opts, color) {
            Ok(out) => out,
            Err(code) => {
                fail(code);
                continue;
            }
        };
        if out == text {
            continue;
        }
        if check {
            println!("{name}");
            fail(EXIT_UNFORMATTED);
        } else if let Err(e) = std::fs::write(file, out) {
            eprintln!("error: cannot write {name}: {e}");
            fail(EXIT_USAGE);
        }
    }
    ExitCode::from(worst)
}

/// Every `.vl` file below `dir`, in name order; hidden folders, `target` and
/// `node_modules` are skipped.
fn vl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        out.push(dir.to_path_buf()); // reported as unreadable
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "node_modules" {
                vl_files(&p, out);
            }
        } else if p.extension().is_some_and(|e| e == "vl") {
            out.push(p);
        }
    }
}
