//! # CLI tests (`tests/cli.rs`)
//!
//! Command-line behaviour that golden files cannot express (plan M0): exit
//! code 64 for unreadable files and bad arguments, `--help` / `--version`,
//! `check --dump bytecode`, and `valo fmt` (files, folders, `--check`,
//! `--stdin`, `--indent`). Each test starts the real `valo` binary;
//! `env!("CARGO_BIN_EXE_valo")` is its path, provided by Cargo.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

mod common;

use std::process::Command;

fn valo() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_valo"));
    c.env("NO_COLOR", "1").env("VALO_CACHE", "off");
    c
}

#[test]
fn unreadable_file_is_a_usage_error() {
    let out = valo()
        .args(["definitely-missing.vl"])
        .output()
        .expect("spawn");
    assert_eq!(out.status.code(), Some(64));
    assert!(String::from_utf8_lossy(&out.stderr).starts_with("error: cannot read"));
}

#[test]
fn bad_arguments_exit_64_help_exits_0() {
    assert_eq!(
        valo().arg("--bogus").output().expect("spawn").status.code(),
        Some(64)
    );
    // The old spelling `valo run FILE` says what replaced it.
    let old = valo().args(["run", "x.vl"]).output().expect("spawn");
    assert_eq!(old.status.code(), Some(64));
    assert!(String::from_utf8_lossy(&old.stderr).contains("valo FILE"));
    assert_eq!(
        valo().arg("--help").output().expect("spawn").status.code(),
        Some(0)
    );
    let v = valo().arg("--version").output().expect("spawn");
    assert_eq!(v.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&v.stdout).contains(valo_compiler::VERSION));
}

/// `-v` and `--version`: version, build date, branch and commit (build.rs).
#[test]
fn version_shows_build_information() {
    for flag in ["-v", "--version"] {
        let out = valo().arg(flag).output().expect("spawn");
        assert_eq!(out.status.code(), Some(0), "{flag}");
        let text = String::from_utf8_lossy(&out.stdout);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], format!("valo {}", valo_compiler::VERSION));
        assert!(
            lines[1].starts_with("built:  ") && lines[1].ends_with(" UTC"),
            "{text}"
        );
        assert!(lines[2].starts_with("branch: "), "{text}");
        assert!(lines[3].starts_with("commit: "), "{text}");
    }
}

/// `valo FILE ARGS…`: everything after the file goes to the program, even
/// words that name a subcommand or a flag of valo; a file can be called
/// like a subcommand when given as a path.
#[test]
fn file_then_program_arguments() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-args");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let program = "import env\nprint(env::args())\n";
    std::fs::write(dir.join("a.vl"), program).expect("write");
    std::fs::write(dir.join("check"), program).expect("write");
    let run = |args: &[&str]| {
        let out = valo().args(args).current_dir(&dir).output().expect("spawn");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    assert_eq!(
        run(&["a.vl", "check", "-v", "--echo"]),
        (Some(0), "['check', '-v', '--echo']\n".into())
    );
    assert_eq!(
        run(&["--color", "never", "a.vl", "--", "x"]),
        (Some(0), "['x']\n".into())
    );
    assert_eq!(run(&["./check", "y"]), (Some(0), "['y']\n".into()));
    // `check` itself is the subcommand; flags of a run do not go with it.
    assert_eq!(run(&["--color", "never", "check", "a.vl"]).0, Some(0));
    assert_eq!(run(&["--echo", "check", "a.vl"]).0, Some(64));
}

#[test]
fn check_dumps_bytecode() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("d.vl"), "1 + 2\n").expect("write");
    let out = valo()
        .args(["check", "d.vl", "--dump", "bytecode"])
        .current_dir(&dir)
        .output()
        .expect("spawn");
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("function <main> arity=0"), "{text}");
    assert!(text.contains("ADD       0 0 1"), "{text}");
}

/// R0501: program output that cannot be written (stdout is `/dev/full`).
#[cfg(target_os = "linux")]
#[test]
fn write_failure_is_r0501() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("p.vl"), "print('hello')\n").expect("write");
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("open /dev/full");
    let out = valo()
        .args(["p.vl"])
        .current_dir(&dir)
        .stdout(full)
        .output()
        .expect("spawn");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error[R0501]: cannot write output"),
        "{err}"
    );
}

/// `--color always` colours the header even when stderr is not a terminal.
#[test]
fn color_flag() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("c.vl"), "print(nope)\n").expect("write");
    for (flag, colored) in [("always", true), ("never", false), ("auto", false)] {
        let out = valo()
            .args(["check", "c.vl", "--color", flag])
            .current_dir(&dir)
            .output()
            .expect("spawn");
        assert_eq!(out.status.code(), Some(2));
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(err.starts_with("\x1b["), colored, "--color {flag}: {err:?}");
    }
}

/// `--lib` and `libs/` (S35) when the program is not in the current folder:
/// names in messages start there, as the name of the main file does.
#[test]
fn libraries_from_another_folder() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-libs");
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        (
            "app/src/main.vl",
            "import near\nimport far\nprint(near::x + far::x)\n",
        ),
        ("app/libs/near.vl", "pub let x = 1\n"),
        ("vendor/far.vl", "pub let x = nope\n"),
    ] {
        let file = dir.join(file);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        std::fs::write(file, text).expect("write");
    }
    let check = |args: &[&str]| {
        let mut cmd = valo();
        cmd.env_remove("VALO_PATH").current_dir(&dir).args(args);
        let out = cmd.output().expect("spawn");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.code(), err)
    };
    // Not found.
    let (code, err) = check(&["check", "app/src/main.vl"]);
    assert_eq!(code, Some(2));
    assert!(
        err.starts_with("error[E0501]: there is no standard module or library `far`"),
        "{err}"
    );
    assert!(
        err.contains("looked for far.vl in `libs` next to the main file"),
        "{err}"
    );
    let (_, err) = check(&["check", "app/src/main.vl", "--lib", "x", "--lib=y"]);
    assert!(
        err.contains("looked for far.vl in x, y, `libs` next"),
        "{err}"
    );
    // Found, with an error in it.
    let (code, err) = check(&["check", "--lib", "x", "--lib", "vendor", "app/src/main.vl"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("vendor/far.vl:1:13"), "{err}");
    std::fs::write(dir.join("vendor/far.vl"), "pub let x = 1 // 0\n").expect("write");
    let (code, err) = check(&["--lib", "vendor", "app/src/main.vl"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("vendor/far.vl:1:13"), "{err}");
    // `libs` in a folder above the program's.
    std::fs::write(dir.join("app/libs/near.vl"), "pub let x = nope\n").expect("write");
    let (code, err) = check(&["--lib", "vendor", "app/src/main.vl"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("[ app/libs/near.vl:1:13 ]"), "{err}");
}

/// A program started through a symlink finds the libraries next to the real
/// file, and messages name a file that exists.
#[cfg(unix)]
#[test]
fn libraries_of_a_symlinked_program() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-symlink");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("real/libs")).expect("mkdir");
    std::fs::create_dir_all(dir.join("bin")).expect("mkdir");
    std::fs::write(dir.join("real/main.vl"), "import a\nprint(a::x)\n").expect("write");
    std::fs::write(dir.join("real/libs/a.vl"), "pub let x = 1 // 0\n").expect("write");
    std::os::unix::fs::symlink(dir.join("real/main.vl"), dir.join("bin/tool")).expect("link");
    let out = valo()
        .env_remove("VALO_PATH")
        .current_dir(&dir)
        .args(["bin/tool"])
        .output()
        .expect("spawn");
    let err = String::from_utf8_lossy(&out.stderr);
    let real = dir.canonicalize().expect("exists").join("real/libs/a.vl");
    assert!(err.contains(&format!("{}:1:13", real.display())), "{err}");
}

/// `valo fmt --stdin`: stdin → stdout; a text with errors is refused (exit 2,
/// errors named `<stdin>`); `--check` only answers with the exit code.
#[test]
fn fmt_stdin() {
    use std::io::Write;
    let run = |args: &[&str], input: &str| {
        let mut child = valo()
            .arg("fmt")
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn");
        let mut stdin = child.stdin.take().expect("stdin");
        stdin.write_all(input.as_bytes()).expect("write stdin");
        drop(stdin);
        let out = child.wait_with_output().expect("wait");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let messy = "fn f(x: int) -> int\n    x  +  1   \n\n\n\nprint(f(1))";
    let tidy = "fn f(x: int) -> int\n  x  +  1\n\nprint(f(1))\n";
    assert_eq!(
        run(&["--stdin"], messy),
        (Some(0), tidy.into(), String::new())
    );
    assert_eq!(run(&["--stdin", "--check"], messy).0, Some(1));
    assert_eq!(
        run(&["--stdin", "--check"], tidy),
        (Some(0), String::new(), String::new())
    );
    let (code, out, err) = run(&["--stdin"], "let x = (1 +\n");
    assert_eq!((code, out.as_str()), (Some(2), ""));
    assert!(err.starts_with("error[E0101]"), "{err}");
    assert!(err.contains("<stdin>:1:"), "{err}");
    // Files and `--stdin` exclude each other; one of them is needed.
    assert_eq!(run(&["--stdin", "a.vl"], "").0, Some(64));
    assert_eq!(run(&[], "").0, Some(64));
}

/// `valo fmt --indent 2|4|tab` (default 2); a program indented with tabs
/// formats back to spaces; any other value is a usage error.
#[test]
fn fmt_indent() {
    use std::io::Write;
    let run = |args: &[&str], input: &str| {
        let mut child = valo()
            .args(["fmt", "--stdin"])
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn");
        let mut stdin = child.stdin.take().expect("stdin");
        // A bad `--indent` may end the process before it reads its input.
        if let Err(e) = stdin.write_all(input.as_bytes()) {
            assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "write stdin");
        }
        drop(stdin);
        let out = child.wait_with_output().expect("wait");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let src = "fn f(x: int) -> int\n    g(x,\n       1)\n";
    let two = "fn f(x: int) -> int\n  g(x,\n     1)\n";
    let four = "fn f(x: int) -> int\n    g(x,\n       1)\n";
    let tab = "fn f(x: int) -> int\n\tg(x,\n\t   1)\n";
    let ok = |out: &str| (Some(0), out.to_string(), String::new());
    assert_eq!(run(&[], src), ok(two));
    assert_eq!(run(&["--indent", "2"], src), ok(two));
    assert_eq!(run(&["--indent", "4"], src), ok(four));
    assert_eq!(run(&["--indent", "tab"], src), ok(tab));
    assert_eq!(run(&["--indent=tab"], two), ok(tab));
    assert_eq!(run(&["--indent", "4"], tab), ok(four));
    assert_eq!(run(&[], tab), ok(two));
    assert_eq!(run(&["--indent", "tab", "--check"], tab).0, Some(0));
    assert_eq!(run(&["--indent", "4", "--check"], tab).0, Some(1));
    for bad in ["3", "8", "tabs", ""] {
        let (code, out, err) = run(&["--indent", bad], src);
        assert_eq!((code, out.as_str()), (Some(64), ""), "--indent {bad:?}");
        assert!(err.contains("possible values: 2, 4, tab"), "{err}");
    }
}

/// `valo fmt FILE|DIR…` rewrites in place; `--check` lists the files that
/// would change (stdout) and exits with 1; a file with errors is left alone.
#[test]
fn fmt_files_and_check() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-fmt");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/.hidden")).expect("mkdir");
    let messy = "if true:\n    print(1)\nelse:\n        print(2)\n";
    let tidy = "if true:\n  print(1)\nelse:\n  print(2)\n";
    let broken = "print(\n";
    for (file, text) in [
        ("a.vl", messy),
        ("src/b.vl", messy),
        ("src/c.vl", tidy),
        ("src/.hidden/d.vl", messy),
        ("src/notes.txt", messy),
    ] {
        std::fs::write(dir.join(file), text).expect("write");
    }
    let fmt = |args: &[&str]| {
        let out = valo()
            .arg("fmt")
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("spawn");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let read = |file: &str| std::fs::read_to_string(dir.join(file)).expect("read");

    assert_eq!(
        fmt(&["--check", "a.vl", "src"]),
        (Some(1), "a.vl\nsrc/b.vl\n".into())
    );
    assert_eq!(read("a.vl"), messy, "--check changes nothing");
    assert_eq!(fmt(&["a.vl", "src"]), (Some(0), String::new()));
    assert_eq!((read("a.vl"), read("src/b.vl")), (tidy.into(), tidy.into()));
    assert_eq!(
        read("src/.hidden/d.vl"),
        messy,
        "hidden folders are skipped"
    );
    assert_eq!(read("src/notes.txt"), messy, "only .vl files");
    assert_eq!(fmt(&["--check", "."]), (Some(0), String::new()));

    std::fs::write(dir.join("e.vl"), broken).expect("write");
    std::fs::write(dir.join("a.vl"), messy).expect("write");
    let out = valo()
        .args(["fmt", "e.vl", "a.vl"])
        .current_dir(&dir)
        .output()
        .expect("spawn");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("e.vl:"));
    assert_eq!((read("e.vl"), read("a.vl")), (broken.into(), tidy.into()));
    assert_eq!(fmt(&["missing.vl"]).0, Some(64));
}

/// `valo build` (12.9). That the result runs is tested in `vm/tests/runner.rs`.
#[test]
fn build_writes_bytecode() {
    use valo_vm::artifact;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-build");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("a.vl", "import fs\nprint(fs::exists('x'))\n");
    write("bad.vl", "print(nothing)\n");
    write("app.vla", "pub fn f() -> int\n");
    write("app.vl", "import app\nprint(app::f())\n");
    let build = |args: &[&str]| {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_valo"));
        common::set_env(&mut cmd);
        let out = cmd
            .current_dir(&dir)
            .arg("build")
            .args(args)
            .output()
            .unwrap();
        assert!(out.stdout.is_empty());
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    let program = |name: &str| artifact::decode(&std::fs::read(dir.join(name)).unwrap()).unwrap();

    assert_eq!(build(&["a.vl"]), (0, String::new()));
    assert_eq!(program("a.vlc").files[0].name.to_string(), "a.vl");
    assert_eq!(build(&["a.vl", "-o", "out/b.bin"]).0, 0);
    program("out/b.bin");
    assert_eq!(build(&["app.vl", "--interface", "app=app.vla"]).0, 0);
    assert_eq!(program("app.vlc").imports.len(), 1);

    let (code, err) = build(&["bad.vl"]);
    assert!(code == 2 && err.starts_with("error[E0201]"), "{err}");
    assert!(!dir.join("bad.vlc").exists());
    let (code, err) = build(&["a.vl", "-o", "e.vlc", "--target", "embedded"]);
    assert!(code == 2 && err.starts_with("error[E0508]"), "{err}");
    assert_eq!(build(&["missing.vl"]).0, 64);
    // The source survives.
    assert_eq!(build(&["a.vl", "-o", "./a.vl"]).0, 64);
    assert!(
        std::fs::read_to_string(dir.join("a.vl"))
            .unwrap()
            .starts_with("import")
    );
    // Nothing is left behind.
    let names = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name());
    assert!(
        names
            .into_iter()
            .all(|n| !n.to_string_lossy().contains("tmp"))
    );
}
