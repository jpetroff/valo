//! # Tokens (`token.rs`)
//!
//! **What this file is:** the vocabulary of the language — the list of
//! "words" the lexer can produce: literals (`Int`, `Float`), names (`Ident`),
//! reserved words (`Kw(Keyword)`), punctuation (`Plus`, `Arrow`, …) and the
//! layout tokens `Newline`, `Indent`, `Dedent` that make indentation
//! meaningful (valo is indentation-based like Python), plus `Eof`.
//!
//! **Pipeline position:** produced by `lexer.rs`, consumed by `parser.rs`.
//!
//! **Textbook chapter:** `docs/impl/03-lexical-analysis.md`.
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                                                         |
//! |------------------------------------|-----------------------------------------------------------------|
//! | add a keyword                      | `enum Keyword`, `Keyword::lookup`, `Keyword::as_str`            |
//! | add an operator / punctuation      | `enum TokenKind` + its spelling in `impl fmt::Display`; then recognise it in `lexer.rs` (`Lexer::token`) |
//! | change "expected X, found Y" texts | `TokenKind::describe`                                           |
//!
//! The full punctuation and keyword set of `.memory/syntax.md` is lexed from
//! M1 on, even where the parser does not accept it yet, so later milestones
//! only touch the parser.
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `enum TokenKind` with data-carrying variants (`Int(i64)`, `Kw(Keyword)`) (*Enums*).
//! - `Option<Keyword>` return from `lookup` (*Option and Result*).
//! - `impl fmt::Display` (*Traits, impl and derive*).
//! - `PartialEq` without `Eq` on `TokenKind`: floats (`f64`) can be NaN,
//!   which is not equal to itself, so full `Eq` is impossible.

use std::fmt;

use crate::span::Span;
use valo_vm::value::quote;

/// Reserved words (syntax.md S2–S25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    Let,
    Fn,
    Def,
    As,
    If,
    Elif,
    Else,
    Then,
    Match,
    And,
    Or,
    Not,
    True,
    False,
    None,
    Import,
    From,
    Pub,
    For,
    In,
    Assert,
    Test,
    Mock,
    Overload,
    /// `self` (C2): the receiver inside a method.
    SelfValue,
    /// `with` (S38): opens a loop over states.
    With,
    /// `on` (S38): a clause of a loop that runs when fields changed.
    On,
    /// `defer` (S38): work for the end of a frame.
    Defer,
}

impl Keyword {
    /// Keyword for an identifier spelling, if reserved.
    pub fn lookup(s: &str) -> Option<Keyword> {
        Some(match s {
            "let" => Keyword::Let,
            "fn" => Keyword::Fn,
            "def" => Keyword::Def,
            "as" => Keyword::As,
            "if" => Keyword::If,
            "elif" => Keyword::Elif,
            "else" => Keyword::Else,
            "then" => Keyword::Then,
            "match" => Keyword::Match,
            "and" => Keyword::And,
            "or" => Keyword::Or,
            "not" => Keyword::Not,
            "true" => Keyword::True,
            "false" => Keyword::False,
            "none" => Keyword::None,
            "import" => Keyword::Import,
            "from" => Keyword::From,
            "pub" => Keyword::Pub,
            "for" => Keyword::For,
            "in" => Keyword::In,
            "assert" => Keyword::Assert,
            "test" => Keyword::Test,
            "mock" => Keyword::Mock,
            "overload" => Keyword::Overload,
            "self" => Keyword::SelfValue,
            "with" => Keyword::With,
            "on" => Keyword::On,
            "defer" => Keyword::Defer,
            _ => return None,
        })
    }

    /// Source spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Keyword::Let => "let",
            Keyword::Fn => "fn",
            Keyword::Def => "def",
            Keyword::As => "as",
            Keyword::If => "if",
            Keyword::Elif => "elif",
            Keyword::Else => "else",
            Keyword::Then => "then",
            Keyword::Match => "match",
            Keyword::And => "and",
            Keyword::Or => "or",
            Keyword::Not => "not",
            Keyword::True => "true",
            Keyword::False => "false",
            Keyword::None => "none",
            Keyword::Import => "import",
            Keyword::From => "from",
            Keyword::Pub => "pub",
            Keyword::For => "for",
            Keyword::In => "in",
            Keyword::Assert => "assert",
            Keyword::Test => "test",
            Keyword::Mock => "mock",
            Keyword::Overload => "overload",
            Keyword::SelfValue => "self",
            Keyword::With => "with",
            Keyword::On => "on",
            Keyword::Defer => "defer",
        }
    }
}

/// Token kinds.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// Integer literal (already range-checked).
    Int(i64),
    /// Float literal (parsed from M3 on).
    Float(f64),
    /// Identifier, including `_` and capitalised constructor names.
    Ident(String),
    /// Reserved word.
    Kw(Keyword),
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `**`
    StarStar,
    /// `/`
    Slash,
    /// `//`
    SlashSlash,
    /// `%`
    Percent,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `,`
    Comma,
    /// `.`
    Dot,
    /// `:`
    Colon,
    /// `::` (paths: `int::parse`, S26)
    ColonColon,
    /// `=`
    Eq,
    /// `==`
    EqEq,
    /// `!=`
    NotEq,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `->` (types)
    Arrow,
    /// `=>` (lambdas)
    FatArrow,
    /// `~>` (match arms)
    SquigArrow,
    /// `|>` (pipe)
    PipeGt,
    /// `|` (unions, process pipes)
    Bar,
    /// `!` (result types)
    Bang,
    /// `?` (error propagation)
    Question,
    /// `@` (decorators, S31)
    At,
    /// `\` (split, S34)
    Backslash,
    /// `\*` (join)
    BackslashStar,
    /// `\?` (found?)
    BackslashQuestion,
    /// `\??` (find all)
    BackslashQuestion2,
    /// `\-` (remove)
    BackslashMinus,
    /// `\/` (replace)
    BackslashSlash,
    /// Opening `'` (or `r'`) of a string literal (M7). A string is
    /// `StrStart (StrText | InterpStart <tokens> InterpEnd)* StrEnd`.
    StrStart,
    /// Literal text inside a string, escapes already decoded.
    StrText(String),
    /// `{` opening an interpolated expression inside a string.
    InterpStart,
    /// `:spec` before that `}` (S34): what stands after the `:`.
    Format(String),
    /// `}` closing an interpolated expression.
    InterpEnd,
    /// Closing `'` of a string literal.
    StrEnd,
    /// `re'…'` (S24): what stands between the quotes.
    Regex(String),
    /// `$(` (false) or `$&(` (true, in the background) opening a command
    /// (S37). A command is `CmdStart (CmdText | InterpStart <tokens>
    /// InterpEnd | CmdSep | CmdPipe)* CmdEnd`; `{*xs}` is `InterpStart *
    /// xs InterpEnd`.
    CmdStart(bool),
    /// Text of an argument, escapes decoded and quotes removed. Pieces of
    /// one argument follow each other without a `CmdSep`.
    CmdText(String),
    /// Unquoted spaces between two arguments.
    CmdSep,
    /// `|` between two commands of a pipeline.
    CmdPipe,
    /// `)` closing a command.
    CmdEnd,
    /// End of a logical line.
    Newline,
    /// Indentation increased.
    Indent,
    /// Indentation decreased (one per level).
    Dedent,
    /// End of input.
    Eof,
}

impl TokenKind {
    /// Short description for "expected X, found Y" messages.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Int(n) => format!("integer `{n}`"),
            TokenKind::Float(x) => format!("float `{x:?}`"),
            TokenKind::Ident(s) => format!("name `{s}`"),
            TokenKind::Kw(k) => format!("keyword `{}`", k.as_str()),
            TokenKind::StrStart => "a string".into(),
            TokenKind::Regex(_) => "a regex".into(),
            TokenKind::StrText(_) => "string text".into(),
            TokenKind::InterpStart => "`{` in a string".into(),
            TokenKind::Format(_) => "a format".into(),
            TokenKind::InterpEnd => "`}` in a string".into(),
            TokenKind::StrEnd => "end of string".into(),
            TokenKind::CmdStart(_) => "a command".into(),
            TokenKind::CmdText(_) => "command text".into(),
            TokenKind::CmdSep => "a space in a command".into(),
            TokenKind::CmdPipe => "`|` in a command".into(),
            TokenKind::CmdEnd => "end of command".into(),
            TokenKind::Newline => "end of line".into(),
            TokenKind::Indent => "indentation".into(),
            TokenKind::Dedent => "end of indented block".into(),
            TokenKind::Eof => "end of file".into(),
            other => format!("`{other}`"),
        }
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            TokenKind::Int(n) => return write!(f, "{n}"),
            TokenKind::Float(x) => return write!(f, "{x:?}"),
            TokenKind::Ident(s) => return f.write_str(s),
            TokenKind::StrText(s) => return write!(f, "STR_TEXT({})", quote(s)),
            TokenKind::Format(s) => return write!(f, "FORMAT({s})"),
            TokenKind::Regex(r) => return write!(f, "re'{r}'"),
            TokenKind::CmdText(s) => return write!(f, "CMD_TEXT({})", quote(s)),
            TokenKind::CmdStart(false) => "CMD_START",
            TokenKind::CmdStart(true) => "CMD_START_BACKGROUND",
            TokenKind::CmdSep => "CMD_SEP",
            TokenKind::CmdPipe => "CMD_PIPE",
            TokenKind::CmdEnd => "CMD_END",
            TokenKind::Kw(k) => k.as_str(),
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::StarStar => "**",
            TokenKind::Slash => "/",
            TokenKind::SlashSlash => "//",
            TokenKind::Percent => "%",
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBracket => "[",
            TokenKind::RBracket => "]",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::Comma => ",",
            TokenKind::Dot => ".",
            TokenKind::Colon => ":",
            TokenKind::ColonColon => "::",
            TokenKind::Eq => "=",
            TokenKind::EqEq => "==",
            TokenKind::NotEq => "!=",
            TokenKind::Lt => "<",
            TokenKind::Le => "<=",
            TokenKind::Gt => ">",
            TokenKind::Ge => ">=",
            TokenKind::Arrow => "->",
            TokenKind::FatArrow => "=>",
            TokenKind::SquigArrow => "~>",
            TokenKind::PipeGt => "|>",
            TokenKind::Bar => "|",
            TokenKind::Bang => "!",
            TokenKind::Question => "?",
            TokenKind::At => "@",
            TokenKind::Backslash => "\\",
            TokenKind::BackslashStar => "\\*",
            TokenKind::BackslashQuestion => "\\?",
            TokenKind::BackslashQuestion2 => "\\??",
            TokenKind::BackslashMinus => "\\-",
            TokenKind::BackslashSlash => "\\/",
            TokenKind::StrStart => "STR_START",
            TokenKind::InterpStart => "INTERP_START",
            TokenKind::InterpEnd => "INTERP_END",
            TokenKind::StrEnd => "STR_END",
            TokenKind::Newline => "NEWLINE",
            TokenKind::Indent => "INDENT",
            TokenKind::Dedent => "DEDENT",
            TokenKind::Eof => "EOF",
        };
        f.write_str(s)
    }
}

/// A token and its source span.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// What it is.
    pub kind: TokenKind,
    /// Where it is.
    pub span: Span,
}
