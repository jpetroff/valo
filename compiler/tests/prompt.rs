//! # Tests of `libs/prompt.vl` with a terminal (`tests/prompt.rs`, Linux)
//!
//! Keys are pressed in a real pseudo-terminal (`common/pty.rs`), and a small
//! emulator (`common/screen.rs`) says what its window then shows: the frame
//! must be drawn over itself only, whatever the size of the window, and leave
//! one line. What each key does, and every form of the lines: `golden/libs/prompt`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

#![cfg(target_os = "linux")]

mod common;

use std::process::Command;

use common::pty::{Pty, valo};
use common::screen::{Grow, Screen};
use common::set_env;
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use valo_vm::tty::width;

/// The end of a frame that is not the last one of its prompt.
const FRAME: &str = "\x1b[J\r";

/// A window, and the program in it.
struct Window {
    pty: Pty,
    screen: Screen,
    settings: String,
}

/// Run a program, up to its first frame. Without colours, with Unicode.
fn window(test: &str, (columns, rows): (u16, u16), program: &str) -> Window {
    let mut cmd = valo(test, &program_with_imports(program));
    cmd.env("LANG", "C.UTF-8");
    let mut w = Window::spawn((columns, rows), Grow::Blank, &mut cmd);
    w.frame();
    w
}

fn program_with_imports(program: &str) -> String {
    format!("import prompt\n{program}")
}

impl Window {
    fn spawn((columns, rows): (u16, u16), grow: Grow, cmd: &mut Command) -> Window {
        let mut pty = Pty::open(columns, rows);
        let settings = pty.settings();
        pty.spawn(cmd);
        let screen = Screen::new(columns.into(), rows.into(), grow);
        Window {
            pty,
            screen,
            settings,
        }
    }

    /// Wait for the next frame. The last one of a prompt is one, too.
    fn frame(&mut self) {
        let text = self.pty.expect(FRAME);
        self.screen.feed(&text);
        self.screen.feed(FRAME);
    }

    /// Press one key after the other; each draws a frame.
    fn press(&mut self, keys: &[&str]) {
        for key in keys {
            self.pty.send(key);
            self.frame();
        }
    }

    fn resize(&mut self, columns: u16, rows: u16) {
        self.pty.resize(columns, rows);
        self.screen.resize(columns.into(), rows.into());
    }

    /// Wait for the end of the program: its exit code. The terminal must be as
    /// before.
    fn end(&mut self) -> Option<i32> {
        let code = self.pty.wait();
        let rest = self.pty.rest();
        self.screen.feed(&rest);
        assert!(self.screen.cursor_shown, "the cursor is hidden");
        assert_eq!(self.pty.settings(), self.settings);
        code
    }

    /// What the window shows.
    #[track_caller]
    fn shows(&self, lines: &[&str]) {
        assert_eq!(self.screen.lines(), lines, "{:?}", self.screen.text());
    }

    /// All that was shown, also what was scrolled out of the window.
    #[track_caller]
    fn has(&self, lines: &[String]) {
        assert_eq!(self.screen.text(), lines);
    }
}

const UP: &str = "\x1b[A";
const DOWN: &str = "\x1b[B";
const END: &str = "\x1b[F";
const HOME: &str = "\x1b[H";
const PGUP: &str = "\x1b[5~";
const PGDN: &str = "\x1b[6~";
const ENTER: &str = "\r";
const ESC: &str = "\x1b";
const CTRL_C: &str = "\x03";

const HOSTS: &str = "\
print('before')
print(prompt::select('Host?', ['nas', 'pi', 'mac']))
print('after')
";

/// `a` and `b`, joined.
fn joined(a: &[String], b: &[&str]) -> Vec<String> {
    a.iter()
        .cloned()
        .chain(b.iter().map(ToString::to_string))
        .collect()
}

/// `line 1` … `line n`, as a program prints them.
fn numbered(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("line {i}")).collect()
}

const KEYS: &str = "↑↓ move · enter choose · esc cancel";

#[test]
fn down_down_enter() {
    let mut w = window("down_down_enter", (60, 12), HOSTS);
    assert!(!w.screen.cursor_shown);
    w.shows(&["before", "Host?", "❯ nas", "  pi", "  mac", KEYS]);
    assert_eq!(w.screen.cursor(), (5, 0));
    w.press(&[DOWN]);
    w.shows(&["before", "Host?", "  nas", "❯ pi", "  mac", KEYS]);
    w.press(&[DOWN]);
    w.shows(&["before", "Host?", "  nas", "  pi", "❯ mac", KEYS]);
    // No wrap-around, and other keys do nothing.
    w.press(&[DOWN, "x", " ", "a", "\x1bOP"]);
    w.shows(&["before", "Host?", "  nas", "  pi", "❯ mac", KEYS]);
    w.press(&[ENTER]);
    assert_eq!(w.end(), Some(0));
    w.shows(&["before", "Host? mac", "ok('mac')", "after"]);
}

#[test]
fn up_and_letters() {
    let mut w = window("up_and_letters", (60, 12), HOSTS);
    w.press(&["j", "j", "k", END, UP, HOME, "j", ENTER]);
    assert_eq!(w.end(), Some(0));
    w.shows(&["before", "Host? pi", "ok('pi')", "after"]);
}

/// Several keys at once, and one that comes before the prompt.
#[test]
fn typed_ahead() {
    let mut w = window("typed_ahead", (60, 12), HOSTS);
    w.pty.send("jjk\r");
    for _ in 0..4 {
        w.frame();
    }
    assert_eq!(w.end(), Some(0));
    w.shows(&["before", "Host? pi", "ok('pi')", "after"]);
}

#[test]
fn space_toggles() {
    let program = "\
print('before')
print(prompt::multiselect('Disks?', ['a', 'b', 'c'], marked=[2]))
";
    let keys = "↑↓ move · space mark · a all · enter accept · esc cancel";
    let mut w = window("space_toggles", (60, 12), program);
    w.shows(&["before", "Disks?", "❯ ◯ a", "  ◯ b", "  ◉ c", keys]);
    w.press(&[" ", DOWN, " "]);
    w.shows(&["before", "Disks?", "  ◉ a", "❯ ◉ b", "  ◉ c", keys]);
    w.press(&[" ", "a", "a"]);
    w.shows(&["before", "Disks?", "  ◯ a", "❯ ◯ b", "  ◯ c", keys]);
    w.press(&["a", " ", ENTER]);
    assert_eq!(w.end(), Some(0));
    w.shows(&["before", "Disks? a, c", "ok(['a', 'c'])"]);
}

/// Cancelled: one line stays, and the program goes on.
#[test]
fn esc_is_none() {
    let mut w = window("esc_is_none", (60, 12), HOSTS);
    w.press(&[DOWN, ESC]);
    assert_eq!(w.end(), Some(0));
    w.shows(&["before", "Host? (cancelled)", "ok(none)", "after"]);
}

#[test]
fn ctrl_c_is_an_err() {
    let mut w = window("ctrl_c_is_an_err", (60, 12), HOSTS);
    w.press(&[DOWN, CTRL_C]);
    assert_eq!(w.end(), Some(0));
    w.shows(&[
        "before",
        "Host? (interrupted)",
        "err('interrupted')",
        "after",
    ]);
}

/// With `?` the program ends.
#[test]
fn ctrl_c_ends_the_program() {
    let program = "print('before')\nprompt::multiselect('Host?', [1, 2])?\nprint('after')\n";
    let mut w = window("ctrl_c_ends_the_program", (100, 40), program);
    w.press(&[CTRL_C]);
    assert_eq!(w.end(), Some(1));
    let text = w.screen.text();
    assert_eq!(text[..2], ["before", "Host? (interrupted)"]);
    assert!(text[2].contains("error[R0601]"), "{text:?}");
    assert!(text[2].contains("'interrupted'"), "{text:?}");
    assert!(!text.contains(&"after".to_string()));
}

/// The terminal that keys come from is closed while a prompt waits.
#[test]
fn input_ends() {
    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
    let keys = openpt(flags).expect("open a pty");
    grantpt(&keys).expect("grantpt");
    unlockpt(&keys).expect("unlockpt");
    let path = ptsname(&keys, Vec::new()).expect("ptsname");
    let valo = valo("input_ends", &program_with_imports(HOSTS));
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "exec \"$0\" run main.vl <\"$KEYS\""])
        .arg(valo.get_program())
        .current_dir(valo.get_current_dir().unwrap())
        .env("KEYS", path.to_str().unwrap());
    set_env(&mut cmd);
    cmd.env("LANG", "C.UTF-8").env("TERM", "xterm");
    let mut w = Window::spawn((60, 12), Grow::Blank, &mut cmd);
    w.frame();
    rustix::io::write(&keys, b"j").expect("press a key");
    w.frame();
    w.shows(&["before", "Host?", "  nas", "❯ pi", "  mac", KEYS]);
    drop(keys);
    assert_eq!(w.end(), Some(0));
    // Raw mode cannot be ended either, but the prompt's own err is kept.
    let error = "err('input ended')";
    w.shows(&["before", "Host? (input ended)", error, "after"]);
}

const MANY: &str = "\
each(range(1, 21), i => print('line {i}'))
print(prompt::select('Host?', [1000 + i for i in range(30)], height=8))
print('after')
";

/// More items than fit: the frame starts on the last row of the window and
/// scrolls it. The lines above stay, in the window and out of it.
#[test]
fn scrolls() {
    let rows: usize = 9;
    let mut w = window("scrolls", (70, 9), MANY);
    // The window has room for `rows - 3` of them.
    let frame = |above: usize, cursor: usize, below: usize| {
        let mut lines = vec![if above == 0 {
            "Host?".to_string()
        } else {
            format!("Host?  ↑ {above} more")
        }];
        for i in above..30 - below {
            let mark = if i == cursor { '❯' } else { ' ' };
            lines.push(format!("{mark} {}", 1000 + i));
        }
        let more = format!("↓ {below} more · ");
        lines.push(format!("{}{KEYS}", if below == 0 { "" } else { &more }));
        assert_eq!(lines.len(), rows - 1);
        lines
    };
    let before = numbered(20);
    let check = |w: &Window, (above, cursor, below)| {
        let all = [before.clone(), frame(above, cursor, below)].concat();
        w.has(&all);
        assert_eq!(w.screen.lines(), all[all.len() - rows..]);
        assert_eq!(w.screen.cursor(), (rows - 1, 0));
    };
    check(&w, (0, 0, 24));
    for _ in 0..5 {
        w.press(&[DOWN]);
    }
    check(&w, (0, 5, 24));
    w.press(&[DOWN]);
    check(&w, (1, 6, 23));
    w.press(&[UP]);
    check(&w, (1, 5, 23));
    w.press(&[PGDN]);
    check(&w, (6, 11, 18));
    w.press(&[PGDN, PGUP]);
    check(&w, (11, 11, 13));
    w.press(&[END]);
    check(&w, (24, 29, 0));
    w.press(&[DOWN, PGDN]);
    check(&w, (24, 29, 0));
    w.press(&[HOME, UP, PGUP]);
    check(&w, (0, 0, 24));
    w.press(&[END, UP, ENTER]);
    assert_eq!(w.end(), Some(0));
    w.has(&joined(&before, &["Host? 1028", "ok(1028)", "after"]));
}

/// A window of any size: the frame is never higher than it, and all else stays.
#[test]
fn tiny() {
    for columns in [1, 2, 3, 5, 8, 20] {
        for rows in [1, 2, 3, 4, 5] {
            let test = format!("tiny_{columns}_{rows}");
            let mut cmd = valo(&test, &program_with_imports(MANY));
            cmd.env("LANG", "C.UTF-8");
            let mut w = Window::spawn((columns, rows), Grow::Blank, &mut cmd);
            w.frame();
            // How many lines the prompt has; those scrolled out are not touched.
            let before = numbered(20);
            let n = match rows {
                1..=3 => usize::from(rows),
                _ => usize::from(rows) - 1,
            };
            for key in [DOWN, PGDN, END, UP, HOME, PGUP, "x", DOWN] {
                w.press(&[key]);
                let text = w.screen.text();
                assert_eq!(text[..20], before, "{test} {key:?}");
                assert!(text.len() <= 20 + n, "{test} {key:?} {text:?}");
                let up = usize::from(rows) - 1;
                assert_eq!(w.screen.cursor(), (up, 0), "{test}");
                if columns == 20 {
                    assert_eq!(text.len(), 20 + n, "{test} {text:?}");
                    let shown = text.iter().filter(|l| l.starts_with('❯')).count();
                    assert_eq!(shown, 1, "{test} {text:?}");
                }
            }
            w.press(&[ENTER]);
            assert_eq!(w.end(), Some(0), "{test}");
            let last: String = "Host? 1001"
                .chars()
                .take(usize::from(columns) - 1)
                .collect();
            let last = match columns {
                1 => String::new(),
                20 => last,
                _ => format!("{}…", &last[..last.len() - 1]),
            };
            let end = [last.trim_end(), "ok(1001)", "after"];
            assert_eq!(w.screen.text(), joined(&before, &end), "{test}");
        }
    }
}

/// Lines at the start, at the end of the window, and one that is not complete.
#[test]
fn starts_anywhere() {
    for (n, unfinished) in [(0, ""), (3, ""), (5, ""), (6, ""), (40, ""), (0, "ab")]
        .into_iter()
        .chain([(2, "ab"), (5, "ab"), (6, "ab"), (9, "0123456789012345678")])
        // The last character is in the last column.
        .chain([(2, "01234567890123456789"), (9, "01234567890123456789")])
        .chain([(9, "012345678901234567890")])
    {
        let program = format!(
            "each(range(1, {}), i => print('line \\{{i}}'))\n\
             print('{unfinished}', end='')\n\
             print(prompt::select('Host?', ['nas', 'pi']))\n",
            n + 1
        )
        .replace("\\{", "{");
        let mut w = window("starts_anywhere", (20, 6), &program);
        let mut before = numbered(n);
        if n == 0 {
            // `range(1, 1)` is empty.
            before.clear();
        }
        let mut rest = unfinished;
        while !rest.is_empty() {
            let (row, more) = rest.split_at(rest.len().min(20));
            before.push(row.to_string());
            rest = more;
        }
        let rows = |w: &Window, lines: &[&str]| {
            let all = joined(&before, lines);
            let top = all.len().saturating_sub(6);
            assert_eq!(w.screen.lines(), all[top..], "{n} {unfinished}");
        };
        rows(&w, &["Host?", "❯ nas", "  pi", "↑↓ move · enter ch…"]);
        w.press(&[DOWN]);
        rows(&w, &["Host?", "  nas", "❯ pi", "↑↓ move · enter ch…"]);
        w.press(&[ENTER]);
        assert_eq!(w.end(), Some(0));
        let lines = w.screen.lines();
        assert_eq!(lines[lines.len() - 2..], ["Host? pi", "ok('pi')"]);
        let text = w.screen.text();
        let kept = before.iter().filter(|l| l.starts_with("line")).count();
        assert_eq!(text[..kept], before[..kept]);
        assert!(text[kept].starts_with(unfinished));
    }
}

const RESIZED: &str = "\
print('before, a line that is longer than the window will be')
print(prompt::select('Which of all these hosts?', ['nas', 'the host with a long name', '日本語' * 8]))
print('after')
";

/// A line in at most `n` columns.
fn cut(line: &str, n: usize) -> String {
    if width(line) <= n {
        return line.to_string();
    }
    let mut kept = String::new();
    for c in line.chars() {
        if width(&format!("{kept}{c}")) > n - 1 {
            break;
        }
        kept.push(c);
    }
    kept + "…"
}

/// Every size of the window after every other: the frame is drawn at the next
/// key, over itself. The terminal has wrapped its lines anew.
#[test]
fn resize() {
    let before = "before, a line that is longer than the window will be";
    for grow in [Grow::Blank, Grow::History] {
        for seed in 0..4 {
            let mut cmd = valo("resize", &program_with_imports(RESIZED));
            cmd.env("LANG", "C.UTF-8");
            let mut w = Window::spawn((60, 30), grow, &mut cmd);
            w.frame();
            let mut random = 12_345 + seed * 678;
            for step in 0..25 {
                random = (random * 1_103_515_245 + 12_345) % 2_147_483_648_u64;
                let columns = 6 + (random >> 8) % 70;
                w.resize(u16::try_from(columns).unwrap(), 30);
                w.press(&[if step % 4 < 2 { DOWN } else { UP }]);
                let n = usize::try_from(columns).unwrap() - 1;
                let cursor = match step % 4 {
                    0 | 2 => 1,
                    1 => 2,
                    _ => 0,
                };
                let mut lines = vec![before.to_string(), cut("Which of all these hosts?", n)];
                let last = "日本語".repeat(8);
                let names = ["nas", "the host with a long name", &last];
                for (i, name) in names.iter().enumerate() {
                    let mark = if i == cursor { '❯' } else { ' ' };
                    lines.push(cut(&format!("{mark} {name}"), n));
                }
                lines.push(cut(KEYS, n));
                let lines: Vec<_> = lines.iter().map(|l| l.trim_end().to_string()).collect();
                assert_eq!(w.screen.text(), lines, "{columns} columns, {grow:?}");
            }
            w.resize(60, 30);
            w.press(&[ENTER]);
            assert_eq!(w.end(), Some(0));
            let name = "the host with a long name";
            let end = [
                format!("Which of all these hosts? {name}"),
                format!("ok('{name}')"),
                "after".to_string(),
            ];
            w.has(&[&[before.to_string()], &end[..]].concat());
        }
    }
}

/// Fewer and more rows: the number of items follows. What was scrolled out of
/// the window stays there, also lines of the frame.
#[test]
fn resize_rows() {
    for grow in [Grow::Blank, Grow::History] {
        let mut cmd = valo("resize_rows", &program_with_imports(MANY));
        cmd.env("LANG", "C.UTF-8");
        let mut w = Window::spawn((70, 14), grow, &mut cmd);
        w.frame();
        let before = numbered(20);
        let shown = |w: &Window| {
            let text = w.screen.text();
            assert_eq!(text[..20], before);
            let item = |l: &&String| l.starts_with("  10") || l.starts_with("❯ 10");
            text.iter().filter(item).count()
        };
        assert_eq!(shown(&w), 8);
        // Higher: `height` is the limit.
        w.resize(70, 30);
        w.press(&[DOWN]);
        assert_eq!(shown(&w), 8);
        w.resize(70, 10);
        w.press(&[END]);
        w.shows(&[
            "Host?  ↑ 23 more",
            "  1023",
            "  1024",
            "  1025",
            "  1026",
            "  1027",
            "  1028",
            "❯ 1029",
            KEYS,
        ]);
        w.resize(70, 5);
        w.press(&[UP]);
        let keys = format!("↓ 1 more · {KEYS}");
        w.shows(&["Host?  ↑ 27 more", "  1027", "❯ 1028", &keys]);
        w.resize(70, 30);
        w.press(&[UP]);
        let text = w.screen.text();
        let frame = text.iter().rposition(|l| l.starts_with("Host?")).unwrap();
        assert_eq!(text[frame], "Host?  ↑ 22 more");
        assert_eq!(text[frame + 6], "❯ 1027");
        assert_eq!(text[frame + 9..], [KEYS]);
        w.press(&[ENTER]);
        assert_eq!(w.end(), Some(0));
        let text = w.screen.text();
        assert_eq!(text[..20], before);
        assert_eq!(text[text.len() - 3..], ["Host? 1027", "ok(1027)", "after"]);
    }
}

/// A frame of one line, and the window becomes higher.
#[test]
fn resize_one_row() {
    let program = "print('before')\nprint(prompt::select('Host?', ['nas', 'pi']))\n";
    let mut cmd = valo("resize_one_row", &program_with_imports(program));
    cmd.env("LANG", "C.UTF-8");
    let mut w = Window::spawn((50, 1), Grow::History, &mut cmd);
    w.frame();
    w.shows(&["❯ nas"]);
    w.press(&[DOWN]);
    w.shows(&["❯ pi"]);
    w.resize(50, 9);
    w.press(&["x"]);
    w.shows(&["before", "Host?", "  nas", "❯ pi", KEYS]);
    w.resize(50, 2);
    w.press(&["x"]);
    w.shows(&["Host?  ↑ 1 more", "❯ pi"]);
    w.resize(50, 1);
    w.press(&["x"]);
    w.shows(&["❯ pi"]);
    w.press(&[ENTER]);
    assert_eq!(w.end(), Some(0));
    assert_eq!(w.screen.text()[0], "before");
}

/// Labels that are too long, take two columns, have several lines, or try to
/// move the cursor; and an answer that is too long.
#[test]
fn labels() {
    let program = "\
let items = ['0123456789' * 9, '日本語' * 9, 'two\\nlines', 'a\\u{1b}[2J\\u{1b}[5Ab\\rc\\u{8}', '\\t']
print('before')
print(prompt::multiselect('Which\\none?', items) |> is_ok)
";
    let mut w = window("labels", (24, 10), program);
    w.shows(&[
        "before",
        "Which one?",
        "❯ ◯ 012345678901234567…",
        "  ◯ 日本語日本語日本語…",
        "  ◯ two lines",
        "  ◯ abc",
        "  ◯",
        "↑↓ move · space mark ·…",
    ]);
    w.press(&["a", ENTER]);
    assert_eq!(w.end(), Some(0));
    w.shows(&["before", "Which one? 01234567890…", "true"]);
}

#[test]
fn colors() {
    let program = "\
import term
print(prompt::select(term::red('Host?'), [term::green('nas'), 'a' + term::red('b') + 'c']))
";
    let mut cmd = valo("colors", &program_with_imports(program));
    cmd.env("LANG", "C.UTF-8").env_remove("NO_COLOR");
    let mut w = Window::spawn((60, 8), Grow::Blank, &mut cmd);
    let text = w.pty.expect(FRAME);
    let spaces = " ".repeat(60);
    let lines = [
        format!("\x1b[?25l{spaces}\r\x1b[2K\x1b[1m\x1b[31mHost?\x1b[39m\x1b[22m"),
        "\x1b[2K\x1b[36m❯ \x1b[32mnas\x1b[39m\x1b[36m\x1b[39m".to_string(),
        "\x1b[2K  a\x1b[31mb\x1b[39mc".to_string(),
        format!("\x1b[2K\x1b[2m{KEYS}\x1b[22m"),
    ];
    assert_eq!(text, lines.join("\r\n"));
    w.pty.send(DOWN);
    let text = w.pty.expect(FRAME);
    assert!(text.starts_with("\x1b[3A\x1b[2K\x1b[1m"), "{text:?}");
    let line = "\x1b[2K\x1b[36m❯ a\x1b[31mb\x1b[39m\x1b[36mc\x1b[39m";
    assert!(text.contains(line), "{text:?}");
    w.pty.send(ENTER);
    let text = w.pty.expect("\r\n\x1b[?25h\x1b[?25h\x1b[0m");
    let line = "\x1b[1m\x1b[31mHost?\x1b[39m\x1b[22m \x1b[36ma\x1b[31mb\x1b[39m\x1b[36mc\x1b[39m";
    assert_eq!(text, format!("\x1b[3A\x1b[2K{line}\x1b[J"));
    assert_eq!(w.pty.wait(), Some(0));
    assert_eq!(w.pty.settings(), w.settings);
}

#[test]
fn two_prompts() {
    let program = "\
import io
print('before')
print(prompt::select('One?', ['a', 'b']))
print(prompt::multiselect('Two?', ['c', 'd'], start=1))
print('name? ', end='')
print(io::read_line())
";
    let mut w = window("two_prompts", (60, 12), program);
    w.press(&[DOWN, ENTER]);
    w.frame();
    let keys = "↑↓ move · space mark · a all · enter accept · esc cancel";
    let first = ["before", "One? b", "ok('b')"];
    w.shows(&[&first[..], &["Two?", "  ◯ c", "❯ ◯ d", keys]].concat());
    assert!(!w.screen.cursor_shown);
    w.press(&[" ", UP, ENTER]);
    let text = w.pty.expect("name? ");
    w.screen.feed(&text);
    assert!(w.screen.cursor_shown);
    assert_eq!(w.pty.settings(), w.settings);
    w.pty.send("nas\n");
    assert_eq!(w.end(), Some(0));
    let second = ["Two? d", "ok(['d'])", "nas", "nas"];
    w.shows(&[&first[..], &second].concat());
}

/// `show` is called before anything is drawn.
#[test]
fn show_fails() {
    let program = "print('before')\nprompt::select('Host?', [1, 0], show=x => str(1 // x))?\n";
    let mut cmd = valo("show_fails", &program_with_imports(program));
    let mut w = Window::spawn((100, 40), Grow::Blank, &mut cmd);
    assert_eq!(w.end(), Some(1));
    let text = w.screen.text();
    assert_eq!(text[0], "before");
    assert!(text[1].contains("error[R0102]"), "{text:?}");
    assert!(!text.iter().any(|l| l.contains("Host?  ")), "{text:?}");
}

/// The program is in raw mode itself, and fails there after a prompt.
#[test]
fn fails_in_raw_mode() {
    let program = "\
import tty
fn both() -> str ! err
    let a = prompt::select('One?', ['a', 'b'])?
    prompt::select('Two?', [a, str(1 // 0)])
tty::raw(both)?
";
    let mut w = window("fails_in_raw_mode", (100, 40), program);
    w.press(&[ENTER]);
    assert_eq!(w.end(), Some(1));
    let text = w.screen.text();
    assert_eq!(text[0], "One? a");
    assert!(text[1].contains("error[R0102]"), "{text:?}");
}

/// Nothing is drawn where the cursor cannot be moved, or where there is only
/// one terminal of the two: a line is read.
#[test]
fn without_keys() {
    for term in [Some("dumb"), Some(""), None] {
        let mut cmd = valo("without_keys", &program_with_imports(HOSTS));
        match term {
            Some(term) => cmd.env("TERM", term),
            None => cmd.env_remove("TERM"),
        };
        let mut w = Window::spawn((60, 12), Grow::Blank, &mut cmd);
        let text = w.pty.expect("Number (empty: none): ");
        assert!(!text.contains('\x1b'), "{text:?}");
        w.screen.feed(&text);
        w.screen.feed("Number (empty: none): ");
        assert_eq!(w.pty.settings(), w.settings);
        w.pty.send("4\n");
        let text = w.pty.expect("Number (empty: none): ");
        w.screen.feed(&text);
        w.screen.feed("Number (empty: none): ");
        w.pty.send("2\n");
        assert_eq!(w.end(), Some(0));
        w.shows(&[
            "before",
            "Host?",
            "  1) nas",
            "  2) pi",
            "  3) mac",
            "Number (empty: none): 4",
            "A number from 1 to 3.",
            "Number (empty: none): 2",
            "ok('pi')",
            "after",
        ]);
    }
    for redirected in ["</dev/null", "| cat"] {
        let valo = valo("without_keys", &program_with_imports(HOSTS));
        let mut cmd = Command::new("sh");
        cmd.args(["-c", &format!("\"$0\" run main.vl {redirected}")])
            .arg(valo.get_program())
            .current_dir(valo.get_current_dir().unwrap());
        set_env(&mut cmd);
        cmd.env("TERM", "xterm");
        let mut w = Window::spawn((60, 12), Grow::Blank, &mut cmd);
        if redirected == "| cat" {
            // The output comes when the program ends, or at a flush.
            w.pty.send("3\n");
        }
        assert_eq!(w.end(), Some(0));
        let text = w.screen.text().join("\n");
        let answer = match redirected {
            "| cat" => "ok('mac')",
            _ => "err('input ended')",
        };
        assert!(text.contains("  3) mac\n"), "{text}");
        assert!(text.contains(answer), "{text}");
    }
}

/// The emulator itself.
#[test]
fn screen() {
    let mut s = Screen::new(5, 3, Grow::Blank);
    s.feed("ab\r\ncd\x1b[1A\x1b[0mx");
    assert_eq!(s.lines(), ["abx", "cd"]);
    assert_eq!(s.cursor(), (0, 3));
    // Text in the last column, and beyond it.
    s.feed("yz");
    assert_eq!((s.lines()[0].as_str(), s.cursor()), ("abxyz", (0, 5)));
    s.feed("\r\x1b[2K12345\r\n");
    assert_eq!(s.cursor(), (1, 0));
    s.feed("1234567");
    assert_eq!(s.lines(), ["12345", "12345", "67"]);
    assert_eq!(s.text(), ["12345", "1234567"]);
    // Scrolling; up, but not out of the window.
    s.feed("\r\nx\r\ny");
    assert_eq!(s.lines(), ["67", "x", "y"]);
    s.feed("\x1b[9A\r*");
    assert_eq!(s.lines(), ["*7", "x", "y"]);
    s.feed("\x1b[J");
    assert_eq!(s.lines(), ["*"]);
    assert_eq!(s.text(), ["12345", "12345*"]);
    // An erase in the last column takes its character.
    s.feed("\r\x1b[2K12345\x1b[J");
    assert_eq!(s.lines(), ["1234"]);
    // Wide characters, and accents.
    s.feed("\r\x1b[2K日本語e\u{301}");
    assert_eq!(s.lines(), ["日本", "語e\u{301}"]);
    s.feed("\rx");
    assert_eq!(s.lines(), ["日本", "x e\u{301}"]);
    s.feed("\x1b[?25l");
    assert!(!s.cursor_shown);

    // Wrapped anew, with the cursor on the same character.
    for grow in [Grow::Blank, Grow::History] {
        let mut s = Screen::new(10, 4, grow);
        s.feed("one\r\ntwo\r\nabcdefgh\r\n12345678\r\x1b[1A");
        assert_eq!(s.cursor(), (2, 0));
        s.resize(3, 4);
        assert_eq!(s.lines(), ["abc", "def", "gh", "123"]);
        assert_eq!(s.text(), ["one", "two", "abcdefgh", "12345678"]);
        s.resize(10, 4);
        assert_eq!(s.text(), ["one", "two", "abcdefgh", "12345678"]);
        assert_eq!(s.lines().len(), if grow == Grow::Blank { 2 } else { 4 });
        s.resize(10, 2);
        assert_eq!(s.lines(), ["abcdefgh", "12345678"]);
        s.resize(10, 3);
        let two = &["two", "abcdefgh", "12345678"][if grow == Grow::Blank { 1 } else { 0 }..];
        assert_eq!(s.lines(), two);
    }
}
