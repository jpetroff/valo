//! # `valo_embed` — valo programs inside a Rust application (phase 12)
//!
//! The application compiles its programs in `build.rs` and puts the bytecode
//! into its executable. This crate runs it. The compiler is a build dependency
//! only; there are no files to ship, and nothing is compiled at run time.
//!
//! ```toml
//! [dependencies]
//! valo-embed = "0.1"
//!
//! [build-dependencies]
//! valo-compiler = { version = "0.1", default-features = false }
//! ```
//!
//! What a program can call is declared in a file, in valo:
//!
//! ```text
//! pub fn double(n: int) -> int            api/app.vla
//! ```
//!
//! ```text
//! import app                              scripts/pricing.vl
//! pub fn price(x: int) -> int = app::double(x + 2)
//! ```
//!
//! `build.rs` compiles it with `valo_compiler::embed::Builder`:
//!
//! ```no_run
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! valo_compiler::embed::Builder::new()
//!     .module_file("app", "api/app.vla")
//!     .compile_to_out_dir("scripts/pricing.vl", "pricing.vlc")?;
//! # Ok(()) }
//! ```
//!
//! The application provides the function and calls the program:
//!
//! ```
//! use valo_embed::{Engine, Module, RestrictedHost};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let pricing = valo_compiler::embed::Builder::new()
//! #     .root("tests/consumer").module_file("app", "api/app.vla")
//! #     .compile("scripts/pricing.vl")?.bytes;
//! // const PRICING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pricing.vlc"));
//! # let PRICING = &pricing[..];
//! let mut host = RestrictedHost::new();
//! let mut calls = 0;
//! {
//!     let app = Module::new("app").function("double", |n: i64| {
//!         calls += 1;
//!         n.saturating_mul(2)
//!     })?;
//!     let mut engine = Engine::new();
//!     engine.register(app)?;
//!     let mut instance = engine.load(&mut host, PRICING)?;
//!     let price: i64 = instance.call("price", (19,))?;
//!     assert_eq!(price, 42);
//!     instance.finish()?;
//! }
//! assert_eq!(calls, 1);
//! # Ok(()) }
//! ```
//!
//! ## What to know
//!
//! - **Types** are in [`convert`]. They are compared when the program is
//!   loaded: declarations and Rust functions that differ are a [`LoadError`].
//! - **Failing**: a [`CallError`] has code, message and trace, and the program
//!   can be called again. An `err` that a function returns is a value, see
//!   [`ValoResult`].
//! - **What a program may do** is decided three times: by the builder
//!   (`allow`), by the features of this crate, and by the host. The default is
//!   nothing. [`RestrictedHost`] also says where output goes.
//! - **Threads**: everything here stays on one thread. Tasks (`task::spawn`)
//!   do not run in embedded programs.
//! - **Stack**: see [`Engine::nesting`].
//! - **Cost**: decode a program once ([`Script`]), start it as often as you
//!   like, and call an [`Instance`] as often as you can.
//! - **Programs that change** while the application runs: the feature `compile`
//!   adds `Builder` and `Script::compile`, and with them the compiler.
//! - **Trust**: load only bytecode that your own compiler wrote. Nothing
//!   limits the time and memory of a program.
//!
//! What a function captures must live as long as the program:
//!
//! ```compile_fail
//! # use valo_embed::Module;
//! fn module() -> Module<'static> {
//!     let mut calls = 0;
//!     Module::new("app").function("tick", || { calls += 1; }).unwrap()
//! }
//! ```
//!
//! A program cannot go to another thread:
//!
//! ```compile_fail
//! # fn f(script: valo_embed::Script) {
//! std::thread::spawn(move || script.exports());
//! # }
//! ```
//!
//! `none` inside of `none` cannot be told apart, so this is no type:
//!
//! ```compile_fail
//! # use valo_embed::Module;
//! Module::new("app").function("f", |x: Option<Option<i64>>| 1);
//! ```
//!
//! ## Files
//!
//! | File | Contents |
//! |---|---|
//! | `engine.rs` | `Script`, `Engine`, `Instance` |
//! | `module.rs` | `Module`, functions of the application |
//! | `convert.rs` | Rust types and valo types |
//! | `error.rs` | errors, and places in the source |

pub mod convert;
mod engine;
mod error;
mod module;

#[cfg(feature = "compile")]
pub use valo_compiler::embed::{BuildError, Builder};

pub use convert::{ValoError, ValoResult};
pub use engine::{Engine, Export, Instance, NESTING, Script};
pub use error::{CallError, Fault, Frame, LoadError, Location, RegistrationError};
pub use module::{HostFunction, Module};

// What applications need of the VM, so that they depend on one crate.
pub use valo_vm::artifact::ArtifactError;
pub use valo_vm::capability::{Cap, Caps, Lacks, Missing};
pub use valo_vm::host::{Host, StdHost};
pub use valo_vm::link::LinkError;
pub use valo_vm::restricted::{Output, RestrictedHost};

/// The stack of a thread on which programs can use everything valo allows
/// (`Engine::nesting(200)`), also in unoptimised builds.
pub const STACK_BYTES: usize = valo_vm::vm::VM_STACK_BYTES;

/// Version of this crate, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
