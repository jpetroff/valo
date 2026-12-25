//! # Modules of an application (`tests/interface.rs`, 12.3)
//!
//! Programs that import what a Rust application declares: what they compile
//! to, and the errors in programs and in declarations (E0509).
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.

use std::io;
use std::path::Path;
use std::process::Command;

use valo_compiler::diagnostic;
use valo_compiler::interface::{Interfaces, NameError, WithInterfaces};
use valo_compiler::modules::{Loader, Located, NoLoader};
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program};
use valo_vm::chunk::{GlobalKind, Program};

const APP: &str = "\
## Twice as much.
pub fn double(n: int) -> int
pub fn find(key: str, other: int | none) -> int | none
pub fn load(ids: list<int>) -> list<str> ! err
";

fn compile_with(text: &str, app: &str, loader: &dyn Loader) -> Result<Program, String> {
    let mut interfaces = Interfaces::new();
    interfaces.add("app", "api/app.vla", app).expect("a name");
    let loader = WithInterfaces {
        loader,
        interfaces: &interfaces,
    };
    let mut sm = SourceMap::new("t.vl", text);
    compile_program(&mut sm, "t.vl", &loader, CompileOptions::default())
        .map_err(|d| diagnostic::render(&sm, &d, false))
}

fn compile(text: &str) -> Result<Program, String> {
    compile_with(text, APP, &NoLoader)
}

/// The imports as `name: type`.
fn imports(p: &Program) -> Vec<String> {
    let show = |i: &valo_vm::chunk::HostImport| {
        format!("{}: {}", i.name, i.sig.as_type(i.sig.params.len()))
    };
    p.imports.iter().map(show).collect()
}

/// The codes of the errors, each with the file it is in.
fn errors(result: Result<Program, String>) -> Vec<String> {
    let text = result.expect_err("has errors");
    let code = |l: &str| l.strip_prefix("error[").map(|r| r[..5].to_string());
    let codes: Vec<String> = text.lines().filter_map(code).collect();
    let files = text.lines().filter_map(|l| l.split("─[ ").nth(1));
    let files = files.map(|f| f.split(':').next().unwrap_or_default());
    codes
        .iter()
        .zip(files)
        .map(|(c, f)| format!("{c} {f}"))
        .collect()
}

#[test]
fn what_is_used_is_imported() {
    let p = compile(
        "\
import app
from app import double as twice
pub fn price(x: int) -> int = twice(app::double(x))
pub fn all(xs: list<int>) -> any = app::load(xs)
",
    )
    .expect("compiles");
    // In the order of the declarations, without `find`.
    assert_eq!(
        imports(&p),
        [
            "app::double: int -> int",
            "app::load: list<int> -> list<str> ! err"
        ]
    );
    let host: Vec<&str> = (p.globals.iter())
        .filter(|g| matches!(g.kind, GlobalKind::Host(_)))
        .map(|g| &*g.name)
        .collect();
    assert_eq!(host, ["app::double", "app::load"]);
    assert_eq!(
        p.files[p.file_at(p.imports[0].span.start)].name,
        "api/app.vla".into()
    );
}

#[test]
fn an_import_alone_needs_nothing() {
    assert!(
        compile("import app\nprint(1)\n")
            .unwrap()
            .imports
            .is_empty()
    );
}

#[test]
fn as_a_value() {
    let p = compile("import app\nprint(map([1, 2], app::double))\n").unwrap();
    assert_eq!(imports(&p), ["app::double: int -> int"]);
    // Its type is known: `str` is no `int`.
    let bad = "import app\nfn f(g: str -> int) -> int = g('a')\nprint(f(app::double))\n";
    assert_eq!(errors(compile(bad)), ["E0404 t.vl"]);
}

#[test]
fn calls_are_checked() {
    let call = |c: &str| errors(compile(&format!("import app\nprint({c})\n")));
    assert_eq!(call("app::double('a')"), ["E0401 t.vl"]);
    assert_eq!(call("app::double()"), ["E0205 t.vl"]);
    assert_eq!(call("app::triple(1)"), ["E0503 t.vl"]);
    assert_eq!(call("ap::double(1)"), ["E0507 t.vl"]);
    // As for every fn: what is required goes by position.
    assert_eq!(call("app::find('a', other=none)"), ["E0424 t.vl"]);
    assert_eq!(call("app::find('a', key=none)"), ["E0424 t.vl"]);
}

#[test]
fn not_without_the_application() {
    let error = compile("import apps\n").unwrap_err();
    assert!(error.contains("did you mean `app`?"), "{error}");
    let sm = SourceMap::new("t.vl", "import app\n");
    let alone = valo_compiler::compile_source(&sm, CompileOptions::default());
    assert_eq!(alone.unwrap_err()[0].code, "E0501");
}

/// A library of every name.
struct Libs;

impl Loader for Libs {
    fn resolve(&self, _: &Located, rel: &str) -> Located {
        NoLoader.resolve(
            &Located {
                key: String::new(),
                name: String::new(),
            },
            rel,
        )
    }
    fn load(&self, _: &Located) -> io::Result<String> {
        Ok("pub fn double(n: int) -> int = n\n".into())
    }
    fn library(&self, _: &Located, name: &str) -> Option<Located> {
        Some(Located {
            key: format!("/libs/{name}.vl"),
            name: format!("libs/{name}.vl"),
        })
    }
}

#[test]
fn a_library_of_the_same_name_is_an_error() {
    let error = compile_with("import app\n", APP, &Libs).unwrap_err();
    assert!(error.starts_with("error[E0504]"), "{error}");
    assert!(error.contains("libs/app.vl"), "{error}");
}

#[test]
fn what_cannot_be_declared() {
    let one = |app: &str| errors(compile_with("import app\n", app, &NoLoader));
    for bad in [
        "pub fn f(n: int) -> int = n\n",
        "pub fn f(n: int) -> int\n  n\n",
        "fn f(n: int) -> int\n",
        "pub fn f<T>() -> int\n",
        "pub fn f(n: int = 1) -> int\n",
        "pub fn f(n: any) -> int\n",
        "pub fn f(n: dict<str, int>) -> int\n",
        "pub fn f(n: int | str) -> int\n",
        "pub fn f(n: int ! err) -> int\n",
        "pub fn f(n: list<int ! err>) -> int\n",
        "pub fn f() -> int ! str\n",
        "pub fn f() -> (int, int)\n",
        "pub fn f(g: int -> int) -> int\n",
        "pub fn f(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int, i: int) -> int\n",
        "pub let x = 1\n",
        "import fs\n",
        "print(1)\n",
    ] {
        assert_eq!(one(bad), ["E0509 api/app.vla"], "{bad}");
    }
    assert_eq!(
        one("pub fn f() -> int\npub fn f() -> str\n"),
        ["E0207 api/app.vla"]
    );
    assert_eq!(one("pub fn f() -> \n")[0], "E0101 api/app.vla");
    let all = "pub fn f(a: (), b: bool, c: float, d: list<list<str>>, e: list<int> | none) -> none | str\n";
    assert!(compile_with("import app\n", all, &NoLoader).is_ok());
}

#[test]
fn names_of_modules() {
    let mut i = Interfaces::new();
    for bad in ["", "a b", "a::b", "1a", "fn", "'a'", " a"] {
        assert_eq!(i.add(bad, "x", ""), Err(NameError::Invalid(bad.into())));
    }
    for taken in ["fs", "http", "dom", "int", "list"] {
        assert_eq!(
            i.add(taken, "x", ""),
            Err(NameError::Reserved(taken.into()))
        );
    }
    assert_eq!(i.add("app", "x", APP), Ok(()));
    assert_eq!(
        i.add("app", "y", ""),
        Err(NameError::Duplicate("app".into()))
    );
    assert!(i.check().is_ok());
    i.add("other", "z", "pub fn f(x: any) -> int\n").unwrap();
    let (sm, diags) = i.check().unwrap_err();
    assert!(diagnostic::render(&sm, &diags, false).contains("─[ z:1:13 ]"));
}

#[test]
fn check_on_the_command_line() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("interface");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app.vla"), APP).unwrap();
    std::fs::write(dir.join("ok.vl"), "import app\nprint(app::double(2))\n").unwrap();
    std::fs::write(dir.join("bad.vl"), "import app\nprint(app::double('2'))\n").unwrap();
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_valo"));
        let out = c.current_dir(&dir).args(args).output().expect("runs");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    assert_eq!(
        run(&["check", "--interface", "app=app.vla", "ok.vl"]),
        (Some(0), String::new())
    );
    let (code, err) = run(&["check", "--interface", "app=app.vla", "bad.vl"]);
    assert!(code == Some(2) && err.starts_with("error[E0401]"), "{err}");
    assert_eq!(run(&["check", "ok.vl"]).0, Some(2));
    assert_eq!(run(&["check", "--interface", "app", "ok.vl"]).0, Some(64));
    assert_eq!(
        run(&["check", "--interface", "fs=app.vla", "ok.vl"]).0,
        Some(64)
    );
}
