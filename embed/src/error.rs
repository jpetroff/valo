//! # What can go wrong (`error.rs`, 12.6)
//!
//! | When | Error |
//! |---|---|
//! | a module is put together | [`RegistrationError`] |
//! | a program is loaded | [`LoadError`] |
//! | a function is called | [`CallError`] |
//!
//! All of them own their text and positions: they outlive the program, and can
//! go to another thread. An `err` that a valo function *returns* is none of
//! these, but a value ([`ValoError`](crate::ValoError)).

use std::fmt;

use valo_vm::artifact::ArtifactError;
use valo_vm::capability::Missing;
use valo_vm::chunk::{Program, SrcSpan};
use valo_vm::error::RuntimeError;
use valo_vm::link::LinkError;

/// A place in the source of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// The file, relative to the package it was compiled in.
    pub file: String,
    /// The line, from 1.
    pub line: u32,
    /// The byte in the line, from 1.
    pub column: u32,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}

/// `None` for a place that is not in the source.
pub(crate) fn location(program: &Program, span: SrcSpan) -> Option<Location> {
    if span == SrcSpan::default() {
        return None;
    }
    let (line, column) = program.line_col(span.start);
    Some(Location {
        file: program.files[program.file_at(span.start)].name.to_string(),
        line,
        column,
    })
}

/// A function that was running when a program failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Its name.
    pub function: String,
    /// Where in it; `None` for a built-in.
    pub location: Option<Location>,
}

/// A program failed: a division by zero, a value of the wrong type, … Its
/// functions can be called again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// The code: `R0102`.
    pub code: &'static str,
    /// What happened.
    pub message: String,
    /// More about it, a line each.
    pub notes: Vec<String>,
    /// The functions that were running, the innermost first.
    pub trace: Vec<Frame>,
}

/// How many frames `Display` shows at each end of a long trace.
const SHOWN: usize = 8;

impl Fault {
    pub(crate) fn new(e: &RuntimeError, program: &Program) -> Fault {
        let frame = |t: &valo_vm::error::TraceEntry| Frame {
            function: t.fn_name.to_string(),
            location: location(program, t.span),
        };
        let mut notes = e.notes.clone();
        if let Some(trail) = &e.trail {
            notes.extend(trail.context.iter().rev().map(|c| format!("context: {c}")));
            if let Some(at) = location(program, trail.origin.span) {
                notes.push(format!("the err was made at {at}"));
            }
        }
        Fault {
            code: e.kind.code(),
            message: e.message.clone(),
            notes,
            trace: e.trace.iter().map(frame).collect(),
        }
    }

    /// Where it happened: the innermost place in the source.
    pub fn location(&self) -> Option<&Location> {
        self.trace.iter().find_map(|f| f.location.as_ref())
    }
}

impl fmt::Display for Fault {
    /// The error, its notes and the trace, a line each.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error[{}]: {}", self.code, self.message)?;
        for note in &self.notes {
            write!(f, "\n  {note}")?;
        }
        let n = self.trace.len();
        for (i, frame) in self.trace.iter().enumerate() {
            if n > 2 * SHOWN && (SHOWN..n - SHOWN).contains(&i) {
                if i == SHOWN {
                    write!(f, "\n  … {} more", n - 2 * SHOWN)?;
                }
                continue;
            }
            write!(f, "\n  in {}", frame.function)?;
            if let Some(at) = &frame.location {
                write!(f, " at {at}")?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for Fault {}

/// A module or function that cannot be offered to programs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationError {
    /// Not a name in valo.
    InvalidName(String),
    /// Valo has a module or type of this name.
    Reserved(String),
    /// There is one of this name already.
    Duplicate(String),
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistrationError::InvalidName(n) => write!(f, "`{n}` is not a name in valo"),
            RegistrationError::Reserved(n) => write!(f, "valo has a module or type `{n}`"),
            RegistrationError::Duplicate(n) => write!(f, "`{n}` is registered twice"),
        }
    }
}

impl std::error::Error for RegistrationError {}

/// Why a program did not start. Unless it is `Fault` or `Exit`, none of its
/// code ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The bytes are no program for this version of valo.
    Artifact(ArtifactError),
    /// It needs what this build of `valo-embed` or the host does not offer.
    Capabilities(Vec<Missing>),
    /// The functions it calls are not registered, or have other types.
    Link(Vec<LinkError>),
    /// Its top-level code failed.
    Fault(Fault),
    /// Its top-level code called `env::exit`.
    Exit(u8),
}

/// `a; b`.
fn list<T: fmt::Display>(f: &mut fmt::Formatter<'_>, what: &str, all: &[T]) -> fmt::Result {
    f.write_str(what)?;
    for (i, e) in all.iter().enumerate() {
        write!(f, "{}{e}", if i == 0 { ": " } else { "; " })?;
    }
    Ok(())
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Artifact(e) => write!(f, "{e}"),
            LoadError::Capabilities(all) => list(f, "the program cannot start", all),
            LoadError::Link(all) => list(f, "the program does not fit the application", all),
            LoadError::Fault(e) => write!(f, "{e}"),
            LoadError::Exit(code) => write!(f, "the program ended with exit code {code}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Why a call gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The program has no `pub fn` of this name in its main file.
    Unknown(String),
    /// The function failed. The arguments may be the reason: R0207 for their
    /// number, R0204 for a type. The program can be called again.
    Fault(Fault),
    /// It returned something else than the application asked for. What it did
    /// is done.
    Type {
        /// The function.
        function: String,
        /// `expected int, got str ('a')`.
        message: String,
    },
    /// It called `env::exit`. The program is closed.
    Exit(u8),
    /// The program is closed: it called `env::exit`, or a function of the
    /// application panicked in it.
    Closed,
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CallError::Unknown(name) => write!(f, "the program has no public function `{name}`"),
            CallError::Fault(e) => write!(f, "{e}"),
            CallError::Type { message, .. } => f.write_str(message),
            CallError::Exit(code) => write!(f, "the program ended with exit code {code}"),
            CallError::Closed => f.write_str("the program is closed"),
        }
    }
}

impl std::error::Error for CallError {}
