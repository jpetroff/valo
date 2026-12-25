//! # Running a program as a process (`runner.rs`, 12.9)
//!
//! **What this file is:** what the commands `valo FILE` and `valo-vm
//! FILE.vlc` have in common: the thread, the exit code, and the text of an
//! error.
//!
//! **Textbook chapter:** `docs/impl/09-driver-and-cli.md`.
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                          |
//! |------------------------------------|----------------------------------|
//! | change an exit code                | the `EXIT_*` constants, `finish` |
//! | change the stack trace             | `render_history`                 |
//! | change an error with source text    | `diagnostic::render_runtime` in the compiler |

use std::fmt::Write as _;
use std::process::ExitCode;

use crate::chunk::Program;
use crate::error::{RuntimeError, Site};
use crate::host::Host;
use crate::value::Value;

/// The program failed.
pub const EXIT_RUNTIME: u8 = 1;
/// Wrong arguments, or a file that cannot be used.
pub const EXIT_USAGE: u8 = 64;

/// Run `f` on a thread with the stack the VM needs: it nests its dispatch
/// loop when built-ins call back into valo (`map`, …), so it gets a big stack
/// of its own (M8).
#[cfg(not(target_family = "wasm"))]
pub fn on_vm_stack(f: impl FnOnce() -> ExitCode + Send + 'static) -> ExitCode {
    let worker = std::thread::Builder::new()
        .stack_size(crate::vm::VM_STACK_BYTES)
        .spawn(f);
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

/// WebAssembly has no threads (WASI preview 1 and 2 refuse to start one):
/// run on the main thread, whose stack is set when linking
/// (`.cargo/config.toml`, `-zstack-size`).
#[cfg(target_family = "wasm")]
pub fn on_vm_stack(f: impl FnOnce() -> ExitCode + Send + 'static) -> ExitCode {
    f()
}

/// The end of a run: write out what the host holds back, then the error, as
/// `render` shows it, and give the exit code.
pub fn finish(
    host: &mut dyn Host,
    result: Result<Value, RuntimeError>,
    render: impl FnOnce(&RuntimeError) -> String,
) -> ExitCode {
    let flushed = host.flush();
    let code = match &result {
        Ok(_) => 0,
        Err(e) => match e.exit_code() {
            // `env::exit(code)` (11.1): a normal end with the program's code.
            Some(code) => code,
            None => {
                eprint!("{}", render(e));
                return ExitCode::from(EXIT_RUNTIME);
            }
        },
    };
    match flushed {
        Ok(()) => ExitCode::from(code),
        Err(e) => {
            eprintln!("error[R0501]: cannot write output: {e}");
            ExitCode::from(EXIT_RUNTIME)
        }
    }
}

/// `err` for a program whose source is not there: places are the file, the
/// line and the byte in it.
pub fn render(program: &Program, err: &RuntimeError) -> String {
    let at = |pos: u32| {
        let (line, column) = program.line_col(pos);
        let file = &program.files[program.file_at(pos)];
        format!("{}:{line}:{column}", file.name)
    };
    let mut out = format!("error[{}]: {}\n", err.kind.code(), err.message);
    if let Some(span) = err.primary_span() {
        let _ = writeln!(out, "  at {}", at(span.start));
    }
    render_history(&mut out, err, &at);
    out
}

/// Innermost stack-trace entries shown for a long trace.
const TRACE_HEAD: usize = 10;
/// Outermost stack-trace entries shown for a long trace.
const TRACE_TAIL: usize = 5;

/// How an `err` got here, the notes and the stack trace. `at` writes a
/// position.
pub fn render_history(out: &mut String, err: &RuntimeError, at: &dyn Fn(u32) -> String) {
    // R0601: where the err came from and how it got here (D26, Q21).
    if let Some(trail) = &err.trail {
        let site = |s: &Site| format!("{} at {}", s.fn_name, at(s.span.start));
        if !trail.context.is_empty() {
            out.push_str("  context (outermost first):\n");
            for msg in trail.context.iter().rev() {
                let _ = writeln!(out, "    {msg}");
            }
        }
        let _ = writeln!(out, "  origin: {}", site(&trail.origin));
        if !trail.propagated.is_empty() {
            out.push_str("  propagated by `?` in:\n");
            for s in &trail.propagated {
                let _ = writeln!(out, "    {}", site(s));
            }
        }
    }
    for note in &err.notes {
        let _ = writeln!(out, "  {note}");
    }
    if !err.trace.is_empty() {
        out.push_str("stack trace (most recent call first):\n");
        // Long traces (deep recursion) keep the innermost `TRACE_HEAD` and
        // the outermost `TRACE_TAIL` entries.
        let n = err.trace.len();
        let shown: Vec<usize> = if n > TRACE_HEAD + TRACE_TAIL {
            (0..TRACE_HEAD).chain(n - TRACE_TAIL..n).collect()
        } else {
            (0..n).collect()
        };
        // Align the "at" column: width of the longest function name shown,
        // and of the largest index.
        let width = shown
            .iter()
            .map(|&i| err.trace[i].fn_name.chars().count())
            .max()
            .unwrap_or(0);
        let iw = (n - 1).to_string().len();
        for (k, &i) in shown.iter().enumerate() {
            if k > 0 && shown[k - 1] + 1 != i {
                let omitted = i - shown[k - 1] - 1;
                let _ = writeln!(out, "  {:iw$}  ... {omitted} frames omitted ...", "");
            }
            let t = &err.trace[i];
            // A built-in running a callback (`<native map>`, M8) has no
            // source position.
            if t.native {
                let _ = writeln!(out, "  {i:>iw$}: {}", t.fn_name);
                continue;
            }
            let place = at(t.span.start);
            let _ = writeln!(out, "  {i:>iw$}: {:<width$} at {place}", t.fn_name);
            if t.tail_calls > 0 {
                let s = if t.tail_calls == 1 { "" } else { "s" };
                let _ = writeln!(
                    out,
                    "  {:iw$}  (... {} tail call{s} elided ...)",
                    "", t.tail_calls
                );
            }
        }
    }
}
