//! # `valo-vm` — run compiled programs (12.9)
//!
//! **What this file is:** a small executable that runs a `.vlc` file, which
//! `valo build` wrote, without the compiler:
//!
//! ```text
//! valo build tool.vl
//! valo-vm tool.vlc [ARGS]...
//! ```
//!
//! Output and exit codes are those of `valo tool.vl`. Errors name file, line
//! and column, but cannot show the source. The file must come from a `valo`
//! of the same version (`artifact::core`).
//!
//! **Built as:** `target/debug/valo-vm` (declared under `[[bin]]` in
//! `vm/Cargo.toml`).
//!
//! **Textbook chapter:** `docs/impl/09-driver-and-cli.md`.

use std::process::ExitCode;
use std::rc::Rc;

use valo_vm::artifact;
use valo_vm::capability::Caps;
use valo_vm::host::StdHost;
use valo_vm::runner::{self, EXIT_USAGE};
use valo_vm::vm::{Options, Vm};

const USAGE: &str = "\
Run a program that `valo build` compiled.

Usage: valo-vm <FILE.vlc> [ARGS]...

Options:
  -h, --help     Print help
  -v, --version  Print the version and what this build can do";

// RUST: `main` may return `ExitCode`; its value becomes the process exit status.
fn main() -> ExitCode {
    // RUST: `args_os`, because `args` panics on text that is not Unicode.
    let args: Result<Vec<String>, _> = std::env::args_os()
        .skip(1)
        .map(|a| a.into_string())
        .collect();
    let mut args = match args {
        Ok(args) => args.into_iter(),
        Err(arg) => return usage(&format!("not Unicode: {}", arg.to_string_lossy())),
    };
    match args.next().as_deref() {
        None => usage("which file?"),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("-v" | "--version") => {
            println!("valo-vm {}\nhas:    {}", valo_vm::VERSION, Caps::compiled());
            ExitCode::SUCCESS
        }
        Some(flag) if flag.starts_with('-') => usage(&format!("unknown option {flag}")),
        Some(file) => {
            let file = file.to_string();
            let args = args.collect();
            runner::on_vm_stack(move || run(file, args))
        }
    }
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("error: {problem}\n\n{USAGE}");
    ExitCode::from(EXIT_USAGE)
}

/// Run `file` with the arguments `args` (everything after the file).
fn run(file: String, args: Vec<String>) -> ExitCode {
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("error: cannot read {file}: {e}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    let program = match artifact::decode(&bytes) {
        Ok(program) => Rc::new(program),
        Err(e) => {
            eprintln!("error: cannot run {file}: {e}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    let mut host = StdHost::new()
        .with_program(file, args)
        .restoring_on_signals();
    let result = Vm::new(&mut host, Options::default()).run(program.clone());
    runner::finish(&mut host, result, |e| runner::render(&program, e))
}
