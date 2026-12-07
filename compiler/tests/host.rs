//! # Programs on a scripted host (`tests/host.rs`)
//!
//! Runs programs in this process on a `TestHost`, whose environment, window
//! size and keys the test chooses (`env`, `tty`, S35). What a real terminal
//! does: `tty.rs`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

use valo_compiler::span::SourceMap;
use valo_compiler::{CompileOptions, compile_source};
use valo_vm::host::TestHost;
use valo_vm::vm::{Options, Vm};

/// Run `program`: what it printed, and the code of its runtime error.
fn run(program: &str, host: &mut TestHost) -> (String, Option<&'static str>) {
    let sm = SourceMap::new("t.vl", program);
    let program = compile_source(&sm, CompileOptions::default()).expect("compiles");
    let result = Vm::new(host, Options::default()).run(&program);
    let out = std::mem::take(&mut host.stdout);
    (out, result.err().map(|e| e.kind.code()))
}

/// `run` without an error.
fn output(program: &str, host: &mut TestHost) -> String {
    let (out, error) = run(program, host);
    assert_eq!(error, None);
    out
}

const KEYS: &str = "\
import tty
@tail
fn keys(seen: list<str>) -> list<str> ! err
    let key = tty::read_key()?
    match key:
        'enter' ~> ok(seen)
        'ctrl-c' ~> err('interrupted')
        'x' ~> ok([str(1 // 0)])
        _ ~> keys(seen->append(key))
fn all() -> list<str> ! err = keys([])
print(tty::raw(all))
";

#[test]
fn environment() {
    let mut host = TestHost::default();
    host.env.insert("A".into(), "1".into());
    let program = "import env\nprint([env::get('A'), env::get('B')])\n";
    assert_eq!(output(program, &mut host), "['1', none]\n");
}

#[test]
fn terminal_or_none() {
    let program = "import tty\nprint([tty::input(), tty::output()])\nprint(tty::size())\n";
    let mut host = TestHost::default();
    assert_eq!(output(program, &mut host), "[false, false]\nnone\n");
    host.size = Some((100, 40));
    assert_eq!(output(program, &mut host), "[true, true]\n(100, 40)\n");
}

#[test]
fn scripted_keys() {
    let mut host = TestHost::with_keys("a space up enter b");
    assert_eq!(output(KEYS, &mut host), "ok(['a', 'space', 'up'])\n");
    assert_eq!((host.raw, host.entered), (false, 1));
    assert_eq!(host.keys, ["b"]);
}

#[test]
fn raw_mode_ends_after_each_kind_of_result() {
    let mut host = TestHost::with_keys("a ctrl-c");
    assert_eq!(output(KEYS, &mut host), "err('interrupted')\n");
    assert!(!host.raw);

    let mut host = TestHost::with_keys("a x");
    assert_eq!(run(KEYS, &mut host), (String::new(), Some("R0102")));
    assert_eq!((host.raw, host.entered), (false, 1));

    // The input ends.
    let mut host = TestHost::with_keys("a");
    assert_eq!(output(KEYS, &mut host), "err('input ended')\n");
    assert!(!host.raw);

    // What is called is no function, takes arguments, or returns no result.
    for (f, code) in [("3", "R0202"), ("x => x", "R0207"), ("() => 3", "R0206")] {
        let mut host = TestHost::with_keys("a");
        let program = format!("import tty\nlet f: any = {f}\ntty::raw(f)\n");
        assert_eq!(run(&program, &mut host).1, Some(code), "{f}");
        assert!(!host.raw);
    }
}

#[test]
fn no_terminal_no_call() {
    let mut host = TestHost::default();
    let no = "err('no raw mode: standard input is not a terminal')\n";
    assert_eq!(output(KEYS, &mut host), no);
    assert_eq!(host.entered, 0);
}

#[test]
fn raw_in_raw_is_one() {
    let program = "\
import tty
fn one() -> str ! err = tty::read_key()
fn fails() -> str ! err = err('inner')
fn all() -> str ! err
    let a = tty::raw(one)?
    let no = tty::raw(fails)
    let b = tty::read_key()?
    ok(a + b + str(no))
print(tty::raw(all))
";
    let mut host = TestHost::with_keys("a b");
    assert_eq!(output(program, &mut host), "ok('aberr(\\'inner\\')')\n");
    assert_eq!((host.raw, host.entered), (false, 1));
}

#[test]
fn keys_need_raw_mode() {
    let mut host = TestHost::with_keys("a");
    let program = "import tty\ntty::read_key()\n";
    assert_eq!(run(program, &mut host).1, Some("R0501"));
    assert_eq!(host.keys.len(), 1);
}

#[test]
fn no_network_is_an_err() {
    // `TestHost` has no network: the program gets an err, not a fault (11.4).
    let mut host = TestHost::default();
    let program = "import http\nprint(http::listen(0))\n";
    assert_eq!(
        output(program, &mut host),
        "err('cannot listen on 127.0.0.1:0: this host has no network')\n"
    );
}

#[test]
fn test_host_random_numbers_repeat() {
    // `TestHost` seeds `random` with a fixed number: every run is the same
    // without `random::seed` (11.7).
    let program = "import random\nprint([random::int(1, 100) for _ in range(5)])\n";
    let first = output(program, &mut TestHost::default());
    assert_eq!(first, output(program, &mut TestHost::default()));
    assert!(first.starts_with('['), "{first}");
}
