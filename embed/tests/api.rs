//! # The public API (`tests/api.rs`, 12.6)
//!
//! Rust and valo exchange every type both ways, every kind of failure, and
//! what stays usable after it. Programs are compiled here with the builder
//! that build scripts use.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.

use std::cell::Cell;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};

use valo_compiler::embed::Builder;
use valo_embed::{
    CallError, Cap, Engine, Host, Instance, LoadError, Module, Output, RegistrationError,
    RestrictedHost, STACK_BYTES, Script, ValoResult,
};

/// Compile `text`, with a module `app` of these declarations.
fn compile(text: &str, app: &str, optional: &[Cap]) -> Vec<u8> {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    // Tests run at the same time, each in its own folder.
    let name = std::thread::current()
        .name()
        .unwrap_or("t")
        .replace("::", "_");
    let dir = dir.join(format!("embed-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.vl"), text).unwrap();
    let mut b = Builder::new().root(&dir).module_text("app", app);
    for cap in optional {
        b = b.optional(*cap);
    }
    b.compile("t.vl").unwrap().bytes
}

/// Start a program that needs nothing.
fn start<'h>(host: &'h mut RestrictedHost, text: &str) -> Instance<'h> {
    Engine::new().load(host, &compile(text, "", &[])).unwrap()
}

#[test]
fn every_type_there_and_back() {
    let mut host = RestrictedHost::new();
    let mut i = start(
        &mut host,
        "\
pub fn unit() -> () = ()
pub fn same(x: any) -> any = x
pub fn maybe(x: int | none) -> int | none = x
pub fn all(a: bool, b: int, c: float, d: str, e: list<int>) -> str = '{a} {b} {c} {d} {e}'
pub fn eight(a: int, b: int, c: int, d: int, e: int, f: int, g: int, h: int) -> int = a - b + c - d + e - f + g - h
",
    );
    i.call::<_, ()>("unit", ()).unwrap();
    assert_eq!(i.call("same", (true,)), Ok(true));
    assert_eq!(i.call("same", (i64::MIN,)), Ok(i64::MIN));
    assert_eq!(i.call("same", (0.5,)), Ok(0.5));
    assert_eq!(i.call("same", ("é",)), Ok("é".to_string()));
    let nested = vec![vec!["a".to_string()], vec![]];
    assert_eq!(i.call("same", (nested.clone(),)), Ok(nested));
    let some = vec![Some(1), None];
    assert_eq!(i.call("same", (some.clone(),)), Ok(some));
    assert_eq!(i.call("maybe", (None::<i64>,)), Ok(None::<i64>));
    assert_eq!(i.call("maybe", (Some(3),)), Ok(Some(3)));
    let text: String = i.call("all", (true, 1, 2.0, "x", vec![3, 4])).unwrap();
    assert_eq!(text, "true 1 2.0 x [3, 4]");
    assert_eq!(i.call("eight", (8, 7, 6, 5, 4, 3, 2, 1)), Ok(4));
}

#[test]
fn functions_of_every_kind() {
    let bytes = compile(
        "\
import app
pub fn all() -> list<any>
    app::nothing()
    [app::text('a', true), app::numbers([1, 2]), app::maybe(none), app::maybe(1.5), app::check(1)]
pub fn check(n: int) -> int ! err = context(app::check(n), 'checking {n}')
",
        "\
pub fn nothing() -> ()
pub fn text(s: str, up: bool) -> str
pub fn numbers(xs: list<int>) -> list<float>
pub fn maybe(x: none | float) -> float | none
pub fn check(n: int) -> int ! err
",
        &[],
    );
    let mut host = RestrictedHost::new();
    let mut engine = Engine::new();
    fn check(n: i64) -> Result<i64, io::Error> {
        match n {
            0.. => Ok(n),
            _ => Err(io::Error::other("negative")),
        }
    }
    let app = Module::new("app")
        .function("nothing", || {})
        .and_then(|m| {
            m.function("text", |s: String, up: bool| match up {
                true => s.to_uppercase(),
                false => s,
            })
        })
        .and_then(|m| {
            m.function("numbers", |xs: Vec<i64>| -> Vec<f64> {
                xs.iter().map(|x| *x as f64 / 2.0).collect()
            })
        })
        .and_then(|m| m.function("maybe", |x: Option<f64>| x))
        .and_then(|m| m.function("check", check));
    engine.register(app.unwrap()).unwrap();
    let script = Script::decode(&bytes).unwrap();
    assert_eq!(script.imports().len(), 5);
    let mut i = engine.load_script(&mut host, &script).unwrap();
    let e = i.call::<_, Vec<i64>>("all", ()).unwrap_err();
    assert_eq!(
        e.to_string(),
        "result of all: expected list<int>, but element [0] is str ('A')"
    );
    let two: ValoResult<i64> = i.call("check", (2,)).unwrap();
    assert_eq!(two, Ok(2));
    let e = i
        .call::<_, ValoResult<i64>>("check", (-2,))
        .unwrap()
        .unwrap_err();
    assert_eq!(e.to_string(), "checking -2: negative");
    assert_eq!(
        (&*e.message, &e.context[..]),
        ("negative", &["checking -2".into()][..])
    );
    // The place of the call, not of the Rust function.
    assert_eq!(e.origin.unwrap().to_string(), "t.vl:5:45");
}

#[test]
fn failures_and_after() {
    let mut host = RestrictedHost::new();
    let mut i = start(
        &mut host,
        "\
import env
fn hide(x: any) -> any = x
pub fn div(a: int, b: int = 1) -> int = a // b
pub fn wrong() -> int = hide('a')
pub fn deep(n: int) -> int = 1 + deep(n)
pub fn fails() -> int ! err = err({'code': 7})
pub fn stop() -> int
    env::exit(3)
    1
",
    );
    let exports = i.script().exports();
    let names: Vec<&str> = exports.iter().map(|e| &*e.name).collect();
    assert_eq!(names, ["div", "wrong", "deep", "fails", "stop"]);
    assert_eq!((exports[0].required, exports[0].arity), (1, 2));
    assert_eq!(exports[0].signatures, ["(int, int) -> int"]);
    let fault = |r: Result<i64, CallError>| match r {
        Err(CallError::Fault(f)) => f,
        other => panic!("{other:?}"),
    };
    let f = fault(i.call("div", (1, 0)));
    assert_eq!(
        f.to_string(),
        "error[R0102]: division by zero: 1 // 0\n  in div at t.vl:3:41"
    );
    assert_eq!(fault(i.call("div", ())).code, "R0207");
    assert_eq!(fault(i.call("div", (1, 2, 3))).code, "R0207");
    let f = fault(i.call("div", ("a",)));
    assert_eq!(
        (f.code, &*f.message),
        ("R0204", "parameter a of div: expected int, got str ('a')")
    );
    assert_eq!(fault(i.call("wrong", ())).code, "R0204");
    let f = fault(i.call("deep", (1,)));
    assert!(
        f.code == "R0301" && f.to_string().lines().count() < 25,
        "{f}"
    );
    assert_eq!(
        i.call::<_, i64>("hide", (1,)),
        Err(CallError::Unknown("hide".into()))
    );
    // An `err` where the application expects a plain value, and one with a
    // payload that is no text.
    assert!(matches!(
        i.call::<_, i64>("fails", ()),
        Err(CallError::Type { .. })
    ));
    let e = i
        .call::<_, ValoResult<i64>>("fails", ())
        .unwrap()
        .unwrap_err();
    assert_eq!(e.message, "{'code': 7}");
    assert_eq!(i.call("div", (7, 2)), Ok(3));
    assert_eq!(i.call("div", (7,)), Ok(7));
    assert_eq!(i.call::<_, i64>("stop", ()), Err(CallError::Exit(3)));
    assert_eq!(i.call::<_, i64>("div", (7,)), Err(CallError::Closed));
    // Errors can go to other threads.
    fn send<T: Send + Sync + 'static>(_: T) {}
    send((f, e));
}

#[test]
fn programs_that_do_not_start() {
    let load = |text: &str, app: &str, optional: &[Cap]| {
        let mut host = RestrictedHost::new();
        let e = Engine::new().load(&mut host, &compile(text, app, optional));
        e.map(|_| ()).unwrap_err()
    };
    let e = load(
        "import app\nprint(app::f(1))\n",
        "pub fn f(n: int) -> int\n",
        &[],
    );
    assert_eq!(
        e.to_string(),
        "the program does not fit the application: no application provides `app::f`"
    );
    let LoadError::Fault(f) = load("let x = [1][3]\n", "", &[]) else {
        panic!("it starts");
    };
    assert_eq!(f.code, "R0401");
    let LoadError::Fault(f) = load("fn f() -> int ! err = err('no')\nlet x = f()?\n", "", &[])
    else {
        panic!("it starts");
    };
    assert_eq!((f.code, f.notes.len()), ("R0601", 1), "{f}");
    assert_eq!(
        load("import env\nenv::exit(4)\n", "", &[]),
        LoadError::Exit(4)
    );
    let e = Script::decode(b"no program").unwrap_err();
    assert_eq!(e.to_string(), "this is not compiled valo");
}

#[test]
fn types_that_differ() {
    let bytes = compile(
        "import app\nprint(app::f(1))\n",
        "pub fn f(n: int) -> int\n",
        &[],
    );
    let mut host = RestrictedHost::new().stdout(Output::capture(100));
    let mut engine = Engine::new();
    engine
        .register(Module::new("app").function("f", |x: f64| x).unwrap())
        .unwrap();
    let e = engine.load(&mut host, &bytes).unwrap_err();
    assert!(
        e.to_string()
            .contains("`int -> int`, but the application provides `float -> float`"),
        "{e}"
    );
    assert_eq!(host.captured().text(), "");
}

#[test]
fn registration() {
    let mut engine = Engine::new();
    engine.register(Module::new("app")).unwrap();
    let again = engine.register(Module::new("app"));
    assert_eq!(again, Err(RegistrationError::Duplicate("app".into())));
    for (name, reserved) in [
        ("fs", true),
        ("list", true),
        ("", false),
        ("a b", false),
        ("1a", false),
    ] {
        let e = engine.register(Module::new(name)).unwrap_err();
        assert_eq!(
            matches!(e, RegistrationError::Reserved(_)),
            reserved,
            "{name}: {e}"
        );
    }
    let one = || Module::new("m").function("f", || 1);
    assert!(one().unwrap().function("f", || 2).is_err());
    assert!(one().unwrap().function("f g", || 2).is_err());
}

#[test]
fn output_and_optional_parts() {
    let mut host = RestrictedHost::new().stdout(Output::capture(100));
    let bytes = compile(
        "import fs\nprint('started')\npub fn f() -> any = fs::read('x')\n",
        "",
        &[Cap::Fs],
    );
    let mut i = Engine::new().load(&mut host, &bytes).unwrap();
    let Err(CallError::Fault(f)) = i.call::<_, ()>("f", ()) else {
        panic!("it has files");
    };
    assert_eq!(f.code, "R0502");
    i.finish().unwrap();
    assert_eq!(host.captured().text(), "started\n");
}

/// A host whose output fails at the end.
struct Full;

impl Host for Full {
    fn read_line(&mut self) -> io::Result<Option<String>> {
        Ok(None)
    }
    fn read_file(&mut self, _: &str) -> io::Result<String> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn write_file(&mut self, _: &str, _: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn write_stdout(&mut self, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn write_stderr(&mut self, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("the disk is full"))
    }
}

#[test]
fn finish_reports_what_was_not_written() {
    let bytes = compile("print(1)\n", "", &[]);
    let i = Engine::new().load(&mut Full, &bytes).map(Instance::finish);
    assert_eq!(i.unwrap().unwrap_err().to_string(), "the disk is full");
}

#[test]
fn instances_are_apart() {
    let bytes = compile(
        "import app\nlet n = app::next()\npub fn get() -> int = n\n",
        "pub fn next() -> int\n",
        &[],
    );
    let script = Script::decode(&bytes).unwrap();
    let n = Cell::new(0);
    let (mut ha, mut hb) = (RestrictedHost::new(), RestrictedHost::new());
    let engine = || {
        let mut e = Engine::new();
        let next = || {
            n.set(n.get() + 1);
            n.get()
        };
        e.register(Module::new("app").function("next", next).unwrap())
            .unwrap();
        e
    };
    let mut a = engine().load_script(&mut ha, &script).unwrap();
    let mut b = engine().load_script(&mut hb, &script).unwrap();
    drop(script);
    assert_eq!((a.call("get", ()), b.call("get", ())), (Ok(1), Ok(2)));
    assert_eq!((a.call("get", ()), n.get()), (Ok(1), 2));
}

#[test]
fn a_panic_closes_the_program() {
    let bytes = compile(
        "import app\npub fn f() -> int = app::f()\n",
        "pub fn f() -> int\n",
        &[],
    );
    let mut host = RestrictedHost::new();
    let mut engine = Engine::new();
    let f = || -> i64 { panic!("in the application") };
    engine
        .register(Module::new("app").function("f", f).unwrap())
        .unwrap();
    let mut i = engine.load(&mut host, &bytes).unwrap();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let caught = catch_unwind(AssertUnwindSafe(|| i.call::<_, i64>("f", ())));
    std::panic::set_hook(hook);
    assert!(caught.is_err());
    assert_eq!(i.call::<_, i64>("f", ()), Err(CallError::Closed));
}

const NESTED: &str = "\
fn nest(n: int) -> int = if n == 0: 0
else: 1 + sum(map([n - 1], nest))
pub fn run(n: int) -> int = nest(n)
";

/// The result of `n` nested calls on a thread with this stack.
fn nested(stack: usize, levels: Option<usize>, n: i64) -> Result<i64, String> {
    let bytes = compile(NESTED, "", &[]);
    let run = move || {
        let mut host = RestrictedHost::new();
        let mut engine = Engine::new();
        if let Some(levels) = levels {
            engine.nesting(levels);
        }
        let mut i = engine.load(&mut host, &bytes).unwrap();
        i.call("run", (n,)).map_err(|e| match e {
            CallError::Fault(f) => f.code.to_string(),
            e => e.to_string(),
        })
    };
    let thread = std::thread::Builder::new().stack_size(stack);
    thread.spawn(run).unwrap().join().unwrap()
}

#[test]
fn nesting_fits_the_stack() {
    // The stack of a thread that nobody chose, in an unoptimised build, too.
    const DEFAULT: usize = 2 << 20;
    assert_eq!(nested(DEFAULT, None, 20), Ok(20));
    assert_eq!(nested(DEFAULT, None, 100_000), Err("R0301".into()));
    assert_eq!(nested(STACK_BYTES, Some(200), 190), Ok(190));
    assert_eq!(
        nested(STACK_BYTES, Some(1000), 100_000),
        Err("R0301".into())
    );
}
