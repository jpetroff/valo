//! # `valo_embed` — Valo programs inside a Rust application (phase 12)
//!
//! An application compiles its Valo sources in `build.rs` with
//! `valo-compiler`, includes the bytes in its executable, and runs them with
//! this crate. The compiler is a build dependency only: the executable holds
//! the VM and the bytecode.
//!
//! The plan is in `notes/phase-12-embedding.md`.

/// Version of this crate, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
