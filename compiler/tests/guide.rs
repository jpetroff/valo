//! # The programs of the library guide (`tests/guide.rs`)
//!
//! Runs every program of `libs/README.md`, `examples/rich.vl` and
//! `examples/chat.vl` (on its scripted network), so that the guide says what
//! happens. In the guide:
//!
//! | fenced block            | meaning                                        |
//! |-------------------------|------------------------------------------------|
//! | `` ```valo ``           | a program; a first line `# NAME.vl` is the name of its file (else `main.vl`) |
//! | `` ```text `` after it  | all that it prints. Without: the `# →` comments, one per line |
//! | `` ```valo KEY=VALUE `` | its environment                                |
//! | `` ```valo terminal ``  | it needs keys: a test of its own (Linux)       |
//!
//! Programs run without colours, with Unicode. The expected output of the
//! example is `golden/libs/examples/rich.stdout` (`VALO_BLESS=1` rewrites it).
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use common::{libs, set_env};

/// A program of the guide.
struct Example {
    /// Where the guide has it.
    line: usize,
    name: String,
    text: String,
    /// The words after `valo`.
    words: Vec<String>,
    /// The `text` blocks up to the next program or heading.
    outputs: Vec<String>,
}

impl Example {
    fn needs_terminal(&self) -> bool {
        self.words.iter().any(|w| w == "terminal")
    }

    fn set_env(&self, cmd: &mut Command) {
        set_env(cmd);
        cmd.env("LANG", "C.UTF-8");
        cmd.envs(self.words.iter().filter_map(|w| w.split_once('=')));
    }

    /// What the guide says it prints.
    fn printed(&self) -> String {
        match &self.outputs[..] {
            [] => {
                let arrows = self.text.lines().filter_map(|l| l.split_once("# → "));
                arrows.map(|(_, text)| format!("{text}\n")).collect()
            }
            [output] => output.clone(),
            _ => panic!("line {}: more than one output", self.line),
        }
    }
}

fn examples() -> Vec<Example> {
    let guide = fs::read_to_string(libs().join("README.md")).expect("the guide exists");
    let mut out: Vec<Example> = Vec::new();
    // Whether an output would belong to the last program.
    let mut open = false;
    let mut lines = guide.lines().enumerate();
    while let Some((n, line)) = lines.next() {
        if line.starts_with('#') {
            open = false;
        }
        let Some(info) = line.strip_prefix("```") else {
            continue;
        };
        let body = lines.by_ref().map(|(_, l)| l).take_while(|l| *l != "```");
        let text: String = body.map(|l| format!("{l}\n")).collect();
        let mut words = info.split_whitespace().map(str::to_string);
        match words.next().as_deref() {
            Some("valo") => {
                let first = text.lines().next().and_then(|l| l.strip_prefix("# "));
                let name = first.filter(|l| l.ends_with(".vl") && !l.contains(' '));
                out.push(Example {
                    line: n + 1,
                    name: name.unwrap_or("main.vl").to_string(),
                    text,
                    words: words.collect(),
                    outputs: Vec::new(),
                });
                open = true;
            }
            Some("text") if open => out.last_mut().expect("a program").outputs.push(text),
            other => panic!("line {}: a block of {other:?}", n + 1),
        }
    }
    out
}

#[test]
fn programs_print_what_the_guide_says() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("guide");
    let _ = fs::remove_dir_all(&root);
    let mut modules: Vec<Example> = Vec::new();
    let mut ran = 0;
    for example in examples() {
        if example.name != "main.vl" {
            modules.push(example);
            continue;
        }
        if example.needs_terminal() {
            continue;
        }
        let dir = root.join(example.line.to_string());
        for file in modules.iter().chain([&example]) {
            let path = dir.join(&file.name);
            fs::create_dir_all(path.parent().expect("a folder")).expect("create a folder");
            fs::write(path, &file.text).expect("write the program");
        }
        modules.clear();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
        example.set_env(&mut cmd);
        cmd.args(["run", "main.vl"]).current_dir(&dir);
        let out = cmd.stdin(Stdio::null()).output().expect("run valo");
        let line = example.line;
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "line {line}:\n{errors}");
        let shown = String::from_utf8_lossy(&out.stdout);
        pretty_assertions::assert_eq!(shown, example.printed(), "line {line}");
        ran += 1;
    }
    assert!(modules.is_empty(), "a file without a program");
    assert!(ran > 15, "{ran} programs");
}

fn rich() -> (PathBuf, Command) {
    let repository = libs().parent().expect("a folder").to_path_buf();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
    set_env(&mut cmd);
    // It finds `libs/` in the folder above its own.
    cmd.env_remove("VALO_PATH").env("LANG", "C.UTF-8");
    cmd.args(["run", "examples/rich.vl"])
        .current_dir(&repository);
    (repository, cmd)
}

/// The example without a terminal and without input.
#[test]
fn rich_example() {
    let (repository, mut cmd) = rich();
    let out = cmd.stdin(Stdio::null()).output().expect("run valo");
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{errors}");
    assert_eq!(errors, "");
    let shown = String::from_utf8_lossy(&out.stdout);
    let expected = repository.join("compiler/tests/golden/libs/examples/rich.stdout");
    if std::env::var_os("VALO_BLESS").is_some() {
        fs::create_dir_all(expected.parent().expect("a folder")).expect("create a folder");
        fs::write(&expected, shown.as_bytes()).expect("write the output");
    }
    let expected = fs::read_to_string(expected).expect("the expected output exists");
    pretty_assertions::assert_eq!(shown, expected);
}

/// `examples/chat.vl` with two guests on a scripted network
/// (`examples/chat.events`, 11.5); the expected output is
/// `golden/libs/examples/chat.stdout`.
#[test]
fn chat_example() {
    let repository = libs().parent().expect("a folder").to_path_buf();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
    set_env(&mut cmd);
    cmd.args([
        "run",
        "--events",
        "examples/chat.events",
        "examples/chat.vl",
    ])
    .current_dir(&repository);
    let out = cmd.stdin(Stdio::null()).output().expect("run valo");
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{errors}");
    let shown = String::from_utf8_lossy(&out.stdout);
    let expected = repository.join("compiler/tests/golden/libs/examples/chat.stdout");
    if std::env::var_os("VALO_BLESS").is_some() {
        fs::write(&expected, shown.as_bytes()).expect("write the output");
    }
    let expected = fs::read_to_string(expected).expect("the expected output exists");
    pretty_assertions::assert_eq!(shown, expected);
}

/// The programs that need keys.
#[cfg(target_os = "linux")]
mod terminal {
    use super::common::pty::{Pty, valo};
    use super::common::screen::{Grow, Screen};
    use super::{Example, examples, rich};

    struct Window {
        pty: Pty,
        screen: Screen,
    }

    impl Window {
        /// Run the program of the guide that contains `part`.
        fn open(test: &str, part: &str) -> (Window, Example) {
            let mut found = examples();
            found.retain(|e| e.needs_terminal() && e.text.contains(part));
            let [example] = <[Example; 1]>::try_from(found).ok().expect("one program");
            let mut cmd = valo(test, &example.text);
            example.set_env(&mut cmd);
            if !example.words.iter().any(|w| w.starts_with("TERM=")) {
                cmd.env("TERM", "xterm");
            }
            (Window::run(&mut cmd), example)
        }

        fn run(cmd: &mut std::process::Command) -> Window {
            let mut pty = Pty::open(80, 40);
            pty.spawn(cmd);
            let screen = Screen::new(80, 40, Grow::Blank);
            Window { pty, screen }
        }

        /// Wait until `text` is written.
        fn until(&mut self, text: &str) -> &mut Window {
            let before = self.pty.expect(text);
            self.screen.feed(&before);
            self.screen.feed(text);
            self
        }

        fn press(&mut self, keys: &str) -> &mut Window {
            self.pty.send(keys);
            self
        }

        /// Wait for the end; the window then shows these lines.
        #[track_caller]
        fn ends(&mut self, lines: &str) {
            assert_eq!(self.pty.wait(), Some(0));
            let rest = self.pty.rest();
            self.screen.feed(&rest);
            assert!(self.screen.cursor_shown);
            self.shows(lines);
        }

        #[track_caller]
        fn shows(&self, lines: &str) {
            assert_eq!(self.screen.lines(), lines.lines().collect::<Vec<_>>());
        }
    }

    /// The end of a frame of a prompt.
    const FRAME: &str = "\x1b[J\r";
    const DOWN: &str = "\x1b[B";
    const ENTER: &str = "\r";

    #[test]
    fn each_has_a_test() {
        let n = examples().iter().filter(|e| e.needs_terminal()).count();
        assert_eq!(n, 4);
    }

    #[test]
    fn read_key() {
        let (mut w, example) = Window::open("guide_read_key", "tty::read_key");
        w.until("Enter: ").press("ab").press(ENTER);
        w.ends(&example.outputs[0]);
    }

    #[test]
    fn ask() {
        let (mut w, example) = Window::open("guide_ask", "term::ask");
        w.until("[nas] ").press("pi").press(ENTER);
        w.ends(&example.outputs[0]);
    }

    #[test]
    fn prompts() {
        let (mut w, example) = Window::open("guide_prompts", "prompt::multiselect");
        let [first, second, end] = &example.outputs[..] else {
            panic!("three outputs");
        };
        w.until(FRAME).press(DOWN).until(FRAME).shows(first);
        w.press(ENTER).until("Disks?").until(FRAME);
        let above: Vec<&str> = end.lines().take(2).collect();
        w.shows(&format!("{}\n{second}", above.join("\n")));
        w.press(ENTER).ends(end);
    }

    #[test]
    fn numbers() {
        let (mut w, example) = Window::open("guide_numbers", "print(prompt::select");
        w.until("none): ").press("2").press(ENTER);
        w.ends(&example.outputs[0]);
    }

    /// The example, with keys; the terminal is as before.
    #[test]
    fn rich_example_with_keys() {
        let (_, mut cmd) = rich();
        cmd.env("TERM", "xterm-256color").env_remove("NO_COLOR");
        let mut w = Window::run(&mut cmd);
        let settings = w.pty.settings();
        w.until("Which disk?").until(FRAME);
        w.press(DOWN).until(FRAME).press(ENTER);
        w.until("What to do").until(FRAME);
        w.press(DOWN).until(FRAME).press(" ").until(FRAME);
        w.press(ENTER).until("check, mount\r\n");
        assert_eq!(w.pty.wait(), Some(0));
        w.until("larger disk.");
        assert_eq!(w.pty.settings(), settings);
    }
}
