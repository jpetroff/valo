//! # Helpers of several test files (`tests/common/`)
//!
//! **What this file is:** the environment in which tests run `valo`, so that
//! the results are the same on every machine, and (Linux) a terminal for it
//! ([`pty`]) with what is seen in its window ([`screen`]). Use it with
//! `mod common;`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

// Every test file uses only a part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "linux")]
pub mod pty;
#[cfg(target_os = "linux")]
pub mod screen;

/// Variables that programs may look at to see what the terminal can do.
const UNSET: &[&str] = &[
    "CLICOLOR",
    "CLICOLOR_FORCE",
    "COLORTERM",
    "COLUMNS",
    "FORCE_COLOR",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "LINES",
    "TERM",
];

/// The extension libraries, `libs/` of the repository.
pub fn libs() -> PathBuf {
    let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../libs");
    libs.canonicalize().expect("libs/ exists")
}

/// The same environment on every machine: no colours, nothing known about the
/// terminal, libraries from `libs/`.
pub fn set_env(cmd: &mut Command) {
    for name in UNSET {
        cmd.env_remove(name);
    }
    cmd.env("NO_COLOR", "1").env("VALO_PATH", libs());
    // Tests of the cache turn it on in a folder of their own (12.10).
    cmd.env("VALO_CACHE", "off");
}
