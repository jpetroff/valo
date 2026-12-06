//! # The formatter (`format.rs`)
//!
//! **What this file is:** `valo fmt`. It rewrites a source text with
//! normalised indentation and keeps everything else as the author wrote
//! it. Editors reach it through the language server (`textDocument/formatting`)
//! or through the Prettier plugin (`tooling/prettier-plugin-valo`, which runs
//! `valo fmt --stdin`), so there is one formatter for every route.
//!
//! **Pipeline position:** source text → `lexer` + `parser` (only to refuse a
//! text with errors, and to learn the layout) → formatted text. Entry point:
//! [`format()`].
//!
//! **Textbook chapter:** `docs/impl/12-editor-tooling.md` (§12.6 *Formatting*).
//!
//! ## Approach: a re-indenter driven by the layout tokens
//!
//! The formatter does not print the syntax tree back out. The tree has no
//! comments, blank lines or the author's line breaks, and putting them back
//! is most of the work (and of the bugs) of a pretty-printer. Instead it
//! works on *physical lines*: the lexer already says where every block opens
//! and closes (`INDENT`/`DEDENT`), so each line gets a new indentation and
//! keeps its text. The token stream of the result — `INDENT`, `DEDENT` and
//! `NEWLINE` included — is the same as that of the input; `format` checks
//! this before it returns, so a formatter bug cannot change a program.
//!
//! Each line is one of:
//!
//! | kind          | what it is                                            | new indentation |
//! |---------------|-------------------------------------------------------|-----------------|
//! | code          | starts a logical line (outside brackets, not `\|>`)   | its block level × the unit |
//! | continuation  | inside `(…)`, `[…]`, `{…}`, or starting with `\|>`    | its logical line's, plus its own offset from it (below) |
//! | comment       | only a `#`/`##` comment, outside brackets             | the level among those open around it that matches its column (below) |
//! | blank         | nothing but spaces                                    | — (empty) |
//!
//! ## What it normalises, and what it keeps
//!
//! - **block indentation** — one unit per level: 2 spaces (the default),
//!   4 spaces or a tab (`IndentUnit`; `valo fmt --indent 2|4|tab`). Any
//!   input indentation is accepted — the lexer's levels are what counts —
//!   so formatting also converts a file between the three;
//! - **indented `elif`/`else` chains** (syntax.md §7) stay indented, aligned
//!   ones stay aligned. An indented chain gets one unit more than its `if`
//!   line and the bodies of all its arms two (`if` at 4 → `elif`/`else` at
//!   6, arm blocks at 8), so the lexer reads the same `DEDENT… INDENT`;
//! - **continuation lines** keep their offset from the start of their logical
//!   line, in two parts: *levels* (converted to the new unit, so a hanging
//!   indent follows the blocks) and *alignment* (kept in spaces, e.g. under
//!   an opening bracket). In a file indented with spaces, an offset that is
//!   a whole number of the file's old unit (the most common step between
//!   block levels) is levels, any other offset alignment. In a file indented
//!   with tabs, the leading tabs beyond the logical line's are levels and
//!   the spaces after them alignment (`Layout::continued`). The output of a
//!   tab-indented file has the same shape — tabs, then spaces — so it formats
//!   to itself, and converting 2 spaces → tabs → 4 spaces → 2 spaces gives
//!   back the same text (`tests/fmt.rs`);
//! - **comment lines** go to the open level whose old column they had, or
//!   the deepest one left of it: a comment at the end of a block stays in
//!   it, one before a dedented line stays where it was;
//! - **blank lines** — runs collapse to one; none at the start or the end;
//! - **trailing spaces** are removed; lines end in `\n` (no `\r`), and the
//!   file ends with exactly one `\n` (an empty file stays empty);
//! - **kept as written:** everything inside a line — spacing around
//!   operators, strings (with interpolation), regex literals, comments —
//!   and where lines break; long lines are not wrapped.
//!
//! A text with lexical or syntax errors is not formatted: [`format()`] returns
//! the errors (`FormatError::Syntax`).
//!
//! ## Where to change things
//!
//! | I want to…                                     | Look at                                      |
//! |------------------------------------------------|----------------------------------------------|
//! | allow another unit (e.g. 3 or 8 spaces)        | `IndentUnit::is_supported` (the renderer, `IndentUnit::push`, takes any width), the `--indent` values in `main.rs`, `fmtArgs` in the Prettier plugin; LSP `format_options` follows `is_supported` |
//! | change how a line kind is indented             | `Layout::indent` (code, comment), `Layout::continued` |
//! | change the blank-line rule                     | `render`                                     |
//! | normalise something inside lines               | not here yet: it needs the tokens of each line (found in `Layout::new`) |
//! | change which lines count as continuations      | `Layout::new` (`Kind`)                       |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `enum FormatError` with `impl Display` and `std::error::Error`
//!   (*Errors and panics*).
//! - `#[derive(Default)]` on a struct holding an enum with a manual
//!   `Default` (*Traits, impl and derive*).
//! - `str::split('\n')`, `trim_matches` with a char array
//!   (*Strings and characters*).
//! - `slice::chunk_by` — runs of equal values in a sorted list (*Collections*).

use std::fmt;

use crate::diagnostic::Diagnostic;
use crate::lexer::{self, indent_width};
use crate::parser;
use crate::token::{Keyword, Token, TokenKind};

/// One level of indentation in the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentUnit {
    /// This many spaces.
    Spaces(u8),
    /// One tab (lines inside brackets are aligned with spaces after the tabs).
    Tab,
}

impl IndentUnit {
    /// Two spaces.
    pub const DEFAULT: IndentUnit = IndentUnit::Spaces(2);

    /// Can [`format()`] produce this indentation? Two or four spaces, or a
    /// tab: the units `valo fmt --indent 2|4|tab` offers. The language
    /// server falls back to [`IndentUnit::DEFAULT`] for any other editor
    /// setting; the Prettier plugin refuses it.
    pub fn is_supported(self) -> bool {
        matches!(self, IndentUnit::Spaces(2 | 4) | IndentUnit::Tab)
    }

    /// Append the indentation `ind` to `out`.
    fn push(self, ind: Indent, out: &mut String) {
        match self {
            IndentUnit::Spaces(n) => {
                let width = ind.units as usize * usize::from(n) + ind.spaces as usize;
                out.extend(std::iter::repeat_n(' ', width));
            }
            IndentUnit::Tab => {
                out.extend(std::iter::repeat_n('\t', ind.units as usize));
                out.extend(std::iter::repeat_n(' ', ind.spaces as usize));
            }
        }
    }
}

impl Default for IndentUnit {
    fn default() -> IndentUnit {
        IndentUnit::DEFAULT
    }
}

impl fmt::Display for IndentUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IndentUnit::Spaces(n) => write!(f, "{n} spaces"),
            IndentUnit::Tab => write!(f, "tabs"),
        }
    }
}

/// Options of [`format()`] (`valo fmt`, the language server, Prettier).
///
/// EXTEND: a new option is a field here, a flag in `main.rs` (`Fmt`), a
/// mapping in `tooling/lsp/src/server.rs` (`format_options`) and in
/// `tooling/prettier-plugin-valo/index.mjs` (`fmtArgs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FormatOptions {
    /// One level of block indentation.
    pub indent: IndentUnit,
}

/// Why [`format()`] returned no text.
#[derive(Debug)]
pub enum FormatError {
    /// The text has lexical or syntax errors (spans are byte offsets into it).
    Syntax(Vec<Diagnostic>),
    /// `FormatOptions::indent` is not supported (`IndentUnit::is_supported`).
    Unsupported(IndentUnit),
    /// A formatter bug: the result would not read as the same program. The
    /// text is left as it is.
    Internal(String),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Syntax(d) => {
                write!(f, "the text has {} error(s); fix them first", d.len())
            }
            FormatError::Unsupported(unit) => {
                write!(
                    f,
                    "indenting with {unit} is not supported (use 2 or 4 spaces, or tabs)"
                )
            }
            FormatError::Internal(why) => write!(f, "formatter bug, text left unchanged: {why}"),
        }
    }
}

impl std::error::Error for FormatError {}

/// Format a source text (see the module docs for what changes).
///
/// Idempotent: `format(format(s)) == format(s)`. The result lexes to the same
/// tokens as `src`, so it means the same program.
pub fn format(src: &str, opts: &FormatOptions) -> Result<String, FormatError> {
    if !opts.indent.is_supported() {
        return Err(FormatError::Unsupported(opts.indent));
    }
    let lexed = lexer::lex(src);
    if !lexed.diags.is_empty() {
        return Err(FormatError::Syntax(lexed.diags));
    }
    let (_, diags) = parser::parse(&lexed.tokens);
    if !diags.is_empty() {
        return Err(FormatError::Syntax(diags));
    }
    let out = render(&Layout::new(src, &lexed.tokens), opts.indent);
    // The safety net: same tokens, layout tokens included.
    let again = lexer::lex(&out);
    if !again.diags.is_empty() {
        return Err(FormatError::Internal(format!(
            "the result has a lexical error ({})",
            again.diags[0].message
        )));
    }
    let kinds = |t: &[Token]| t.iter().map(|t| t.kind.clone()).collect::<Vec<_>>();
    if kinds(&lexed.tokens) != kinds(&again.tokens) {
        return Err(FormatError::Internal(
            "the result has different tokens".into(),
        ));
    }
    Ok(out)
}

/// A line's new indentation: `units` levels, then `spaces` (alignment).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Indent {
    units: u32,
    spaces: u32,
}

/// What a physical line is (module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blank,
    /// Only a comment, outside brackets.
    Comment,
    /// Starts a logical line; the index of its first token.
    Code(usize),
    /// Inside brackets.
    InBrackets,
    /// Starts with `|>` (outside brackets).
    Pipe,
}

/// An open block level: its column in the input, its depth in the output.
#[derive(Debug, Clone, Copy)]
struct Level {
    width: u32,
    units: u32,
}

/// The lines of a text and the facts about them the formatter needs.
struct Layout<'a> {
    /// The text of each line, without its `\n`.
    lines: Vec<&'a str>,
    kinds: Vec<Kind>,
    tokens: &'a [Token],
    /// By token index: an `INDENT` whose block is the first arm of an
    /// indented `elif`/`else` chain (its `DEDENT` is followed by `INDENT
    /// elif`). Its body goes two units deeper than the `if` line.
    first_arm: Vec<bool>,
    /// The most common step between block levels in the input (0: no blocks).
    old_unit: u32,
    /// Does the input indent its blocks with tabs? (The first indented code
    /// line decides, as in the lexer.)
    tabs: bool,
}

impl<'a> Layout<'a> {
    fn new(src: &'a str, tokens: &'a [Token]) -> Layout<'a> {
        let lines: Vec<&str> = src.split('\n').collect();
        let mut starts = Vec::with_capacity(lines.len());
        let mut at = 0;
        for l in &lines {
            starts.push(at);
            at += l.len() + 1;
        }
        // The first token starting on each line, and the bracket depth there.
        let mut first: Vec<Option<usize>> = vec![None; lines.len()];
        let mut depth_at = vec![0u32; lines.len()];
        let mut depth = 0u32;
        let mut line = 0;
        for (i, t) in tokens.iter().enumerate() {
            if matches!(
                t.kind,
                TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::Eof
            ) {
                continue;
            }
            let start = t.span.start as usize;
            while line + 1 < lines.len() && starts[line + 1] <= start {
                line += 1;
                depth_at[line] = depth;
            }
            first[line].get_or_insert(i);
            match t.kind {
                TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace
                | TokenKind::InterpStart => depth += 1,
                TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
                | TokenKind::InterpEnd => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        for d in depth_at.iter_mut().skip(line + 1) {
            *d = depth;
        }
        let kinds = lines
            .iter()
            .enumerate()
            .map(|(l, text)| {
                if text.trim_matches([' ', '\t', '\r']).is_empty() {
                    Kind::Blank
                } else if depth_at[l] > 0 {
                    Kind::InBrackets
                } else {
                    match first[l] {
                        None => Kind::Comment,
                        Some(i) if tokens[i].kind == TokenKind::PipeGt => Kind::Pipe,
                        Some(i) => Kind::Code(i),
                    }
                }
            })
            .collect();
        let mut layout = Layout {
            lines,
            kinds,
            tokens,
            first_arm: first_arms(tokens),
            old_unit: 0,
            tabs: false,
        };
        layout.tabs = layout
            .kinds
            .iter()
            .zip(&layout.lines)
            .find(|(kind, text)| matches!(kind, Kind::Code(_)) && text.starts_with([' ', '\t']))
            .is_some_and(|(_, text)| text.starts_with('\t'));
        layout.old_unit = layout.old_unit();
        layout
    }

    /// The layout tokens before the first token of a code line: how many
    /// levels close (`DEDENT`s), and the `INDENT` that opens one, if any.
    fn opens(&self, first: usize) -> (usize, Option<usize>) {
        let mut j = first;
        while j > 0
            && matches!(
                self.tokens[j - 1].kind,
                TokenKind::Indent | TokenKind::Dedent
            )
        {
            j -= 1;
        }
        let layout = &self.tokens[j..first];
        let closed = layout
            .iter()
            .filter(|t| t.kind == TokenKind::Dedent)
            .count();
        let opened =
            (layout.last().map(|t| &t.kind) == Some(&TokenKind::Indent)).then(|| first - 1);
        (closed, opened)
    }

    /// The most common step between a block level and the one it opens in
    /// (smallest on a tie; 0 if there are no blocks).
    fn old_unit(&self) -> u32 {
        let mut stack = vec![0u32];
        let mut steps: Vec<u32> = Vec::new();
        for (l, kind) in self.kinds.iter().enumerate() {
            let Kind::Code(first) = *kind else { continue };
            let (closed, opened) = self.opens(first);
            stack.truncate(stack.len().saturating_sub(closed).max(1));
            if opened.is_some() {
                let width = indent_width(self.lines[l]);
                steps.push(width - stack.last().copied().unwrap_or(0));
                stack.push(width);
            }
        }
        steps.sort_unstable();
        let mut best = (0, 0); // (count, step)
        for run in steps.chunk_by(|a, b| a == b) {
            if run.len() > best.0 {
                best = (run.len(), run[0]);
            }
        }
        best.1
    }

    /// The new indentation of every line (`None` for blank lines).
    fn indent(&self) -> Vec<Option<Indent>> {
        let mut out = vec![None; self.lines.len()];
        let mut stack = vec![Level { width: 0, units: 0 }];
        // The logical line that continuation lines belong to.
        let mut logical = Level { width: 0, units: 0 };
        // Comment lines waiting for the next code line.
        let mut comments: Vec<usize> = Vec::new();
        for (l, kind) in self.kinds.iter().enumerate() {
            match *kind {
                Kind::Blank => {}
                Kind::Comment => comments.push(l),
                Kind::InBrackets | Kind::Pipe => {
                    // Comments just above a `|>` line belong to that line.
                    for c in comments.drain(..).chain([l]) {
                        out[c] = Some(self.continued(c, logical));
                    }
                }
                Kind::Code(first) => {
                    let (closed, opened) = self.opens(first);
                    let width = indent_width(self.lines[l]);
                    let mut levels = stack.clone();
                    stack.truncate(stack.len().saturating_sub(closed).max(1));
                    if let Some(at) = opened {
                        let top = stack.last().expect("level 0 is never closed");
                        let deeper = if self.first_arm[at] { 2 } else { 1 };
                        let level = Level {
                            width,
                            units: top.units + deeper,
                        };
                        stack.push(level);
                        levels.push(level);
                    }
                    for c in comments.drain(..) {
                        out[c] = Some(comment(indent_width(self.lines[c]), &levels));
                    }
                    logical = *stack.last().expect("level 0 is never closed");
                    out[l] = Some(Indent {
                        units: logical.units,
                        spaces: 0,
                    });
                }
            }
        }
        for c in comments {
            out[c] = Some(comment(indent_width(self.lines[c]), &stack));
        }
        out
    }

    /// The new indentation of continuation line `l` of `logical`: levels
    /// beyond the logical line's (`units`) plus alignment (`spaces`).
    fn continued(&self, l: usize, logical: Level) -> Indent {
        let line = self.lines[l];
        if self.tabs {
            // Leading tabs are levels (`logical.width` is the logical line's
            // tab count), whatever follows them is alignment.
            let tabs = line.len() - line.trim_start_matches('\t').len();
            let tabs = u32::try_from(tabs).unwrap_or(u32::MAX);
            return Indent {
                units: logical.units + tabs.saturating_sub(logical.width),
                spaces: indent_width(line.trim_start_matches('\t')),
            };
        }
        let offset = indent_width(line).saturating_sub(logical.width);
        if self.old_unit > 0 && offset % self.old_unit == 0 {
            Indent {
                units: logical.units + offset / self.old_unit,
                spaces: 0,
            }
        } else {
            Indent {
                units: logical.units,
                spaces: offset,
            }
        }
    }
}

/// A comment line at column `width`, among the open `levels`: the level at
/// that column, else the deepest one left of it.
fn comment(width: u32, levels: &[Level]) -> Indent {
    let level = levels
        .iter()
        .filter(|lv| lv.width <= width)
        .max_by_key(|lv| lv.width)
        .copied()
        .unwrap_or(Level { width: 0, units: 0 });
    Indent {
        units: level.units,
        spaces: 0,
    }
}

/// By token index: is this the `INDENT` of the first arm of an indented
/// `elif`/`else` chain? The lexer closes the arm's block and opens the
/// chain's own level (`DEDENT INDENT elif`, `Lexer::line_start`).
fn first_arms(tokens: &[Token]) -> Vec<bool> {
    let mut first_arm = vec![false; tokens.len()];
    let mut open = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        match t.kind {
            TokenKind::Indent => open.push(i),
            TokenKind::Dedent => {
                let Some(o) = open.pop() else { continue };
                let next = |n: usize| tokens.get(i + n).map(|t| &t.kind);
                first_arm[o] = next(1) == Some(&TokenKind::Indent)
                    && matches!(next(2), Some(TokenKind::Kw(Keyword::Elif | Keyword::Else)));
            }
            _ => {}
        }
    }
    first_arm
}

/// The formatted text: each line's new indentation and its text without
/// surrounding whitespace; at most one blank line in a row, none at the
/// start or the end.
fn render(layout: &Layout<'_>, unit: IndentUnit) -> String {
    let mut out = String::with_capacity(layout.lines.iter().map(|l| l.len() + 1).sum());
    let mut blank = false;
    for (text, indent) in layout.lines.iter().zip(layout.indent()) {
        let Some(indent) = indent else {
            blank = !out.is_empty();
            continue;
        };
        if blank {
            out.push('\n');
            blank = false;
        }
        unit.push(indent, &mut out);
        out.push_str(text.trim_matches([' ', '\t', '\r']));
        out.push('\n');
    }
    out
}

// Tests: `cargo test -p valo-compiler format`. Round trips over the files of
// the repository are in `tests/fmt.rs`, the CLI in `tests/cli.rs`.
#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    /// Format with the default options; must succeed and be idempotent.
    fn fmt(src: &str) -> String {
        fmt_with(src, IndentUnit::DEFAULT)
    }

    /// Format with `unit`; must succeed and be idempotent.
    fn fmt_with(src: &str, unit: IndentUnit) -> String {
        let opts = FormatOptions { indent: unit };
        let out = match format(src, &opts) {
            Ok(out) => out,
            Err(FormatError::Syntax(d)) => panic!("{d:?}"),
            Err(e) => panic!("{e}"),
        };
        let again = format(&out, &opts).expect("formats its own output");
        assert_eq!(again, out, "not idempotent");
        out
    }

    #[test]
    fn blocks_get_two_spaces_per_level() {
        let src = "fn f(x: int) -> int\n    if x > 0:\n        x\n    else:\n        0\nf(1)\n";
        let want = "fn f(x: int) -> int\n  if x > 0:\n    x\n  else:\n    0\nf(1)\n";
        assert_eq!(fmt(src), want);
        assert_eq!(fmt(want), want);
    }

    /// Loops (S38): stacked `on` lines share one block; `defer` with a
    /// block; a child `with` with `key=` inside a body.
    #[test]
    fn loops_keep_their_shape() {
        let src = "@state(keep=1)\ndef c as\n    n: int = 0\n\n\
                   with c() as a key=1 while a.current.n < 2:\n\
                   \x20   on a.n:\n    on a:\n        defer(after=0.5)\n            a->set(n = 1)\n\
                   \x20   with c() as b key=a.current.n:\n        b.current.n\n";
        let want = "@state(keep=1)\ndef c as\n  n: int = 0\n\n\
                    with c() as a key=1 while a.current.n < 2:\n\
                    \x20 on a.n:\n  on a:\n    defer(after=0.5)\n      a->set(n = 1)\n\
                    \x20 with c() as b key=a.current.n:\n    b.current.n\n";
        assert_eq!(fmt(src), want);
        assert_eq!(fmt(want), want);
    }

    #[test]
    fn trailing_spaces_crlf_and_final_newline() {
        assert_eq!(fmt("let x = 1   \r\nprint(x)\t"), "let x = 1\nprint(x)\n");
        assert_eq!(fmt(""), "");
        assert_eq!(fmt("\n\n  \n"), "");
    }

    #[test]
    fn blank_lines_collapse() {
        let src = "\n\nlet a = 1\n\n\n\nlet b = 2\n\n\n";
        assert_eq!(fmt(src), "let a = 1\n\nlet b = 2\n");
        // Inside a block too, and a blank line right after a header stays.
        let src = "fn f() -> int\n\n\n    let a = 1\n\n\n    a\n";
        assert_eq!(fmt(src), "fn f() -> int\n\n  let a = 1\n\n  a\n");
    }

    #[test]
    fn comments_keep_their_level() {
        let src = "\
#!/usr/bin/env valo
## Doc comment of f.
fn f() -> int
        # first line of the body
    let a = 1   # trailing, kept
    # end of the body
# between, at the top
    ## doc comment, at the body level
    a
# last
";
        let want = "\
#!/usr/bin/env valo
## Doc comment of f.
fn f() -> int
  # first line of the body
  let a = 1   # trailing, kept
  # end of the body
# between, at the top
  ## doc comment, at the body level
  a
# last
";
        assert_eq!(fmt(src), want);
        // A comment at the end of an inner block stays in it.
        let src = "if a:\n    if b:\n        c\n        # in the inner block\n    else: e\n    # in the outer\nelse: d\n";
        let want = "if a:\n  if b:\n    c\n    # in the inner block\n  else: e\n  # in the outer\nelse: d\n";
        assert_eq!(fmt(src), want);
    }

    #[test]
    fn strings_and_regexes_are_untouched() {
        let src = "let s = 'a   {x  +  1}   b'  +  r'\\d  {2}'\n\
                   let t = re'  a+  '\n\
                   if s:\n        print('  # not a comment   ')\nelse: 0\n";
        let want = "let s = 'a   {x  +  1}   b'  +  r'\\d  {2}'\n\
                    let t = re'  a+  '\n\
                    if s:\n  print('  # not a comment   ')\nelse: 0\n";
        assert_eq!(fmt(src), want);
    }

    #[test]
    fn brackets_keep_their_lines() {
        // Hanging indents follow the blocks (4 → 2); alignment stays.
        let src = "\
fn f() -> int
    let xs = [
        1,
        2,
    ]
    g(a,
      b)
    xs
        |> h
";
        let want = "\
fn f() -> int
  let xs = [
    1,
    2,
  ]
  g(a,
    b)
  xs
    |> h
";
        assert_eq!(fmt(src), want);
        // Offsets that are not whole units are kept in spaces.
        let src = "fn f() -> int\n    g(1,\n       2)\n";
        assert_eq!(fmt(src), "fn f() -> int\n  g(1,\n     2)\n");
    }

    #[test]
    fn comment_between_pipe_lines() {
        let src = "fn f() -> int\n    xs\n        # step one\n        |> g\n    1\n";
        assert_eq!(
            fmt(src),
            "fn f() -> int\n  xs\n    # step one\n    |> g\n  1\n"
        );
    }

    #[test]
    fn aligned_elif_stays_aligned() {
        let src = "if a:\n    1\nelif b:\n    2\nelse:\n    3\n";
        assert_eq!(fmt(src), "if a:\n  1\nelif b:\n  2\nelse:\n  3\n");
    }

    #[test]
    fn indented_elif_chain_stays_indented() {
        // Inline arms: `if` at 2, the chain one unit deeper.
        let src = "\
fn f(b: int) -> int
    let top = if b > 1: 10
        elif b > 0: 5
        else: 0
    top
";
        let want = "\
fn f(b: int) -> int
  let top = if b > 1: 10
    elif b > 0: 5
    else: 0
  top
";
        assert_eq!(fmt(src), want);
        // Block arms: `if` at 2 → chain at 4, every arm body at 6.
        let src = "\
fn f(b: int) -> int
    if b > 1:
            10
      elif b > 0:
            5
      else:
            0
";
        let want = "\
fn f(b: int) -> int
  if b > 1:
      10
    elif b > 0:
      5
    else:
      0
";
        assert_eq!(fmt(src), want);
    }

    #[test]
    fn nested_indented_chains_get_their_own_columns() {
        let src = "\
if a:
    if b:
        1
      else:
        2
  else:
    3
";
        let want = "\
if a:
    if b:
        1
      else:
        2
  else:
    3
";
        // Already in the formatted shape (unit 2): outer chain at 2, its
        // bodies at 4; inner chain at 6, its bodies at 8.
        assert_eq!(fmt(src), want);
    }

    #[test]
    fn refuses_text_with_errors() {
        let Err(FormatError::Syntax(d)) = format("let x = (1 +\n", &FormatOptions::default())
        else {
            panic!("expected a syntax error")
        };
        assert_eq!(d[0].code, "E0101");
        let Err(FormatError::Syntax(d)) = format("a:\n\tb\nc:\n  d\n", &FormatOptions::default())
        else {
            panic!("expected a lexical error")
        };
        assert_eq!(d[0].code, "E0006");
    }

    #[test]
    fn units_other_than_2_4_tab_are_refused() {
        for unit in [IndentUnit::Spaces(3), IndentUnit::Spaces(8)] {
            let opts = FormatOptions { indent: unit };
            let err = format("1\n", &opts).expect_err("unsupported");
            assert!(matches!(err, FormatError::Unsupported(u) if u == unit));
            assert!(err.to_string().contains("use 2 or 4 spaces, or tabs"));
        }
    }

    const MIXED: &str = "\
fn f(b: int) -> int
  # a comment
  g(1,
     2)
  h([
    1])
  xs
    |> k
  if b > 1:
      10
    elif b > 0:
      5
    else:
      0
";

    #[test]
    fn four_spaces() {
        let want = "\
fn f(b: int) -> int
    # a comment
    g(1,
       2)
    h([
        1])
    xs
        |> k
    if b > 1:
            10
        elif b > 0:
            5
        else:
            0
";
        assert_eq!(fmt_with(MIXED, IndentUnit::Spaces(4)), want);
        assert_eq!(fmt(want), MIXED);
    }

    #[test]
    fn tabs_for_levels_spaces_for_alignment() {
        // An indented chain at +1 tab, every arm body at +2.
        let want = "\
fn f(b: int) -> int
\t# a comment
\tg(1,
\t   2)
\th([
\t\t1])
\txs
\t\t|> k
\tif b > 1:
\t\t\t10
\t\telif b > 0:
\t\t\t5
\t\telse:
\t\t\t0
";
        let tabs = fmt_with(MIXED, IndentUnit::Tab);
        assert_eq!(tabs, want);
        // Back to spaces: the alignment stays, the levels follow the unit.
        assert_eq!(fmt(&tabs), MIXED);
        assert_eq!(
            fmt_with(&tabs, IndentUnit::Spaces(4)),
            fmt_with(MIXED, IndentUnit::Spaces(4))
        );
    }

    #[test]
    fn tab_file_continuations_measure_tabs_and_spaces_apart() {
        // Two tabs deep plus three spaces: one level beyond the logical
        // line and three columns of alignment, not "five".
        let src = "fn f() -> int\n\tg(1,\n\t\t   2)\n";
        assert_eq!(
            fmt_with(src, IndentUnit::Spaces(2)),
            "fn f() -> int\n  g(1,\n       2)\n"
        );
        // Alignment in spaces only, under a tab-indented line.
        let src = "fn f() -> int\n\tg(1,\n   2)\n";
        assert_eq!(
            fmt_with(src, IndentUnit::Tab),
            "fn f() -> int\n\tg(1,\n\t   2)\n"
        );
    }
}
