//! # Tests of `libs/term.vl` with a terminal (`tests/term.rs`, Linux)
//!
//! What `term::detect` finds out about a real pseudo-terminal
//! (`common/pty.rs`): its colours, its size, and whether the program is
//! interactive. The rules themselves, and all text: `golden/libs/term`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

#![cfg(target_os = "linux")]

mod common;

use std::process::Stdio;

use common::pty::{Pty, valo};

const SHOW: &str = "\
import term
print(term::out)
print(term::bold(term::red('x')))
";

/// What `SHOW` prints in a terminal with these variables (`None`: not set).
fn show(test: &str, (columns, rows): (u16, u16), env: &[(&str, Option<&str>)]) -> String {
    let mut t = Pty::open(columns, rows);
    let mut cmd = valo(test, SHOW);
    cmd.env_remove("NO_COLOR");
    for &(name, value) in env {
        match value {
            Some(value) => cmd.env(name, value),
            None => cmd.env_remove(name),
        };
    }
    t.spawn(&mut cmd);
    assert_eq!(t.wait(), Some(0));
    t.rest()
}

fn term(color: u8, unicode: bool, (width, height): (u16, u16)) -> String {
    let text = if color == 0 {
        "x"
    } else {
        "\x1b[1m\x1b[31mx\x1b[39m\x1b[22m"
    };
    format!(
        "term(color={color}, unicode={unicode}, width={width}, height={height}, \
         interactive=true)\r\n{text}\r\n"
    )
}

#[test]
fn colors() {
    let size = (80, 24);
    for (i, (color, env)) in [
        (2, &[][..]),
        (1, &[("TERM", Some("xterm"))]),
        (3, &[("COLORTERM", Some("truecolor"))]),
        (0, &[("TERM", Some("dumb"))]),
        (0, &[("TERM", None)]),
        (0, &[("NO_COLOR", Some("1"))]),
        (0, &[("FORCE_COLOR", Some("0"))]),
        (1, &[("FORCE_COLOR", Some("1"))]),
        (2, &[("CLICOLOR_FORCE", Some("1"))]),
    ]
    .into_iter()
    .enumerate()
    {
        let shown = show(&format!("term_colors_{i}"), size, env);
        assert_eq!(shown, term(color, false, size), "{env:?}");
    }
}

#[test]
fn locale() {
    let size = (80, 24);
    let utf8 = ("LANG", Some("en_US.UTF-8"));
    assert_eq!(
        show("term_locale", size, &[utf8]),
        term(2, true, size),
        "UTF-8"
    );
    assert_eq!(
        show("term_console", size, &[utf8, ("TERM", Some("linux"))]),
        term(1, false, size),
        "the console of Linux"
    );
}

#[test]
fn size() {
    let env = [("COLUMNS", Some("50")), ("LINES", Some("10"))];
    // The terminal goes first.
    assert_eq!(show("term_size", (33, 7), &env), term(2, false, (33, 7)));
    // It does not know its size.
    assert_eq!(
        show("term_size_env", (0, 0), &env),
        term(2, false, (50, 10))
    );
    assert_eq!(
        show("term_size_unknown", (0, 0), &[]),
        term(2, false, (80, 24))
    );
}

/// Both streams must be a terminal; without one for the output, its size is not
/// known either.
#[test]
fn interactive() {
    let program = "\
import term
import tty
print([tty::input(), tty::output()])
print(term::detect(input=false).interactive)
print(term::detect(output=false).interactive)
print(term::detect(output=false).color)
";
    let mut t = Pty::open(33, 7);
    let mut cmd = valo("term_interactive", program);
    cmd.env_remove("NO_COLOR");
    t.spawn(&mut cmd);
    assert_eq!(t.wait(), Some(0));
    assert_eq!(t.rest(), "[true, true]\r\nfalse\r\nfalse\r\n0\r\n");

    let mut cmd = valo("term_pipe", SHOW);
    let out = cmd
        .env_remove("NO_COLOR")
        .stdin(Stdio::null())
        .output()
        .expect("run valo");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "term(color=0, unicode=false, width=80, height=24, interactive=false)\nx\n"
    );
}

/// The question is shown before the answer is typed.
#[test]
fn ask() {
    let program = "\
import term
print(['{term::ask('Name?', default='nas')}'])
print([term::ask('Name?')])
";
    let mut t = Pty::open(80, 24);
    let mut cmd = valo("term_ask", program);
    cmd.env_remove("NO_COLOR");
    t.spawn(&mut cmd);
    t.expect("Name? \x1b[2m[nas]\x1b[22m ");
    t.send("pi\r");
    t.expect("['pi']\r\n");
    t.expect("Name? ");
    // Ctrl+D ends the input.
    t.send("\x04");
    t.expect("\r\n[none]\r\n");
    assert_eq!(t.wait(), Some(0));
}
