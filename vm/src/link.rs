//! # Functions of an application (`link.rs`, 12.4)
//!
//! **What this file is:** a Rust application gives a VM functions
//! ([`Binding`]) before it loads a program. Loading looks up every function
//! the program calls (`Program::imports`) by name and compares the types; a
//! program that needs what is not there does not start.
//!
//! **How a call works:** the global slot of such a function holds a
//! [`HostFn`]: which import it is, its name and types. The Rust closure stays
//! in the VM. `Vm::call` checks the arguments, hands them over, and checks what
//! comes back. The closure does not get the VM, so it cannot call back into
//! the program, and no frame is ever above it.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.
//!
//! ## Where to change things
//!
//! | I want to…                           | Look at                         |
//! |--------------------------------------|---------------------------------|
//! | change when two types are the same   | `same_type`                     |
//! | change how a function is called      | `Vm::call_host` in `vm.rs`      |
//! | convert between Rust and valo values | `embed/src/convert.rs`          |

use std::fmt;

use crate::chunk::{FnSig, HostImport, Program, Type};
use crate::value::Value;

/// What a function of an application returns.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// A value of the declared type.
    Value(Value),
    /// The `err` of a `T ! err`, with this text. The VM makes it, because it
    /// remembers the place of the call.
    Err(String),
}

/// The Rust side of a function. The arguments have the declared types.
// RUST: `FnMut` may change what it captured; `'h` lets it borrow from the
// application for as long as the VM lives.
pub type Callback<'h> = Box<dyn FnMut(Vec<Value>) -> Reply + 'h>;

/// A function that an application offers.
pub struct Binding<'h> {
    /// Its path: `app::double`.
    pub name: String,
    /// The types it takes and returns.
    pub sig: FnSig,
    /// What it does.
    pub call: Callback<'h>,
}

impl fmt::Debug for Binding<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, shown(&self.sig))
    }
}

/// The value of a function of the application: no code, only which it is.
#[derive(Debug, PartialEq)]
pub struct HostFn {
    /// Its place in `Program::imports`.
    pub index: u32,
    /// Its declaration.
    pub import: HostImport,
}

/// Why a program does not fit an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// The application has no such function.
    Unknown {
        /// The path of the function.
        name: String,
    },
    /// It has other types.
    Types {
        /// The path of the function.
        name: String,
        /// The type the program was compiled with.
        declared: String,
        /// The type of the application's function.
        provided: String,
    },
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Unknown { name } => write!(f, "no application provides `{name}`"),
            LinkError::Types {
                name,
                declared,
                provided,
            } => write!(
                f,
                "`{name}` is declared as `{declared}`, but the application provides `{provided}`"
            ),
        }
    }
}

impl std::error::Error for LinkError {}

fn shown(sig: &FnSig) -> String {
    sig.as_type(sig.params.len()).to_string()
}

/// For each import of `program` its place in `offered`, or all reasons why it
/// does not fit. What the program does not use may stay unused.
pub fn link(program: &Program, offered: &[Binding<'_>]) -> Result<Vec<usize>, Vec<LinkError>> {
    let mut places = Vec::new();
    let mut errors = Vec::new();
    for want in &program.imports {
        match offered.iter().position(|b| *b.name == *want.name) {
            None => errors.push(LinkError::Unknown {
                name: want.name.to_string(),
            }),
            Some(i) if same_sig(&want.sig, &offered[i].sig) => places.push(i),
            Some(i) => errors.push(LinkError::Types {
                name: want.name.to_string(),
                declared: shown(&want.sig),
                provided: shown(&offered[i].sig),
            }),
        }
    }
    if errors.is_empty() {
        Ok(places)
    } else {
        Err(errors)
    }
}

fn same_sig(a: &FnSig, b: &FnSig) -> bool {
    a.params.len() == b.params.len()
        && a.params.iter().zip(&b.params).all(|(a, b)| same_type(a, b))
        && same_type(&a.ret, &b.ret)
}

/// Whether two types are the same: exactly, but the members of a union may
/// come in another order (`none | int`).
pub fn same_type(a: &Type, b: &Type) -> bool {
    match (a, b) {
        (Type::List(a), Type::List(b)) => same_type(a, b),
        (Type::Result(a, _), Type::Result(b, _)) => same_type(a, b),
        (Type::Union(a), Type::Union(b)) => {
            let all = |a: &[Type], b: &[Type]| a.iter().all(|t| b.iter().any(|u| same_type(t, u)));
            all(a, b) && all(b, a)
        }
        _ => a == b,
    }
}
