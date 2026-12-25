//! # Calling the functions of a program (`tests/invoke.rs`, 12.2)
//!
//! `Vm::init` and `Vm::invoke` with compiled programs: the top-level code
//! runs once, and every way in which a call can end leaves the program ready
//! for the next one.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md`.

use std::rc::Rc;

use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_source};
use valo_vm::chunk::Program;
use valo_vm::host::{Host, StdHost, TestHost};
use valo_vm::value::Value;
use valo_vm::vm::{Options, Phase, Vm};

fn compile(text: &str) -> Rc<Program> {
    let sm = SourceMap::new("t.vl", text);
    Rc::new(compile_source(&sm, CompileOptions::default()).expect("compiles"))
}

/// A started program whose functions are called by name.
struct App<'h> {
    program: Rc<Program>,
    vm: Vm<'h>,
}

impl<'h> App<'h> {
    fn start(text: &str, host: &'h mut dyn Host) -> App<'h> {
        let program = compile(text);
        let mut vm = Vm::new(host, Options::default());
        vm.init(&program).expect("starts");
        App { program, vm }
    }

    /// The result as text, or the code of the fault and its trace.
    fn call(&mut self, name: &str, args: &[i64]) -> String {
        let export = self.program.exports.iter().find(|e| &*e.name == name);
        let slot = export.expect("a public function").slot;
        let args = args.iter().map(|n| Value::Int(*n)).collect();
        match self.vm.invoke(slot, args) {
            Ok(v) => v.to_string(),
            Err(e) => {
                let trace: Vec<&str> = e.trace.iter().map(|t| &*t.fn_name).collect();
                format!("{} {}", e.kind.code(), trace.join(" "))
            }
        }
    }
}

const PROGRAM: &str = "\
print('started')
let base = 100
fn check(x: int) -> int ! err = if x < 0: err('negative')
else: ok(x)
fn deep(x: int) -> int = 1 + deep(x)
pub fn add(x: int, y: int = 1) -> int = base + x + y
pub fn part(x: int) -> int ! err
    let y = check(x)?
    ok(y * 2)
pub fn halves(x: int) -> list<int> = map([4, 2], n => n // x)
fn hide(x: any) -> any = x
pub fn wrong(x: int) -> str = hide(x)
pub fn endless(x: int) -> int = deep(x) + 1
pub fn down(x: int) -> int = if x == 0: base
else: down(x - 1)
";

#[test]
fn every_end_of_a_call_leaves_the_program_ready() {
    let mut host = TestHost::default();
    let mut app = App::start(PROGRAM, &mut host);
    for _ in 0..3 {
        assert_eq!(app.call("add", &[1]), "102");
        assert_eq!(app.call("add", &[1, 2]), "103");
        assert_eq!(app.call("add", &[]), "R0207 ");
        assert_eq!(app.call("add", &[1, 2, 3]), "R0207 ");
        // An `err` is a result, also from a `?`.
        assert_eq!(app.call("part", &[4]), "ok(8)");
        assert_eq!(app.call("part", &[-1]), "err('negative')");
        assert_eq!(app.call("halves", &[2]), "[2, 1]");
        let fault = app.call("halves", &[0]);
        assert!(fault.starts_with("R0102 <lambda@"), "{fault}");
        assert!(fault.ends_with(" <native map> halves"), "{fault}");
        // A tail call: `hide` took the place of `wrong`.
        assert_eq!(app.call("wrong", &[1]), "R0204 hide");
        assert!(app.call("endless", &[1]).starts_with("R0301 deep"));
        assert_eq!(app.call("down", &[100_000]), "100");
        assert_eq!(app.vm.phase(), Phase::Ready);
    }
    drop(app);
    assert_eq!(host.stdout, "started\n", "the top-level code runs once");
}

#[test]
fn a_fault_in_a_loop_ends_the_loop() {
    let text = "\
import time
pub fn ticks(n: int) -> int
    with time::every(0.1) as t while t.current.count < 5:
        10 // (n - t.current.count)
    7
";
    let mut host = TestHost::default();
    let mut app = App::start(text, &mut host);
    for _ in 0..3 {
        assert!(app.call("ticks", &[2]).starts_with("R0102"));
        assert_eq!(app.call("ticks", &[50]), "7");
    }
}

#[test]
fn exit_closes_the_program() {
    let text = "\
import env
pub fn quit(code: int) -> int = env::exit(code)
";
    let mut host = TestHost::default();
    let mut app = App::start(text, &mut host);
    assert!(app.call("quit", &[3]).starts_with("R0802"));
    assert_eq!(app.vm.phase(), Phase::Closed);
    let slot = app.program.exports[0].slot;
    let error = app.vm.invoke(slot, vec![Value::Int(0)]).unwrap_err();
    assert_eq!(error.exit_code(), None, "nothing ran: {error}");
}

#[test]
fn a_program_that_fails_to_start_is_closed() {
    let program = compile("print(1 // 0)\npub fn f() -> int = 1\n");
    let mut host = TestHost::default();
    let mut vm = Vm::new(&mut host, Options::default());
    assert_eq!(vm.init(&program).unwrap_err().kind.code(), "R0102");
    assert_eq!(vm.phase(), Phase::Closed);
}

/// No tasks in an application, even with a host that could run them (12.8).
#[test]
fn no_tasks_even_if_the_host_has_them() {
    let program = compile("import task\npub fn f() -> any = task::wait(task::spawn(() => 1))\n");
    let mut host = StdHost::new();
    let error = Vm::new(&mut host, Options::default())
        .init(&program)
        .unwrap_err();
    assert_eq!(error.kind.code(), "R0502");
    assert!(error.message.contains("tasks"), "{error}");
}

#[test]
fn programs_on_one_thread_share_code_but_not_values() {
    let program =
        compile("import random\nlet n = random::int(1, 1000000)\npub fn get() -> int = n\n");
    let slot = program.exports[0].slot;
    let (mut a, mut b) = (StdHost::new(), StdHost::new());
    let mut one = Vm::new(&mut a, Options::default());
    let mut two = Vm::new(&mut b, Options::default());
    one.init(&program).unwrap();
    two.init(&program).unwrap();
    assert_eq!(Rc::strong_count(&program), 3, "shared, not copied");
    assert_ne!(one.invoke(slot, vec![]), two.invoke(slot, vec![]));
}
