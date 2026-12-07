//! # Headers of the built-in functions (`headers.rs`)
//!
//! **What this file is:** the types and documentation of the functions that
//! are written in Rust (`vm/src/builtins.rs`). They are declared in valo, in
//! `std/*.vl`, which is embedded in the compiler: a `pub fn` without a body
//! (only allowed there) names a native.
//!
//! ```text
//! ## The text of a file, or an err …          std/fs.vl
//! pub fn read(path: str) -> str ! err         declares NATIVES "fs::read"
//!
//! pub def str                                 std/str.vl
//!     ## The text without …
//!     fn trim() -> str                        declares NATIVES "str->trim"
//! ```
//!
//! A `pub def` without `as` (only allowed there, C3) holds the methods of a
//! built-in type. `self` is the first parameter of the native.
//!
//! A standard module may also hold valo code (C4 `json`, X4 `tree`): what has a
//! body is compiled like a file of the program, what has none is a native as
//! above.
//!
//! **Used by:** `resolve.rs` (signatures: E0401 for literal arguments) and
//! the language server (hover, signature help). The VM does not read them:
//! natives check their own arguments (R0206).
//!
//! The VM's table stays the authority on names and parameters; the test below
//! checks that each header agrees with it.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (*Calls*).
//!
//! ## Where to change things
//!
//! | I want to…                       | Look at                              |
//! |----------------------------------|--------------------------------------|
//! | add a built-in                   | `NATIVES`, then its header in `std/` |
//! | add a std module with valo code  | a new file in `std/`, `FILES` and `MODULES` |
//! | add a namespace                  | a new file in `std/`, and `FILES`    |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `include_str!` — a file's text as a constant (*Macros*).
//! - `OnceLock` — computed on first use, then shared by all threads.

use std::sync::OnceLock;

use valo_vm::builtins::NATIVES;

use crate::ast::{FnDef, Item};
use crate::{lexer, parser};

/// Namespace (empty: the prelude) and text of every header file.
const FILES: &[(&str, &str)] = &[
    ("", include_str!("std/prelude.vl")),
    ("int", include_str!("std/int.vl")),
    ("float", include_str!("std/float.vl")),
    ("bool", include_str!("std/bool.vl")),
    ("str", include_str!("std/str.vl")),
    ("regex", include_str!("std/regex.vl")),
    ("list", include_str!("std/list.vl")),
    ("dict", include_str!("std/dict.vl")),
    ("tuple", include_str!("std/tuple.vl")),
    ("fs", include_str!("std/fs.vl")),
    ("io", include_str!("std/io.vl")),
    ("env", include_str!("std/env.vl")),
    ("tty", include_str!("std/tty.vl")),
    ("json", include_str!("std/json.vl")),
    ("tree", include_str!("std/tree.vl")),
    ("task", include_str!("std/task.vl")),
    ("time", include_str!("std/time.vl")),
    ("proc", include_str!("std/proc.vl")),
    ("state", include_str!("std/state.vl")),
    ("http", include_str!("std/http.vl")),
    ("js", include_str!("std/js.vl")),
    ("dom", include_str!("std/dom.vl")),
    ("random", include_str!("std/random.vl")),
];

/// Those that also hold valo code: they are modules of a program that imports
/// them (`modules.rs`).
const MODULES: &[&str] = &[
    "json", "tree", "task", "proc", "tty", "time", "fs", "http", "dom",
];

/// The standard modules with valo code.
pub fn module_names() -> &'static [&'static str] {
    MODULES
}

/// The text of a standard module written in valo.
pub fn module_text(name: &str) -> Option<&'static str> {
    let file = FILES.iter().find(|(n, _)| *n == name)?;
    MODULES.contains(&name).then_some(file.1)
}

/// The header of one native.
#[derive(Debug)]
pub struct Header {
    /// The declaration. Its spans are byte ranges of `text`; its body is
    /// meaningless.
    pub def: FnDef,
    /// The file it is in.
    pub text: &'static str,
}

/// Parse every header file: path (`fs::read`) and header.
fn parse_all() -> Vec<(String, Header)> {
    let mut out = Vec::new();
    for (namespace, text) in FILES {
        let lexed = lexer::lex(text);
        let (program, diags) = parser::parse_std(&lexed.tokens, 0);
        assert!(
            lexed.diags.is_empty() && diags.is_empty(),
            "std header `{namespace}`: {:?} {diags:?}",
            lexed.diags
        );
        for item in program.items {
            match item {
                Item::Fn(def) if def.native => {
                    let path = match *namespace {
                        "" => def.name.clone(),
                        ns => format!("{ns}::{}", def.name),
                    };
                    out.push((path, Header { def, text }));
                }
                Item::Def(d) => {
                    for def in d.methods.into_iter().filter(|m| m.native) {
                        let path = format!("{}->{}", d.name, def.name);
                        out.push((path, Header { def, text }));
                    }
                }
                Item::Fn(_) | Item::Let(_) | Item::Expr(_) => {}
            }
        }
    }
    out
}

/// The header of `NATIVES[i]`.
pub fn header(i: usize) -> &'static Header {
    static HEADERS: OnceLock<Vec<Header>> = OnceLock::new();
    let headers = HEADERS.get_or_init(|| {
        let mut all = parse_all();
        NATIVES
            .iter()
            .map(|n| {
                let k = all.iter().position(|(path, _)| path == n.name);
                let k = k.unwrap_or_else(|| panic!("built-in `{}` has no header", n.name));
                all.swap_remove(k).1
            })
            .collect()
    });
    &headers[i]
}

/// The documentation of a definition: the `##` lines right above the line
/// that contains byte `at` of `text`. Decorators (S31) may stand between.
pub fn doc_above(text: &str, at: usize) -> String {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let mut above: Vec<&str> = text[..line_start].lines().map(str::trim).collect();
    let mut lines: Vec<&str> = Vec::new();
    while let Some(line) = above.pop() {
        if let Some(doc) = line.strip_prefix("##") {
            lines.push(doc.trim());
        } else if !line.starts_with('@') {
            // The last line of a decorator over several lines?
            let first = above.iter().rposition(|l| l.starts_with('@'));
            match first.filter(|&i| !line.is_empty() && is_decorator(&above[i..], line)) {
                Some(i) => above.truncate(i),
                None => break,
            }
        }
    }
    lines.reverse();
    lines.join("\n")
}

/// Whether the bracket opened in the first of `lines` is closed in `last`, and
/// not before.
fn is_decorator(lines: &[&str], last: &str) -> bool {
    let opened = |line: &str| line.matches('(').count() as i32 - line.matches(')').count() as i32;
    let mut depth = 0;
    for line in lines {
        depth += opened(line);
        if depth <= 0 {
            return false;
        }
    }
    depth + opened(last) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every header declares a native, with the same parameters, and every
    /// native has a header.
    #[test]
    fn headers_match_the_natives() {
        let all = parse_all();
        assert_eq!(all.len(), NATIVES.len());
        for (i, n) in NATIVES.iter().enumerate() {
            let h = header(i);
            let declared: Vec<(&str, bool)> = h
                .def
                .params
                .iter()
                .map(|p| (p.name.as_str(), p.default.is_some()))
                .collect();
            let want: Vec<(&str, bool)> =
                n.params.iter().map(|p| (p.name, p.has_default)).collect();
            // `range(a, b)`: `b` is omittable but positional (Q26), which a
            // header cannot say; `NATIVES` decides.
            assert_eq!(declared, want, "{}", n.name);
            assert_eq!(h.def.public, n.method().is_none(), "{}", n.name);
            assert!(h.def.params.iter().all(|p| p.ann.is_some()) && h.def.ret.is_some());
            let at = h.def.name_span.start as usize;
            assert!(!doc_above(h.text, at).is_empty(), "{} has no ##", n.name);
        }
    }

    #[test]
    fn docs_are_the_lines_above() {
        let text = "## no\n\n# no\n## one\n##two\npub fn f() -> int = 1\n";
        assert_eq!(doc_above(text, text.find("f()").unwrap()), "one\ntwo");
        assert_eq!(doc_above("let x = 1", 4), "");
        let f = |text: &str| doc_above(text, text.find("f()").unwrap());
        assert_eq!(f("## one\n@tail\n@acc(a = 0)\nfn f()"), "one");
        assert_eq!(
            f("## one\n@acc(\n    a = g(0),\n)\n## two\nfn f()"),
            "one\ntwo"
        );
        assert_eq!(f("## no\n@tail\nfn g()\n(1)\nfn f()"), "");
        assert_eq!(f("## no\n@tail\n\nfn f()"), "");
    }
}
