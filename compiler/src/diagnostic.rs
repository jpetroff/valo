//! # Diagnostics (`diagnostic.rs`)
//!
//! **What this file is:** how errors are represented and printed.
//! `Diagnostic` is a compile-time error (code `E####`, message, the source
//! span to underline, optional labels and help lines). `render` prints
//! diagnostics with source snippets using the `ariadne` crate.
//! `render_runtime` prints a VM `RuntimeError` (code `R####`) with its
//! location and stack trace.
//!
//! **Pipeline position:** every compiler stage creates `Diagnostic`s;
//! `main.rs` renders them to stderr.
//!
//! **Textbook chapter:** `docs/impl/08-errors-and-diagnostics.md`.
//!
//! ## Where to change things
//!
//! | I want to…                                   | Look at                                          |
//! |----------------------------------------------|--------------------------------------------------|
//! | create an error in a compiler stage          | `Diagnostic::new(code, message, span)` + `.label()`, `.with()`, `.help()` |
//! | change how compile errors look               | `render` (ariadne `Config`, labels)              |
//! | change how runtime errors look               | `render_runtime` (trace truncation: `TRACE_HEAD`, `TRACE_TAIL`) |
//! | change when colours are used                 | `ColorChoice` (`--color`)                         |
//!
//! Compile and runtime errors share one layout (M9): our own rustc-style
//! header `error[CODE]: message`, then an ariadne box with the source line
//! (its first line `╭─[ file:line:col ]` is the location). ariadne always
//! starts a report with its own `Error: …` header line; `snippet` drops it.
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - builder methods taking and returning `self` (`.label(..).help(..)`) (*Ownership and borrowing*).
//! - an external crate's API (`ariadne::Report::build(...)...finish().write(...)`) (*Cargo, crates and workspaces*).
//! - `use std::fmt::Write as _;` — import a trait only for its methods (*Traits, impl and derive*).

use std::fmt::Write as _;

use ariadne::{Config, IndexType, Label, Report, ReportKind, sources};
use valo_vm::chunk::SrcSpan;
use valo_vm::error::{ErrorKind, RuntimeError};

use crate::span::{SourceMap, Span};
use crate::token::TokenKind;

/// Catalogue of compile-time error codes (plan §5): code and meaning.
/// Codes are stable once a golden test uses them; `compiler/tests/codes.rs`
/// checks that every live code here has a golden test.
pub const E_CODES: &[(&str, &str)] = &[
    // lexer
    ("E0001", "unexpected character"),
    ("E0002", "integer literal out of range"),
    ("E0003", "inconsistent dedent"),
    ("E0004", "unterminated string"),
    ("E0005", "invalid escape"),
    ("E0006", "tabs and spaces mixed in indentation"),
    ("E0007", "unterminated interpolation (missing `}`)"),
    ("E0008", "empty interpolation `{}`"),
    ("E0009", "syntax not supported yet"),
    ("E0010", "malformed number literal"),
    ("E0011", "invalid regex"),
    ("E0012", "malformed format spec"),
    ("E0013", "unterminated command"),
    ("E0014", "shell syntax in a command"),
    ("E0015", "malformed command"),
    // parser
    ("E0101", "unexpected token"),
    ("E0102", "`if` without `else`"),
    ("E0103", "unclosed delimiter"),
    ("E0104", "block ends with a `let` or `fn`"),
    ("E0105", "expression nested too deeply"),
    // resolver
    ("E0201", "undefined name"),
    ("E0202", "retired (same-scope rebinding is allowed)"),
    ("E0203", "top-level name used before its definition"),
    ("E0204", "local mutual recursion"),
    ("E0205", "wrong number of arguments to a known function"),
    ("E0206", "`_` used as a value"),
    ("E0207", "defined twice"),
    ("E0208", "`?` directly inside a comprehension"),
    // code generation
    (
        "E0301",
        "limit exceeded (registers, constants, jumps, elements)",
    ),
    // types
    ("E0401", "literal does not match its annotation"),
    ("E0402", "unknown type name"),
    ("E0403", "malformed type"),
    (
        "E0404",
        "value of a type that can never match its annotation",
    ),
    ("E0410", "missing parameter or return annotation"),
    // arguments
    ("E0421", "defaulted parameter passed by position"),
    (
        "E0422",
        "keyword arguments to a function not known at compile time",
    ),
    ("E0423", "required parameter after a defaulted one"),
    ("E0424", "unknown keyword argument"),
    ("E0425", "duplicate keyword argument"),
    // modules
    ("E0501", "module not found"),
    ("E0502", "import cycle"),
    ("E0503", "name not found in a module or type, or private"),
    ("E0504", "import collision"),
    ("E0505", "module used as a value"),
    ("E0506", "statement not allowed in an imported file"),
    ("E0507", "unknown module or type before `::`"),
    ("E0508", "not available where the program will run"),
    ("E0509", "not allowed in the declarations of an application"),
    // overloads
    (
        "E0601",
        "members of an overload family differ in their parameters",
    ),
    (
        "E0602",
        "ambiguous or duplicate members of an overload family",
    ),
    (
        "E0603",
        "`overload` without a first member, or not at the top level",
    ),
    // match
    ("E0604", "arm that can never be reached"),
    ("E0605", "wrong number of patterns"),
    ("E0606", "malformed text pattern"),
    ("E0701", "type that contains itself without end"),
    ("E0702", "`self` declared, or used outside of a method"),
    ("E0703", "unknown method or field of a known type"),
    ("E0704", "wrong arguments of a constructor"),
    (
        "E0705",
        "method named like a special method that does not fit it",
    ),
    // recursion
    ("E0801", "own call in a `@tail` fn that is not a tail call"),
    (
        "E0802",
        "own call that is no tail call and does not name every accumulator",
    ),
    ("E0803", "unknown, repeated or misplaced decorator"),
    ("E0804", "malformed `@acc`"),
    // states (S38)
    ("E0901", "malformed or misplaced `@state`"),
    ("E0902", "`previous` of a state that keeps no older value"),
    ("E0903", "wrong use of `set` or `immediate_set` on a state"),
    ("E0904", "a new state made outside of a loop is dropped"),
    ("E0905", "`state<X>` of a type without `@state`"),
    ("E0906", "`with` of a value that is not a state"),
    ("E0907", "`defer` outside of a `with` loop"),
    ("E0908", "malformed `defer`"),
    ("E0909", "`on` outside of the body of a `with`"),
    ("E0910", "`defer` directly in the body of a loop"),
    (
        "E0911",
        "`on` of something that is not a field of a state of the loop",
    ),
];

/// Codes in `E_CODES` that are no longer produced.
pub const E_RETIRED: &[&str] = &["E0202"];

/// A compile-time error with a stable `E####` code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Stable code, e.g. `E0101`.
    pub code: &'static str,
    /// One-line message.
    pub message: String,
    /// Where the problem is.
    pub primary: Span,
    /// Text attached to the primary span (may be empty).
    pub label: String,
    /// Further annotated spans.
    pub secondary: Vec<(Span, String)>,
    /// `help:` lines.
    pub help: Vec<String>,
}

impl Diagnostic {
    /// New diagnostic with a primary span.
    ///
    /// ```
    /// use valo_compiler::diagnostic::Diagnostic;
    /// use valo_compiler::span::Span;
    /// let d = Diagnostic::new("E0101", "unexpected token", Span::new(4, 5))
    ///     .label("here")
    ///     .help("remove it");
    /// assert_eq!(d.code, "E0101");
    /// ```
    pub fn new(code: &'static str, message: impl Into<String>, primary: Span) -> Diagnostic {
        debug_assert!(primary.start <= primary.end, "inverted span in {code}");
        Diagnostic {
            code,
            message: message.into(),
            primary,
            label: String::new(),
            secondary: Vec::new(),
            help: Vec::new(),
        }
    }

    /// Set the primary label.
    pub fn label(mut self, text: impl Into<String>) -> Diagnostic {
        self.label = text.into();
        self
    }

    /// Add a secondary label.
    pub fn with(mut self, span: Span, text: impl Into<String>) -> Diagnostic {
        self.secondary.push((span, text.into()));
        self
    }

    /// Add a help line.
    pub fn help(mut self, text: impl Into<String>) -> Diagnostic {
        self.help.push(text.into());
        self
    }
}

/// When to colour diagnostics (`--color`, plan D15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorChoice {
    /// Colour when stderr is a terminal and `NO_COLOR` is unset.
    #[default]
    Auto,
    /// Always colour.
    Always,
    /// Never colour (golden tests set `NO_COLOR=1` and use `Auto`).
    Never,
}

impl ColorChoice {
    /// Whether output to stderr should be coloured.
    pub fn stderr(self) -> bool {
        use std::io::IsTerminal;
        match self {
            ColorChoice::Always => true,
            ColorChoice::Never => false,
            ColorChoice::Auto => {
                std::env::var_os("NO_COLOR").is_none() && std::io::stderr().is_terminal()
            }
        }
    }
}

/// The header line shared by compile and runtime errors:
/// `error[E0101]: message` (bold red `error[…]` when coloured).
fn header(out: &mut String, code: &str, message: &str, color: bool) {
    if color {
        let _ = writeln!(
            out,
            "\x1b[1;31merror[{code}]\x1b[0m\x1b[1m: {message}\x1b[0m"
        );
    } else {
        let _ = writeln!(out, "error[{code}]: {message}");
    }
}

/// An ariadne source box for `primary` (+ `secondary` labels, which may be in
/// other files, and `help:` lines), without ariadne's own header line.
fn snippet(
    sm: &SourceMap,
    primary: Span,
    label: &str,
    secondary: &[(Span, String)],
    help: &[String],
    color: bool,
) -> String {
    // Byte-based indices, because our spans are byte offsets.
    let config = Config::default()
        .with_color(color)
        .with_index_type(IndexType::Byte);
    // ariadne wants ranges within a file and the file's id (here its name).
    let place = |span: Span| {
        let file = sm.file_at(span.start);
        (file.name.clone(), file.range(span))
    };
    let mut files = vec![sm.file_at(primary.start)];
    // ariadne draws no marker for a label without text, so always add one.
    let text = if label.is_empty() { "here" } else { label };
    // An empty message keeps ariadne's header to exactly one line.
    let mut report = Report::build(ReportKind::Error, place(primary))
        .with_config(config)
        .with_label(Label::new(place(primary)).with_message(text));
    for (span, text) in secondary {
        report = report.with_label(Label::new(place(*span)).with_message(text));
        let file = sm.file_at(span.start);
        if files.iter().all(|f| f.base != file.base) {
            files.push(file);
        }
    }
    for h in help {
        report = report.with_help(h);
    }
    let mut out = Vec::new();
    let cache = sources(files.iter().map(|f| (f.name.clone(), f.text.as_str())));
    let _ = report.finish().write(cache, &mut out);
    let text = String::from_utf8_lossy(&out);
    match text.split_once('\n') {
        Some((_, rest)) => rest.to_string(),
        None => String::new(),
    }
}

/// Render compile diagnostics, one report each:
///
/// ```text
/// error[E0201]: undefined name `lenght`
///    ╭─[ t.vl:1:7 ]
///    │
///  1 │ print(lenght(xs))
///    │       ───┬──
///    │          ╰──── not found in this scope
///    │
///    │ Help: did you mean `len`?
/// ───╯
/// ```
///
/// At most `MAX_SHOWN` diagnostics are drawn; a last line counts the rest
/// (every stage keeps going after an error, so one typo can cascade).
pub fn render(sm: &SourceMap, diags: &[Diagnostic], color: bool) -> String {
    let mut out = String::new();
    for d in diags.iter().take(MAX_SHOWN) {
        header(&mut out, d.code, &d.message, color);
        out.push_str(&snippet(
            sm,
            d.primary,
            &d.label,
            &d.secondary,
            &d.help,
            color,
        ));
    }
    if diags.len() > MAX_SHOWN {
        let more = diags.len() - MAX_SHOWN;
        let s = if more == 1 { "" } else { "s" };
        let _ = writeln!(out, "error: {more} more error{s} not shown");
    }
    out
}

/// Most compile errors `render` draws (plan M9).
pub const MAX_SHOWN: usize = 20;

/// The source of the value that an index expression reads from: `rows[1]` for
/// `rows[1][i + 1]`. Lexed rather than scanned, so that a bracket inside a
/// string key does not count. `None` if the text does not have that shape.
fn access_base(sm: &SourceMap, span: SrcSpan) -> Option<String> {
    let text = sm.slice(Span::new(span.start as usize, span.end as usize));
    let mut depth = 0usize;
    let tokens = crate::lexer::lex(text).tokens;
    let mut code = tokens.iter().rev().skip_while(|t| {
        matches!(
            t.kind,
            TokenKind::Eof | TokenKind::Newline | TokenKind::Dedent
        )
    });
    let open = code.find_map(|t| match t.kind {
        TokenKind::RBracket => {
            depth += 1;
            None
        }
        TokenKind::LBracket => {
            depth = depth.saturating_sub(1);
            (depth == 0).then_some(Some(t.span.start as usize))
        }
        // The text does not end with a `]`.
        _ => (depth == 0).then_some(None),
    })??;
    let base = one_line(&text[..open]);
    (!base.is_empty()).then_some(base)
}

/// Code as one line: text written over several lines is joined with single
/// spaces.
fn one_line(text: &str) -> String {
    let text = text.trim();
    if text.contains('\n') {
        return text.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    text.to_string()
}

/// Innermost stack-trace entries shown for a long trace.
const TRACE_HEAD: usize = 10;
/// Outermost stack-trace entries shown for a long trace.
const TRACE_TAIL: usize = 5;

/// Render a runtime error: header, source box of the innermost frame's
/// instruction (M9), notes and stack trace (plan §5). A trace longer than 15
/// entries shows the innermost 10 and the outermost 5; a frame that made
/// tail calls (M5) is followed by `(... N tail calls elided ...)`.
///
/// ```text
/// error[R0701]: assertion failed: a == b
///    ╭─[ t.vl:3:8 ]
///    │
///  3 │ assert a == b
///    │        ───┬──
///    │           ╰──── this is false
/// ───╯
///   left: 4
///   right: 5
/// stack trace (most recent call first):
///   0: <main> at t.vl:3:8
/// ```
///
/// A failed `assert` quotes its source text: the VM has no source, but the
/// span of the `ASSERT` instruction is the asserted expression.
pub fn render_runtime(sm: &SourceMap, err: &RuntimeError, color: bool) -> String {
    let message = match (&err.access, err.primary_span()) {
        // R0401 (M8): name the access path, `rows[1][3]: …`, `cfg.port: …`.
        (Some(a), Some(span)) => {
            let path = match &a.index {
                Some(i) => access_base(sm, span).map(|base| format!("{base}[{i}]")),
                None => Some(one_line(
                    sm.slice(Span::new(span.start as usize, span.end as usize)),
                )),
            };
            match path {
                Some(path) => format!("{path}: {}", a.problem),
                None => err.message.clone(),
            }
        }
        _ => err.message.clone(),
    };
    let message = match (err.kind, err.primary_span()) {
        (ErrorKind::AssertionFailed, Some(span)) => {
            let s = Span::new(span.start as usize, span.end as usize);
            format!("{message}: {}", sm.slice(s))
        }
        _ => message,
    };
    let mut out = String::new();
    header(&mut out, err.kind.code(), &message, color);
    if let Some(span) = err.primary_span() {
        let span = Span::new(span.start as usize, span.end as usize);
        out.push_str(&snippet(sm, span, err.label(), &[], &[], color));
    }
    // R0601: where the err came from and how it got here (D26, Q21).
    if let Some(trail) = &err.trail {
        let at = |site: &valo_vm::error::Site| {
            let file = sm.file_at(site.span.start);
            let (l, c) = file.line_col(site.span.start);
            format!("{} at {}:{l}:{c}", site.fn_name, file.name)
        };
        if !trail.context.is_empty() {
            out.push_str("  context (outermost first):\n");
            for msg in trail.context.iter().rev() {
                let _ = writeln!(out, "    {msg}");
            }
        }
        let _ = writeln!(out, "  origin: {}", at(&trail.origin));
        if !trail.propagated.is_empty() {
            out.push_str("  propagated by `?` in:\n");
            for site in &trail.propagated {
                let _ = writeln!(out, "    {}", at(site));
            }
        }
    }
    for note in &err.notes {
        let _ = writeln!(out, "  {note}");
    }
    if !err.trace.is_empty() {
        out.push_str("stack trace (most recent call first):\n");
        // Long traces (deep recursion) keep the innermost `TRACE_HEAD` and
        // the outermost `TRACE_TAIL` entries.
        let n = err.trace.len();
        let shown: Vec<usize> = if n > TRACE_HEAD + TRACE_TAIL {
            (0..TRACE_HEAD).chain(n - TRACE_TAIL..n).collect()
        } else {
            (0..n).collect()
        };
        // Align the "at" column: width of the longest function name shown,
        // and of the largest index.
        let width = shown
            .iter()
            .map(|&i| err.trace[i].fn_name.chars().count())
            .max()
            .unwrap_or(0);
        let iw = (n - 1).to_string().len();
        for (k, &i) in shown.iter().enumerate() {
            if k > 0 && shown[k - 1] + 1 != i {
                let omitted = i - shown[k - 1] - 1;
                let _ = writeln!(out, "  {:iw$}  ... {omitted} frames omitted ...", "");
            }
            let t = &err.trace[i];
            // A built-in running a callback (`<native map>`, M8) has no
            // source position.
            if t.native {
                let _ = writeln!(out, "  {i:>iw$}: {}", t.fn_name);
                continue;
            }
            let file = sm.file_at(t.span.start);
            let (l, c) = file.line_col(t.span.start);
            let _ = writeln!(
                out,
                "  {i:>iw$}: {:<width$} at {}:{l}:{c}",
                t.fn_name, file.name
            );
            if t.tail_calls > 0 {
                let s = if t.tail_calls == 1 { "" } else { "s" };
                let _ = writeln!(
                    out,
                    "  {:iw$}  (... {} tail call{s} elided ...)",
                    "", t.tail_calls
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `snippet` drops ariadne's own header line; if an ariadne upgrade
    /// changes its layout, this fails before every golden does.
    #[test]
    fn header_is_ours_and_box_follows() {
        let sm = SourceMap::new("t.vl", "1 $ 2\n");
        let d = Diagnostic::new("E0001", "unexpected character `$`", Span::new(2, 3));
        let out = render(&sm, &[d], false);
        let mut lines = out.lines();
        assert_eq!(lines.next(), Some("error[E0001]: unexpected character `$`"));
        assert_eq!(lines.next(), Some("   ╭─[ t.vl:1:3 ]"));
        assert!(!out.contains("Error:"), "{out}");
    }

    /// What `src` prints to stderr when it is compiled and run as the last
    /// of the files in `sm`; its imports are read from next to `path`.
    fn run_last(sm: &mut SourceMap, path: &std::path::Path) -> String {
        use crate::modules::{DiskLoader, load_from};
        let main = sm.files().len() - 1;
        let key = path.display().to_string();
        // 1000: as if earlier files had used up some node ids.
        let compiled = load_from(sm, main, &key, 1000, &DiskLoader::new(Vec::new()))
            .and_then(|m| crate::compile_modules(&m, sm, crate::CompileOptions::default()));
        match compiled {
            Err(diags) => render(sm, &diags, false),
            Ok(program) => {
                let mut host = valo_vm::host::TestHost::default();
                let options = valo_vm::vm::Options::default();
                match valo_vm::vm::Vm::new(&mut host, options).run(&program) {
                    Ok(_) => String::new(),
                    Err(e) => render_runtime(sm, &e, false),
                }
            }
        }
    }

    /// A file reports its errors the same way whether it is the first file
    /// of the program or comes after others (I1): every golden with an
    /// expected stderr, alone and after another file, gives one output.
    #[test]
    fn positions_do_not_depend_on_the_other_files() {
        // Some goldens recurse deeply; a test thread's stack is too small.
        std::thread::Builder::new()
            .stack_size(valo_vm::vm::VM_STACK_BYTES)
            .spawn(compare_goldens)
            .unwrap()
            .join()
            .unwrap();
    }

    fn compare_goldens() {
        fn programs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let p = entry.path();
                if p.is_dir() {
                    programs(&p, out);
                } else if p.extension().is_some_and(|e| e == "vl") {
                    out.push(p);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
        let mut paths = Vec::new();
        programs(&root, &mut paths);
        let mut compared = 0;
        for path in paths.iter().filter(|p| p.with_extension("stderr").exists()) {
            let src = std::fs::read_to_string(path).unwrap();
            // The fixtures are next to the program when it runs.
            let at = path.with_extension("files").join("t.vl");
            let alone = run_last(&mut SourceMap::new("t.vl", src.as_str()), &at);
            let mut sm = SourceMap::new("other.vl", "# ä\nlet other = 1\n");
            sm.add("t.vl", src.as_str());
            assert_eq!(run_last(&mut sm, &at), alone, "{}", path.display());
            compared += usize::from(!alone.is_empty());
        }
        assert!(compared > 40, "only {compared} programs with errors");
    }

    /// Labels may be in another file than the error itself.
    #[test]
    fn labels_in_two_files() {
        let mut sm = SourceMap::new("a.vl", "let len = 1\n");
        sm.add("b.vl", "\nfn len() -> int = 2\n");
        let b = sm.files()[1].base as usize;
        let d = Diagnostic::new(
            "E0207",
            "fn `len` is defined twice",
            Span::new(b + 4, b + 7),
        )
        .label("second definition")
        .with(Span::new(4, 7), "first defined here");
        insta::assert_snapshot!(render(&sm, &[d], false));
    }

    /// A stack trace names each frame's file.
    #[test]
    fn traces_name_each_file() {
        use valo_vm::error::TraceEntry;
        let mut sm = SourceMap::new("main.vl", "import lib\nlib::f()\n");
        sm.add("lib.vl", "fn f() -> int = 1 // 0\n");
        let b = sm.files()[1].base;
        let entry = |fn_name: &str, start, end| TraceEntry {
            fn_name: fn_name.into(),
            span: SrcSpan::new(start, end),
            tail_calls: 0,
            native: false,
        };
        let mut e = RuntimeError::division_by_zero(
            "//",
            &valo_vm::value::Value::Int(1),
            &valo_vm::value::Value::Int(0),
        );
        e.trace = vec![entry("f", b + 16, b + 22), entry("<main>", 11, 19)];
        insta::assert_snapshot!(render_runtime(&sm, &e, false));
    }

    /// Compile `src` and render every diagnostic (plain, no colour).
    fn errors_of(src: &str) -> String {
        let sm = SourceMap::new("t.vl", src);
        match crate::compile_source(&sm, crate::CompileOptions::default()) {
            Ok(_) => "(no errors)".to_string(),
            Err(d) => render(&sm, &d, false),
        }
    }

    // Multi-error files (plan M9): each stage reports every error it finds
    // before the pipeline stops.

    #[test]
    fn multi_lexer_errors() {
        insta::assert_snapshot!(errors_of("let a = 1 $ 2\nprint('x\\q')\nlet b = 007\n"));
    }

    #[test]
    fn multi_parser_errors() {
        insta::assert_snapshot!(errors_of("let a = 1 +\nprint(a))\nif a then 1\nlet = 2\n"));
    }

    #[test]
    fn multi_resolver_errors() {
        insta::assert_snapshot!(errors_of(
            "fn add(a: int, b: int) -> int = a + b\nprint(ad(1, 2))\nprint(add(1))\nlet x: integer = 1\n"
        ));
    }

    #[test]
    fn errors_inside_a_block_recover_per_line() {
        insta::assert_snapshot!(errors_of(
            "fn f(x: int) -> int\n  let a = x +\n  let b = )\n  a\nprint(f(1) +)\n"
        ));
    }

    #[test]
    fn more_than_twenty_errors_are_counted() {
        let src = "print(nope)\n".repeat(23);
        let out = errors_of(&src);
        assert_eq!(out.matches("error[E0201]").count(), MAX_SHOWN);
        assert!(out.ends_with("error: 3 more errors not shown\n"), "{out}");
    }

    #[test]
    fn color_always_marks_the_header() {
        let sm = SourceMap::new("t.vl", "x\n");
        let d = Diagnostic::new("E0201", "undefined name `x`", Span::new(0, 1));
        let out = render(&sm, &[d], true);
        assert!(out.starts_with("\x1b[1;31merror[E0201]"), "{out:?}");
    }
}
