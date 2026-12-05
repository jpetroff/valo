//! # Formatter round trips (`tests/fmt.rs`)
//!
//! Runs `valo_compiler::format::format` over every `.vl` file of the
//! repository — examples, libraries, the editor showcase, the std headers
//! and the golden programs — and checks, for each file that parses:
//!
//! - the result parses to the same syntax tree (`ast::dump`);
//! - formatting it again changes nothing (idempotence);
//! - no formatter bug was caught by `format`'s own token check
//!   (`FormatError::Internal`);
//!
//! all three for each indentation unit (2 spaces, 4 spaces, tabs), and:
//!
//! - converting the 2-space result to tabs, then to 4 spaces, then back to
//!   2 spaces gives the 2-space result again.
//!
//! Files with errors must be refused (`FormatError::Syntax`). The unit tests
//! of single rules are in `src/format.rs`; the CLI (`valo fmt`) is tested in
//! `tests/cli.rs`.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

use std::fs;
use std::path::{Path, PathBuf};

use valo_compiler::format::{FormatError, FormatOptions, IndentUnit, format};
use valo_compiler::{ast, lexer, parser};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "vl") {
            out.push(p);
        }
    }
}

/// The syntax tree of a text that parses.
fn tree(src: &str) -> String {
    let lexed = lexer::lex(src);
    assert!(lexed.diags.is_empty(), "{:?}", lexed.diags);
    let (program, diags) = parser::parse(&lexed.tokens);
    assert!(diags.is_empty(), "{diags:?}");
    ast::dump(&program)
}

#[test]
fn every_repository_file_round_trips() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for dir in [
        "examples",
        "libs",
        "tooling/vscode/samples",
        "compiler/src/std",
        "compiler/tests/golden",
    ] {
        collect(&root.join(dir), &mut files);
    }
    files.sort();
    let with = |unit| FormatOptions { indent: unit };
    let units = [
        IndentUnit::Spaces(2),
        IndentUnit::Spaces(4),
        IndentUnit::Tab,
    ];
    let (mut formatted, mut refused, mut changed) = (0, 0, 0);
    for file in &files {
        let src = fs::read_to_string(file).expect("read");
        let name = file.display();
        for unit in units {
            let opts = with(unit);
            match format(&src, &opts) {
                Ok(out) => {
                    if unit == IndentUnit::DEFAULT {
                        formatted += 1;
                        changed += usize::from(out != src);
                    }
                    assert_eq!(tree(&out), tree(&src), "{name} ({unit}): the tree changed");
                    let again =
                        format(&out, &opts).unwrap_or_else(|e| panic!("{name} ({unit}): {e}"));
                    assert!(again == out, "{name} ({unit}): not idempotent");
                }
                Err(FormatError::Syntax(_)) => refused += usize::from(unit == IndentUnit::DEFAULT),
                Err(e) => panic!("{name} ({unit}): {e}"),
            }
        }
        // 2 → tabs → 4 → 2 gives the same text.
        let Ok(two) = format(&src, &with(IndentUnit::Spaces(2))) else {
            continue;
        };
        let mut text = two.clone();
        for unit in [
            IndentUnit::Tab,
            IndentUnit::Spaces(4),
            IndentUnit::Spaces(2),
        ] {
            text = format(&text, &with(unit)).unwrap_or_else(|e| panic!("{name} ({unit}): {e}"));
        }
        pretty_assertions::assert_eq!(text, two, "{name}: 2 → tabs → 4 → 2 is not a round trip");
    }
    eprintln!("{formatted} formatted ({changed} changed), {refused} refused (syntax errors)");
    assert!(formatted > 300, "only {formatted} files formatted");
    // The libraries are indented with 4 spaces: they do change.
    assert!(changed > 0);
}
