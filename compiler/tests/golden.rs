//! # Golden tests (`tests/golden.rs`)
//!
//! **What this file is:** an end-to-end test runner. Every
//! `tests/golden/**/<name>.vl` program is run with the real `valo` binary
//! and its stdout, stderr and exit code are compared with files next to it:
//!
//! | file              | meaning                                              |
//! |-------------------|------------------------------------------------------|
//! | `<name>.vl`       | the program                                          |
//! | `<name>.stdout`   | expected standard output (required, may be empty)   |
//! | `<name>.stderr`   | expected standard error (absent = must be empty)    |
//! | `<name>.exit`     | expected exit code (absent = 0)                      |
//! | `<name>.args`     | extra `run` flags, e.g. `--echo`, before the file (optional) |
//! | `<name>.argv`     | arguments for the program, after the file: `env::args()` (optional, 11.1) |
//! | `<name>.stdin`    | standard input to feed (optional)                    |
//! | `<name>.env`      | environment, one `KEY=VALUE` per line; `KEY` alone removes it (optional, L1) |
//! | `<name>.files/`   | fixtures copied next to the program (optional, M7)  |
//! | `<name>.events`   | timed keys, window sizes and HTTP clients on a virtual clock: `valo --events` (optional, 10.1, 11.5) |
//!
//! **How to add a test:** create `tests/golden/<area>/<topic>/<name>.vl` (folders:
//! `tests/golden/README.md`) and a
//! `<name>.stdout` with the output you *expect* (write it by hand first), then
//! run `cargo test -p valo-compiler --test golden`.
//!
//! - `VALO_BLESS=1` rewrites the expectation files from the actual output.
//!   Review the diff before committing.
//! - `VALO_GOLDEN=<substring>` runs only tests whose path contains it.
//!
//! Each program runs in a fresh directory holding only a copy of the `.vl`
//! file (and the contents of `<name>.files/`), so paths in messages are
//! stable (`name.vl:1:1`) and files the program writes go nowhere else.
//! Extension libraries are found in `libs/` of the repository (`VALO_PATH`),
//! which is called `<libs>` in the expected output. The environment says
//! nothing about a terminal (`common::set_env`).
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        // `<name>.files/` holds fixtures, not tests.
        if p.is_dir() && p.extension().is_some_and(|e| e == "files") {
            continue;
        }
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "vl") {
            out.push(p);
        }
    }
}

/// Copy the contents of directory `from` into `to` (recursively).
fn copy_dir(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("read fixtures").flatten() {
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            fs::create_dir_all(&dst).expect("create fixture dir");
            copy_dir(&src, &dst);
        } else {
            fs::copy(&src, &dst).expect("copy fixture");
        }
    }
}

fn read_opt(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok()
}

#[derive(Debug, PartialEq)]
struct Outcome {
    stdout: String,
    stderr: String,
    exit: i32,
}

/// Run a program, with compiled programs kept in `cache` if it is given.
fn run_case(vl: &Path, scratch: &Path, cache: Option<&Path>) -> Outcome {
    let name = vl.file_name().expect("file name");
    let rel = vl.strip_prefix(golden_root()).expect("under golden root");
    let dir = scratch.join(rel.with_extension(""));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create scratch dir");
    fs::copy(vl, dir.join(name)).expect("copy source");
    let fixtures = vl.with_extension("files");
    if fixtures.is_dir() {
        copy_dir(&fixtures, &dir);
    }

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
    cmd.current_dir(&dir);
    if let Some(args) = read_opt(&vl.with_extension("args")) {
        cmd.args(args.split_whitespace());
    }
    common::set_env(&mut cmd);
    if let Some(cache) = cache {
        cmd.env("VALO_CACHE", cache);
    }
    for line in read_opt(&vl.with_extension("env"))
        .unwrap_or_default()
        .lines()
    {
        match line.split_once('=') {
            Some((key, value)) => cmd.env(key, value),
            None => cmd.env_remove(line),
        };
    }
    let events = vl.with_extension("events");
    if events.is_file() {
        let local = Path::new(name).with_extension("events");
        fs::copy(&events, dir.join(&local)).expect("copy events");
        cmd.arg("--events").arg(local);
    }
    cmd.arg(name);
    if let Some(argv) = read_opt(&vl.with_extension("argv")) {
        cmd.args(argv.split_whitespace());
    }
    let stdin = read_opt(&vl.with_extension("stdin"));
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("spawn valo");
    if let Some(input) = stdin {
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait for valo");
    // Messages name a library by its full path or relative to the program.
    let libs = common::libs();
    let shown = libs.display().to_string();
    let relative = relative(&dir, &libs);
    let text = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .replace(&shown, "<libs>")
            .replace(&relative, "<libs>")
    };
    Outcome {
        stdout: text(&out.stdout),
        stderr: text(&out.stderr),
        exit: out.status.code().unwrap_or(-1),
    }
}

/// The path from folder `from` to folder `to`, as `../../to`.
fn relative(from: &Path, to: &Path) -> String {
    let mut up = PathBuf::new();
    for base in from.ancestors() {
        if let Ok(down) = to.strip_prefix(base) {
            return up.join(down).display().to_string();
        }
        up.push("..");
    }
    to.display().to_string()
}

fn golden_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

#[test]
fn golden() {
    let mut cases = Vec::new();
    collect(&golden_root(), &mut cases);
    cases.sort();
    let filter = std::env::var("VALO_GOLDEN").ok();
    let bless = std::env::var_os("VALO_BLESS").is_some();
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("golden");

    let mut failures = Vec::new();
    let mut ran = 0;
    for vl in &cases {
        let shown = vl
            .strip_prefix(golden_root())
            .unwrap_or(vl)
            .display()
            .to_string();
        if filter.as_deref().is_some_and(|f| !shown.contains(f)) {
            continue;
        }
        ran += 1;
        let got = run_case(vl, &scratch, None);
        let stdout_path = vl.with_extension("stdout");
        let stderr_path = vl.with_extension("stderr");
        let exit_path = vl.with_extension("exit");

        if bless {
            fs::write(&stdout_path, &got.stdout).expect("write .stdout");
            if got.stderr.is_empty() {
                let _ = fs::remove_file(&stderr_path);
            } else {
                fs::write(&stderr_path, &got.stderr).expect("write .stderr");
            }
            if got.exit == 0 {
                let _ = fs::remove_file(&exit_path);
            } else {
                fs::write(&exit_path, format!("{}\n", got.exit)).expect("write .exit");
            }
            continue;
        }

        let Some(want_stdout) = read_opt(&stdout_path) else {
            failures.push(format!("{shown}: missing {}", stdout_path.display()));
            continue;
        };
        let want_stderr = read_opt(&stderr_path).unwrap_or_default();
        let want_exit: i32 =
            read_opt(&exit_path).map_or(0, |s| s.trim().parse().expect("exit code"));

        let mut problems = Vec::new();
        if got.stdout != want_stdout {
            problems.push(format!(
                "stdout differs:\n{}",
                pretty_assertions::StrComparison::new(&want_stdout, &got.stdout)
            ));
        }
        if got.stderr != want_stderr {
            problems.push(format!(
                "stderr differs:\n{}",
                pretty_assertions::StrComparison::new(&want_stderr, &got.stderr)
            ));
        }
        if got.exit != want_exit {
            problems.push(format!("exit code: want {want_exit}, got {}", got.exit));
        }
        if !problems.is_empty() {
            failures.push(format!("{shown}:\n{}", problems.join("\n")));
        }
    }

    assert!(
        ran > 0 || filter.is_some(),
        "no golden tests found under {}",
        golden_root().display()
    );
    assert!(
        failures.is_empty(),
        "{} of {ran} golden tests failed (VALO_BLESS=1 to accept after review):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// Compiled programs that were kept give the same output, errors and exit
/// codes (12.10): each program runs twice with a cache, first making the entry
/// and then using it.
#[cfg(feature = "cache")]
#[test]
fn golden_from_the_cache() {
    use std::sync::Mutex;
    let mut cases = Vec::new();
    collect(&golden_root(), &mut cases);
    if let Ok(f) = std::env::var("VALO_GOLDEN") {
        cases.retain(|vl| {
            let shown = vl.strip_prefix(golden_root()).unwrap_or(vl);
            shown.display().to_string().contains(&f)
        });
    }
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    // The only entry in a folder and when it was written.
    let entry = |dir: &Path| {
        let mut files = fs::read_dir(dir).ok()?.flatten();
        let file = files.next()?;
        assert!(files.next().is_none(), "two entries in {}", dir.display());
        Some((file.file_name(), file.metadata().ok()?.modified().ok()?))
    };
    let check = |vl: &Path| -> Result<(), String> {
        let rel = vl.strip_prefix(golden_root()).expect("a golden program");
        let cache = tmp.join("golden-cache").join(rel);
        let _ = fs::remove_dir_all(&cache);
        let run = || run_case(vl, &tmp.join("golden-cached"), Some(&cache));
        let want = Outcome {
            stdout: read_opt(&vl.with_extension("stdout")).unwrap_or_default(),
            stderr: read_opt(&vl.with_extension("stderr")).unwrap_or_default(),
            exit: read_opt(&vl.with_extension("exit"))
                .map_or(0, |s| s.trim().parse().expect("exit code")),
        };
        for what in ["made", "used"] {
            let before = entry(&cache);
            let got = run();
            if got != want {
                return Err(format!("{}, entry {what}: {got:#?}", rel.display()));
            }
            // (Programs with errors have no entry.)
            if what == "used" && before != entry(&cache) {
                return Err(format!("{}: compiled again", rel.display()));
            }
            if what == "used" && want.exit != 2 && before.is_none() {
                return Err(format!("{}: nothing was kept", rel.display()));
            }
        }
        Ok(())
    };
    let (queue, failures) = (Mutex::new(cases), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let Some(vl) = queue.lock().expect("no panic").pop() else {
                        return;
                    };
                    if let Err(e) = check(&vl) {
                        failures.lock().expect("no panic").push(e);
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().expect("no panic");
    assert!(
        failures.is_empty(),
        "{}:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
