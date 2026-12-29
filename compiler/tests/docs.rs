//! # The markdown documentation (`tests/docs.rs`)
//!
//! `docs/` is written for language models, which believe what they read: this
//! file keeps it true. It checks that
//!
//! - every program in `docs/` does what the text says ([`programs`]);
//! - every link and every `§` reference leads somewhere ([`links`]);
//! - `docs/lang` names every public function of the standard modules, every
//!   method of the built-in types and every error code ([`coverage`]);
//! - `docs/impl` names only files, functions, types and constants that are
//!   in the code ([`names`]);
//! - no file grows beyond what a model reads in one go ([`sizes`]).
//!
//! | fenced block            | meaning                                          |
//! |-------------------------|--------------------------------------------------|
//! | `` ```valo ``           | a program that runs. A first line `# NAME.vl` names its file (else `main.vl`); a file other than `main.vl` is only saved, for the programs after it in the same `##` section |
//! | `` ```valo check ``     | only compiled: it needs keys, a network or a browser |
//! | `` ```valo KEY=VALUE `` | its environment; words with `--` are flags of `valo` |
//! | `# → text`              | the next line that it prints                     |
//! | `# error[E0201]`        | it ends with this error                          |
//! | `` ```text `` after it  | all that it prints, instead of the `# →` comments; may end with the error |
//! | `` ```stdin `` before it | its standard input                              |
//!
//! Other blocks are not checked. To look at a single file:
//! `VALO_DOCS=09-standard cargo test -p valo-compiler --test docs`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

mod common;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use common::set_env;
use valo_compiler::diagnostic::{E_CODES, E_RETIRED};
use valo_vm::error::ErrorKind;

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    root.canonicalize().expect("the repository")
}

/// Every markdown file below `docs/`, with its text.
fn pages() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("read docs/").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    walk(&root().join("docs"), &mut paths);
    paths.sort();
    let read = |p: PathBuf| {
        let text = fs::read_to_string(&p).expect("read a page");
        (p, text)
    };
    paths.into_iter().map(read).collect()
}

/// A fenced block: where it is, the words after the fence, its text and the
/// number of the `##` section around it.
struct Block {
    line: usize,
    words: Vec<String>,
    text: String,
    section: usize,
    /// Only blank lines are between it and the block before.
    follows: bool,
}

fn blocks(page: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut section = 0;
    let mut follows = false;
    let mut lines = page.lines().enumerate();
    while let Some((n, line)) = lines.next() {
        if line.starts_with("## ") {
            section += 1;
        }
        // Programs in list items are indented.
        let margin = line.len() - line.trim_start().len();
        let Some(info) = line.trim_start().strip_prefix("```") else {
            follows &= line.trim().is_empty();
            continue;
        };
        let body = lines
            .by_ref()
            .map(|(_, l)| l)
            .take_while(|l| l.trim() != "```");
        let text = body
            .map(|l| format!("{}\n", l.get(margin..).unwrap_or("")))
            .collect();
        out.push(Block {
            line: n + 1,
            words: info.split_whitespace().map(str::to_string).collect(),
            text,
            section,
            follows,
        });
        follows = true;
    }
    out
}

/// The codes of the lines `error[CODE]: …` in a text, in order.
fn codes(text: &str) -> Vec<&str> {
    let errors = text.lines().filter_map(|l| l.strip_prefix("error["));
    errors.filter_map(|l| Some(l.split_once(']')?.0)).collect()
}

/// What a program should print, and the errors it should end with.
fn expected<'a>(program: &'a str, output: Option<&'a str>) -> (Option<String>, Vec<&'a str>) {
    if let Some(output) = output {
        let end = output.find("error[").unwrap_or(output.len());
        return (Some(output[..end].to_string()), codes(output));
    }
    let arrows: Vec<&str> = program
        .lines()
        .filter_map(|l| l.split_once("# → "))
        .map(|(_, text)| text)
        .collect();
    let shown = arrows.iter().map(|text| format!("{text}\n")).collect();
    let comments = program.lines().filter_map(|l| l.split_once("# error["));
    let codes = comments.filter_map(|(_, c)| c.split_once(']').map(|c| c.0));
    (Some(shown), codes.collect())
}

/// How long a program may take.
const LIMIT: Duration = Duration::from_secs(20);

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn valo(dir: &Path, words: &[String], file: &str, stdin: &str) -> Run {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
    set_env(&mut cmd);
    cmd.env("LANG", "C.UTF-8").current_dir(dir);
    if words.iter().any(|w| w == "check") {
        cmd.arg("check");
    }
    for w in words {
        if w.starts_with("--") {
            cmd.arg(w);
        } else if let Some((name, value)) = w.split_once('=') {
            cmd.env(name, value);
        }
    }
    cmd.arg(file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("run valo");
    let mut input = child.stdin.take().expect("its input");
    // A program that does not read may have ended.
    let _ = input.write_all(stdin.as_bytes());
    drop(input);
    // A program that never ends (a server) is a mistake in the page: `check`.
    let id = child.id().to_string();
    let (done, ended) = std::sync::mpsc::channel::<()>();
    let limit = std::thread::spawn(move || {
        if ended.recv_timeout(LIMIT) == Err(RecvTimeoutError::Timeout) {
            let _ = Command::new("kill").args(["-9", &id]).status();
        }
    });
    let out = child.wait_with_output().expect("wait for valo");
    drop(done);
    limit.join().expect("the time limit");
    Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

#[test]
fn programs() {
    let only = std::env::var("VALO_DOCS").unwrap_or_default();
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs");
    let _ = fs::remove_dir_all(&scratch);
    let mut problems = String::new();
    let (mut ran, mut failed) = (0, 0);
    for (path, page) in pages() {
        let name = path.strip_prefix(root()).expect("in the repository");
        if !name.to_string_lossy().contains(&only) {
            continue;
        }
        let blocks = blocks(&page);
        for (i, b) in blocks.iter().enumerate() {
            if b.words.first().is_none_or(|w| w != "valo") {
                continue;
            }
            let dir = scratch.join(name).join(b.section.to_string());
            let first = b.text.lines().next().and_then(|l| l.strip_prefix("# "));
            let file = first
                .filter(|l| l.ends_with(".vl") && !l.contains(' '))
                .unwrap_or("main.vl");
            let to = dir.join(file);
            fs::create_dir_all(to.parent().expect("a folder")).expect("create a folder");
            fs::write(&to, &b.text).expect("write the program");
            if file != "main.vl" {
                continue;
            }
            let is = |b: &Block, lang: &str| b.words.first().is_some_and(|w| w == lang);
            let before = i.checked_sub(1).map(|i| &blocks[i]);
            let stdin = before.filter(|b| is(b, "stdin")).map_or("", |b| &b.text);
            let output = blocks.get(i + 1).filter(|b| is(b, "text") && b.follows);
            let run = valo(&dir, &b.words, file, stdin);
            let (shown, errors) = expected(&b.text, output.map(|b| b.text.as_str()));
            let shown = shown.filter(|_| b.words.iter().all(|w| w != "check"));
            ran += 1;
            let ok = (run.code == 0) == errors.is_empty()
                && codes(&run.stderr) == errors
                && shown.as_ref().is_none_or(|s| *s == run.stdout);
            if !ok {
                failed += 1;
                let shown = shown.unwrap_or_default();
                let _ = writeln!(
                    problems,
                    "== {}:{}: exit code {}, expected errors {errors:?}\n-- expected\n{shown}-- printed\n{}-- errors\n{}",
                    name.display(),
                    b.line,
                    run.code,
                    run.stdout,
                    run.stderr,
                );
            }
        }
    }
    assert!(failed == 0, "{failed} of {ran} programs:\n{problems}");
    assert!(ran > 0, "no programs");
    println!("{ran} programs");
}

/// The anchor GitHub gives a heading.
fn anchor(heading: &str) -> String {
    let kept = heading
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    kept.collect::<String>().to_lowercase().replace(' ', "-")
}

/// The text of the headings of a page, outside of fenced blocks.
fn headings(page: &str) -> Vec<&str> {
    let mut fenced = false;
    page.lines()
        .filter(|l| {
            let fence = l.trim_start().starts_with("```");
            fenced ^= fence;
            !fenced && !fence && l.starts_with('#')
        })
        .map(|l| l.trim_start_matches('#').trim())
        .collect()
}

/// The lines of a page that are not in fenced blocks, without the text in
/// backquotes: `[](i: int)` there is code, not a link.
fn prose(page: &str) -> impl Iterator<Item = (usize, String)> {
    let mut fenced = false;
    let lines = page.lines().enumerate().filter(move |(_, l)| {
        let fence = l.trim_start().starts_with("```");
        fenced ^= fence;
        !fenced && !fence
    });
    lines.map(|(n, l)| (n, l.split('`').step_by(2).collect::<Vec<_>>().join("`")))
}

#[test]
fn links() {
    let pages = pages();
    let mut problems = Vec::new();
    // `§9.5` is a heading `9.5 …` of some file of the same folder; `lang §9.5`
    // and `impl §9.5` name the folder.
    let mut sections: HashMap<&Path, HashSet<&str>> = HashMap::new();
    let docs = root().join("docs");
    let (lang, implementation) = (docs.join("lang"), docs.join("impl"));
    for (path, page) in &pages {
        let here = sections
            .entry(path.parent().expect("a folder"))
            .or_default();
        here.extend(
            headings(page)
                .iter()
                .filter_map(|h| h.split(' ').next())
                .map(|n| n.trim_end_matches('.')),
        );
    }
    for (path, page) in &pages {
        let dir = path.parent().expect("a folder");
        for (n, line) in prose(page) {
            let at = format!("{}:{}", path.display(), n + 1);
            for part in line.split("](").skip(1) {
                let target = part.split(')').next().expect("a part");
                if target.contains("://") {
                    continue;
                }
                let (file, fragment) = target.split_once('#').unwrap_or((target, ""));
                let to = if file.is_empty() {
                    path.clone()
                } else {
                    dir.join(file)
                };
                if !to.exists() {
                    problems.push(format!("{at}: no file {target}"));
                } else if !fragment.is_empty() && to.extension().is_some_and(|e| e == "md") {
                    let text = fs::read_to_string(&to).expect("read the target");
                    if !headings(&text).iter().any(|h| anchor(h) == fragment) {
                        problems.push(format!("{at}: no heading {target}"));
                    }
                }
            }
            let parts: Vec<&str> = line.split('§').collect();
            for (before, part) in parts.iter().zip(&parts[1..]) {
                let dir = match before.trim_end().rsplit([' ', '(', '[']).next() {
                    Some("lang") => lang.as_path(),
                    Some("impl") => implementation.as_path(),
                    _ => dir,
                };
                let end = part.find(|c: char| !c.is_ascii_digit() && c != '.');
                let number = part[..end.unwrap_or(part.len())].trim_end_matches('.');
                if number.contains('.') && !sections[dir].contains(number) {
                    problems.push(format!("{at}: no section §{number}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The names of the functions declared at `indent` in a header of `std/`,
/// except those that take or return the ids of host objects.
fn declared<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
    let lines = text.lines().filter_map(|l| l.strip_prefix(start));
    lines
        .filter_map(|l| l.split(['(', '<', ' ']).next())
        .collect()
}

#[test]
fn coverage() {
    let lang: Vec<_> = pages()
        .into_iter()
        .filter(|(p, _)| p.starts_with(root().join("docs/lang")))
        .collect();
    let all: String = lang.iter().map(|(_, t)| t.as_str()).collect();
    let std = root().join("compiler/src/std");
    let mut missing = Vec::new();
    let modules = [
        "io", "fs", "env", "tty", "json", "tree", "task", "time", "random", "proc", "http", "js",
        "dom", "regex", "int", "float",
    ];
    // Public only for the valo half of their module.
    let internal = [
        "fs::stat_of",
        "fs::open_id",
        "fs::read_line_of",
        "fs::write_to",
        "fs::close_id",
        "tty::keys_of",
        "task::start",
        "task::result",
        "task::finished",
        "task::ready",
        "time::every_of",
        "proc::exec",
        "proc::launch",
        "proc::poll",
        "proc::finish",
        "proc::terminate",
        "http::listen_of",
        "http::next_of",
        "http::reply_to",
        "http::upgrade_of",
        "http::send_to",
        "http::close_socket",
        "http::close_of",
        "http::listener_of",
    ];
    let read = |m: &str| fs::read_to_string(std.join(format!("{m}.vl"))).expect("read a header");
    for m in modules {
        for name in declared(&read(m), "pub fn ") {
            let path = format!("{m}::{name}");
            if !internal.contains(&path.as_str()) && !all.contains(&path) {
                missing.push(path);
            }
        }
    }
    for name in declared(&read("prelude"), "pub fn ") {
        if !all.contains(&format!("{name}(")) && !all.contains(&format!("{name}<")) {
            missing.push(name.to_string());
        }
    }
    for m in ["str", "list", "dict", "json", "tree"] {
        for name in declared(&read(m), "    fn ") {
            let named = name.starts_with(|c: char| c.is_alphabetic());
            if named && !all.contains(&format!("->{name}(")) {
                missing.push(format!("{m}: ->{name}("));
            }
        }
    }
    let codes = E_CODES
        .iter()
        .map(|(c, _)| *c)
        .chain(ErrorKind::ALL.iter().map(|k| k.code()));
    // `env::exit`, never printed.
    let codes = codes.filter(|c| !E_RETIRED.contains(c) && *c != "R0802");
    missing.extend(codes.filter(|c| !all.contains(c)).map(str::to_string));
    assert!(missing.is_empty(), "not in docs/lang: {missing:?}");
}

/// The words of all source files below `dir`, and the names of the files.
fn words(dir: &Path, found: &mut HashSet<String>) {
    for entry in fs::read_dir(dir).expect("read a folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if !["target", "node_modules", "golden", "snapshots"].contains(&&*name) {
                words(&path, found);
            }
            continue;
        }
        let kinds = ["rs", "vl", "toml", "js", "mjs", "json"];
        if !path
            .extension()
            .is_some_and(|e| kinds.iter().any(|k| e == *k))
        {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_default();
        for text in [&*text, &*name] {
            let split = text.split(|c: char| !c.is_alphanumeric() && c != '_');
            found.extend(split.map(str::to_string));
        }
    }
}

/// Names in backquotes such as `` `Vm::call_value` `` in `docs/impl` are
/// words of the code: whoever renames a function finds the pages that name it.
#[test]
fn names() {
    let mut code = HashSet::new();
    for dir in ["compiler", "vm", "embed", "tooling", "libs"] {
        words(&root().join(dir), &mut code);
    }
    let mut unknown = Vec::new();
    for (path, page) in pages() {
        if !path.starts_with(root().join("docs/impl")) {
            continue;
        }
        let mut fenced = false;
        for (n, line) in page.lines().enumerate() {
            fenced ^= line.starts_with("```");
            if fenced {
                continue;
            }
            for name in line.split('`').skip(1).step_by(2) {
                let plain = |c: char| c.is_alphanumeric() || matches!(c, '_' | ':' | '.');
                if !name.chars().all(plain) {
                    continue;
                }
                let gone = name
                    .split([':', '.'])
                    .any(|w| w.len() > 3 && !code.contains(w));
                if gone {
                    unknown.push(format!("{}:{}: {name}", path.display(), n + 1));
                }
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "not in the code:\n{}",
        unknown.join("\n")
    );
}

/// The most bytes in a page: about 8000 tokens. A model that needs a fact
/// reads a page with a part of its context, not with all of it.
const MOST: usize = 28_000;

#[test]
fn sizes() {
    let big: Vec<String> = pages()
        .iter()
        .filter(|(_, text)| text.len() > MOST)
        .map(|(p, text)| format!("{}: {} bytes", p.display(), text.len()))
        .collect();
    assert!(big.is_empty(), "split or shorten:\n{}", big.join("\n"));
}
