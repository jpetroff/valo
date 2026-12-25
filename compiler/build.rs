//! Build script of the `valo` CLI: records when and from what it was built,
//! for `valo --version` (`VERSION` in `src/main.rs`).
//!
//! Sets four compile-time variables (read with `env!`):
//!
//! | variable            | value                                   | override with        |
//! |---------------------|-----------------------------------------|----------------------|
//! | `VALO_BUILD_DATE`   | UTC date and time, `2026-12-10 16:20 UTC` | `SOURCE_DATE_EPOCH` (seconds) |
//! | `VALO_BUILD_BRANCH` | the git branch checked out              | `VALO_BUILD_BRANCH`  |
//! | `VALO_BUILD_COMMIT` | short commit hash                       | `VALO_BUILD_COMMIT`  |
//! | `VALO_BUILD_SOURCES` | hash of the sources, for the cache (12.10) | –                 |
//!
//! Outside a git checkout (a crates.io download, a source tarball) branch
//! and commit are `unknown`. A detached HEAD (CI checking out a tag or a
//! pull request) takes the branch from GitHub Actions' variables.
//!
//! Cargo reruns this script when the commit, the branch or a source file of the
//! compiler or the VM changes, not on every build. Release builds (CI) always
//! start fresh.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    println!("cargo:rerun-if-env-changed=VALO_BUILD_BRANCH");
    println!("cargo:rerun-if-env-changed=VALO_BUILD_COMMIT");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    watch_git();

    let branch = env("VALO_BUILD_BRANCH")
        .or_else(|| git(&["symbolic-ref", "--short", "-q", "HEAD"]))
        .or_else(|| env("GITHUB_HEAD_REF"))
        .or_else(|| env("GITHUB_REF_NAME"))
        .unwrap_or_else(|| "unknown".into());
    let commit = env("VALO_BUILD_COMMIT")
        .or_else(|| git(&["rev-parse", "--short=10", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    let seconds = env("SOURCE_DATE_EPOCH")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
        });

    println!("cargo:rustc-env=VALO_BUILD_SOURCES={}", sources());
    println!("cargo:rustc-env=VALO_BUILD_DATE={}", utc(seconds));
    println!("cargo:rustc-env=VALO_BUILD_BRANCH={branch}");
    println!("cargo:rustc-env=VALO_BUILD_COMMIT={commit}");
}

/// A hash of the sources of the compiler and the VM: what one compiler kept is
/// nothing for another one (`src/cache.rs`, 12.10). Downloaded from crates.io
/// the VM is elsewhere; then its version, which `cache.rs` adds, has to do.
fn sources() -> String {
    let package = std::path::PathBuf::from(env("CARGO_MANIFEST_DIR").unwrap_or_default());
    let mut files = Vec::new();
    for dir in ["src", "../vm/src"] {
        let dir = package.join(dir);
        if dir.is_dir() {
            println!("cargo:rerun-if-changed={}", dir.display());
            list(&dir, &mut files);
        }
    }
    files.sort();
    let mut hash = DefaultHasher::new();
    env("CARGO_PKG_VERSION").hash(&mut hash);
    for file in files {
        // Not where the package is.
        file.strip_prefix(&package).unwrap_or(&file).hash(&mut hash);
        std::fs::read(&file).unwrap_or_default().hash(&mut hash);
    }
    format!("{:016x}", hash.finish())
}

/// All files in `dir` and the folders in it.
fn list(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match entry.path() {
            path if path.is_dir() => list(&path, out),
            path => out.push(path),
        }
    }
}

/// A non-empty environment variable.
fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// The trimmed stdout of a successful `git` command.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// Rerun when HEAD moves: a new commit, or another branch checked out.
/// Only files that exist: Cargo reruns the script on every build for a
/// missing one (a branch whose ref sits in `packed-refs`).
fn watch_git() {
    let mut files = vec!["HEAD".to_string(), "packed-refs".to_string()];
    if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
        files.push(reference);
    }
    for file in files {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", &file])
            && std::path::Path::new(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

/// `seconds` since 1970 as `YYYY-MM-DD HH:MM UTC` (Howard Hinnant's
/// days-to-civil algorithm, so the build needs no date library).
fn utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rem = seconds % 86_400;
    let (hour, minute) = (rem / 3600, rem % 3600 / 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}
