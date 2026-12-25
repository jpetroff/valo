//! # Programs that call Rust (`tests/link.rs`, 12.4)
//!
//! Programs with the functions of an application: how they are found, called
//! and checked, and what happens when they do not fit.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.

use std::cell::RefCell;
use std::rc::Rc;

use valo_compiler::interface::{Interfaces, WithInterfaces};
use valo_compiler::modules::NoLoader;
use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_program};
use valo_vm::chunk::{FnSig, Program, Type};
use valo_vm::error::RuntimeError;
use valo_vm::host::TestHost;
use valo_vm::link::{Binding, LinkError, Reply};
use valo_vm::value::Value;
use valo_vm::vm::{Options, Phase, Vm};

const APP: &str = "\
pub fn double(n: int) -> int
pub fn find(key: str, other: none | int) -> int | none
pub fn load(ids: list<int>) -> list<str> ! err
pub fn tick() -> ()
";

fn compile(text: &str) -> Rc<Program> {
    let mut interfaces = Interfaces::new();
    interfaces.add("app", "app.vla", APP).expect("a name");
    let loader = WithInterfaces {
        loader: &NoLoader,
        interfaces: &interfaces,
    };
    let mut sm = SourceMap::new("t.vl", text);
    let program = compile_program(&mut sm, "t.vl", &loader, CompileOptions::default());
    Rc::new(program.expect("compiles"))
}

fn sig(params: &[Type], ret: Type) -> FnSig {
    FnSig {
        params: params.to_vec(),
        ret,
        declared: true,
    }
}

fn binding<'h>(name: &str, sig: FnSig, call: impl FnMut(Vec<Value>) -> Reply + 'h) -> Binding<'h> {
    Binding {
        name: name.into(),
        sig,
        call: Box::new(call),
    }
}

fn double(args: Vec<Value>) -> Reply {
    match args[..] {
        [Value::Int(n)] => Reply::Value(Value::Int(n * 2)),
        _ => panic!("the VM checked the arguments"),
    }
}

/// The functions that `APP` declares, in another order.
fn bind_all<'h>(vm: &mut Vm<'h>) {
    let maybe = |ts: [Type; 2]| Type::Union(ts.to_vec());
    let list = |t: Type| Type::List(Box::new(t));
    vm.bind(binding("app::tick", sig(&[], Type::Unit), |_| {
        Reply::Value(Value::Unit)
    }));
    let strs = Type::Result(Box::new(list(Type::Str)), Box::new(Type::Any));
    vm.bind(binding(
        "app::load",
        sig(&[list(Type::Int)], strs),
        |args| {
            match &args[0] {
                Value::List(ids) if ids.is_empty() => Reply::Err("nothing to load".into()),
                // No `list<str>`, as declared.
                Value::List(ids) if ids.len() > 1 => {
                    Reply::Value(Value::Ok(Rc::new(args[0].clone())))
                }
                _ => Reply::Value(Value::Ok(Rc::new(Value::List(Rc::new(vec![Value::Str(
                    "one".into(),
                )]))))),
            }
        },
    ));
    vm.bind(binding("app::other", sig(&[], Type::Int), |_| {
        Reply::Value(Value::Int(0))
    }));
    vm.bind(binding(
        "app::find",
        sig(
            &[Type::Str, maybe([Type::Int, Type::None])],
            maybe([Type::Int, Type::None]),
        ),
        |mut args| Reply::Value(args.remove(1)),
    ));
    vm.bind(binding("app::double", sig(&[Type::Int], Type::Int), double));
}

/// Run a program with all functions: its output, and its error with trace.
fn run(text: &str) -> (String, String) {
    let program = compile(text);
    let mut host = TestHost::default();
    let result = {
        let mut vm = Vm::new(&mut host, Options::default());
        bind_all(&mut vm);
        vm.run(&program)
    };
    (
        host.stdout,
        result.map_or_else(|e| shown(&e), |_| String::new()),
    )
}

fn shown(e: &RuntimeError) -> String {
    let trace: Vec<&str> = e.trace.iter().map(|t| &*t.fn_name).collect();
    format!("{} {} [{}]", e.kind.code(), e.message, trace.join(" "))
}

#[test]
fn every_kind_of_call() {
    let (out, error) = run("\
import app
from app import double as twice
fn tail(n: int) -> int = app::double(n)
fn part(ids: list<int>) -> int ! err
    let names = app::load(ids)?
    ok(len(names))
print((app::double(2), twice(3), tail(4)))
print([1, 2] |> map(app::double))
let f = app::double
print((f(5), str(f)))
print((app::find('a', none), app::find('a', 7), app::tick()))
print((part([1]), part([])))
match app::load([]):
    ok(_) ~> print('loaded')
    err(e) ~> print('failed: {e}')
");
    assert_eq!(error, "");
    assert_eq!(
        out,
        "(4, 6, 8)\n[2, 4]\n(10, '<native app::double/1>')\n(none, 7, ())\n(ok(1), err('nothing to load'))\nfailed: nothing to load\n"
    );
}

#[test]
fn values_are_checked() {
    let hide = "import app\nfn hide(x: any) -> any = x\n";
    let error = |call: &str| run(&format!("{hide}fn f() -> any = [{call}]\nf()\n")).1;
    assert_eq!(
        error("app::double(hide('a'))"),
        "R0204 parameter n of app::double: expected int, got str ('a') [f <main>]"
    );
    assert_eq!(
        error("app::load(hide([1, 'b']))"),
        "R0204 parameter ids of app::load: expected list<int>, but element [1] is str ('b') [f <main>]"
    );
    // The application breaks its own declaration.
    assert_eq!(
        error("app::load([1, 2])"),
        "R0204 return value of app::load: expected list<str> ! err, got result (ok([1, 2])) [f <main>]"
    );
    assert_eq!(
        error("hide(app::double)(1, 2)"),
        "R0207 `app::double` takes 1 argument but 2 were given [f <main>]"
    );
    assert_eq!(
        error("app::double == app::double"),
        "R0205 functions cannot be compared [f <main>]"
    );
}

#[test]
fn an_err_knows_where_it_was_made() {
    let (_, error) = run("import app\nfn f() -> any = [app::load([])]\nlet r = app::load([])?\n");
    assert!(error.starts_with("R0601"), "{error}");
}

#[test]
fn a_program_that_does_not_fit_does_not_start() {
    let program = compile("import app\nprint('started')\napp::tick()\nprint(app::double(1))\n");
    let mut host = TestHost::default();
    {
        let mut vm = Vm::new(&mut host, Options::default());
        vm.bind(binding(
            "app::double",
            sig(&[Type::Float], Type::Int),
            double,
        ));
        assert_eq!(
            vm.link_errors(&program),
            [
                LinkError::Types {
                    name: "app::double".into(),
                    declared: "int -> int".into(),
                    provided: "float -> int".into(),
                },
                LinkError::Unknown {
                    name: "app::tick".into()
                },
            ]
        );
        let error = vm.init(&program).unwrap_err();
        assert_eq!(error.kind.code(), "R0502");
        assert!(error.message.contains("`app::tick`"), "{}", error.message);
        assert_eq!(vm.phase(), Phase::Closed);
        assert_eq!(vm.run(&program).unwrap_err().kind.code(), "R0502");
    }
    assert_eq!(host.stdout, "");
}

#[test]
fn state_of_the_application() {
    let program = compile("import app\npub fn f(n: int) -> int = app::double(n)\n");
    let slot = program.exports[0].slot;
    // Borrowed, and one per VM.
    let (mut calls, seen) = (0, RefCell::new(Vec::new()));
    let (mut ha, mut hb) = (TestHost::default(), TestHost::default());
    {
        let mut a = Vm::new(&mut ha, Options::default());
        let mut b = Vm::new(&mut hb, Options::default());
        a.bind(binding(
            "app::double",
            sig(&[Type::Int], Type::Int),
            |args| {
                calls += 1;
                double(args)
            },
        ));
        b.bind(binding(
            "app::double",
            sig(&[Type::Int], Type::Int),
            |args| {
                seen.borrow_mut().push(args[0].to_string());
                Reply::Value(Value::Int(0))
            },
        ));
        a.init(&program).unwrap();
        b.init(&program).unwrap();
        assert_eq!(a.invoke(slot, vec![Value::Int(2)]), Ok(Value::Int(4)));
        assert_eq!(b.invoke(slot, vec![Value::Int(5)]), Ok(Value::Int(0)));
        assert_eq!(a.invoke(slot, vec![Value::Int(3)]), Ok(Value::Int(6)));
    }
    assert_eq!((calls, seen.into_inner()), (2, vec!["5".to_string()]));
}

#[test]
fn no_tasks() {
    let (out, error) =
        run("import app\nimport task\nprint('started')\napp::tick()\ntask::spawn(app::tick)\n");
    assert_eq!(out, "");
    assert!(error.starts_with("R0502"), "{error}");
}
