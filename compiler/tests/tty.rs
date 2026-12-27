//! # Tests with a terminal (`tests/tty.rs`, Linux)
//!
//! Keys, raw mode and the window size (`tty`, S35) in a real pseudo-terminal
//! (`common/pty.rs`): keys arrive, and the settings of the terminal are the
//! same before and after, however the program ends. Every test fails instead
//! of waiting forever.
//!
//! Which bytes are which key: unit tests in `vm/src/tty.rs`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

#![cfg(target_os = "linux")]

mod common;

use std::time::{Duration, Instant};

use common::pty::{Pty, TIMEOUT, valo};
use rustix::termios::{InputModes, LocalModes, OutputModes, SpecialCodeIndex};
use valo_vm::host::{Host, StdHost};

/// Prints each key on a line, up to `q`, Ctrl+C, or `x`, a runtime error.
const KEYS: &str = "\
import tty
import io

@tail
fn keys() -> str ! err
    let key = tty::read_key()?
    print('key {key}')
    match key:
        'q' ~> ok('done')
        'ctrl-c' ~> err('interrupted')
        'x' ~> ok(str(1 // 0))
        _ ~> keys()

fn all() -> str ! err
    print('ready')
    keys()

print('before')
print(tty::raw(all))
";

/// The program `KEYS`, ready for keys.
fn keys(test: &str) -> Pty {
    let mut t = Pty::open(80, 24);
    t.valo(test, KEYS);
    t.expect("ready\r\n");
    t
}

/// What `tty::raw` writes at its end.
const RESET: &str = "\x1b[?25h\x1b[0m";

#[test]
fn keys_arrive() {
    let mut t = keys("keys_arrive");
    for (bytes, name) in [
        ("a", "a"),
        ("\r", "enter"),
        (" ", "space"),
        ("\t", "tab"),
        ("\x7f", "backspace"),
        ("\x01", "ctrl-a"),
        // These stop, quit or suspend a program, or its output, otherwise.
        ("\x13", "ctrl-s"),
        ("\x1a", "ctrl-z"),
        ("\x1c", "unknown"),
        ("\x04", "ctrl-d"),
        ("\x16", "ctrl-v"),
        ("\x0f", "ctrl-o"),
        ("é", "é"),
        ("日", "日"),
        ("\x1b[A", "up"),
        ("\x1bOB", "down"),
        ("\x1b[5~", "pgup"),
        ("\x1b[Z", "shift-tab"),
        ("\x1b[1;5C", "unknown"),
    ] {
        t.send(bytes);
        // Nothing is echoed, and `\n` still starts a line (`OPOST`).
        assert_eq!(t.expect(&format!("key {name}\r\n")), "", "{name}");
    }
    // Several at once, and one key in pieces.
    t.send("j\x1b[Bk");
    t.expect("key j\r\nkey down\r\nkey k\r\n");
    t.send_bytes(b"\xe6");
    t.send_bytes(b"\x97\xa5");
    t.expect("key 日\r\n");
    t.send("q");
    t.expect("key q\r\n");
    assert_eq!(t.wait(), Some(0));
    assert_eq!(t.rest(), format!("{RESET}ok('done')\r\n"));
}

#[test]
fn esc_alone() {
    let mut t = keys("esc_alone");
    t.send("\x1b");
    t.expect("key esc\r\n");
    // Esc again and again, and a key after each pause.
    t.send("\x1b\x1b");
    t.expect("key esc\r\nkey esc\r\n");
    t.send("a");
    t.expect("key a\r\n");
    // After a pause in a key, reading waits for the next one as before.
    std::thread::sleep(Duration::from_millis(300));
    t.send("\x1b[");
    t.expect("key unknown\r\n");
    std::thread::sleep(Duration::from_millis(300));
    t.send("q");
    assert_eq!(t.expect("key q\r\n"), "");
    assert_eq!(t.wait(), Some(0));
}

/// Raw mode changes what it must, and nothing else.
#[test]
fn settings_in_raw_mode() {
    let mut t = Pty::open(80, 24);
    let before = t.termios();
    t.valo("settings_in_raw_mode", KEYS);
    t.expect("ready\r\n");
    let mut raw = t.termios();
    assert!(raw.output_modes.contains(OutputModes::OPOST));
    assert!(!raw.local_modes.contains(LocalModes::ECHO));
    raw.local_modes |=
        LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG | LocalModes::IEXTEN;
    raw.input_modes |= InputModes::IXON | InputModes::ICRNL;
    for i in [SpecialCodeIndex::VMIN, SpecialCodeIndex::VTIME] {
        raw.special_codes[i] = before.special_codes[i];
    }
    assert_eq!(format!("{raw:?}"), format!("{before:?}"));
    t.send("q");
    assert_eq!(t.wait(), Some(0));
}

/// Press `keys` in `KEYS`: the exit code and the last output. The settings of
/// the terminal must be the same as before.
fn restored(test: &str, send: &str, last_key: &str) -> (Option<i32>, String) {
    let mut t = Pty::open(80, 24);
    // Not the usual settings: they must come back, too.
    let mut unusual = t.termios();
    unusual.input_modes -= InputModes::IXON;
    unusual.local_modes -= LocalModes::ECHOK;
    unusual.special_codes[SpecialCodeIndex::VTIME] = 7;
    t.set_termios(&unusual);
    let before = t.settings();
    t.valo(test, KEYS);
    t.expect("ready\r\n");
    assert_ne!(t.settings(), before);
    t.send(send);
    t.expect(&format!("key {last_key}\r\n"));
    let code = t.wait();
    assert_eq!(t.settings(), before);
    (code, t.rest())
}

#[test]
fn restored_after_success() {
    let (code, out) = restored("restored_after_success", "q", "q");
    assert_eq!((code, out), (Some(0), format!("{RESET}ok('done')\r\n")));
}

/// Also after a key that was waited for (`VTIME`).
#[test]
fn restored_after_esc() {
    let (code, _) = restored("restored_after_esc", "\x1b[Aq", "q");
    assert_eq!(code, Some(0));
}

/// Ctrl+C is a key: the program ends it as it likes, here with an err.
#[test]
fn restored_after_ctrl_c_and_err() {
    let (code, out) = restored("restored_after_ctrl_c", "\x03", "ctrl-c");
    assert_eq!(code, Some(0));
    assert_eq!(out, format!("{RESET}err('interrupted')\r\n"));
}

/// In a `with` loop over `tty::keys()` Ctrl+C ends the program with the exit
/// code of SIGINT, also inside of `tty::raw`; with `ctrl_c=true` it is a key.
#[test]
fn ctrl_c_ends_a_loop_over_keys() {
    let looped = |keys: &str| {
        format!(
            "\
import tty
fn all() -> str ! err
    with {keys}? as keys while keys.current.key != 'ctrl-c':
        print('key {{keys.current.key}}')
    ok('done')
"
        )
    };
    let plain = looped("tty::keys()");
    let option = looped("tty::keys(ctrl_c=true)");
    for (test, program, code, end) in [
        ("ctrl_c_loop", format!("{plain}print(all())\n"), 130, ""),
        (
            "ctrl_c_loop_in_raw",
            format!("{plain}print(tty::raw(all))\n"),
            130,
            "",
        ),
        (
            "ctrl_c_loop_key",
            format!("{option}print(all())\n"),
            0,
            "ok('done')\r\n",
        ),
    ] {
        let mut t = Pty::open(80, 24);
        let before = t.settings();
        t.valo(test, &program);
        t.expect("key \r\n");
        t.send("a");
        t.expect("key a\r\n");
        t.send("\x03");
        assert_eq!(t.wait(), Some(code), "{test}");
        assert_eq!(t.settings(), before, "{test}");
        assert_eq!(t.rest(), format!("{RESET}{end}"), "{test}");
    }
}

/// A signal from elsewhere ends the program as always, with the terminal
/// restored: while it waits for a key, while it is busy, and after raw mode.
#[test]
fn restored_after_signals() {
    use rustix::process::{Resource, Rlimit, Signal, getrlimit, setrlimit};
    // SIGQUIT leaves no core files behind.
    let limit = Rlimit {
        current: Some(0),
        ..getrlimit(Resource::Core)
    };
    setrlimit(Resource::Core, limit).expect("switch core files off");
    let waits = "import tty\nfn f() -> str ! err\n    print('go')\n    tty::read_key()\n";
    let busy = "import tty\nimport time\nfn f() -> () ! err\n    print('go')\n    \
                tty::wait_key(0)?\n    ok(time::sleep(60.0))\n";
    let waits = format!("{waits}print(tty::raw(f))\n");
    let busy = format!("{busy}print(tty::raw(f))\n");
    let after = "import tty\nimport time\nprint(is_ok(tty::raw(() => tty::wait_key(0))))\n\
                 print('go')\ntty::raw(() => ok(()))\ntime::sleep(60.0)\n";
    for (test, program, signal, end) in [
        ("signal_term", waits.as_str(), Signal::TERM, RESET),
        ("signal_int", &waits, Signal::INT, RESET),
        ("signal_hup", &waits, Signal::HUP, RESET),
        ("signal_quit", &waits, Signal::QUIT, RESET),
        ("signal_busy", &busy, Signal::TERM, RESET),
        // Nothing to restore any more: nothing is written.
        ("signal_after_raw", after, Signal::TERM, ""),
    ] {
        let mut t = Pty::open(80, 24);
        let before = t.settings();
        t.valo(test, program);
        t.expect("go\r\n");
        if test == "signal_after_raw" {
            t.expect(RESET);
        }
        t.signal(signal);
        assert_eq!(t.wait(), None, "{test}");
        assert_eq!(t.settings(), before, "{test}");
        assert_eq!(t.rest(), end, "{test}");
    }
}

#[test]
fn restored_after_runtime_error() {
    let (code, out) = restored("restored_after_runtime_error", "x", "x");
    assert_eq!(code, Some(1));
    assert!(out.starts_with(RESET), "{out:?}");
    assert!(out.contains("error[R0102]"), "{out}");
    assert!(out.contains("<native tty::raw>"), "{out}");
}

#[test]
fn restored_after_wrong_result() {
    let mut t = Pty::open(80, 24);
    let before = t.settings();
    let program = "import tty\nprint('go')\ntty::raw(() => tty::read_key()?->len())?\n";
    t.valo("restored_after_wrong_result", program);
    t.expect("go\r\n");
    t.send("k");
    // The callback returns an int, not a result.
    assert_eq!(t.wait(), Some(1));
    assert!(t.rest().contains("error[R0206]"));
    assert_eq!(t.settings(), before);
}

/// The inner call neither switches off nor fails.
#[test]
fn nested_raw_mode() {
    let mut t = Pty::open(80, 24);
    let before = t.settings();
    let program = "\
import tty
fn one() -> str ! err
    print('inner')
    tty::read_key()
fn two() -> str ! err
    let a = tty::raw(one)?
    print('outer')
    let b = tty::read_key()?
    ok(a + b)
print(tty::raw(two))
print(tty::raw(one))
";
    t.valo("nested_raw_mode", program);
    t.expect("inner\r\n");
    t.send("a");
    assert_eq!(t.expect("outer\r\n"), "");
    assert_ne!(t.settings(), before);
    t.send("b");
    t.expect(&format!("{RESET}ok('ab')\r\n"));
    t.expect("inner\r\n");
    t.send("c");
    assert_eq!(t.wait(), Some(0));
    assert_eq!(t.rest(), format!("{RESET}ok('c')\r\n"));
    assert_eq!(t.settings(), before);
}

/// What is typed before it is read is not lost, whichever way it is read.
#[test]
fn typed_ahead() {
    let mut t = Pty::open(80, 24);
    let program = "\
import tty
import io
fn key() -> str ! err = tty::read_key()
fn two() -> str ! err
    let a = tty::read_key()?
    let b = tty::read_key()?
    ok(a + b)
print('go')
let first = io::read_line()
print(tty::raw(two))
print(io::read_line())
print(io::read_line())
print(tty::raw(key))
print(io::read_line())
print('first {first}')
";
    t.valo("typed_ahead", program);
    t.expect("go\r\n");
    // All at once: the first line is complete, the rest is not.
    t.send("line\nab\nsecond\nthird\ncrest\n");
    t.expect("ok('ab')\r\n");
    // `\n` ended the keys; it is an empty line for `read_line`.
    t.expect("\r\nsecond\r\n");
    t.expect("ok('t')\r\n");
    t.expect("hird\r\n");
    t.expect("first line\r\n");
    assert_eq!(t.wait(), Some(0));
}

/// Lines typed while raw mode is on end with `\r`, as Enter sends it.
#[test]
fn lines_typed_in_raw_mode() {
    let mut t = Pty::open(80, 24);
    let program = "\
import tty
import io
fn first() -> str ! err
    print('go')
    tty::read_key()
print(tty::raw(first))
print(io::read_line())
print(io::read_line())
print('now')
print(io::read_line())
";
    t.valo("lines_typed_in_raw_mode", program);
    t.expect("go\r\n");
    t.send("xone\rtwo\r");
    t.expect("ok('x')\r\none\r\ntwo\r\nnow\r\n");
    t.send("three\r");
    t.expect("three\r\nthree\r\n");
    assert_eq!(t.wait(), Some(0));
}

/// Keys that nobody reads are left to the next program in the terminal.
#[test]
fn keys_are_not_taken_in_advance() {
    let mut t = keys("keys_are_not_taken_in_advance");
    t.send("qxyz\r");
    assert_eq!(t.wait(), Some(0));
    t.valo(
        "keys_are_not_taken",
        "import io\nprint('got {io::read_line()}')\n",
    );
    // As typed: without line editing, Enter is `\r`.
    t.send("\n");
    t.expect("got xyz");
    assert_eq!(t.wait(), Some(0));
}

#[test]
fn window_size() {
    let mut t = Pty::open(97, 31);
    let program = "\
import tty
fn show() -> str ! err
    print(tty::size())
    tty::read_key()
fn both() -> str ! err
    show()?
    show()
print((tty::input(), tty::output()))
print(is_ok(tty::raw(both)))
";
    t.valo("window_size", program);
    t.expect("(true, true)\r\n");
    t.expect("(97, 31)\r\n");
    t.resize(20, 5);
    t.send("a");
    t.expect("(20, 5)\r\n");
    t.send("b");
    t.expect("true\r\n");
    assert_eq!(t.wait(), Some(0));

    let mut t = Pty::open(0, 0);
    t.valo("window_size_unknown", "import tty\nprint(tty::size())\n");
    t.expect("none\r\n");
    assert_eq!(t.wait(), Some(0));
}

/// `tty::wait_key` (10.1): a key, `none` after the time limit; a task that
/// ends and a new window size do not end the wait; typed-ahead keys come at
/// once.
#[test]
fn wait_for_keys() {
    let mut t = Pty::open(80, 24);
    let program = "\
import tty
import task
import time

@tail
fn keys() -> str ! err
    match tty::wait_key(150)?:
        none ~>
            print('tick')
            keys()
        'q' ~> ok('done')
        k ~>
            print('key {k}')
            keys()

fn all() -> str ! err
    let t = task::spawn(() => time::sleep(0.2))
    print('ready')
    let first = tty::wait_key(-1)?
    print('first {first} {task::done(t)}')
    keys()

print(tty::raw(all))
";
    t.valo("wait_for_keys", program);
    t.expect("ready\r\n");
    std::thread::sleep(Duration::from_millis(400));
    t.resize(40, 10);
    std::thread::sleep(Duration::from_millis(200));
    t.send("a");
    assert_eq!(t.expect("first a true\r\n"), "");
    let start = Instant::now();
    t.expect("tick\r\n");
    assert!(start.elapsed() >= Duration::from_millis(100));
    t.send("bc");
    t.expect("key b\r\nkey c\r\n");
    t.send("q");
    t.expect("ok('done')\r\n");
    assert_eq!(t.wait(), Some(0));
}

/// A time limit of 0 looks at the terminal, too: a program that only polls
/// gets its keys.
#[test]
fn poll_for_keys() {
    let mut t = Pty::open(80, 24);
    let program = "\
import tty
import time

@tail
fn poll() -> str ! err
    match tty::wait_key(0)?:
        none ~>
            time::sleep(0.005)
            poll()
        k ~> ok(k)

fn all() -> str ! err
    print('ready')
    poll()

print(tty::raw(all))
";
    t.valo("poll_for_keys", program);
    t.expect("ready\r\n");
    t.send("q");
    t.expect("ok('q')\r\n");
    assert_eq!(t.wait(), Some(0));
}

/// A `with` loop whose clock ticks faster than its frames run: a tick is
/// always due, and keys still arrive, in order and one per frame.
#[test]
fn keys_beside_a_fast_clock() {
    let mut t = Pty::open(80, 24);
    let before = t.settings();
    let program = "\
import time
import tty

with tty::keys()? as keys, time::every(0.01) as t while keys.current.key != 'q':
    on t.count if t.current.count == 3:
        print('ready')
    on keys.key if keys.current.count > 0:
        print('key {keys.current.key} {keys.current.count}')
    time::sleep(0.03)
print('end')
";
    t.valo("keys_beside_a_fast_clock", program);
    t.expect("ready\r\n");
    t.send("a");
    assert_eq!(t.expect("key a 1\r\n"), "");
    t.send("bbq");
    assert_eq!(t.expect("key b 2\r\nkey b 3\r\n"), "");
    t.expect("end\r\n");
    assert_eq!(t.wait(), Some(0));
    assert_eq!(t.settings(), before);
}

/// The same while every frame changes a state: the loop never waits.
#[test]
fn keys_in_a_busy_loop() {
    let mut t = Pty::open(80, 24);
    let program = "\
import time
import tty

@state
def work as
    n: int = 0

with tty::keys()? as keys, time::every(0.01) as t, work() as w while keys.current.key != 'q':
    on t.count:
        w->set(n = w.current.n + 1)
    on w.n if w.current.n == 3:
        print('ready')
    time::sleep(0.03)
print('end')
";
    t.valo("keys_in_a_busy_loop", program);
    t.expect("ready\r\n");
    t.send("q");
    t.expect("end\r\n");
    assert_eq!(t.wait(), Some(0));
}

/// Only one of the streams is the terminal.
#[test]
fn redirected() {
    let program = "\
import tty
fn key() -> str ! err = tty::read_key()
print((tty::input(), tty::output(), tty::size()))
print(tty::raw(key))
";
    // Input: no raw mode.
    let mut t = Pty::open(80, 24);
    let before = t.settings();
    let mut cmd = std::process::Command::new("sh");
    let valo_cmd = valo("redirected_input", program);
    cmd.args(["-c", "exec \"$0\" main.vl </dev/null"])
        .env("VALO_CACHE", "off")
        .arg(valo_cmd.get_program())
        .current_dir(valo_cmd.get_current_dir().unwrap());
    t.spawn(&mut cmd);
    t.expect("(false, true, (80, 24))\r\n");
    t.expect("err('no raw mode: standard input is not a terminal')\r\n");
    assert_eq!(t.wait(), Some(0));
    assert_eq!(t.settings(), before);

    // Output: no escape sequences in a file.
    let mut t = Pty::open(80, 24);
    let valo_cmd = valo("redirected_output", program);
    let dir = valo_cmd.get_current_dir().unwrap();
    let mut cmd = std::process::Command::new("sh");
    cmd.args(["-c", "exec \"$0\" main.vl >out.txt"])
        .env("VALO_CACHE", "off")
        .arg(valo_cmd.get_program())
        .current_dir(dir);
    t.spawn(&mut cmd);
    let before = t.settings();
    let end = Instant::now() + TIMEOUT;
    while t.settings() == before {
        assert!(Instant::now() < end, "no raw mode");
        std::thread::sleep(Duration::from_millis(5));
    }
    t.send("k");
    assert_eq!(t.wait(), Some(0));
    assert_eq!(t.settings(), before);
    let out = std::fs::read_to_string(dir.join("out.txt")).unwrap();
    assert_eq!(out, "(true, false, none)\nok('k')\n");
}

/// The test below runs this one in a terminal: raw mode, then a panic.
#[test]
fn panics_in_raw_mode() {
    if std::env::var_os("VALO_TEST_PANIC").is_none() {
        return;
    }
    let mut host = StdHost::new();
    host.enter_raw().unwrap();
    host.write_stdout("raw\n").unwrap();
    assert_eq!(host.read_key().unwrap().as_deref(), Some("k"));
    panic!("as planned");
}

#[test]
fn restored_after_a_panic() {
    let mut t = Pty::open(80, 24);
    let before = t.settings();
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["panics_in_raw_mode", "--exact", "--nocapture"])
        .env("VALO_TEST_PANIC", "1");
    t.spawn(&mut cmd);
    t.expect("raw\r\n");
    assert_ne!(t.settings(), before);
    t.send("k");
    t.expect("as planned");
    t.expect(RESET);
    assert_eq!(t.wait(), Some(101));
    assert_eq!(t.settings(), before);
}
