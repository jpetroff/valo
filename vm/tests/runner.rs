//! # `valo-vm` runs what `valo` runs (`tests/runner.rs`, 12.9)
//!
//! Every golden program of the compiler that needs no flags is compiled to a
//! file and run by the `valo-vm` executable: output, exit code and stack trace
//! are the expected ones of `valo FILE`. Then the command line itself.
//!
//! **Textbook chapter:** `docs/impl/09-driver-and-cli.md`.

// The programs use the whole standard library.
#![cfg(feature = "full")]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

use valo_compiler::capabilities::Target;
use valo_compiler::modules::DiskLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program};
use valo_vm::artifact;

fn valo_vm() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo-vm"));
    // As `common::set_env` of the compiler's tests.
    for name in [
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
    ] {
        cmd.env_remove(name);
    }
    cmd.env("NO_COLOR", "1");
    cmd
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .unwrap()
}

/// An empty folder for a test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("runner")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The bytecode of the program `dir/name`, or `None` if it has errors.
fn compile(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let path = dir.join(name);
    let mut sm = SourceMap::new(name, fs::read_to_string(&path).ok()?);
    let key = DiskLoader::locate(&path).key;
    let loader = DiskLoader::new(vec![repository().join("libs")]);
    // As `valo build`.
    let opts = CompileOptions {
        target: Target::native(),
        ..CompileOptions::default()
    };
    let program = compile_program(&mut sm, &key, &loader, opts).ok()?;
    Some(artifact::encode(&program).unwrap())
}

fn programs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() && p.extension().is_none_or(|e| e != "files") {
            programs(&p, out);
        } else if p.extension().is_some_and(|e| e == "vl") {
            out.push(p);
        }
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let to = to.join(entry.file_name());
        match entry.path() {
            dir if dir.is_dir() => copy_dir(&dir, &to),
            file => drop(fs::copy(file, to).unwrap()),
        }
    }
}

fn run(mut cmd: Command, stdin: Option<String>) -> Output {
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        // (It may end without reading everything.)
        let _ = child.stdin.take().unwrap().write_all(text.as_bytes());
    }
    child.wait_with_output().unwrap()
}

/// The names of the functions in a stack trace, with their places.
fn trace(stderr: &str) -> Vec<String> {
    let lines = stderr.lines().skip_while(|l| !l.starts_with("stack trace"));
    lines
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// `None` if the program does not run or needs more than a file.
fn compare(vl: &Path) -> Option<Result<(), String>> {
    let expected = |e: &str| fs::read_to_string(vl.with_extension(e)).ok();
    if expected("args").is_some() || expected("events").is_some() {
        return None;
    }
    let shown = vl.strip_prefix(repository()).unwrap().with_extension("");
    let dir = scratch(&format!("golden/{}", shown.display()));
    let name = vl.file_name().unwrap().to_str().unwrap();
    fs::copy(vl, dir.join(name)).unwrap();
    if vl.with_extension("files").is_dir() {
        copy_dir(&vl.with_extension("files"), &dir);
    }
    let bytes = compile(&dir, name)?;
    // In place of the source, which is not needed: programs print this name.
    fs::write(dir.join(name), bytes).unwrap();

    let mut cmd = valo_vm();
    cmd.current_dir(&dir);
    for line in expected("env").unwrap_or_default().lines() {
        match line.split_once('=') {
            Some((key, value)) => cmd.env(key, value),
            None => cmd.env_remove(line),
        };
    }
    cmd.arg(name);
    cmd.args(expected("argv").unwrap_or_default().split_whitespace());
    let got = run(cmd, expected("stdin"));

    // As the golden tests write it.
    let libs = repository().join("libs").display().to_string();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace(&libs, "<libs>");
    let (stdout, stderr) = (text(&got.stdout), text(&got.stderr));
    let exit = expected("exit").map_or(0, |e| e.trim().parse().unwrap());
    let mut wrong = Vec::new();
    if Some(&stdout) != expected("stdout").as_ref() {
        wrong.push(format!("stdout:\n{stdout}"));
    }
    if got.status.code() != Some(exit) {
        wrong.push(format!("exit {:?}, not {exit}", got.status.code()));
    }
    let expected = expected("stderr").unwrap_or_default();
    if trace(&stderr) != trace(&expected) {
        wrong.push(format!("trace of\n{stderr}\nnot of\n{expected}"));
    }
    Some(match wrong.is_empty() {
        true => Ok(()),
        false => Err(format!("{}: {}", shown.display(), wrong.join("\n"))),
    })
}

#[test]
fn golden_programs() {
    let mut all = Vec::new();
    programs(&repository().join("compiler/tests/golden"), &mut all);
    let (queue, failures, ran) = (Mutex::new(all), Mutex::new(Vec::new()), Mutex::new(0));
    std::thread::scope(|s| {
        for _ in 0..4 {
            let work = || {
                loop {
                    let Some(vl) = queue.lock().unwrap().pop() else {
                        return;
                    };
                    match compare(&vl) {
                        Some(Ok(())) => *ran.lock().unwrap() += 1,
                        Some(Err(e)) => failures.lock().unwrap().push(e),
                        None => {}
                    }
                }
            };
            // The compiler nests deeply in some of them.
            let thread = std::thread::Builder::new().stack_size(valo_vm::vm::VM_STACK_BYTES);
            thread.spawn_scoped(s, work).unwrap();
        }
    });
    let failures = failures.into_inner().unwrap();
    let ran = ran.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} of {ran}:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
    assert!(ran > 200, "only {ran} programs");
}

#[test]
fn command_line() {
    let dir = scratch("command-line");
    let start = |args: &[&str]| {
        let mut cmd = valo_vm();
        cmd.current_dir(&dir).args(args);
        let out = run(cmd, None);
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (
            out.status.code().unwrap(),
            text(out.stdout),
            text(out.stderr),
        )
    };
    fs::write(
        dir.join("a.vl"),
        "import env\nprint((env::script(), env::args()))\nlet xs = [1]\nprint(xs[2])\n",
    )
    .unwrap();
    let bytes = compile(&dir, "a.vl").unwrap();
    fs::write(dir.join("a.vlc"), &bytes).unwrap();
    // Everything after the file belongs to the program.
    let (code, out, err) = start(&["a.vlc", "--help", "x"]);
    assert_eq!((code, &*out), (1, "('a.vlc', ['--help', 'x'])\n"));
    let first: Vec<&str> = err.lines().take(2).collect();
    assert!(first[0].starts_with("error[R0401]: "), "{err}");
    assert_eq!(first[1], "  at a.vl:4:7");

    fs::write(dir.join("cut.vlc"), &bytes[..bytes.len() - 1]).unwrap();
    let mut other = bytes.clone();
    // The fingerprint of the built-ins.
    other[8] ^= 1;
    fs::write(dir.join("other.vlc"), other).unwrap();
    for file in ["cut.vlc", "other.vlc", "a.vl", "missing.vlc"] {
        let (code, out, err) = start(&[file]);
        assert_eq!((code, &*out), (64, ""), "{file}: {err}");
        assert!(err.starts_with("error: cannot "), "{file}: {err}");
    }
    assert_eq!(start(&[]).0, 64);
    assert_eq!(start(&["--echo", "a.vlc"]).0, 64);
    assert_eq!(start(&["--help"]).0, 0);
    assert!(start(&["--version"]).1.contains("has:    "));
}
