//! # Functions of the application (`module.rs`, 12.6)
//!
//! A [`Module`] is what a program imports: `import app` for `Module::new("app")`.
//! Its functions are Rust functions or closures with up to eight arguments.
//! Their types come from the Rust types (`convert.rs`), and are compared with
//! the declarations the program was compiled with when it is loaded.

use valo_vm::builtins::NATIVES;
use valo_vm::chunk::FnSig;
use valo_vm::link::{Binding, Callback, Reply};

use crate::convert::{Answer, Boundary, FromValo};
use crate::error::RegistrationError;

/// Functions of the application that programs can import together.
pub struct Module<'h> {
    pub(crate) name: String,
    pub(crate) functions: Vec<Binding<'h>>,
}

/// A name as valo writes them.
fn is_name(name: &str) -> bool {
    !name.starts_with(|c: char| c.is_numeric())
        && !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Whether valo has a module or type of this name.
pub(crate) fn check_module(name: &str) -> Result<(), RegistrationError> {
    if !is_name(name) {
        return Err(RegistrationError::InvalidName(name.into()));
    }
    if NATIVES.iter().any(|n| n.path().0 == Some(name)) {
        return Err(RegistrationError::Reserved(name.into()));
    }
    Ok(())
}

impl<'h> Module<'h> {
    /// An empty module. `Engine::register` checks the name.
    pub fn new(name: impl Into<String>) -> Module<'h> {
        Module {
            name: name.into(),
            functions: Vec::new(),
        }
    }

    /// Add the function `name`.
    ///
    /// `f` may keep state and borrow from the application. It runs on the
    /// thread of the program and cannot call back into it. If it panics, the
    /// panic passes through the program, which cannot be called afterwards.
    pub fn function<Args, F>(mut self, name: &str, f: F) -> Result<Module<'h>, RegistrationError>
    where
        F: HostFunction<'h, Args>,
    {
        if !is_name(name) {
            return Err(RegistrationError::InvalidName(name.into()));
        }
        let path = format!("{}::{name}", self.name);
        if self.functions.iter().any(|b| b.name == path) {
            return Err(RegistrationError::Duplicate(path));
        }
        self.functions.push(Binding {
            name: path,
            sig: F::sig(),
            call: f.into_callback(),
        });
        Ok(self)
    }
}

/// A Rust function that programs can call. `Args` tells functions with
/// different numbers of arguments apart; the compiler finds it.
// RUST: one closure type could implement `FnMut` for several argument lists.
// `Args` makes the implementations below different traits.
pub trait HostFunction<'h, Args> {
    /// Its type in valo.
    #[doc(hidden)]
    fn sig() -> FnSig;
    /// What the VM calls.
    #[doc(hidden)]
    fn into_callback(self) -> Callback<'h>;
}

macro_rules! functions {
    ($($t:ident)*) => {
        impl<'h, Func, R, $($t),*> HostFunction<'h, ($($t,)*)> for Func
        where
            Func: FnMut($($t),*) -> R + 'h,
            R: Answer,
            $($t: FromValo),*
        {
            fn sig() -> FnSig {
                FnSig {
                    params: vec![$(<$t as Boundary>::valo_type()),*],
                    ret: R::valo_type(),
                    declared: true,
                }
            }

            fn into_callback(mut self) -> Callback<'h> {
                Box::new(move |args| {
                    #[allow(unused_mut, unused_variables)]
                    let mut args = args.iter();
                    // The VM compared the types when it loaded the program,
                    // and the arguments with them.
                    $(
                        #[allow(non_snake_case)]
                        let Some($t) = args.next().and_then($t::from_value) else {
                            return Reply::Err("an argument of another type".into());
                        };
                    )*
                    self($($t),*).into_reply()
                })
            }
        }
    };
}
functions!();
functions!(A);
functions!(A B);
functions!(A B C);
functions!(A B C D);
functions!(A B C D E);
functions!(A B C D E F);
functions!(A B C D E F G);
functions!(A B C D E F G H);
