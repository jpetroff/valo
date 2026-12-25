//! # `valo_vm` — the valo runtime and bytecode format
//!
//! This crate owns everything needed to *execute* valo programs. It
//! deliberately does not depend on the compiler, so a VM-only build (for
//! example for WASM, or for running precompiled `.vlc` files) stays small, in
//! the same way Lua can run `luac` output without the parser.
//!
//! ## Map of the crate
//!
//! | File            | Contents                                                        | Chapter in `docs/` |
//! |-----------------|-----------------------------------------------------------------|--------------------|
//! | [`opcode`]      | instruction set (`OpCode`) and 32-bit encoding (`Instr`)         | 05-bytecode-format |
//! | [`chunk`]       | compiled functions (`Proto`), whole programs (`Program`), constants | 05-bytecode-format |
//! | [`disasm`]      | bytecode → readable text (`--dump bytecode`)                     | 05-bytecode-format |
//! | [`value`]       | runtime values (`Value`)                                         | 07-virtual-machine |
//! | [`vm`]          | the interpreter loop (`Vm`), arithmetic semantics                | 07-virtual-machine |
//! | [`signature`]   | whether a function fits a function type (S32)                    | 07-virtual-machine |
//! | [`host`]        | the door to the outside world (`Host`, `StdHost`, `TestHost`)    | 07-virtual-machine |
//! | [`error`]       | runtime errors (`RuntimeError`, `ErrorKind`, `R####` codes)      | 08-errors-and-diagnostics |
//! | [`builtins`]    | native functions (`print`, `int`, `float`)                       | 07-virtual-machine |
//! | [`capability`]  | parts a build or host may lack: `Cap`, `Caps` (12.8)              | 07-virtual-machine |
//! | [`restricted`]  | a host that offers only what it is told to (12.8)                | 07-virtual-machine |
//! | [`link`]        | functions of a Rust application (12.4)                           | 16-embedding       |
//! | [`artifact`]    | compiled programs as bytes, `.vlc` (12.5)                        | 16-embedding       |
//! | [`verify`]      | checks of a program that was read (12.5)                         | 16-embedding       |
//! | [`debug`]       | debugger hook (`DebugHook`), paused-VM view, line table          | 13-debugger |
//! | [`format`](mod@format) | format specs `'{x:>8}'` (S34)                                | 07-virtual-machine |
//! | [`text`]        | the built-ins behind the text operators (S34)                    | 07-virtual-machine |
//! | [`tty`]         | keys, raw mode, the width of a text (S35)                        | 07-virtual-machine |
//! | [`json`]        | JSON text to values and back (serde_json)                        | 07-virtual-machine |
//! | `bin/valo-vm.rs`| standalone bytecode runner (placeholder until M11)               | 09-driver-and-cli |
//!
//! ## Comment conventions used in every source file
//!
//! - The `//!` block at the top of a file is its **guide**: what it does,
//!   where it sits in the pipeline, a "where to change things" table, and the
//!   Rust features it uses (explained in `docs/impl/01-rust-primer.md`).
//! - `/// ...` documents the item below it (shown by `cargo doc --open`).
//! - `// RUST: ...` explains a Rust language feature at the point it is used.
//! - `// EXTEND: ...` marks the place to edit when adding a feature.
//!   Search for it: `grep -rn "EXTEND" vm compiler`.

// RUST: `pub mod x;` declares a module whose code lives in `src/x.rs` and
// makes it visible to other crates (the compiler uses `valo_vm::chunk`, ...).
pub mod artifact;
pub mod builtins;
pub mod capability;
pub mod chunk;
pub mod codec;
pub mod collect;
pub mod debug;
pub mod disasm;
pub mod error;
pub mod event;
pub mod files;
pub mod format;
pub mod host;
// Without the feature `json` (12.8) nothing calls it: a stand-in with the
// same functions keeps `serde_json` out of the build.
#[cfg_attr(not(feature = "json"), path = "json_off.rs")]
pub mod json;
pub mod link;
pub mod net;
pub mod opcode;
pub mod portable;
pub mod process;
pub mod restricted;
pub mod runner;
pub mod signature;
pub mod state;
pub mod state_loop;
pub mod suggest;
pub mod task;
pub mod text;
pub mod tty;
pub mod value;
pub mod verify;
pub mod vm;

/// Version of this crate, as declared in `Cargo.toml`.
// RUST: `env!` reads an environment variable at *compile* time; Cargo sets
// `CARGO_PKG_VERSION` from the `version` field of Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
