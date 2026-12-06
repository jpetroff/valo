//! # The parser (`parser.rs`)
//!
//! **What this file is:** the second compiler stage ("syntax analysis"). It
//! reads the token list from the lexer and builds the syntax tree
//! (`ast::Program`), checking that tokens come in a grammatical order.
//!
//! **Pipeline position:** `&[Token]` in → `(ast::Program, Vec<Diagnostic>)`
//! out → `resolve.rs` / `codegen.rs`. Entry point: `parse`.
//!
//! **Textbook chapter:** `docs/impl/04-syntax-analysis.md`.
//!
//! ## Technique
//!
//! - **Recursive descent** for statements, blocks, `if`, `fn` definitions and
//!   type annotations: one method per grammar rule (`program`, `item`,
//!   `let_binding`, `fn_def`, `if_expr`, `branch`, `block`, `type_expr`…).
//! - **Pratt parsing** (top-down operator precedence) for expressions:
//!   `expr(min_bp)` with a *binding power* per operator (`Parser::expr`).
//! - **Error recovery**: on an error the parser records a diagnostic and
//!   skips to the end of the logical line (`sync_line`), so one run reports
//!   several errors.
//!
//! ## Precedence (syntax.md S11, Python order)
//!
//! `|>` < `or` < `and` < `not` < comparisons < `+ -` < `* / // %`
//! < unary `-` < `**` (right-assoc) < call `f(…)`. As in Python, `-2 ** 2`
//! is `-(2 ** 2)`, the right operand of `**` may be negated (`2 ** -1`), and
//! `not a == b` is `not (a == b)`.
//!
//! | operator                   | left bp | right bp | associativity |
//! |----------------------------|---------|----------|---------------|
//! | `|>`                       | 1       | 2        | left          |
//! | `or`                       | 3       | 4        | left          |
//! | `and`                      | 5       | 6        | left          |
//! | prefix `not`               | —       | 7        | prefix        |
//! | `== != < <= > >=`          | 8       | 9        | chained       |
//! | `+` `-`                    | 10      | 11       | left          |
//! | `*` `/` `//` `%`           | 20      | 21       | left          |
//! | prefix `-`                 | —       | 30       | prefix        |
//! | `**`                       | 41      | 40       | right         |
//! | call, `e?`, `x[i]`, `d.k`  | 50      | —        | postfix       |
//!
//! Comparisons *chain* (Python): `a < b <= c` becomes one `Compare` node
//! with two links, not `(a < b) <= c` (`Parser::compare_chain`).
//!
//! Lambdas (S3, M6) are a prefix form: `x =>` (an identifier followed by
//! `=>`) or `( … ) =>` (found by scanning to the matching `)`). The body
//! after `=>` is parsed at the lowest binding power, so it extends as far
//! as possible; `=>` at the end of a line opens an indented block. Inside
//! brackets the lexer suppresses line breaks, so a block-bodied lambda
//! cannot be written directly as a call argument (bind it with `let`).
//!
//! ## Layout: lines, blocks and `if` (syntax.md S6)
//!
//! - A block is `NEWLINE INDENT item+ DEDENT` after a `:` of `if`/`elif`/`else`
//!   (`Parser::branch`) or directly after a `fn` header line, which takes no
//!   `:` (`Parser::fn_def`); its last item must be an expression (E0104).
//! - The lexer emits `NEWLINE` *before* `DEDENT`, so an expression that ends
//!   with a block has already consumed its line: `end_of_line` accepts a
//!   just-consumed `DEDENT`.
//! - In the block form of `if`, `elif`/`else` start a new line. After an
//!   inline branch (`if c: a`) the token stream is `… a NEWLINE else …`, so
//!   `NEWLINE` followed by `elif`/`else` is skipped (`skip_newline_before_else`).
//! - The `elif`/`else` lines may all stand one level deeper than the `if`
//!   line: `[NEWLINE] INDENT elif … [NEWLINE] DEDENT` (`Chain`, `if_arms`,
//!   `lined_up`, `close_continuation`). An expression that ended with a
//!   `DEDENT` (a block or such a chain) takes no more infix operators, so
//!   the next line is never joined to it.
//! - Both branches are required (plan D22); a missing `else` is E0102.
//!
//! ## Where to change things
//!
//! | I want to…                                  | Look at                                               |
//! |---------------------------------------------|-------------------------------------------------------|
//! | add a binary operator / change precedence   | `Parser::expr`, the `match t.kind` table (`Infix`, `l_bp`, `r_bp`) |
//! | add a prefix form (literals, lambdas)       | `Parser::prefix`                                      |
//! | change lambda syntax (S3)                   | `paren_lambda_ahead`, `lambda_params`, `lambda_rest`  |
//! | change `if` syntax                          | `if_expr`, `if_block_rest`, `if_arms`, `else_part`, `branch` |
//! | add postfix forms (`.field`, `[i]`)         | `Parser::expr` loop (calls: `call_args`, `?`: `Infix::Try`, `.`: `field_name`, `->`: `method_name`) |
//! | change list, dict or tuple literals         | `list`, `dict`, `tuple`, `comprehension`              |
//! | change call arguments (keywords, `_`)       | `call_args`                                           |
//! | change `fn` definitions / bodies            | `fn_def`, `params`, `colon_after_fn_header`, `missing_fn_body` |
//! | change type definitions (S8)                | `type_def`, `members`, `field`, `method`              |
//! | change imports (S26)                        | `import`, `import_path`, `late_import`                |
//! | add a decorator                             | `Parser::decorators` (S31)                   |
//! | add statements                              | `Parser::item` (dispatch on the first token; see `let_binding`) |
//! | change type annotation syntax               | `type_expr`, `type_result`, `type_union`, `type_primary` |
//! | add a construct with an indented body       | call `branch` (or `block`) after its `:`              |
//! | change `match`, clauses or patterns         | `match_expr`, `clauses`, `arm`, `pattern_inner`       |
//! | change error recovery                       | `sync_line`, `skip_block`                             |
//!
//! Syntax error codes: E0101 unexpected token, E0102 `if` without `else`,
//! E0103 unclosed `(`, E0104 block ends with a `let`/`fn`, E0105 nesting too
//! deep, E0410 missing parameter or return annotation (S13), E0606 text pattern, E0423 required
//! parameter after a defaulted one (S19), E0803 and E0804 decorators
//! (S31), E0009 construct not supported yet.
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `type PResult<T> = Result<T, Failed>` — a type alias; `Failed` is a
//!   marker meaning "an error was already recorded" (*Option and Result*).
//! - `?` to bail out of nested parsing functions on the first error (*Option and Result*).
//! - `Box::new(expr)` to put child nodes on the heap (*Ownership and borrowing*).
//! - nested or-patterns: `TokenKind::Kw(Keyword::And | Keyword::Or)` (*Pattern matching*).
//! - `.clone()` of a token to keep it while advancing (*Ownership and borrowing*).

use std::borrow::Cow;

use regex_syntax::ast::{Ast, GroupKind, RepetitionKind, RepetitionRange};
use valo_vm::text::HoleType;

use crate::ast::{
    Arg, Arm, BinOp, Binding, Clause, CmdArg, CmpLink, CmpOp, DefBody, Defer, Expr, ExprKind,
    FnDef, Hole, INDEX_METHOD, Import, ImportName, ImportPath, ImportWhat, Item, Lambda,
    LambdaOrigin, LogicOp, Match, NodeId, On, OnLine, Param, Path, Pattern, PatternKind, Program,
    SELF, StateDecl, StrPart, TextOp, TextPat, TextSource, TypeDef, TypeExpr, TypeKind, UnaryOp,
    With, WithHead,
};
use crate::diagnostic::Diagnostic;
use crate::lexer::bad_format;
use crate::span::Span;
use crate::token::{Keyword, Token, TokenKind};
use valo_vm::suggest::suggest;

/// Binding power of prefix `-`: binds tighter than `*`, looser than `**`.
const PREFIX_NEG_BP: u8 = 30;
/// Deepest allowed recursion of `Parser::expr` (and of `type_expr`). Every
/// later pass recurses over the tree too, so the limit keeps the compiler
/// from overflowing its stack on pathological input (E0105). Each level of
/// `(1 + (…))` costs two (the group, then the right operand), so this allows
/// about 100 nested parentheses.
pub const MAX_DEPTH: u32 = 200;

/// Binding power of prefix `not`: looser than comparisons, tighter than `and`.
const PREFIX_NOT_BP: u8 = 7;
/// Left binding power of the comparison operators; operands are parsed at
/// `CMP_BP + 1`, so a comparison never swallows another comparison.
const CMP_BP: u8 = 8;

/// Left binding power of a call's `(`: tighter than every operator.
const CALL_BP: u8 = 50;

/// What an infix token does (rows of the Pratt table in `Parser::expr`).
enum Infix {
    Arith(BinOp),
    Logic(LogicOp),
    Compare,
    Pipe,
    Call,
    Try,
    /// `xs[i]` (M8).
    Index,
    Field,
    /// `x->f(…)` (C2).
    Method,
    /// `x in xs` / `x not in xs` (M8); `true` = `not in`.
    In(bool),
    /// `s \ p`, … (S34).
    Text(TextOp),
}

/// The comparison operator a token spells, if any.
fn cmp_op(kind: &TokenKind) -> Option<CmpOp> {
    Some(match kind {
        TokenKind::EqEq => CmpOp::Eq,
        TokenKind::NotEq => CmpOp::Ne,
        TokenKind::Lt => CmpOp::Lt,
        TokenKind::Le => CmpOp::Le,
        TokenKind::Gt => CmpOp::Gt,
        TokenKind::Ge => CmpOp::Ge,
        _ => return None,
    })
}

/// Parse a token stream (which must end with `EOF`).
pub fn parse(tokens: &[Token]) -> (Program, Vec<Diagnostic>) {
    parse_from(tokens, 0)
}

/// [`parse`], with `NodeId`s from `first_id` on. The files of one program
/// each start where the previous one ended (`Program::next_id`), so that one
/// set of side tables (`resolve::Resolved`) can serve all of them.
pub fn parse_from(tokens: &[Token], first_id: u32) -> (Program, Vec<Diagnostic>) {
    parse_file(tokens, first_id, false)
}

/// Parse a file of `std/`, which may have `pub fn`s without a body
/// (`FnDef::native`) and methods of built-in types.
pub fn parse_std(tokens: &[Token], first_id: u32) -> (Program, Vec<Diagnostic>) {
    parse_file(tokens, first_id, true)
}

fn parse_file(tokens: &[Token], first_id: u32, header: bool) -> (Program, Vec<Diagnostic>) {
    let mut p = Parser {
        tokens: Cow::Borrowed(tokens),
        pos: 0,
        diags: Vec::new(),
        next_id: first_id,
        depth: 0,
        header,
    };
    let program = p.program();
    (program, p.diags)
}

/// The operators that a type can define as methods (C3): the name of the
/// method.
fn operator_name(t: &TokenKind) -> Option<&'static str> {
    Some(match t {
        TokenKind::Plus => "+",
        TokenKind::Minus => "-",
        TokenKind::Star => "*",
        TokenKind::Slash => "/",
        TokenKind::SlashSlash => "//",
        TokenKind::Percent => "%",
        TokenKind::StarStar => "**",
        TokenKind::Lt => "<",
        TokenKind::Le => "<=",
        _ => return None,
    })
}

/// A method of a `def` with type variables (S36): it has them too, before its
/// own, and `self` is the type with them as arguments: `tree<T>`.
fn generic_method(m: &mut FnDef, vars: &[(String, Span)]) {
    let mut all = vars.to_vec();
    all.append(&mut m.type_params);
    m.type_params = all;
    let receiver = m.params.first_mut().and_then(|p| p.ann.as_mut());
    if let Some(TypeExpr {
        kind: kind @ TypeKind::Name(_),
        ..
    }) = receiver
    {
        let TypeKind::Name(name) = std::mem::replace(kind, TypeKind::Unit) else {
            unreachable!("matched above")
        };
        let args = vars
            .iter()
            .map(|(v, at)| TypeExpr {
                span: *at,
                kind: TypeKind::Name(v.clone()),
            })
            .collect();
        *kind = TypeKind::Generic(name, args);
    }
}

/// E0101 for an operator after `fn` that cannot be defined (here).
fn not_a_method_operator(t: &Token, method: bool) -> Option<Diagnostic> {
    let help = match t.kind {
        TokenKind::EqEq | TokenKind::NotEq if method => {
            "`==` and `!=` compare all fields of a value; that cannot be changed"
        }
        TokenKind::Gt | TokenKind::Ge if method => {
            "`a > b` is `b < a`, and `a >= b` is `b <= a`: define `<` and `<=`"
        }
        TokenKind::Backslash
        | TokenKind::BackslashStar
        | TokenKind::BackslashQuestion
        | TokenKind::BackslashQuestion2
        | TokenKind::BackslashMinus
        | TokenKind::BackslashSlash => "the text operators work on str and list only",
        _ if !method && operator_name(&t.kind).is_some() => {
            "operators are methods: define them in the block of a `def`"
        }
        _ => return None,
    };
    Some(
        Diagnostic::new(
            "E0101",
            format!("{} cannot be defined here", t.kind.describe()),
            t.span,
        )
        .label("expected a name")
        .help(help),
    )
}

/// Marker: a diagnostic was recorded; the caller should recover.
// RUST: a struct with no fields carries no data; it only says "failed".
struct Failed;

/// The decorators above a fn (S31).
#[derive(Default)]
struct Decorators {
    /// The first one: its name and span.
    first: Option<(String, Span)>,
    /// `@tail`.
    tail: Option<Span>,
    /// `@acc` and its accumulators.
    acc: Option<(Span, Vec<Param>)>,
    /// `@state(keep=n)` (S38).
    state: Option<StateDecl>,
}

/// Help of E0803.
const DECORATORS: &str =
    "the decorators are `@acc(name = start)` and `@tail` above a fn, `@state(keep=n)` above a def";

/// The largest `keep` of `@state` (S38).
pub const MAX_KEEP: i64 = 1024;

/// What every arm of a `match`, or every clause of a fn, must look like.
struct ArmShape<'n> {
    /// Number of patterns.
    count: usize,
    /// For clauses: name of the fn and its span.
    of: Option<(&'n str, Span)>,
}

/// Where the `elif`/`else` lines of a block-form `if` stand (syntax.md §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chain {
    /// None seen yet: after the first arm, either layout may follow.
    First,
    /// At the indentation of the line holding the `if`.
    Aligned,
    /// All one level deeper: `INDENT` before the first, `DEDENT` after the
    /// chain (`Parser::close_continuation`).
    Indented,
}

/// Result of a parsing function.
type PResult<T> = Result<T, Failed>;

/// Parser state: a cursor over the token slice.
struct Parser<'t> {
    /// Borrowed until a `>=` that closes type arguments is split (`close_angle`).
    tokens: Cow<'t, [Token]>,
    /// Index of the current token.
    pos: usize,
    diags: Vec<Diagnostic>,
    /// Next `NodeId` to hand out.
    next_id: u32,
    /// Current expression/type nesting depth (see `MAX_DEPTH`).
    depth: u32,
    /// A std header: a `fn` needs no body.
    header: bool,
}

impl Parser<'_> {
    // ---- cursor helpers ------------------------------------------------

    /// The current token (EOF forever once the end is reached).
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    /// Consume and return the current token.
    fn bump(&mut self) -> Token {
        let t = self.peek().clone();
        if t.kind != TokenKind::Eof {
            self.pos += 1;
        }
        t
    }

    /// A fresh node id.
    fn id(&mut self) -> NodeId {
        self.next_id += 1;
        NodeId(self.next_id - 1)
    }

    /// Record a diagnostic and return the `Failed` marker, so callers can
    /// write `return Err(self.error(...))`.
    fn error(&mut self, d: Diagnostic) -> Failed {
        self.diags.push(d);
        Failed
    }

    // ---- statements ----------------------------------------------------

    /// program := (NEWLINE | import)* (NEWLINE | item)* EOF
    fn program(&mut self) -> Program {
        let mut imports = Vec::new();
        let mut items = Vec::new();
        loop {
            match self.peek().kind {
                TokenKind::Eof => break,
                TokenKind::Newline | TokenKind::Dedent => {
                    self.bump();
                }
                TokenKind::Indent => {
                    // No construct opens a block yet, so any indentation at
                    // top level is an error.
                    let span = self.peek().span;
                    self.diags.push(
                        Diagnostic::new("E0101", "unexpected indentation", span)
                            .label("this line is indented, but no block was opened"),
                    );
                    self.skip_block();
                }
                TokenKind::Kw(Keyword::Import | Keyword::From) => {
                    let late = !items.is_empty();
                    match self.import() {
                        Ok(import) => {
                            if late {
                                self.late_import(import.span);
                            }
                            match self.end_of_line() {
                                Ok(()) => imports.push(import),
                                Err(Failed) => self.sync_line(),
                            }
                        }
                        Err(Failed) => self.sync_line(),
                    }
                }
                _ => match self.item(true) {
                    Ok(item) => items.push(item),
                    Err(Failed) => self.sync_line(),
                },
            }
        }
        Program {
            imports,
            items,
            next_id: self.next_id,
        }
    }

    /// ```text
    /// import := 'import' module ('as' NAME)?
    ///         | 'from' module 'import' import_name (',' import_name)* ','?
    /// import_name := NAME ('as' NAME)?
    /// ```
    fn import(&mut self) -> PResult<Import> {
        let kw = self.bump();
        let path = self.import_path(&kw)?;
        let what = if kw.kind == TokenKind::Kw(Keyword::Import) {
            let alias = self.import_alias()?;
            // The module's name must be usable before `::`.
            if alias.is_none() && Keyword::lookup(path.module_name()).is_some() {
                let d = Diagnostic::new(
                    "E0101",
                    format!(
                        "`{}` is a keyword and cannot name a module",
                        path.module_name()
                    ),
                    path.span,
                )
                .label("needs another name")
                .help(format!("write `import {} as …`", path.text));
                return Err(self.error(d));
            }
            ImportWhat::Module { alias }
        } else {
            self.expect(&TokenKind::Kw(Keyword::Import), "`import`")?;
            let mut names = Vec::new();
            loop {
                let (name, span) = self.import_name_token("a name to import")?;
                let alias = self.import_alias()?;
                names.push(ImportName { name, span, alias });
                if self.peek().kind != TokenKind::Comma {
                    break;
                }
                self.bump();
                // A trailing comma is allowed.
                if matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof) {
                    break;
                }
            }
            ImportWhat::Names(names)
        };
        let last = self.tokens[self.pos - 1].span;
        Ok(Import {
            span: kw.span.to(last),
            path,
            what,
        })
    }

    /// `module := NAME | ('.' | '..') '/' ('..' '/')* (NAME '/')* NAME`.
    /// The lexer has no path token, so this joins the pieces, which must
    /// touch each other: `./lib/json` is `.` `/` `lib` `/` `json`.
    fn import_path(&mut self, kw: &Token) -> PResult<ImportPath> {
        let first = self.peek().clone();
        if let TokenKind::Ident(name) = &first.kind {
            if name != "_" {
                self.bump();
                let next = self.peek().clone();
                if matches!(next.kind, TokenKind::Slash | TokenKind::Dot) {
                    return Err(self.error(
                        Diagnostic::new(
                            "E0101",
                            format!("expected end of line, found {}", next.kind.describe()),
                            next.span,
                        )
                        .label("unexpected here")
                        .help("the path of a file starts with `./` or `../`"),
                    ));
                }
                return Ok(ImportPath {
                    text: name.clone(),
                    span: first.span,
                });
            }
        }
        let mut text = String::new();
        let mut span = first.span;
        // Whether the last piece was a name or dots; `/` comes next.
        let mut after_part = false;
        // Whether a name was seen (dots may only come before names).
        let mut named = false;
        loop {
            let t = self.peek().clone();
            if !text.is_empty() && t.span.start != span.end {
                break;
            }
            match &t.kind {
                TokenKind::Slash if after_part => {
                    text.push('/');
                    after_part = false;
                }
                TokenKind::Dot if !named && !after_part => {
                    text.push('.');
                    let next = &self.tokens[(self.pos + 1).min(self.tokens.len() - 1)];
                    if next.kind == TokenKind::Dot && next.span.start == t.span.end {
                        text.push('.');
                        span = span.to(next.span);
                        self.bump();
                    }
                    after_part = true;
                }
                // Keywords are fine as directory names.
                TokenKind::Ident(name) if !after_part && !text.is_empty() && name != "_" => {
                    text.push_str(name);
                    (after_part, named) = (true, true);
                }
                TokenKind::Kw(k) if !after_part && !text.is_empty() => {
                    text.push_str(k.as_str());
                    (after_part, named) = (true, true);
                }
                _ => break,
            }
            span = span.to(t.span);
            self.bump();
        }
        if named && after_part {
            if self.peek().kind == TokenKind::Dot && self.peek().span.start == span.end {
                let at = self.peek().span;
                return Err(self.error(
                    Diagnostic::new("E0101", "a module path has no file extension", at)
                        .label("unexpected here")
                        .help(format!("write `{text}`; `.vl` is added")),
                ));
            }
            return Ok(ImportPath { text, span });
        }
        let t = self.peek().clone();
        let mut d = if matches!(t.kind, TokenKind::StrStart) && text.is_empty() {
            Diagnostic::new("E0101", "a module path is not a string", t.span)
                .label("expected a module here")
        } else {
            Diagnostic::new(
                "E0101",
                format!("expected a module, found {}", t.kind.describe()),
                t.span,
            )
            .label("expected a module here")
        };
        d = d.with(kw.span, "import starts here").help(
            "write `./lib/json` for a file (relative to this one, without `.vl`), or the name of a standard module or library",
        );
        Err(self.error(d))
    }

    /// `('as' NAME)?`
    fn import_alias(&mut self) -> PResult<Option<(String, Span)>> {
        if self.peek().kind != TokenKind::Kw(Keyword::As) {
            return Ok(None);
        }
        self.bump();
        self.import_name_token("a name after `as`").map(Some)
    }

    /// A name that an import binds or asks for (not `_`).
    fn import_name_token(&mut self, what: &str) -> PResult<(String, Span)> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Ident(name) if name != "_" => {
                self.bump();
                Ok((name, t.span))
            }
            other => {
                let mut d = Diagnostic::new(
                    "E0101",
                    format!("expected {what}, found {}", other.describe()),
                    t.span,
                )
                .label("expected a name here");
                if other == TokenKind::Star {
                    d = d.help("name each import; there is no `import *`");
                }
                Err(self.error(d))
            }
        }
    }

    /// E0101 for an import below the first item or inside a block.
    fn late_import(&mut self, span: Span) {
        self.diags.push(
            Diagnostic::new("E0101", "imports come first in the file", span)
                .label("import after other code")
                .help("move this line to the top of the file"),
        );
    }

    /// item := ('pub'? (let_binding | fn_def | type_def) | 'overload' fn_def) (NEWLINE | EOF)
    ///       | expr (NEWLINE | EOF)
    ///
    /// `top_level`: a line of the file itself, where `pub` is allowed (S26).
    ///
    /// EXTEND: look at the first token here to dispatch to `test`, …
    fn item(&mut self, top_level: bool) -> PResult<Item> {
        let decorators = self.decorators()?;
        if decorators.first.is_some()
            && matches!(
                self.peek().kind,
                TokenKind::Kw(Keyword::Import | Keyword::From)
            )
        {
            self.misplaced(&decorators, self.peek().span, "this is an import");
            return Err(Failed);
        }
        let public = match self.peek().kind {
            TokenKind::Kw(Keyword::Pub) => Some(self.bump().span),
            _ => None,
        };
        let mut item = match self.peek().kind {
            TokenKind::Kw(Keyword::Let) => Item::Let(self.let_binding()?),
            TokenKind::Kw(Keyword::Fn) => Item::Fn(self.fn_def(false)?),
            TokenKind::Kw(Keyword::Overload) => {
                if let Some(span) = public {
                    self.pub_overload(span);
                }
                let kw = self.bump().span;
                if self.peek().kind == TokenKind::Kw(Keyword::Pub) {
                    let span = self.bump().span;
                    self.pub_overload(span);
                }
                if self.peek().kind != TokenKind::Kw(Keyword::Fn) {
                    let t = self.peek().clone();
                    return Err(self.error(
                        Diagnostic::new(
                            "E0101",
                            format!(
                                "expected `fn` after `overload`, found {}",
                                t.kind.describe()
                            ),
                            t.span,
                        )
                        .label("expected `fn` here"),
                    ));
                }
                let mut d = self.fn_def(false)?;
                d.overload = Some(kw);
                if !top_level {
                    self.diags.push(
                        Diagnostic::new(
                            "E0603",
                            "`overload fn` is only allowed at the top level",
                            kw,
                        )
                        .label("this fn belongs to a block")
                        .help("define the family at the top level of the file"),
                    );
                }
                Item::Fn(d)
            }
            // Only inside a block: `program` handles the top level.
            TokenKind::Kw(Keyword::Import | Keyword::From) if public.is_none() => {
                let import = self.import()?;
                self.late_import(import.span);
                return Err(Failed);
            }
            TokenKind::Kw(Keyword::Def) => {
                let kw = self.peek().span;
                let d = self.type_def()?;
                if !top_level {
                    return Err(self.error(
                        Diagnostic::new("E0101", "`def` is only allowed at the top level", kw)
                            .label("this type belongs to a block")
                            .help("define the type at the top level of the file"),
                    ));
                }
                Item::Def(d)
            }
            _ => match public {
                Some(span) => return Err(self.pub_without_item(span)),
                None => Item::Expr(self.expr(0)?),
            },
        };
        let overload = matches!(&item, Item::Fn(d) if d.overload.is_some());
        if let (Some(span), false) = (public, overload) {
            self.check_pub(span, &item, top_level);
        }
        match &mut item {
            Item::Let(b) => b.public = public.is_some(),
            Item::Fn(d) => d.public = public.is_some(),
            Item::Def(d) => d.public = public.is_some(),
            Item::Expr(_) => {}
        }
        self.decorate(decorators, &mut item);
        self.end_of_line()?;
        Ok(item)
    }

    /// The decorators of a fn (S31): `('@' NAME args? NEWLINE)*`. The next
    /// token is then what they stand above.
    fn decorators(&mut self) -> PResult<Decorators> {
        let mut out = Decorators::default();
        while self.peek().kind == TokenKind::At {
            let at = self.bump().span;
            let t = self.peek().clone();
            let TokenKind::Ident(name) = t.kind else {
                return Err(self.error(
                    Diagnostic::new(
                        "E0803",
                        format!(
                            "expected a decorator after `@`, found {}",
                            t.kind.describe()
                        ),
                        at,
                    )
                    .label("no name here")
                    .help(DECORATORS),
                ));
            };
            self.bump();
            let span = at.to(t.span);
            out.first.get_or_insert((name.clone(), span));
            match name.as_str() {
                "tail" => self.tail_decorator(&mut out, span),
                "acc" => self.acc_decorator(&mut out, span)?,
                "state" => self.state_decorator(&mut out, span)?,
                _ => {
                    let d =
                        Diagnostic::new("E0803", format!("there is no decorator `@{name}`"), span)
                            .label("unknown");
                    self.diags
                        .push(match suggest(&name, &["acc", "state", "tail"]) {
                            Some(s) => d.help(format!("did you mean `@{s}`?")),
                            None => d.help(DECORATORS),
                        });
                    self.skip_args();
                }
            }
            match self.peek().kind {
                TokenKind::Newline => {
                    self.bump();
                }
                TokenKind::Eof => {}
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0803",
                            format!("`@{name}` needs a line of its own"),
                            self.peek().span,
                        )
                        .label("this starts on the same line")
                        .with(span, "the decorator"),
                    );
                    // Most likely the fn itself.
                    break;
                }
            }
            match self.peek().kind {
                TokenKind::Indent => {
                    let d = Diagnostic::new(
                        "E0803",
                        format!("`@{name}` is indented less than the line below it"),
                        span,
                    )
                    .label("this decorator")
                    .help("a decorator has the same indentation as its fn");
                    let failed = self.error(d);
                    self.skip_block();
                    return Err(failed);
                }
                TokenKind::Dedent | TokenKind::Eof => {
                    let d = Diagnostic::new(
                        "E0803",
                        format!("`@{name}` does not stand above a fn"),
                        span,
                    )
                    .label("no fn follows")
                    .help("a decorator stands directly above its fn, with the same indentation");
                    let failed = self.error(d);
                    // `sync_line` must not skip the end of this block.
                    if self.peek().kind == TokenKind::Dedent {
                        self.pos -= 1;
                    }
                    return Err(failed);
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// `@tail`, after its name.
    fn tail_decorator(&mut self, out: &mut Decorators, span: Span) {
        if let Some(open) = self.skip_args() {
            self.diags.push(
                Diagnostic::new("E0803", "`@tail` takes no arguments", open)
                    .label("remove these")
                    .with(span, "the decorator"),
            );
        }
        if let Some(first) = out.tail {
            self.repeated("tail", span, first);
        } else {
            out.tail = Some(span);
        }
    }

    /// `@acc`, after its name: `'(' acc (',' acc)* ','? ')'`,
    /// `acc := NAME (':' type)? '=' expr`. Not `params`: the type may be
    /// missing, the start value may not (E0804).
    fn acc_decorator(&mut self, out: &mut Decorators, span: Span) -> PResult<()> {
        let mut accs = Vec::new();
        let mut close = span;
        let mut empty = true;
        if self.peek().kind == TokenKind::LParen {
            self.bump();
            while self.peek().kind != TokenKind::RParen {
                empty = false;
                self.acc(&mut accs)?;
                if self.peek().kind != TokenKind::RParen {
                    self.expect(&TokenKind::Comma, "`,` or `)`")?;
                }
            }
            close = self.bump().span;
        }
        if empty {
            self.diags.push(
                Diagnostic::new("E0804", "`@acc` without accumulators", span.to(close))
                    .label("nothing is declared here")
                    .help("write `@acc(name = start)`"),
            );
        }
        match &out.acc {
            Some((first, _)) => self.repeated("acc", span, *first),
            None => out.acc = Some((span, accs)),
        }
        Ok(())
    }

    /// `@state`, after its name: `('(' 'keep' '=' INT ','? ')')?` (S38,
    /// 10.2). E0901 for anything else.
    fn state_decorator(&mut self, out: &mut Decorators, span: Span) -> PResult<()> {
        let mut keep = 0;
        if self.peek().kind == TokenKind::LParen {
            self.bump();
            let mut seen = false;
            while self.peek().kind != TokenKind::RParen {
                let t = self.peek().clone();
                let bad = |what: String| {
                    Diagnostic::new("E0901", what, t.span)
                        .help("write `@state` or `@state(keep=n)`, n from 0 to 1024")
                };
                match &t.kind {
                    TokenKind::Ident(n) if n == "keep" && !seen => {}
                    TokenKind::Ident(n) if n == "keep" => {
                        return Err(self.error(bad("`keep` is given twice".into()).label("again")));
                    }
                    k => {
                        let what = format!("`@state` takes `keep = n`, found {}", k.describe());
                        return Err(self.error(bad(what).label("not `keep`")));
                    }
                }
                seen = true;
                self.bump();
                self.expect(&TokenKind::Eq, "`=`")?;
                let v = self.peek().clone();
                let span = v.span;
                let bad = |what: &str| {
                    Diagnostic::new("E0901", what.to_string(), span)
                        .help("`keep` is how many older values a state keeps: 0 to 1024")
                };
                match v.kind {
                    TokenKind::Int(n) if (0..=MAX_KEEP).contains(&n) => keep = n as u16,
                    TokenKind::Int(_) => {
                        self.diags
                            .push(bad("`keep` must be from 0 to 1024").label("out of range"));
                    }
                    _ => {
                        let d = bad("`keep` must be a whole number written out");
                        return Err(self.error(d.label("not a number")));
                    }
                }
                self.bump();
                if self.peek().kind != TokenKind::RParen {
                    self.expect(&TokenKind::Comma, "`)`")?;
                }
            }
            self.bump();
        }
        match out.state {
            Some(first) => self.repeated("state", span, first.span),
            None => out.state = Some(StateDecl { keep, span }),
        }
        Ok(())
    }

    /// One accumulator of `@acc`; not added if it is malformed.
    fn acc(&mut self, accs: &mut Vec<Param>) -> PResult<()> {
        let t = self.peek().clone();
        let TokenKind::Ident(name) = t.kind else {
            return Err(self.error(
                Diagnostic::new(
                    "E0804",
                    format!("expected an accumulator, found {}", t.kind.describe()),
                    t.span,
                )
                .label("expected `name = start` here"),
            ));
        };
        self.bump();
        let ann = if self.peek().kind == TokenKind::Colon {
            self.bump();
            Some(self.type_expr()?)
        } else {
            None
        };
        if self.peek().kind != TokenKind::Eq {
            self.diags.push(
                Diagnostic::new(
                    "E0804",
                    format!("accumulator `{name}` has no start value"),
                    t.span,
                )
                .label("no `= …` after it")
                .help(format!(
                    "the start value is what `{name}` is on every call from outside: `{name} = …`"
                )),
            );
            return Ok(());
        }
        self.bump();
        let start = self.expr(0)?;
        if name == "_" {
            self.diags.push(
                Diagnostic::new("E0804", "an accumulator needs a name", t.span)
                    .label("`_` cannot be read or set"),
            );
            return Ok(());
        }
        accs.push(Param {
            id: self.id(),
            name,
            span: t.span,
            ann,
            default: Some(start),
        });
        Ok(())
    }

    /// E0803: a decorator that the fn already has.
    fn repeated(&mut self, name: &str, span: Span, first: Span) {
        self.diags.push(
            Diagnostic::new("E0803", format!("`@{name}` is given twice"), span)
                .label("second time")
                .with(first, "first time"),
        );
    }

    /// Skip the parenthesised arguments of a decorator in error; returns their
    /// span.
    fn skip_args(&mut self) -> Option<Span> {
        if self.peek().kind != TokenKind::LParen {
            return None;
        }
        let open = self.peek().span;
        let mut depth = 0u32;
        loop {
            let t = self.peek().clone();
            match t.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => depth -= 1,
                TokenKind::Newline | TokenKind::Eof => return Some(open),
                _ => {}
            }
            self.bump();
            if depth == 0 {
                return Some(open.to(t.span));
            }
        }
    }

    /// Give decorators to the item below them; E0803 unless that is a fn
    /// (`@tail`, `@acc`) or a def (`@state`).
    fn decorate(&mut self, decorators: Decorators, item: &mut Item) {
        match item {
            Item::Fn(d) => self.decorate_fn(decorators, d),
            Item::Let(b) => self.misplaced(&decorators, b.name_span, "this is a `let`"),
            Item::Def(d) => self.decorate_def(decorators, d),
            Item::Expr(e) => self.misplaced(&decorators, e.span, "this is an expression"),
        }
    }

    /// `@state` above a def (S38); the others are misplaced there.
    fn decorate_def(&mut self, decorators: Decorators, d: &mut TypeDef) {
        let Some(state) = decorators.state else {
            return self.misplaced(&decorators, d.name_span, "this is a type");
        };
        for (name, span) in [
            ("tail", decorators.tail),
            ("acc", decorators.acc.map(|a| a.0)),
        ] {
            if let Some(span) = span {
                self.diags.push(
                    Diagnostic::new(
                        "E0803",
                        format!("`@{name}` does not stand above a fn"),
                        span,
                    )
                    .label("only a `fn` can have this decorator")
                    .with(d.name_span, "this is a type"),
                );
            }
        }
        if let DefBody::Alias(_) = d.body {
            self.diags.push(
                Diagnostic::new(
                    "E0901",
                    format!(
                        "`@state` needs a record or class, but `{}` is another name for a type",
                        d.name
                    ),
                    state.span,
                )
                .with(d.name_span, "an alias")
                .help("give the type fields: `def name as` with `field: type` lines below"),
            );
            return;
        }
        if let DefBody::Record(fields) = &d.body {
            for f in fields {
                if matches!(f.name.as_str(), "current" | "previous" | "stack") {
                    self.diags.push(
                        Diagnostic::new(
                            "E0901",
                            format!("a `@state` type cannot have a field `{}`", f.name),
                            f.span,
                        )
                        .label("a state has this name itself")
                        .with(state.span, "a state type")
                        .help("`s.current`, `s.previous` and `s.stack` read the state: rename the field"),
                    );
                }
            }
        }
        d.state = Some(state);
    }

    fn decorate_fn(&mut self, decorators: Decorators, d: &mut FnDef) {
        if let Some(state) = decorators.state {
            self.diags.push(
                Diagnostic::new("E0803", "`@state` does not stand above a def", state.span)
                    .label("only a `def` can have this decorator")
                    .with(d.name_span, "this is a fn"),
            );
        }
        if d.native {
            return self.misplaced(&decorators, d.name_span, "this fn is written in Rust");
        }
        d.tail = decorators.tail;
        if let Some((span, accs)) = decorators.acc {
            d.acc_span = Some(span);
            d.accs = accs;
        }
    }

    /// E0803: decorators above something else than a fn.
    fn misplaced(&mut self, decorators: &Decorators, at: Span, what: &str) {
        if let Some((name, span)) = &decorators.first {
            let (target, kw) = match name.as_str() {
                "state" => ("a def", "def"),
                _ => ("a fn", "fn"),
            };
            self.diags.push(
                Diagnostic::new(
                    "E0803",
                    format!("`@{name}` does not stand above {target}"),
                    *span,
                )
                .label(format!("only a `{kw}` can have this decorator"))
                .with(at, what),
            );
        }
    }

    /// `pub` together with `overload`.
    fn pub_overload(&mut self, span: Span) {
        self.diags.push(
            Diagnostic::new("E0101", "`pub` and `overload` do not go together", span)
                .label("remove this `pub`")
                .help("a family is exported as a whole: write `pub` before its first `fn`"),
        );
    }

    /// `pub` before something that cannot be exported.
    fn pub_without_item(&mut self, span: Span) -> Failed {
        let t = self.peek().clone();
        self.error(
            Diagnostic::new(
                "E0101",
                format!(
                    "expected `fn`, `def` or `let` after `pub`, found {}",
                    t.kind.describe()
                ),
                t.span,
            )
            .label("expected `fn`, `def` or `let` here")
            .with(span, "`pub` exports a named item"),
        )
    }

    /// Report a `pub` that has no meaning where it stands.
    fn check_pub(&mut self, span: Span, item: &Item, top_level: bool) {
        if !top_level {
            self.diags.push(
                Diagnostic::new("E0101", "`pub` is only allowed at the top level", span)
                    .label("this item belongs to a block")
                    .help("remove `pub`: a block's names are never visible outside it"),
            );
        } else if let Item::Let(b) = item {
            if b.name == "_" {
                self.diags.push(
                    Diagnostic::new("E0101", "`_` cannot be exported", span)
                        .label("`let _` binds no name"),
                );
            }
        }
    }

    /// The rest of `namespace::name` after `namespace` (token `t`); the
    /// current token is `::`.
    fn path(&mut self, namespace: String, namespace_span: Span) -> PResult<Path> {
        self.bump();
        let t = self.peek().clone();
        let TokenKind::Ident(name) = t.kind else {
            return Err(self.error(
                Diagnostic::new(
                    "E0101",
                    format!("expected a name after `::`, found {}", t.kind.describe()),
                    t.span,
                )
                .label("expected a name here"),
            ));
        };
        self.bump();
        if self.peek().kind == TokenKind::ColonColon {
            let at = self.peek().span;
            return Err(self.error(
                Diagnostic::new("E0101", "a path has only two parts", at)
                    .label("second `::`")
                    .help("write `module::name`"),
            ));
        }
        Ok(Path {
            namespace,
            namespace_span,
            name,
            name_span: t.span,
        })
    }

    /// ```text
    /// type_def := 'def' NAME type_vars? 'as' type                alias
    ///           | 'def' NAME 'as' type NEWLINE INDENT fn_def+ DEDENT        class
    ///           | 'def' NAME 'as' NEWLINE INDENT (field | fn_def)+ DEDENT  record
    /// field    := NAME ':' type ('=' expr)? NEWLINE
    /// ```
    ///
    /// Tagged unions (M13) are E0009. Type variables (`def tree<T> as`, S36)
    /// are also those of the methods. The `span` covers the fields, not the
    /// methods.
    fn type_def(&mut self) -> PResult<TypeDef> {
        let kw = self.bump();
        let t = self.peek().clone();
        let name = match t.kind {
            TokenKind::Ident(name) if name != "_" => name,
            other => {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!(
                            "expected a type name after `def`, found {}",
                            other.describe()
                        ),
                        t.span,
                    )
                    .label("expected a name here"),
                ));
            }
        };
        self.bump();
        if self.header && !self.def_as_follows() {
            return self.builtin_type(kw.span, name, t.span);
        }
        if self.peek().kind == TokenKind::LBracket {
            let at = self.peek().span;
            let failed = self.square_type_args(at, &format!("def {name}<T> as …"));
            return Err(self.skip_def(failed));
        }
        let type_params = match self.type_vars() {
            Ok(vars) => vars,
            Err(failed) => return Err(self.skip_def(failed)),
        };
        self.expect(&TokenKind::Kw(Keyword::As), "`as`")?;
        let mut methods = Vec::new();
        let body = if self.indent_follows() {
            self.bump();
            self.bump();
            match self.peek().kind {
                TokenKind::Bar => {
                    let at = self.peek().span;
                    let failed = self.unsupported("tagged unions are", at);
                    // Back to the INDENT.
                    self.pos -= 1;
                    self.skip_block();
                    return Err(failed);
                }
                _ => {
                    let (fields, m) = self.members(&name, t.span, false);
                    methods = m;
                    DefBody::Record(fields)
                }
            }
        } else {
            match (
                &self.peek().kind,
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
            ) {
                (TokenKind::Newline | TokenKind::Eof, _) => {
                    let at = self.peek().span;
                    return Err(self.error(
                        Diagnostic::new("E0101", "expected a type or indented fields", at)
                            .label("the definition ends here")
                            .help("write a type after `as`, or one field per line below it: `name: type`"),
                    ));
                }
                (TokenKind::Ident(_), Some(TokenKind::LParen)) => {
                    let at = self.peek().span;
                    return Err(self.unsupported("tagged unions are", at));
                }
                _ => {}
            }
            let alias = self.type_expr()?;
            if self.indent_follows() {
                self.bump();
                self.bump();
                methods = self.members(&name, t.span, true).1;
                DefBody::Class(Param {
                    id: self.id(),
                    name: "value".to_string(),
                    span: alias.span,
                    ann: Some(alias),
                    default: None,
                })
            } else {
                DefBody::Alias(alias)
            }
        };
        let end = match &body {
            DefBody::Alias(t) => t.span,
            DefBody::Class(p) => p.span,
            DefBody::Record(fields) => fields.last().map_or(t.span, |p| {
                let ann = p.ann.as_ref().map_or(p.span, |t| t.span);
                p.default.as_ref().map_or(ann, |d| d.span)
            }),
        };
        if !type_params.is_empty() {
            for m in &mut methods {
                generic_method(m, &type_params);
            }
        }
        Ok(TypeDef {
            id: self.id(),
            name,
            name_span: t.span,
            type_params,
            body,
            methods,
            span: kw.span.to(end),
            public: false,
            state: None,
        })
    }

    /// In a std header, after `def name`: the type variables and the methods of
    /// a built-in type (C3). Written as a record without fields.
    fn builtin_type(&mut self, kw: Span, name: String, name_span: Span) -> PResult<TypeDef> {
        if self.peek().kind == TokenKind::Lt {
            while self.bump().kind != TokenKind::Gt {}
        }
        self.expect(&TokenKind::Newline, "the end of the line")?;
        self.expect(&TokenKind::Indent, "indented methods")?;
        let (_, methods) = self.members(&name, name_span, true);
        Ok(TypeDef {
            id: self.id(),
            name,
            name_span,
            type_params: Vec::new(),
            body: DefBody::Record(Vec::new()),
            methods,
            span: kw.to(name_span),
            public: false,
            state: None,
        })
    }

    /// E0009 for valid syntax of a later milestone; `what`: `methods are`.
    fn unsupported(&mut self, what: &str, at: Span) -> Failed {
        self.error(
            Diagnostic::new("E0009", format!("{what} not supported yet"), at)
                .label("not implemented in this version of valo"),
        )
    }

    /// After an error in a `def` line: skip the line and the block below it.
    fn skip_def(&mut self, failed: Failed) -> Failed {
        while !matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof) {
            self.bump();
        }
        if self.indent_follows() {
            self.bump();
            self.skip_block();
        }
        failed
    }

    /// The lines of a `def` block, up to the DEDENT: fields (unless it is a
    /// class) and methods. Errors are recovered line by line.
    fn members(&mut self, def_name: &str, def_span: Span, class: bool) -> (Vec<Param>, Vec<FnDef>) {
        let (mut fields, mut methods) = (Vec::new(), Vec::new());
        loop {
            let failed = match self.peek().kind {
                TokenKind::Dedent => {
                    self.bump();
                    return (fields, methods);
                }
                TokenKind::Eof => return (fields, methods),
                TokenKind::Newline => {
                    self.bump();
                    continue;
                }
                TokenKind::At | TokenKind::Kw(Keyword::Fn | Keyword::Pub | Keyword::Overload) => {
                    match self.method(def_name, def_span) {
                        Ok(m) => {
                            methods.push(m);
                            self.end_of_line().is_err()
                        }
                        Err(Failed) => true,
                    }
                }
                _ => match self.field(def_name, class) {
                    Ok(p) => {
                        fields.push(p);
                        self.end_of_line().is_err()
                    }
                    Err(Failed) => true,
                },
            };
            if failed {
                self.sync_line();
                if self.peek().kind == TokenKind::Indent {
                    self.skip_block();
                }
            }
        }
    }

    /// A method of a `def`: a `fn` that gets a hidden first parameter `self`
    /// of the defined type.
    fn method(&mut self, def_name: &str, def_span: Span) -> PResult<FnDef> {
        let decorators = self.decorators()?;
        if !matches!(
            self.peek().kind,
            TokenKind::Kw(Keyword::Fn | Keyword::Pub | Keyword::Overload)
        ) {
            self.misplaced(&decorators, self.peek().span, "this is not a `fn`");
            return Err(Failed);
        }
        while self.peek().kind != TokenKind::Kw(Keyword::Fn) {
            let t = self.bump();
            let d = match t.kind {
                TokenKind::Kw(Keyword::Pub) => {
                    Diagnostic::new("E0101", "`pub` is not needed here", t.span)
                        .label("remove this `pub`")
                        .help("the methods of a type can be called wherever its values are")
                }
                TokenKind::Kw(Keyword::Overload) => {
                    Diagnostic::new("E0603", "methods cannot be overloaded", t.span)
                        .label("this fn is a method")
                        .help("give it another name, or test the argument with `match`")
                }
                other => Diagnostic::new(
                    "E0101",
                    format!("expected `fn`, found {}", other.describe()),
                    t.span,
                )
                .label("expected `fn` here"),
            };
            let known = d.message.starts_with('`') || d.code == "E0603";
            let failed = self.error(d);
            if !known {
                return Err(failed);
            }
        }
        let mut m = self.fn_def(true)?;
        if !m.name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            // `fn -()` is unary minus (S36).
            let ok = matches!(&m.params[..], [p] if p.default.is_none())
                || (m.name == "-" && m.params.is_empty());
            if !ok {
                self.diags.push(
                    Diagnostic::new(
                        "E0101",
                        format!("operator `{}` needs one parameter", m.name),
                        m.name_span,
                    )
                    .label("the right operand")
                    .help("the left operand is `self`"),
                );
            }
        }
        let receiver = Param {
            id: self.id(),
            name: SELF.to_string(),
            span: m.name_span,
            ann: Some(TypeExpr {
                span: def_span,
                kind: TypeKind::Name(def_name.to_string()),
            }),
            default: None,
        };
        m.params.insert(0, receiver);
        self.decorate_fn(decorators, &mut m);
        Ok(m)
    }

    /// One field line of a record.
    fn field(&mut self, def_name: &str, class: bool) -> PResult<Param> {
        let t = self.peek().clone();
        let name = match t.kind {
            _ if class => {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a method, found {}", t.kind.describe()),
                        t.span,
                    )
                    .label("expected `fn` here")
                    .help("a type after `as` wraps one value; for fields, end the line after `as`"),
                ));
            }
            TokenKind::Ident(name) if name != "_" => name,
            other => {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a field name, found {}", other.describe()),
                        t.span,
                    )
                    .label("expected `name: type` here"),
                ));
            }
        };
        self.bump();
        let ann = if self.peek().kind == TokenKind::Colon {
            self.bump();
            Some(self.type_expr()?)
        } else {
            self.diags.push(
                Diagnostic::new(
                    "E0410",
                    format!("field {name} of {def_name} needs a type, e.g. {name}: int"),
                    t.span,
                )
                .label("missing `: type`"),
            );
            None
        };
        let default = if self.peek().kind == TokenKind::Eq {
            self.bump();
            Some(self.expr(0)?)
        } else {
            None
        };
        Ok(Param {
            id: self.id(),
            name,
            span: t.span,
            ann,
            default,
        })
    }

    /// let_binding := 'let' NAME (':' type)? '=' expr   (syntax.md S5)
    fn let_binding(&mut self) -> PResult<Binding> {
        let kw = self.bump();
        let t = self.bump();
        let TokenKind::Ident(name) = t.kind else {
            return Err(self.error(
                Diagnostic::new(
                    "E0101",
                    format!("expected a name after `let`, found {}", t.kind.describe()),
                    t.span,
                )
                .label("expected a name here")
                .with(kw.span, "binding starts here"),
            ));
        };
        let ann = if self.peek().kind == TokenKind::Colon {
            self.bump();
            Some(self.type_expr()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "`=`")?;
        let init = self.expr(0)?;
        Ok(Binding {
            id: self.id(),
            name,
            name_span: t.span,
            ann,
            init,
            public: false,
        })
    }

    /// `('<' NAME (',' NAME)* ','? '>')?`: the type variables of a `fn` (S20)
    /// or a `def` (S36).
    /// Whether `as` comes next, maybe after type variables `<T, …>`: in a
    /// std header, `def list<T>` without it holds the methods of a built-in
    /// type, `def tree<T> as` is a type of a std module (X4).
    fn def_as_follows(&self) -> bool {
        let mut at = self.pos;
        if self.tokens.get(at).map(|t| &t.kind) == Some(&TokenKind::Lt) {
            while let Some(t) = self.tokens.get(at) {
                at += 1;
                match t.kind {
                    TokenKind::Gt => break,
                    TokenKind::Newline | TokenKind::Eof => return false,
                    _ => {}
                }
            }
        }
        self.tokens.get(at).map(|t| &t.kind) == Some(&TokenKind::Kw(Keyword::As))
    }

    fn type_vars(&mut self) -> PResult<Vec<(String, Span)>> {
        let mut type_params = Vec::new();
        if self.peek().kind != TokenKind::Lt {
            return Ok(type_params);
        }
        self.bump();
        loop {
            let p = self.bump();
            let TokenKind::Ident(tv) = p.kind else {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a type variable, found {}", p.kind.describe()),
                        p.span,
                    )
                    .label("expected a name such as `T` here"),
                ));
            };
            type_params.push((tv, p.span));
            if self.peek().kind == TokenKind::Comma {
                self.bump();
                if self.peek().kind != TokenKind::Gt {
                    continue;
                }
            }
            self.expect(&TokenKind::Gt, "`,` or `>`")?;
            return Ok(type_params);
        }
    }

    /// ```text
    /// fn_def := 'fn' NAME ('<' NAME (',' NAME)* ','? '>')? '(' params ')'
    ///           ('->' type)? fn_body
    /// fn_body := '=' expr                        one-liner
    ///          | '=' NEWLINE INDENT expr DEDENT  one-liner continued below
    ///          | NEWLINE INDENT block            block body (no `:`, S2)
    ///          | NEWLINE INDENT clause+ DEDENT   clauses (S29)
    /// clause := '|' arm
    /// ```
    ///
    /// Missing annotations are reported (E0410, S13) without stopping. A `:`
    /// after the header is reserved for a future meaning and rejected
    /// (`colon_after_fn_header`); a header with no body is rejected by
    /// `missing_fn_body`, except in a std header (`parse_std`). `method`: the
    /// name may be an operator (C3).
    fn fn_def(&mut self, method: bool) -> PResult<FnDef> {
        let kw = self.bump();
        let mut t = self.bump();
        let name = match &t.kind {
            TokenKind::Ident(name) => Some(name.clone()),
            // `fn [](k)`: the method behind `v[k]` (S36).
            TokenKind::LBracket if method && self.peek().kind == TokenKind::RBracket => {
                t.span = t.span.to(self.bump().span);
                Some(INDEX_METHOD.to_string())
            }
            op if method => operator_name(op).map(str::to_string),
            _ => None,
        };
        let Some(name) = name else {
            if let Some(d) = not_a_method_operator(&t, method) {
                return Err(self.error(d));
            }
            if matches!(t.kind, TokenKind::Newline | TokenKind::Eof) {
                self.pos -= usize::from(t.kind != TokenKind::Eof);
            }
            return Err(self.error(
                Diagnostic::new(
                    "E0101",
                    format!(
                        "expected a function name after `fn`, found {}",
                        t.kind.describe()
                    ),
                    t.span,
                )
                .label("expected a name here"),
            ));
        };
        if self.peek().kind == TokenKind::LBracket {
            let at = self.peek().span;
            return Err(self.square_type_args(at, &format!("fn {name}<T>(…)")));
        }
        let type_params = self.type_vars()?;
        self.expect(&TokenKind::LParen, "`(` and the parameters")?;
        let (params, close) = self.params(&name)?;
        let ret = if self.peek().kind == TokenKind::Arrow {
            self.bump();
            Some(self.type_expr()?)
        } else {
            self.diags.push(
                Diagnostic::new(
                    "E0410",
                    format!("fn {name} needs a return type, e.g. -> int"),
                    t.span.to(close),
                )
                .label("add `-> type` after the parameters")
                .help(
                    "every fn declares its return type (use `-> ()` if it returns nothing useful)",
                ),
            );
            None
        };
        let native = self.header && !self.indent_follows() && self.peek().kind != TokenKind::Eq;
        let body = match self.peek().kind {
            TokenKind::Eq => {
                self.bump();
                self.one_liner_body()?
            }
            TokenKind::Newline if self.indent_follows() => {
                self.bump();
                self.bump();
                if self.peek().kind == TokenKind::Bar {
                    self.clauses(&name, t.span, &params)
                } else {
                    self.block()?
                }
            }
            TokenKind::Colon => {
                self.colon_after_fn_header();
                // Recover: parse the body as the old `:` form did, so the
                // error does not cascade into the indented lines below.
                self.branch()?
            }
            TokenKind::Newline | TokenKind::Eof if self.header => Expr {
                id: self.id(),
                span: self.peek().span,
                kind: ExprKind::Unit,
            },
            TokenKind::Newline | TokenKind::Eof => return Err(self.missing_fn_body()),
            _ => {
                let at = self.peek().clone();
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!(
                            "expected `=` or an indented body, found {}",
                            at.kind.describe()
                        ),
                        at.span,
                    )
                    .label("expected `=` (one-line body) or the end of the header line here"),
                ));
            }
        };
        Ok(FnDef {
            id: self.id(),
            name,
            name_span: t.span,
            type_params,
            params,
            ret,
            span: kw.span.to(body.span),
            body,
            public: false,
            overload: None,
            tail: None,
            accs: Vec::new(),
            acc_span: None,
            native,
        })
    }

    /// `params := (param (',' param)* ','?)? ')'`,
    /// `param := NAME (':' type)? ('=' expr)?`.
    /// Returns the parameters and the span of `)`. Parameters with a default
    /// are keyword-only and come after the required ones (S19, E0423).
    fn params(&mut self, fn_name: &str) -> PResult<(Vec<Param>, Span)> {
        let mut params = Vec::new();
        loop {
            if self.peek().kind == TokenKind::RParen {
                return Ok((params, self.bump().span));
            }
            let t = self.bump();
            if t.kind == TokenKind::Kw(Keyword::SelfValue) {
                self.diags.push(
                    Diagnostic::new("E0702", "`self` is not declared", t.span)
                        .label("remove this parameter")
                        .help("every method of a `def` has `self`"),
                );
                if self.peek().kind == TokenKind::Colon {
                    self.bump();
                    self.type_expr()?;
                }
                if self.peek().kind == TokenKind::Comma {
                    self.bump();
                }
                continue;
            }
            let TokenKind::Ident(name) = t.kind else {
                if matches!(t.kind, TokenKind::Newline | TokenKind::Eof) {
                    self.pos -= usize::from(t.kind != TokenKind::Eof);
                }
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a parameter name, found {}", t.kind.describe()),
                        t.span,
                    )
                    .label("expected a parameter name or `)` here"),
                ));
            };
            let ann = if self.peek().kind == TokenKind::Colon {
                self.bump();
                Some(self.type_expr()?)
            } else {
                self.diags.push(
                    Diagnostic::new(
                        "E0410",
                        format!(
                            "parameter {name} of fn {fn_name} needs a type annotation, e.g. {name}: int"
                        ),
                        t.span,
                    )
                    .label("missing `: type`"),
                );
                None
            };
            let default = if self.peek().kind == TokenKind::Eq {
                self.bump();
                Some(self.expr(0)?)
            } else {
                None
            };
            if default.is_none() {
                if let Some(d) = params.iter().find(|p: &&Param| p.default.is_some()) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0423",
                            format!(
                                "required parameter `{name}` comes after a parameter with a default"
                            ),
                            t.span,
                        )
                        .label("no default")
                        .with(d.span, "this parameter has a default")
                        .help("put the required parameters first; parameters with defaults are passed by name"),
                    );
                }
            }
            params.push(Param {
                id: self.id(),
                name,
                span: t.span,
                ann,
                default,
            });
            if self.peek().kind == TokenKind::Comma {
                self.bump();
                continue;
            }
            if self.peek().kind != TokenKind::RParen {
                let at = self.peek().clone();
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected `,` or `)`, found {}", at.kind.describe()),
                        at.span,
                    )
                    .label("expected `,` or `)` here"),
                ));
            }
        }
    }

    /// `:` after a fn header (S2): reported, then consumed so the caller can
    /// still parse the body. The `:` is reserved for a future meaning (e.g. a
    /// short form for declarations), so it is an error rather than optional.
    fn colon_after_fn_header(&mut self) {
        let colon = self.bump();
        self.diags.push(
            Diagnostic::new("E0101", "`fn` bodies do not use `:`", colon.span)
                .label("remove this `:`")
                .help(
                    "start the body on the next, indented line, or use `= expr` for a one-line body",
                ),
        );
    }

    /// A fn header with neither `=` nor an indented block after it (the
    /// current token is the NEWLINE or EOF ending the header). Kept as its
    /// own path: a body-less header may become a declaration later.
    fn missing_fn_body(&mut self) -> Failed {
        let at = self.peek().span;
        self.error(
            Diagnostic::new("E0101", "expected `=` or an indented body", at)
                .label("the fn header ends here without a body")
                .help("indent the body on the lines below the header, or write `= expr`"),
        )
    }

    /// Is the current token a NEWLINE followed by an INDENT (an indented
    /// block starts on the next line)?
    fn indent_follows(&self) -> bool {
        self.peek().kind == TokenKind::Newline
            && self.tokens.get(self.pos + 1).map(|t| &t.kind) == Some(&TokenKind::Indent)
    }

    /// After `=` in a fn header: one expression, either on the same line or
    /// alone on an indented line below (S2, provisional).
    fn one_liner_body(&mut self) -> PResult<Expr> {
        if !self.indent_follows() {
            return self.expr(0);
        }
        self.bump();
        self.bump();
        if self.peek().kind == TokenKind::Bar {
            let d = Diagnostic::new(
                "E0101",
                "clauses come right after the header",
                self.peek().span,
            )
            .label("the header ends with `=`")
            .help("drop the `=`");
            // Recover at the end of the clauses.
            let failed = self.error(d);
            self.pos -= 1;
            self.skip_block();
            return Err(failed);
        }
        let e = self.expr(0)?;
        if self.peek().kind == TokenKind::Newline {
            self.bump();
        }
        if self.peek().kind == TokenKind::Dedent {
            self.bump();
            return Ok(e);
        }
        let at = self.peek().span;
        Err(self.error(
            Diagnostic::new("E0101", "a `=` body is a single expression", at)
                .label("this line continues the body")
                .help("drop the `=` and indent the body below the header for a body with several lines"),
        ))
    }

    /// Consume a token of kind `kind`, or report E0101 "expected {what}".
    fn expect(&mut self, kind: &TokenKind, what: &str) -> PResult<Token> {
        if &self.peek().kind == kind {
            return Ok(self.bump());
        }
        let t = self.peek().clone();
        Err(self.error(
            Diagnostic::new(
                "E0101",
                format!("expected {what}, found {}", t.kind.describe()),
                t.span,
            )
            .label(format!("expected {what} here")),
        ))
    }

    // ---- type annotations ----------------------------------------------

    /// type := result ('->' type)?        `->` is right-associative (S4)
    /// result := union ('!' union)?       `!` binds looser than `|` (S10)
    /// union := primary ('|' primary)*
    fn type_expr(&mut self) -> PResult<TypeExpr> {
        self.enter()?;
        let r = self.type_expr_inner();
        self.depth -= 1;
        r
    }

    fn type_expr_inner(&mut self) -> PResult<TypeExpr> {
        let lhs = self.type_result()?;
        if self.peek().kind != TokenKind::Arrow {
            return Ok(lhs);
        }
        self.bump();
        let ret = self.type_expr()?;
        let span = lhs.span.to(ret.span);
        // `(A, B) -> C` lists parameters; `() -> C` has none.
        let params = match lhs.kind {
            TypeKind::Unit => Vec::new(),
            TypeKind::Tuple(ts) => ts,
            _ => vec![lhs],
        };
        Ok(TypeExpr {
            span,
            kind: TypeKind::Fn(params, Box::new(ret)),
        })
    }

    fn type_result(&mut self) -> PResult<TypeExpr> {
        let ok = self.type_union()?;
        if self.peek().kind != TokenKind::Bang {
            return Ok(ok);
        }
        self.bump();
        let err = self.type_union()?;
        Ok(TypeExpr {
            span: ok.span.to(err.span),
            kind: TypeKind::Result(Box::new(ok), Box::new(err)),
        })
    }

    fn type_union(&mut self) -> PResult<TypeExpr> {
        let mut lhs = self.type_primary()?;
        while self.peek().kind == TokenKind::Bar {
            self.bump();
            let rhs = self.type_primary()?;
            lhs = TypeExpr {
                span: lhs.span.to(rhs.span),
                kind: TypeKind::Union(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    /// primary := NAME ('<' type (',' type)* ','? '>')? | 'none' | '(' ')'
    ///          | '(' type ')' | '(' type (',' type)+ ','? ')'
    fn type_primary(&mut self) -> PResult<TypeExpr> {
        let t = self.bump();
        match t.kind {
            TokenKind::Ident(name) => {
                if self.peek().kind == TokenKind::ColonColon {
                    let path = self.path(name, t.span)?;
                    if self.peek().kind == TokenKind::Lt {
                        self.bump();
                        let (args, close) = self.type_list(&TokenKind::Gt, "`,` or `>`")?;
                        return Ok(TypeExpr {
                            span: path.span().to(close),
                            kind: TypeKind::PathGeneric(path, args),
                        });
                    }
                    return Ok(TypeExpr {
                        span: path.span(),
                        kind: TypeKind::Path(path),
                    });
                }
                if self.peek().kind == TokenKind::LBracket {
                    let at = self.peek().span;
                    return Err(self.square_type_args(at, &format!("{name}<int>")));
                }
                if self.peek().kind != TokenKind::Lt {
                    return Ok(TypeExpr {
                        span: t.span,
                        kind: TypeKind::Name(name),
                    });
                }
                self.bump();
                let (args, close) = self.type_list(&TokenKind::Gt, "`,` or `>`")?;
                Ok(TypeExpr {
                    span: t.span.to(close),
                    kind: TypeKind::Generic(name, args),
                })
            }
            TokenKind::Kw(Keyword::None) => Ok(TypeExpr {
                span: t.span,
                kind: TypeKind::Name("none".into()),
            }),
            TokenKind::LParen => {
                if self.peek().kind == TokenKind::RParen {
                    let close = self.bump();
                    return Ok(TypeExpr {
                        span: t.span.to(close.span),
                        kind: TypeKind::Unit,
                    });
                }
                let first = self.type_expr()?;
                if self.peek().kind == TokenKind::RParen {
                    let close = self.bump();
                    // Grouping: `(int | none)`.
                    return Ok(TypeExpr {
                        span: t.span.to(close.span),
                        kind: first.kind,
                    });
                }
                self.expect(&TokenKind::Comma, "`,` or `)`")?;
                let mut elems = vec![first];
                if self.peek().kind == TokenKind::RParen {
                    // `(A,)`: one-element tuple.
                    let close = self.bump();
                    return Ok(TypeExpr {
                        span: t.span.to(close.span),
                        kind: TypeKind::Tuple(elems),
                    });
                }
                let (rest, close) = self.type_list(&TokenKind::RParen, "`)`")?;
                elems.extend(rest);
                Ok(TypeExpr {
                    span: t.span.to(close),
                    kind: TypeKind::Tuple(elems),
                })
            }
            other => {
                if matches!(other, TokenKind::Newline | TokenKind::Eof) {
                    self.pos -= usize::from(other != TokenKind::Eof);
                }
                Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a type, found {}", other.describe()),
                        t.span,
                    )
                    .label("expected a type here"),
                ))
            }
        }
    }

    /// `type (',' type)* ','? CLOSE`; returns the types and the closer's span.
    fn type_list(
        &mut self,
        close: &TokenKind,
        what: &str,
    ) -> PResult<(Vec<TypeExpr>, crate::span::Span)> {
        let mut out = Vec::new();
        loop {
            out.push(self.type_expr()?);
            if self.peek().kind == TokenKind::Comma {
                self.bump();
                if &self.peek().kind != close {
                    continue;
                }
            }
            if close == &TokenKind::Gt {
                return Ok((out, self.close_angle(what)?));
            }
            let c = self.expect(close, what)?;
            return Ok((out, c.span));
        }
    }

    /// The `>` that closes type arguments; returns its span. A `>=` here is
    /// that `>` and the `=` after it, as in `let xs: list<int>= []`: the
    /// lexer had no way to know, so the token is split in two.
    fn close_angle(&mut self, what: &str) -> PResult<Span> {
        let t = self.peek().clone();
        if t.kind != TokenKind::Ge {
            return Ok(self.expect(&TokenKind::Gt, what)?.span);
        }
        let (start, end) = (t.span.start as usize, t.span.end as usize);
        let pos = self.pos;
        self.tokens.to_mut()[pos] = Token {
            kind: TokenKind::Eq,
            span: Span::new(start + 1, end),
        };
        Ok(Span::new(start, start + 1))
    }

    /// E0101 for type arguments in `[…]`, the spelling before `<…>`.
    fn square_type_args(&mut self, at: Span, example: &str) -> Failed {
        self.error(
            Diagnostic::new(
                "E0101",
                "type arguments are written in `<…>`, not `[…]`",
                at,
            )
            .label("expected `<` here")
            .help(format!("write `{example}`")),
        )
    }

    /// Expect the end of a logical line. A line whose expression ended with
    /// an indented block is already complete: the `NEWLINE` came before the
    /// block's `DEDENT`, which was just consumed.
    fn end_of_line(&mut self) -> PResult<()> {
        match self.peek().kind {
            TokenKind::Newline => {
                self.bump();
                Ok(())
            }
            TokenKind::Eof => Ok(()),
            _ if self.pos > 0 && self.tokens[self.pos - 1].kind == TokenKind::Dedent => Ok(()),
            _ => {
                let t = self.peek().clone();
                Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected end of line, found {}", t.kind.describe()),
                        t.span,
                    )
                    .label("unexpected here"),
                ))
            }
        }
    }

    // ---- error recovery ------------------------------------------------

    /// Skip to just after the next NEWLINE (or to EOF). If the failed line
    /// ended with an indented block, its DEDENT was just consumed and the
    /// cursor is already at the start of the next line: skip nothing.
    fn sync_line(&mut self) {
        if self.pos > 0 && self.tokens[self.pos - 1].kind == TokenKind::Dedent {
            return;
        }
        loop {
            match self.bump().kind {
                TokenKind::Newline | TokenKind::Eof => break,
                TokenKind::Indent => {
                    self.skip_block();
                    break;
                }
                _ => {}
            }
        }
    }

    /// Skip an INDENT ... matching DEDENT region (the INDENT is current).
    fn skip_block(&mut self) {
        let mut depth = 0u32;
        loop {
            match self.bump().kind {
                TokenKind::Indent => depth += 1,
                TokenKind::Dedent => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                TokenKind::Eof => break,
                _ => {}
            }
        }
    }

    // ---- expressions (Pratt) -------------------------------------------

    /// Parse an expression whose operators all bind at least as tightly as
    /// `min_bp`.
    ///
    /// The Pratt loop: parse a prefix (literal, `-x`, `( ... )`), then, while
    /// the next token is an infix operator with left binding power
    /// `l_bp >= min_bp`, consume it and parse its right side with `r_bp`.
    /// `r_bp > l_bp` makes an operator left-associative
    /// (`10 - 4 - 3 = (10 - 4) - 3`); `r_bp < l_bp` makes it right-associative
    /// (`2 ** 3 ** 2 = 2 ** (3 ** 2)`).
    fn expr(&mut self, min_bp: u8) -> PResult<Expr> {
        self.enter()?;
        let r = self.expr_inner(min_bp);
        self.depth -= 1;
        r
    }

    /// Count one nesting level; E0105 beyond `MAX_DEPTH`.
    fn enter(&mut self) -> PResult<()> {
        if self.depth >= MAX_DEPTH {
            let span = self.peek().span;
            return Err(self.error(
                Diagnostic::new("E0105", "expression is nested too deeply", span)
                    .label(format!("more than {MAX_DEPTH} levels of nesting"))
                    .help("split it into several `let` bindings"),
            ));
        }
        self.depth += 1;
        Ok(())
    }

    fn expr_inner(&mut self, min_bp: u8) -> PResult<Expr> {
        let mut lhs = self.prefix()?;
        loop {
            // An expression that ended with a block (or an indented `if`
            // chain) has ended its line: the next line is not an operand.
            if self.pos > 0 && self.tokens[self.pos - 1].kind == TokenKind::Dedent {
                break;
            }
            let t = self.peek().clone();
            // EXTEND: new infix operators get a row here.
            let (op, l_bp, r_bp) = match t.kind {
                TokenKind::Kw(Keyword::Or) => (Infix::Logic(LogicOp::Or), 3, 4),
                TokenKind::Kw(Keyword::And) => (Infix::Logic(LogicOp::And), 5, 6),
                TokenKind::EqEq
                | TokenKind::NotEq
                | TokenKind::Lt
                | TokenKind::Le
                | TokenKind::Gt
                | TokenKind::Ge => (Infix::Compare, CMP_BP, CMP_BP + 1),
                TokenKind::Plus => (Infix::Arith(BinOp::Add), 10, 11),
                TokenKind::Minus => (Infix::Arith(BinOp::Sub), 10, 11),
                TokenKind::Star => (Infix::Arith(BinOp::Mul), 20, 21),
                TokenKind::Slash => (Infix::Arith(BinOp::Div), 20, 21),
                TokenKind::SlashSlash => (Infix::Arith(BinOp::IDiv), 20, 21),
                TokenKind::Percent => (Infix::Arith(BinOp::Mod), 20, 21),
                // Right-associative; the right side starts over at prefix level,
                // which admits `2 ** -1`.
                TokenKind::StarStar => (Infix::Arith(BinOp::Pow), 41, 40),
                TokenKind::PipeGt => (Infix::Pipe, 1, 2),
                TokenKind::LParen => (Infix::Call, CALL_BP, 0),
                // Postfix `?` (S10): as tight as a call, so `f(x)?` and
                // `x |> f(a)?` (whose `?` the desugaring moves outside the
                // pipe) apply it to the call.
                TokenKind::Question => (Infix::Try, CALL_BP, 0),
                // Postfix index `xs[i]` (M8) and `.key` (C0): as tight as a call.
                TokenKind::LBracket => (Infix::Index, CALL_BP, 0),
                TokenKind::Dot => (Infix::Field, CALL_BP, 0),
                // `x->f(…)` (C2).
                TokenKind::Arrow => (Infix::Method, CALL_BP, 0),
                // Membership (S14, M8): comparison precedence, no chaining.
                TokenKind::Kw(Keyword::In) => (Infix::In(false), CMP_BP, CMP_BP + 1),
                TokenKind::Kw(Keyword::Not)
                    if self.tokens.get(self.pos + 1).map(|t| &t.kind)
                        == Some(&TokenKind::Kw(Keyword::In)) =>
                {
                    (Infix::In(true), CMP_BP, CMP_BP + 1)
                }
                // Text operators (S34): like `*`, but `\?` like `in`.
                TokenKind::Backslash => (Infix::Text(TextOp::Split), 20, 21),
                TokenKind::BackslashStar => (Infix::Text(TextOp::Join), 20, 21),
                TokenKind::BackslashQuestion2 => (Infix::Text(TextOp::FindAll), 20, 21),
                TokenKind::BackslashMinus => (Infix::Text(TextOp::Remove), 20, 21),
                TokenKind::BackslashSlash => (Infix::Text(TextOp::Replace), 20, 21),
                TokenKind::BackslashQuestion => (Infix::Text(TextOp::Found), CMP_BP, CMP_BP + 1),
                // Anything else ends the expression (NEWLINE, `)`, ...).
                _ => break,
            };
            if l_bp < min_bp {
                break;
            }
            if !matches!(
                op,
                Infix::Arith(_) | Infix::Logic(_) | Infix::Text(_) | Infix::Pipe
            ) {
                lhs = self.postfix(op, lhs, r_bp)?;
                continue;
            }
            self.bump();
            if let Infix::Text(_) = op {
                self.text_operand_follows(t.span)?;
            }
            let literal = self.peek().kind == TokenKind::StrStart;
            let rhs = self.expr(r_bp)?;
            if let Infix::Text(op) = op
                && literal
            {
                self.no_literal_index(op, &rhs);
            }
            if let Infix::Text(TextOp::Found) = op {
                self.no_chain_after(t.span, "\\?")?;
            }
            let span = lhs.span.to(rhs.span);
            let (lhs_box, rhs_box) = (Box::new(lhs), Box::new(rhs));
            let kind = match op {
                Infix::Arith(op) => ExprKind::Binary {
                    op,
                    op_span: t.span,
                    lhs: lhs_box,
                    rhs: rhs_box,
                },
                Infix::Logic(op) => ExprKind::Logic {
                    op,
                    op_span: t.span,
                    lhs: lhs_box,
                    rhs: rhs_box,
                },
                Infix::Text(op) => ExprKind::Text {
                    op,
                    op_span: t.span,
                    lhs: lhs_box,
                    rhs: rhs_box,
                },
                Infix::Pipe => ExprKind::Pipe {
                    op_span: t.span,
                    lhs: lhs_box,
                    rhs: rhs_box,
                },
                Infix::Compare
                | Infix::Call
                | Infix::Try
                | Infix::Index
                | Infix::Field
                | Infix::Method
                | Infix::In(_) => unreachable!("handled above"),
            };
            lhs = Expr {
                id: self.id(),
                span,
                kind,
            };
        }
        Ok(lhs)
    }

    /// `lhs` with what starts at the current token: a postfix form, `in`, or a
    /// chain of comparisons.
    // Apart from `expr_inner`, whose frame must stay small (200 levels).
    #[inline(never)]
    fn postfix(&mut self, op: Infix, lhs: Expr, r_bp: u8) -> PResult<Expr> {
        if let Infix::Compare = op {
            return self.compare_chain(lhs);
        }
        if let Infix::Try = op {
            let q = self.bump();
            return Ok(Expr {
                id: self.id(),
                span: lhs.span.to(q.span),
                kind: ExprKind::Try(Box::new(lhs)),
            });
        }
        if let Infix::Index = op {
            return self.index_rest(lhs);
        }
        if let Infix::Field = op {
            self.bump();
            let (name, name_span) = self.field_name()?;
            return Ok(Expr {
                id: self.id(),
                span: lhs.span.to(name_span),
                kind: ExprKind::Field {
                    base: Box::new(lhs),
                    name,
                    name_span,
                },
            });
        }
        if let Infix::Method = op {
            let arrow = self.bump().span;
            let (name, name_span) = self.method_name(arrow)?;
            let open = self.bump();
            let (args, close) = self.call_args(open.span)?;
            return Ok(Expr {
                id: self.id(),
                span: lhs.span.to(close),
                kind: ExprKind::MethodCall {
                    recv: Box::new(lhs),
                    name,
                    name_span,
                    args,
                    piped: None,
                },
            });
        }
        if let Infix::In(negated) = op {
            let first = self.bump();
            let op_span = if negated {
                first.span.to(self.bump().span)
            } else {
                first.span
            };
            let rhs = self.expr(r_bp)?;
            self.no_chain_after(op_span, "in")?;
            return Ok(Expr {
                id: self.id(),
                span: lhs.span.to(rhs.span),
                kind: ExprKind::In {
                    op_span,
                    item: Box::new(lhs),
                    coll: Box::new(rhs),
                    negated,
                },
            });
        }
        if let Infix::Call = op {
            let open = self.bump();
            let (args, close) = self.call_args(open.span)?;
            return Ok(Expr {
                id: self.id(),
                span: lhs.span.to(close),
                kind: ExprKind::Call {
                    callee: Box::new(lhs),
                    args,
                    piped: None,
                },
            });
        }
        unreachable!("the caller handles binary operators")
    }

    /// Arguments after `(` (already consumed; its span is `open`):
    ///
    /// ```text
    /// args := (arg (',' arg)* ','?)? ')'
    /// arg  := NAME '=' expr        keyword argument (S19)
    ///       | '_'                  placeholder (S1; accepted from M6)
    ///       | '**' expr            fields of a record (S17, C1)
    ///       | expr                 positional; not after a keyword argument
    /// ```
    ///
    /// Returns the arguments and the span of `)`.
    fn call_args(&mut self, open: Span) -> PResult<(Vec<Arg>, Span)> {
        let mut args = Vec::new();
        let mut seen_keyword = false;
        loop {
            if self.peek().kind == TokenKind::RParen {
                return Ok((args, self.bump().span));
            }
            let next = self.tokens.get(self.pos + 1).map(|t| &t.kind);
            let arg = match (&self.peek().kind, next) {
                (TokenKind::Ident(name), Some(TokenKind::Eq)) => {
                    let name = name.clone();
                    let name_span = self.bump().span;
                    self.bump();
                    seen_keyword = true;
                    Arg::Keyword {
                        name,
                        name_span,
                        value: self.expr(0)?,
                    }
                }
                (TokenKind::Ident(name), Some(TokenKind::Comma | TokenKind::RParen))
                    if name == "_" =>
                {
                    Arg::Placeholder(self.bump().span)
                }
                (TokenKind::StarStar, _) => {
                    let start = self.bump().span;
                    let value = self.expr(0)?;
                    Arg::Spread {
                        span: start.to(value.span),
                        value,
                    }
                }
                _ => {
                    let e = self.expr(0)?;
                    if seen_keyword {
                        return Err(self.error(
                            Diagnostic::new(
                                "E0101",
                                "positional argument after a keyword argument",
                                e.span,
                            )
                            .label("move this argument before the keyword arguments"),
                        ));
                    }
                    Arg::Positional(e)
                }
            };
            args.push(arg);
            if self.peek().kind == TokenKind::Comma {
                self.bump();
                continue;
            }
            if self.peek().kind == TokenKind::RParen {
                continue;
            }
            let at = self.peek().clone();
            let d = if matches!(at.kind, TokenKind::Newline | TokenKind::Eof) {
                Diagnostic::new("E0103", "unclosed `(`", open).label("opened here, never closed")
            } else {
                Diagnostic::new(
                    "E0101",
                    format!("expected `,` or `)`, found {}", at.kind.describe()),
                    at.span,
                )
                .label("expected `,` or `)` here")
                .with(open, "in the call starting here")
            };
            return Err(self.error(d));
        }
    }

    /// `first op1 x1 op2 x2 …` while the next token is a comparison: one
    /// `Compare` node for the whole chain (Python semantics).
    fn compare_chain(&mut self, first: Expr) -> PResult<Expr> {
        let mut rest = Vec::new();
        while let Some(op) = cmp_op(&self.peek().kind) {
            let op_span = self.bump().span;
            let rhs = self.expr(CMP_BP + 1)?;
            rest.push(CmpLink { op, op_span, rhs });
        }
        if let Some(op) = self.membership_ahead() {
            let at = self.peek().span;
            return Err(self.error(unchained(op, at)));
        }
        let span = first
            .span
            .to(rest.last().expect("at least one link").rhs.span);
        Ok(Expr {
            id: self.id(),
            span,
            kind: ExprKind::Compare {
                first: Box::new(first),
                rest,
            },
        })
    }

    /// `[i]` or `[from:to]` after `base` (the current token is `[`).
    // Not inlined: the frame of `expr_inner` must stay small (200 levels).
    #[inline(never)]
    fn index_rest(&mut self, base: Expr) -> PResult<Expr> {
        let open = self.bump().span;
        let from = match self.peek().kind {
            TokenKind::Colon => None,
            _ => Some(self.expr(0)?),
        };
        let index = match from {
            Some(index) if self.peek().kind != TokenKind::Colon => index,
            from => return self.slice_rest(open, base, from),
        };
        let close = self.close_bracket(open, &TokenKind::RBracket, "`]`", "the index")?;
        Ok(Expr {
            id: self.id(),
            span: base.span.to(close),
            kind: ExprKind::Index {
                base: Box::new(base),
                index: Box::new(index),
            },
        })
    }

    /// The rest of `base[from:to]` (S34), from the `:` on.
    fn slice_rest(&mut self, open: Span, base: Expr, from: Option<Expr>) -> PResult<Expr> {
        self.bump();
        let to = match self.peek().kind {
            TokenKind::RBracket => None,
            _ => Some(self.expr(0)?),
        };
        if let TokenKind::Colon | TokenKind::ColonColon = self.peek().kind {
            let at = self.peek().span;
            return Err(self.error(
                Diagnostic::new("E0101", "a slice has no step", at)
                    .label("expected `]` here")
                    .help("write `x[from:to]`"),
            ));
        }
        let close = self.close_bracket(open, &TokenKind::RBracket, "`]`", "the slice")?;
        Ok(Expr {
            id: self.id(),
            span: base.span.to(close),
            kind: ExprKind::Slice {
                base: Box::new(base),
                from: from.map(Box::new),
                to: to.map(Box::new),
            },
        })
    }

    /// `in` or `\?`, if the next token starts such a test.
    fn membership_ahead(&self) -> Option<&'static str> {
        match self.peek().kind {
            TokenKind::Kw(Keyword::In) => Some("in"),
            TokenKind::BackslashQuestion => Some("\\?"),
            TokenKind::Kw(Keyword::Not) => {
                let next = self.tokens.get(self.pos + 1).map(|t| &t.kind);
                (next == Some(&TokenKind::Kw(Keyword::In))).then_some("in")
            }
            _ => None,
        }
    }

    /// After `a in b` or `s \? p`: another comparison or such test would
    /// chain, which valo does not do for them (Python does for `in`); ask for
    /// parentheses (E0101).
    fn no_chain_after(&mut self, op_span: Span, op: &str) -> PResult<()> {
        if cmp_op(&self.peek().kind).is_some() || self.membership_ahead().is_some() {
            let at = self.peek().span;
            return Err(self.error(unchained(op, at).with(op_span, "after this test")));
        }
        Ok(())
    }

    /// E0101 if a text operator (at `op_span`) ends the line.
    #[inline(never)]
    fn text_operand_follows(&mut self, op_span: Span) -> PResult<()> {
        match self.peek().kind {
            TokenKind::Newline => Err(self.error(backslash_at_end(op_span))),
            _ => Ok(()),
        }
    }

    /// E0101 for `s \ ','[0]`: it would index the literal, not the list.
    /// `rhs` starts with a string literal.
    #[inline(never)]
    fn no_literal_index(&mut self, op: TextOp, rhs: &Expr) {
        let mut e = rhs;
        while let ExprKind::Index { base, .. } | ExprKind::Slice { base, .. } = &e.kind {
            e = base;
        }
        if e.id == rhs.id || !matches!(e.kind, ExprKind::Str(_) | ExprKind::Interp(_)) {
            return;
        }
        self.error(
            Diagnostic::new("E0101", "this would index the string literal", rhs.span)
                .label("the index belongs to this string")
                .help(format!(
                    "to index the result, write `(a {op} b)[i]`; to index the string, `a {op} ('…'[i])`",
                    op = op.as_str()
                )),
        );
    }

    /// The method name after `->`; the current token afterwards is `(`.
    fn method_name(&mut self, arrow: Span) -> PResult<(String, Span)> {
        let t = self.peek().clone();
        let TokenKind::Ident(name) = t.kind else {
            return Err(self.error(
                Diagnostic::new(
                    "E0101",
                    format!(
                        "expected a method name after `->`, found {}",
                        t.kind.describe()
                    ),
                    t.span,
                )
                .label("expected a name here"),
            ));
        };
        self.bump();
        if self.peek().kind != TokenKind::LParen {
            let at = self.peek().span;
            return Err(self.error(
                Diagnostic::new("E0101", "a method must be called", at)
                    .label("expected `(` here")
                    .with(arrow, "method call")
                    .help(format!(
                        "write `->{name}()`; for a function value, `x => x->{name}()`; to read a field, `.{name}`"
                    )),
            ));
        }
        Ok((name, t.span))
    }

    /// The name after `.`: an identifier, or a keyword (`d.match`).
    fn field_name(&mut self) -> PResult<(String, Span)> {
        let t = self.peek().clone();
        let name = match t.kind {
            TokenKind::Ident(name) => name,
            TokenKind::Kw(k) => k.as_str().to_string(),
            other => {
                let d = Diagnostic::new(
                    "E0101",
                    format!("expected a key after `.`, found {}", other.describe()),
                    t.span,
                )
                .label("expected a name here");
                let d = match other {
                    TokenKind::Int(n) => {
                        d.help(format!("to index a tuple or list, write `x[{n}]`"))
                    }
                    _ => d.help("`d.name` is short for `d['name']`"),
                };
                return Err(self.error(d));
            }
        };
        self.bump();
        Ok((name, t.span))
    }

    /// The closing bracket `close` of one opened at `open`: E0103 when the
    /// line (or file) ends first, else E0101 "expected `what` after `after`".
    fn close_bracket(
        &mut self,
        open: Span,
        close: &TokenKind,
        what: &str,
        after: &str,
    ) -> PResult<Span> {
        let at = self.peek().clone();
        if at.kind == *close {
            return Ok(self.bump().span);
        }
        let opener = match close {
            TokenKind::RBracket => '[',
            TokenKind::RBrace => '{',
            _ => '(',
        };
        let d = if matches!(at.kind, TokenKind::Newline | TokenKind::Eof) {
            Diagnostic::new("E0103", format!("unclosed `{opener}`"), open)
                .label("opened here, never closed")
        } else {
            Diagnostic::new(
                "E0101",
                format!(
                    "expected {what} after {after}, found {}",
                    at.kind.describe()
                ),
                at.span,
            )
            .label(format!("expected {what} here"))
            .with(open, format!("to close this `{opener}`"))
        };
        Err(self.error(d))
    }

    /// After `[` (already consumed, at `open`): a list literal or a list
    /// comprehension (S14, S15).
    ///
    /// ```text
    /// list   := '[' ']' | '[' expr (',' expr)* ','? ']'
    ///         | '[' expr clause+ ']'
    /// clause := 'for' NAME 'in' expr | 'if' expr
    /// ```
    ///
    /// Line breaks inside the brackets are ignored (the lexer drops them).
    fn list(&mut self, open: Span) -> PResult<Expr> {
        if self.peek().kind == TokenKind::RBracket {
            let close = self.bump().span;
            return Ok(Expr {
                id: self.id(),
                span: open.to(close),
                kind: ExprKind::List(Vec::new()),
            });
        }
        let first = self.expr(0)?;
        if self.peek().kind == TokenKind::Kw(Keyword::For) {
            return self.comprehension(open, None, first);
        }
        let mut items = vec![first];
        while self.peek().kind == TokenKind::Comma {
            self.bump();
            if self.peek().kind == TokenKind::RBracket {
                break;
            }
            items.push(self.expr(0)?);
        }
        let close =
            self.close_bracket(open, &TokenKind::RBracket, "`,` or `]`", "a list element")?;
        Ok(Expr {
            id: self.id(),
            span: open.to(close),
            kind: ExprKind::List(items),
        })
    }

    /// After `{` (already consumed, at `open`): a dict literal or a dict
    /// comprehension (S14, S15, C0).
    ///
    /// ```text
    /// dict  := '{' '}' | '{' entry (',' entry)* ','? '}'
    ///        | '{' entry clause+ '}'
    /// entry := expr ':' expr
    /// ```
    fn dict(&mut self, open: Span) -> PResult<Expr> {
        let mut entries = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            let key = self.expr(0)?;
            let at = self.peek().clone();
            if matches!(at.kind, TokenKind::Newline | TokenKind::Eof) {
                return Err(self.error(
                    Diagnostic::new("E0103", "unclosed `{`", open)
                        .label("opened here, never closed"),
                ));
            }
            if at.kind != TokenKind::Colon {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!(
                            "expected `:` after a dict key, found {}",
                            at.kind.describe()
                        ),
                        at.span,
                    )
                    .label("expected `:` and a value here")
                    .with(open, "in the dict starting here")
                    .help("an entry is written `key: value`; there are no set literals"),
                ));
            }
            self.bump();
            let value = self.expr(0)?;
            if entries.is_empty() && self.peek().kind == TokenKind::Kw(Keyword::For) {
                return self.comprehension(open, Some(key), value);
            }
            entries.push((key, value));
            if self.peek().kind != TokenKind::Comma {
                break;
            }
            self.bump();
        }
        let close = self.close_bracket(open, &TokenKind::RBrace, "`,` or `}`", "a dict entry")?;
        Ok(Expr {
            id: self.id(),
            span: open.to(close),
            kind: ExprKind::Dict(entries),
        })
    }

    /// The clauses of `[elem for x in xs if c …]` or (with a `key`)
    /// `{key: elem for …}`, starting at `for`.
    fn comprehension(&mut self, open: Span, key: Option<Expr>, elem: Expr) -> PResult<Expr> {
        let mut clauses = Vec::new();
        loop {
            match self.peek().kind {
                TokenKind::Kw(Keyword::For) => {
                    self.bump();
                    let t = self.bump();
                    let var = match t.kind {
                        TokenKind::Ident(name) => name,
                        TokenKind::LParen => {
                            return Err(self.error(
                                Diagnostic::new(
                                    "E0009",
                                    "destructuring in a comprehension is not supported yet",
                                    t.span,
                                )
                                .label("not implemented in this version of valo")
                                .help("loop over one name and index the element instead"),
                            ));
                        }
                        other => {
                            return Err(self.error(
                                Diagnostic::new(
                                    "E0101",
                                    format!(
                                        "expected a name after `for`, found {}",
                                        other.describe()
                                    ),
                                    t.span,
                                )
                                .label("expected the loop variable here"),
                            ));
                        }
                    };
                    self.expect(&TokenKind::Kw(Keyword::In), "`in`")?;
                    let iter = self.expr(0)?;
                    clauses.push(Clause::For {
                        var,
                        var_span: t.span,
                        iter,
                    });
                }
                TokenKind::Kw(Keyword::If) => {
                    self.bump();
                    clauses.push(Clause::If(self.expr(0)?));
                }
                _ => break,
            }
        }
        let (close, what) = match key {
            Some(_) => (TokenKind::RBrace, "`for`, `if` or `}`"),
            None => (TokenKind::RBracket, "`for`, `if` or `]`"),
        };
        let close = self.close_bracket(open, &close, what, "a comprehension clause")?;
        Ok(Expr {
            id: self.id(),
            span: open.to(close),
            kind: ExprKind::Comprehension {
                key: key.map(Box::new),
                elem: Box::new(elem),
                clauses,
            },
        })
    }

    // ---- conditionals and blocks ---------------------------------------

    /// After `if` (already consumed as `kw`):
    ///
    /// ```text
    /// if_expr := 'if' expr 'then' expr 'else' expr        inline form
    ///          | 'if' if_block_rest                       block form
    /// ```
    ///
    /// The inline form has no `elif`; nest `if … then … else if …` instead.
    fn if_expr(&mut self, kw: Token) -> PResult<Expr> {
        let cond = self.expr(0)?;
        if self.peek().kind != TokenKind::Kw(Keyword::Then) {
            return self.if_block_rest(kw.span, cond);
        }
        self.bump();
        let then_br = self.expr(0)?;
        if self.peek().kind != TokenKind::Kw(Keyword::Else) {
            return Err(self.missing_else(kw.span));
        }
        self.bump();
        let else_br = self.expr(0)?;
        Ok(self.make_if(kw.span, cond, then_br, else_br))
    }

    /// ```text
    /// if_block_rest := ':' branch ( [INDENT] if_rest [DEDENT] )
    /// if_rest       := 'elif' expr ':' branch if_rest | 'else' ':' branch
    /// ```
    ///
    /// `elif c: …` becomes a nested `If` in the else branch, spanning from
    /// the `elif` keyword. The `elif`/`else` lines either line up with the
    /// line holding the `if`, or all stand one level deeper (a readability
    /// indent, syntax.md §7): then the first is preceded by an `INDENT` and
    /// the chain is followed by its `DEDENT` (`Chain`).
    fn if_block_rest(&mut self, start: Span, cond: Expr) -> PResult<Expr> {
        self.if_arms(start, cond, Chain::First)
    }

    /// `':' branch` and what follows it, for the `if` or `elif` at `start`.
    fn if_arms(&mut self, start: Span, cond: Expr, chain: Chain) -> PResult<Expr> {
        self.expect(&TokenKind::Colon, "`:` or `then` after the condition")?;
        let then_br = self.branch()?;
        let else_br = match chain {
            Chain::First => match self.continuation_indent() {
                Some(indent) => {
                    let r = self.else_part(start, Chain::Indented);
                    self.close_continuation(indent, r)?
                }
                None => self.else_part(start, Chain::Aligned)?,
            },
            _ => {
                self.lined_up(start, chain)?;
                self.else_part(start, chain)?
            }
        };
        Ok(self.make_if(start, cond, then_br, else_br))
    }

    /// `elif …` or `else: …` after an arm of the `if` at `start`.
    fn else_part(&mut self, start: Span, chain: Chain) -> PResult<Expr> {
        self.skip_newline_before_else();
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Kw(Keyword::Elif) => {
                self.bump();
                let c = self.expr(0)?;
                self.if_arms(t.span, c, chain)
            }
            TokenKind::Kw(Keyword::Else) => {
                self.bump();
                self.expect(&TokenKind::Colon, "`:` after `else`")?;
                self.branch()
            }
            _ => Err(self.missing_else(start)),
        }
    }

    /// After the first arm: `[NEWLINE] INDENT` before `elif`/`else` starts
    /// an indented chain. Consumes them and returns the INDENT's index.
    fn continuation_indent(&mut self) -> Option<usize> {
        let at = self.pos + usize::from(self.peek().kind == TokenKind::Newline);
        let indent = self.tokens.get(at).map(|t| &t.kind) == Some(&TokenKind::Indent);
        if !indent || !self.else_at(at + 1) {
            return None;
        }
        self.pos = at + 1;
        Some(at)
    }

    /// Is the token at `i` an `elif` or `else`?
    fn else_at(&self, i: usize) -> bool {
        matches!(
            self.tokens.get(i).map(|t| &t.kind),
            Some(TokenKind::Kw(Keyword::Elif | Keyword::Else))
        )
    }

    /// The end of an indented chain (opened by the INDENT at `indent`): its
    /// DEDENT. `else_br` is the chain parsed so far. After an error, skips
    /// the rest of the chain, so recovery goes on below it.
    fn close_continuation(&mut self, indent: usize, else_br: PResult<Expr>) -> PResult<Expr> {
        let end = self.matching_dedent(indent);
        if else_br.is_err() || end < self.pos {
            // An error was reported. The DEDENT is behind us if a
            // shallower line ended the chain early (`lined_up`).
            self.pos = self.pos.max(end + 1).min(self.tokens.len() - 1);
            return else_br;
        }
        if self.peek().kind == TokenKind::Newline && self.pos + 1 == end {
            self.bump();
        }
        if self.pos == end {
            self.bump();
            return else_br;
        }
        let at = self.pos + usize::from(self.peek().kind == TokenKind::Newline);
        let span = self.tokens[at].span;
        self.diags.push(
            Diagnostic::new("E0101", "unexpected indentation", span)
                .label("indented like the `elif`/`else` lines above")
                .help("only `elif` and `else` lines continue an `if`; unindent this line"),
        );
        self.pos = (end + 1).min(self.tokens.len() - 1);
        Err(Failed)
    }

    /// Index of the DEDENT closing the INDENT at `indent` (or of EOF).
    fn matching_dedent(&self, indent: usize) -> usize {
        let mut depth = 0u32;
        for (i, t) in self.tokens.iter().enumerate().skip(indent) {
            match t.kind {
                TokenKind::Indent => depth += 1,
                TokenKind::Dedent => {
                    depth -= 1;
                    if depth == 0 {
                        return i;
                    }
                }
                TokenKind::Eof => return i,
                _ => {}
            }
        }
        self.tokens.len() - 1
    }

    /// Before the second and later `elif`/`else` of a chain: E0101 if it is
    /// not lined up with the `elif` at `prev`. An indented chain's line at
    /// the `if` line's indentation is parsed on as part of the chain.
    fn lined_up(&mut self, prev: Span, chain: Chain) -> PResult<()> {
        let kind = |i: usize| self.tokens.get(i).map(|t| &t.kind);
        let at = self.pos + usize::from(self.peek().kind == TokenKind::Newline);
        let indent_at = |i: usize| kind(i) == Some(&TokenKind::Indent) && self.else_at(i + 1);
        // `DEDENT elif`, or `DEDENT INDENT elif` between two levels.
        let (deeper, shallower) = match kind(at) {
            Some(TokenKind::Indent) if self.else_at(at + 1) => (true, false),
            Some(TokenKind::Dedent) if chain == Chain::Indented => {
                if self.else_at(at + 1) {
                    (false, true)
                } else if indent_at(at + 1) {
                    (true, true)
                } else {
                    return Ok(());
                }
            }
            _ => return Ok(()),
        };
        let kw = &self.tokens[at + usize::from(shallower) + usize::from(deeper)];
        let d = Diagnostic::new(
            "E0101",
            format!("`{}` is not lined up with the `elif` above", kw.kind),
            kw.span,
        )
        .label(if shallower {
            "indented less"
        } else {
            "indented more"
        })
        .with(prev, "the `elif` above")
        .help("the `elif` and `else` lines of one `if` have the same indentation");
        let failed = self.error(d);
        self.pos = at;
        if shallower {
            // The chain's DEDENT.
            self.bump();
            if !deeper {
                // Go on with this line.
                return Ok(());
            }
        }
        if chain == Chain::Aligned || shallower {
            // A level of the line's own: skip it.
            self.skip_block();
        }
        Err(failed)
    }

    fn make_if(&mut self, start: Span, cond: Expr, then_br: Expr, else_br: Expr) -> Expr {
        Expr {
            id: self.id(),
            span: start.to(else_br.span),
            kind: ExprKind::If {
                cond: Box::new(cond),
                then_br: Box::new(then_br),
                else_br: Box::new(else_br),
            },
        }
    }

    /// E0102 (plan D22): every `if` needs an `else`, since its value may be used.
    fn missing_else(&mut self, if_span: Span) -> Failed {
        let at = self.peek().span;
        self.error(
            Diagnostic::new("E0102", "`if` without `else`", if_span)
                .label("this `if` has no `else` branch")
                .with(at, "expected `elif` or `else` here")
                .help("an `if` is an expression and needs a value in both cases: add `else: …`"),
        )
    }

    /// After an inline branch (`if c: a`), `elif`/`else` on the next line
    /// arrive as `NEWLINE elif …`; drop that NEWLINE.
    fn skip_newline_before_else(&mut self) {
        let next_is_else = matches!(
            self.tokens.get(self.pos + 1).map(|t| &t.kind),
            Some(TokenKind::Kw(Keyword::Elif | Keyword::Else))
        );
        if self.peek().kind == TokenKind::Newline && next_is_else {
            self.bump();
        }
    }

    /// branch := NEWLINE INDENT block | expr      (the body after a `:`)
    fn branch(&mut self) -> PResult<Expr> {
        if !self.indent_follows() {
            return self.expr(0);
        }
        self.bump();
        self.bump();
        self.block()
    }

    /// After `with` (S38, 10.4):
    ///
    /// ```text
    /// with := 'with' head (',' head)* ['while' expr] ':' branch
    /// head := expr 'as' NAME
    /// ```
    ///
    /// `while` is not a keyword: only here, after a head, does it start the
    /// condition.
    fn with_expr(&mut self, kw: Token) -> PResult<Expr> {
        let mut heads = Vec::new();
        loop {
            let value = self.expr(0)?;
            self.expect(
                &TokenKind::Kw(Keyword::As),
                "`as` and a name after the state",
            )?;
            let (name, name_span) = self.import_name_token("the name of the state")?;
            heads.push(WithHead {
                value,
                name,
                name_span,
            });
            if self.peek().kind != TokenKind::Comma {
                break;
            }
            self.bump();
        }
        // `key=k` (10.8): `key` is no keyword.
        let is_key = matches!(&self.peek().kind, TokenKind::Ident(w) if w == "key")
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| t.kind == TokenKind::Eq);
        let key = if is_key {
            self.bump();
            self.bump();
            Some(self.expr(0)?)
        } else {
            None
        };
        let cond = match &self.peek().kind {
            TokenKind::Ident(w) if w == "while" => {
                self.bump();
                Some(self.expr(0)?)
            }
            _ => None,
        };
        self.expect(&TokenKind::Colon, "`:` after the `with` header")?;
        let body = self.branch()?;
        Ok(Expr {
            id: self.id(),
            span: kw.span.to(body.span),
            kind: ExprKind::With(Box::new(With {
                heads,
                key,
                cond,
                body,
            })),
        })
    }

    /// After `defer` (S38, 10.4):
    ///
    /// ```text
    /// defer  := 'defer' ['(' option (',' option)* ')'] ( NEWLINE INDENT block | expr )
    /// option := ('after' | 'key') '=' expr
    /// ```
    ///
    /// Other options are E0908; the work is parsed anyway.
    fn defer_expr(&mut self, kw: Token) -> PResult<Expr> {
        let (mut after, mut key, mut when) = (None, None, None);
        if self.peek().kind == TokenKind::LParen {
            let open = self.bump().span;
            let (args, _) = self.call_args(open)?;
            for a in args {
                let bad = |msg: String, span: Span| {
                    Diagnostic::new("E0908", msg, span)
                        .label("not an option of `defer`")
                        .help("the options are `after=` (seconds), `key=` and `when=` (a task)")
                };
                match a {
                    Arg::Keyword {
                        name,
                        name_span,
                        value,
                    } => {
                        let slot = match name.as_str() {
                            "after" => &mut after,
                            "key" => &mut key,
                            "when" => &mut when,
                            _ => {
                                self.diags.push(bad(
                                    format!("`defer` has no option `{name}`"),
                                    name_span,
                                ));
                                continue;
                            }
                        };
                        if slot.is_some() {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0908",
                                    format!("`{name}` is given twice"),
                                    name_span,
                                )
                                .label("second time"),
                            );
                        }
                        *slot = Some(value);
                    }
                    Arg::Positional(x) => self
                        .diags
                        .push(bad("an option of `defer` without a name".into(), x.span)),
                    Arg::Spread { span, .. } | Arg::Placeholder(span) => self
                        .diags
                        .push(bad("not an option of `defer`".into(), span)),
                }
            }
            if let (Some(_), Some(t)) = (&after, &when) {
                self.diags.push(
                    Diagnostic::new("E0908", "`after=` and `when=` together", t.span)
                        .label("the work waits for this task")
                        .help("a timer and a task are two ways to wait: defer twice"),
                );
            }
        }
        let body = if self.indent_follows() {
            self.bump();
            self.bump();
            self.block()?
        } else {
            self.expr(0)?
        };
        Ok(Expr {
            id: self.id(),
            span: kw.span.to(body.span),
            kind: ExprKind::Defer(Box::new(Defer {
                kw: kw.span,
                after,
                key,
                when,
                body,
                state: None,
                in_body: false,
            })),
        })
    }

    /// After `on` (S38, 10.5):
    ///
    /// ```text
    /// on      := on_line ( NEWLINE on_line )* branch
    /// on_line := 'on' expr (',' expr)* ['if' expr] ':'
    /// ```
    ///
    /// A line whose `:` ends the line and is followed by another `on` line
    /// at the same indentation is stacked with it: one body for all.
    fn on_expr(&mut self, kw: Token) -> PResult<Expr> {
        let mut lines = Vec::new();
        let mut at = kw.span;
        loop {
            let mut paths = vec![self.expr(0)?];
            while self.peek().kind == TokenKind::Comma {
                self.bump();
                paths.push(self.expr(0)?);
            }
            let guard = if self.peek().kind == TokenKind::Kw(Keyword::If) {
                self.bump();
                Some(self.expr(0)?)
            } else {
                None
            };
            self.expect(&TokenKind::Colon, "`:` after the `on` line")?;
            lines.push(OnLine {
                kw: at,
                paths,
                guard,
            });
            let next = self.tokens.get(self.pos + 1).map(|t| &t.kind);
            if self.peek().kind == TokenKind::Newline && next == Some(&TokenKind::Kw(Keyword::On)) {
                self.bump();
                at = self.bump().span;
                continue;
            }
            break;
        }
        let body = self.branch()?;
        Ok(Expr {
            id: self.id(),
            span: kw.span.to(body.span),
            kind: ExprKind::On(Box::new(On { lines, body })),
        })
    }

    /// ```text
    /// match := 'match' expr ':' NEWLINE INDENT arm+ DEDENT
    /// ```
    ///
    /// Errors inside an arm are recovered line by line, like in a block.
    fn match_expr(&mut self, kw: Token) -> PResult<Expr> {
        let subject = self.expr(0)?;
        self.expect(&TokenKind::Colon, "`:` after the value to match")?;
        if !self.indent_follows() {
            let at = self.peek().clone();
            return Err(self.error(
                Diagnostic::new(
                    "E0101",
                    format!("expected indented arms, found {}", at.kind.describe()),
                    at.span,
                )
                .label("expected the end of the line and indented arms")
                .with(kw.span, "match starts here")
                .help("write one arm per line, indented: `pattern ~> value` (a match cannot stand inside brackets)"),
            ));
        }
        self.bump();
        self.bump();
        let arms = self.arms(&ArmShape { count: 1, of: None });
        let end = arms.last().map_or(subject.span, |a| a.body.span);
        Ok(Expr {
            id: self.id(),
            span: kw.span.to(end),
            kind: ExprKind::Match(Box::new(Match {
                subjects: vec![subject],
                arms,
                clauses: false,
            })),
        })
    }

    /// The clauses of fn `name` (S29, O3), up to the DEDENT: a `match` over its
    /// required parameters.
    fn clauses(&mut self, name: &str, name_span: Span, params: &[Param]) -> Expr {
        let start = self.peek().span;
        let required = || params.iter().filter(|p| p.default.is_none());
        for p in required().filter(|p| p.name == "_") {
            self.diags.push(
                Diagnostic::new(
                    "E0101",
                    "a parameter of a fn with clauses needs a name",
                    p.span,
                )
                .label("`_` cannot be matched")
                .help("write `_` in the clauses instead"),
            );
        }
        let subjects: Vec<Expr> = required()
            .map(|p| Expr {
                id: self.id(),
                span: p.span,
                kind: ExprKind::Name(p.name.clone()),
            })
            .collect();
        let arms = self.arms(&ArmShape {
            count: subjects.len(),
            of: Some((name, name_span)),
        });
        let end = arms.last().map_or(start, |a| a.body.span);
        Expr {
            id: self.id(),
            span: start.to(end),
            kind: ExprKind::Match(Box::new(Match {
                subjects,
                arms,
                clauses: true,
            })),
        }
    }

    /// arm+ DEDENT, or clause+ DEDENT.
    fn arms(&mut self, shape: &ArmShape) -> Vec<Arm> {
        let mut arms = Vec::new();
        loop {
            match self.peek().kind {
                TokenKind::Dedent => {
                    self.bump();
                    break;
                }
                TokenKind::Eof => break,
                TokenKind::Newline => {
                    self.bump();
                }
                _ => match self.arm(shape) {
                    Ok(arm) => arms.push(arm),
                    Err(Failed) => self.sync_line(),
                },
            }
        }
        arms
    }

    /// arm := pattern (',' pattern)* ('if' expr)? '~>' branch
    fn arm(&mut self, shape: &ArmShape) -> PResult<Arm> {
        let first = self.peek().clone();
        match (&shape.of, first.kind == TokenKind::Bar) {
            (Some(_), true) => {
                self.bump();
            }
            (None, false) => {}
            (Some((name, _)), false) => {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected `|`, found {}", first.kind.describe()),
                        first.span,
                    )
                    .label("every clause starts with `|`")
                    .help(format!(
                        "the body of `{name}` is either clauses or a block, not both"
                    )),
                ));
            }
            (None, true) => {
                return Err(self.error(
                    Diagnostic::new("E0101", "expected a pattern, found `|`", first.span)
                        .label("remove this `|`")
                        .help("only the clauses of a fn start with `|`"),
                ));
            }
        }
        let mut patterns = vec![self.pattern()?];
        while self.peek().kind == TokenKind::Comma {
            self.bump();
            patterns.push(self.pattern()?);
        }
        if patterns.len() != shape.count {
            let span = patterns[0].span.to(patterns[patterns.len() - 1].span);
            self.wrong_pattern_count(span, patterns.len(), shape);
        }
        let guard = if self.peek().kind == TokenKind::Kw(Keyword::If) {
            self.bump();
            Some(self.expr(0)?)
        } else {
            None
        };
        if self.peek().kind != TokenKind::SquigArrow {
            return Err(self.after_pattern(guard.is_some()));
        }
        self.bump();
        let body = self.branch()?;
        self.end_of_line()?;
        Ok(Arm {
            patterns,
            guard,
            body,
        })
    }

    /// E0605.
    fn wrong_pattern_count(&mut self, span: Span, found: usize, shape: &ArmShape) {
        let ArmShape { count, of } = shape;
        let s = if *count == 1 { "" } else { "s" };
        let mut d = Diagnostic::new(
            "E0605",
            format!("expected {count} pattern{s}, found {found}"),
            span,
        )
        .label("wrong number of patterns");
        if let Some((_, name_span)) = of {
            d = d.with(
                *name_span,
                format!("has {count} parameter{s} without a default"),
            );
            d = match count {
                0 => d.help("only parameters without a default can be matched"),
                _ => d.help("clauses match the parameters without a default, in order"),
            };
        }
        self.diags.push(d);
    }

    /// Something else than `~>` after a pattern or guard.
    fn after_pattern(&mut self, guarded: bool) -> Failed {
        let t = self.peek().clone();
        if t.kind == TokenKind::Bar {
            return self.error(
                Diagnostic::new("E0009", "`|` in patterns is not supported yet", t.span)
                    .label("not implemented in this version of valo")
                    .help("write one arm for each pattern; for types, `n: int | none` works"),
            );
        }
        let mut d = Diagnostic::new(
            "E0101",
            format!("expected `~>`, found {}", t.kind.describe()),
            t.span,
        )
        .label("expected `~>` here");
        if !guarded && t.kind != TokenKind::Newline {
            d = d.help("a pattern is a literal, a name, `_`, `n: type`, `ok(…)` or `err(…)`; to compare with an expression, use a guard: `n if n == … ~> …`");
        }
        self.error(d)
    }

    /// ```text
    /// pattern := '_' | NAME | ('_' | NAME) ':' type
    ///          | ('ok' | 'err') '(' pattern ')'
    ///          | '-'? (INT | FLOAT) | STRING | 'true' | 'false' | 'none' | '(' ')'
    /// ```
    fn pattern(&mut self) -> PResult<Pattern> {
        self.enter()?;
        let r = self.pattern_inner();
        self.depth -= 1;
        r
    }

    fn pattern_inner(&mut self) -> PResult<Pattern> {
        let t = self.peek().clone();
        let next = self.tokens.get(self.pos + 1).map(|t| t.kind.clone());
        let (span, kind) = match (&t.kind, next) {
            (TokenKind::Ident(n), Some(TokenKind::LParen)) => {
                if n != "ok" && n != "err" {
                    return Err(self.error(
                        Diagnostic::new("E0101", format!("`{n}(…)` is not a pattern"), t.span)
                            .label("only `ok(…)` and `err(…)` can be matched")
                            .help("match any value and test it in a guard: `x if … ~> …`"),
                    ));
                }
                self.bump();
                let open = self.bump().span;
                let inner = Box::new(self.pattern()?);
                let close = match self.peek().kind {
                    TokenKind::Newline | TokenKind::Eof => {
                        return Err(self.error(
                            Diagnostic::new("E0103", "unclosed `(`", open)
                                .label("opened here, never closed"),
                        ));
                    }
                    _ => self.expect(&TokenKind::RParen, "`)`")?.span,
                };
                let kind = match n.as_str() {
                    "ok" => PatternKind::Ok(inner),
                    _ => PatternKind::Err(inner),
                };
                (t.span.to(close), kind)
            }
            (TokenKind::Ident(n), next) => {
                let name = (n != "_").then(|| n.clone());
                self.bump();
                if next == Some(TokenKind::Colon) {
                    self.bump();
                    let ty = self.type_expr()?;
                    let kind = PatternKind::Type {
                        name,
                        name_span: t.span,
                        ty,
                    };
                    let end = self.tokens[self.pos - 1].span;
                    (t.span.to(end), kind)
                } else {
                    (t.span, name.map_or(PatternKind::Wild, PatternKind::Bind))
                }
            }
            (TokenKind::StrStart, _) => self.string_pattern()?,
            (TokenKind::Regex(source), _) => {
                self.bump();
                (t.span, self.regex_pattern(source, t.span))
            }
            (TokenKind::LParen, Some(TokenKind::RParen))
            | (
                TokenKind::Int(_)
                | TokenKind::Float(_)
                | TokenKind::Kw(Keyword::True | Keyword::False | Keyword::None),
                _,
            )
            | (TokenKind::Minus, Some(TokenKind::Int(_) | TokenKind::Float(_))) => {
                let literal = self.pattern_literal()?;
                (literal.span, PatternKind::Literal(literal))
            }
            (TokenKind::LBracket | TokenKind::LBrace | TokenKind::LParen, _) => {
                let what = match t.kind {
                    TokenKind::LBracket => "list",
                    TokenKind::LParen => "tuple",
                    _ => "dict",
                };
                return Err(self.error(
                    Diagnostic::new(
                        "E0009",
                        format!("{what} patterns are not supported yet"),
                        t.span,
                    )
                    .label("not implemented in this version of valo"),
                ));
            }
            _ => {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a pattern, found {}", t.kind.describe()),
                        t.span,
                    )
                    .label("expected a pattern here"),
                ));
            }
        };
        Ok(Pattern {
            id: self.id(),
            span,
            kind,
        })
    }

    /// A string in a pattern: fixed text, or text with holes (S34):
    ///
    /// ```text
    /// hole := '{' (NAME | '_') (':' ('int' | 'float' | 'str'))? '}'
    /// ```
    fn string_pattern(&mut self) -> PResult<(Span, PatternKind)> {
        let open = self.bump().span;
        let mut texts = vec![String::new()];
        let mut holes: Vec<Hole> = Vec::new();
        let mut last = None;
        let end = loop {
            let t = self.bump();
            match t.kind {
                TokenKind::StrText(text) => {
                    texts.last_mut().expect("never empty").push_str(&text);
                }
                TokenKind::StrEnd => break t.span,
                _ => {
                    let hole = self.hole(t.span)?;
                    if let Some(before) = last
                        && texts.last().is_some_and(String::is_empty)
                    {
                        self.error(
                            Diagnostic::new(
                                "E0606",
                                "two holes without text between them",
                                hole.span,
                            )
                            .label("it is not clear where this one starts")
                            .with(before, "the hole before it"),
                        );
                    }
                    last = Some(hole.span);
                    holes.push(hole);
                    texts.push(String::new());
                }
            }
        };
        let span = open.to(end);
        let kind = if holes.is_empty() {
            PatternKind::Literal(Expr {
                id: self.id(),
                span,
                kind: ExprKind::Str(texts.concat()),
            })
        } else {
            PatternKind::Text(TextPat {
                source: TextSource::Texts(texts),
                holes,
            })
        };
        Ok((span, kind))
    }

    /// A hole after its `{` (at `open`).
    fn hole(&mut self, open: Span) -> PResult<Hole> {
        let t = self.peek().clone();
        let name = match &t.kind {
            TokenKind::Ident(n) => n.clone(),
            _ => return Err(self.bad_hole(open, &t)),
        };
        self.bump();
        let mut ty = HoleType::Str;
        if self.peek().kind == TokenKind::Colon {
            self.bump();
            let at = self.bump();
            ty = match &at.kind {
                TokenKind::Ident(n) if n == "int" => HoleType::Int,
                TokenKind::Ident(n) if n == "float" => HoleType::Float,
                TokenKind::Ident(n) if n == "str" => HoleType::Str,
                _ => {
                    return Err(self.error(
                        Diagnostic::new("E0606", "a hole cannot have this type", at.span)
                            .label("expected `int`, `float` or `str`"),
                    ));
                }
            };
        }
        let close = self.peek().clone();
        if close.kind != TokenKind::InterpEnd {
            return Err(self.bad_hole(open, &close));
        }
        self.bump();
        Ok(Hole {
            id: self.id(),
            span: t.span,
            name: (name != "_").then_some(name),
            ty,
            optional: false,
        })
    }

    /// E0606 for what is no hole, at the token `at`.
    fn bad_hole(&mut self, open: Span, at: &Token) -> Failed {
        self.error(
            Diagnostic::new("E0606", "in a pattern, `{…}` can only hold a name", at.span)
                .label("not a hole")
                .with(open, "in the hole starting here")
                .help("write `{name}`, `{_}` or `{name: int}`; to compare with a computed text, use a guard: `s if s == '…' ~> …`"),
        )
    }

    /// A regex in a pattern (S24): its named groups are the holes.
    fn regex_pattern(&mut self, source: &str, span: Span) -> PatternKind {
        // (Not valid: E0011 was reported.)
        let groups = named_groups(source);
        let mut holes = Vec::with_capacity(groups.len());
        // After `re'`.
        let base = span.start as usize + 3;
        for g in &groups {
            let at = Span::new(base + g.start, base + g.start + g.name.len());
            if !is_name(&g.name) {
                self.error(
                    Diagnostic::new(
                        "E0606",
                        format!("the group `{}` cannot be a name", g.name),
                        at,
                    )
                    .label("this name would be bound in the arm")
                    .help("rename the group, or write `(?:…)` or `(…)` to bind nothing"),
                );
            }
            holes.push(Hole {
                id: self.id(),
                span: at,
                name: Some(g.name.clone()),
                ty: HoleType::Str,
                optional: g.optional,
            });
        }
        let numbers = groups.iter().map(|g| g.number).collect();
        PatternKind::Text(TextPat {
            source: TextSource::Regex(source.to_string(), numbers),
            holes,
        })
    }

    /// A literal in a pattern (the current token starts one).
    fn pattern_literal(&mut self) -> PResult<Expr> {
        let t = self.bump();
        if t.kind != TokenKind::Minus {
            self.pos -= 1;
            return self.prefix();
        }
        let operand = self.prefix()?;
        Ok(Expr {
            id: self.id(),
            span: t.span.to(operand.span),
            kind: ExprKind::Unary {
                op: UnaryOp::Neg,
                operand: Box::new(operand),
            },
        })
    }

    /// block := item+ DEDENT   (after NEWLINE INDENT; value = last item)
    ///
    /// Errors inside the block are recovered line by line, so one run can
    /// report several of them.
    fn block(&mut self) -> PResult<Expr> {
        let start = self.peek().span;
        let mut items = Vec::new();
        let mut failed = false;
        loop {
            match self.peek().kind {
                TokenKind::Dedent => {
                    self.bump();
                    break;
                }
                TokenKind::Eof => break,
                TokenKind::Newline => {
                    self.bump();
                }
                _ => match self.item(false) {
                    Ok(item) => items.push(item),
                    Err(Failed) => {
                        failed = true;
                        self.sync_line();
                    }
                },
            }
        }
        if failed {
            // The errors are recorded; return what parsed so the caller goes
            // on with the line after the block (the pipeline stops anyway).
            return Ok(Expr {
                id: self.id(),
                span: start,
                kind: ExprKind::Block(items),
            });
        }
        let Some(last) = items.last() else {
            let span = self.peek().span;
            return Err(self.error(
                Diagnostic::new("E0101", "expected an indented block", span).label("empty block"),
            ));
        };
        let first_span = match &items[0] {
            Item::Expr(e) => e.span,
            Item::Let(b) => b.name_span,
            Item::Fn(d) => d.span,
            Item::Def(_) => unreachable!("`item` rejects a def in a block"),
        };
        let span = match last {
            Item::Def(_) => unreachable!("`item` rejects a def in a block"),
            Item::Expr(e) => first_span.to(e.span),
            Item::Fn(d) => {
                self.diags.push(
                    Diagnostic::new("E0104", "block ends with a `fn` definition", d.span)
                        .label("a block's value is its last line, which must be an expression"),
                );
                first_span.to(d.span)
            }
            Item::Let(b) => {
                // Recorded, but not fatal: the surrounding `if` can still be
                // parsed (the pipeline stops after the parser anyway).
                let span = b.name_span.to(b.init.span);
                self.diags.push(
                    Diagnostic::new("E0104", "block ends with a `let` binding", span)
                        .label("a block's value is its last line, which must be an expression")
                        .help(format!(
                            "add a line with the block's value after this binding, e.g. `{}`",
                            b.name
                        )),
                );
                first_span.to(span)
            }
        };
        Ok(Expr {
            id: self.id(),
            span,
            kind: ExprKind::Block(items),
        })
    }

    /// After a `(` (consumed): is this the parameter list of a lambda, i.e.
    /// is the matching `)` followed by `=>`? A token scan, no backtracking
    /// of the AST (S3). Brackets do not span lines here: the lexer suppresses
    /// NEWLINE inside them, so the scan stops at the first NEWLINE/EOF.
    fn paren_lambda_ahead(&self) -> bool {
        let mut depth = 1u32;
        for (i, t) in self.tokens[self.pos..].iter().enumerate() {
            match t.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        return self.tokens.get(self.pos + i + 1).map(|t| &t.kind)
                            == Some(&TokenKind::FatArrow);
                    }
                }
                TokenKind::Newline | TokenKind::Eof => return false,
                _ => {}
            }
        }
        false
    }

    /// ```text
    /// lambda_params := (lparam (',' lparam)* ','?)? ')'
    /// lparam := NAME (':' type)?          no defaults in lambdas (S19)
    /// ```
    /// (after the `(`; consumes the `)`).
    fn lambda_params(&mut self) -> PResult<Vec<Param>> {
        let mut params = Vec::new();
        loop {
            if self.peek().kind == TokenKind::RParen {
                self.bump();
                return Ok(params);
            }
            let t = self.bump();
            let TokenKind::Ident(name) = t.kind else {
                return Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected a parameter name, found {}", t.kind.describe()),
                        t.span,
                    )
                    .label("expected a parameter name or `)` here"),
                ));
            };
            let ann = if self.peek().kind == TokenKind::Colon {
                self.bump();
                Some(self.type_expr()?)
            } else {
                None
            };
            if self.peek().kind == TokenKind::Eq {
                let at = self.peek().span;
                return Err(self.error(
                    Diagnostic::new("E0101", "lambda parameters cannot have defaults", at)
                        .label("default value here")
                        .help("use a named `fn` for a function with keyword parameters"),
                ));
            }
            params.push(Param {
                id: self.id(),
                name,
                span: t.span,
                ann,
                default: None,
            });
            match self.peek().kind {
                TokenKind::Comma => {
                    self.bump();
                }
                TokenKind::RParen => {}
                _ => {
                    let at = self.peek().clone();
                    return Err(self.error(
                        Diagnostic::new(
                            "E0101",
                            format!("expected `,` or `)`, found {}", at.kind.describe()),
                            at.span,
                        )
                        .label("expected `,` or `)` here"),
                    ));
                }
            }
        }
    }

    /// `'=>' (expr | NEWLINE INDENT block)` after the parameters of a lambda
    /// that starts at `start`. An inline body extends as far as possible
    /// (`x => x + 1 |> f` is `x => ((x + 1) |> f)`), like JavaScript arrows.
    fn lambda_rest(&mut self, start: Span, params: Vec<Param>) -> PResult<Expr> {
        self.expect(&TokenKind::FatArrow, "`=>`")?;
        let body = self.branch()?;
        Ok(Expr {
            id: self.id(),
            span: start.to(body.span),
            kind: ExprKind::Lambda(Box::new(Lambda {
                params,
                body,
                origin: LambdaOrigin::Source,
            })),
        })
    }

    /// The rest of a string literal after `StrStart` (at `open`):
    ///
    /// ```text
    /// string := STR_START (STR_TEXT | INTERP_START expr INTERP_END)* STR_END
    /// ```
    ///
    /// Without interpolation the result is a plain `Str`.
    fn string(&mut self, open: Span) -> PResult<Expr> {
        let mut parts = Vec::new();
        let end = loop {
            let t = self.bump();
            match t.kind {
                TokenKind::StrText(text) => parts.push(StrPart::Text(text)),
                TokenKind::InterpStart => {
                    let value = self.expr(0)?;
                    let e = self.formatted(value)?;
                    if self.peek().kind != TokenKind::InterpEnd {
                        let at = self.peek().clone();
                        return Err(self.error(
                            Diagnostic::new(
                                "E0101",
                                format!(
                                    "expected `}}` after the interpolated expression, found {}",
                                    at.kind.describe()
                                ),
                                at.span,
                            )
                            .label("expected `}` here")
                            .with(t.span, "interpolation starts here"),
                        ));
                    }
                    self.bump();
                    parts.push(StrPart::Expr(e));
                }
                TokenKind::StrEnd => break t.span,
                // The lexer always closes a string; anything else is a bug.
                other => {
                    return Err(self.error(Diagnostic::new(
                        "E0101",
                        format!("unexpected {} in a string", other.describe()),
                        t.span,
                    )));
                }
            }
        };
        let span = open.to(end);
        let kind = match parts.as_slice() {
            [] => ExprKind::Str(String::new()),
            [StrPart::Text(t)] => ExprKind::Str(t.clone()),
            _ => ExprKind::Interp(parts),
        };
        Ok(Expr {
            id: self.id(),
            span,
            kind,
        })
    }

    /// The rest of a command after `CmdStart` (at `open`; S37):
    ///
    /// ```text
    /// command := CMD_START arg ((CMD_SEP | CMD_PIPE) arg)* CMD_END
    /// arg     := (CMD_TEXT | INTERP_START expr INTERP_END)+ | INTERP_START '*' expr INTERP_END
    /// ```
    fn command(&mut self, open: Span, background: bool) -> PResult<Expr> {
        let mut commands = Vec::new();
        let mut args: Vec<CmdArg> = Vec::new();
        let mut parts: Vec<StrPart> = Vec::new();
        let mut spread: Option<(Expr, Span)> = None;
        let mut glued: Option<Span> = None;
        let end = loop {
            let t = self.bump();
            match t.kind {
                TokenKind::CmdText(text) => {
                    glued = glued.or(spread.as_ref().map(|s| s.1));
                    parts.push(StrPart::Text(text));
                }
                TokenKind::InterpStart => {
                    let star = (self.peek().kind == TokenKind::Star).then(|| self.bump().span);
                    let value = self.expr(0)?;
                    let e = self.formatted(value)?;
                    let close = self.peek().clone();
                    if close.kind != TokenKind::InterpEnd {
                        return Err(self.error(
                            Diagnostic::new(
                                "E0101",
                                format!(
                                    "expected `}}` after the interpolated expression, found {}",
                                    close.kind.describe()
                                ),
                                close.span,
                            )
                            .label("expected `}` here")
                            .with(t.span, "interpolation starts here"),
                        ));
                    }
                    self.bump();
                    let whole = t.span.to(close.span);
                    match star {
                        Some(_) if !parts.is_empty() || spread.is_some() => glued = Some(whole),
                        Some(_) => spread = Some((e, whole)),
                        None => {
                            glued = glued.or(spread.as_ref().map(|s| s.1));
                            parts.push(StrPart::Expr(e));
                        }
                    }
                }
                TokenKind::CmdSep | TokenKind::CmdPipe | TokenKind::CmdEnd => {
                    if let Some(at) = glued.take() {
                        return Err(self.error(
                            Diagnostic::new("E0015", "malformed command", at)
                                .label("`{*…}` must be a whole argument")
                                .help("each element of the list becomes one argument; put spaces around it"),
                        ));
                    }
                    match spread.take() {
                        Some((x, _)) => args.push(CmdArg::Spread(x)),
                        None if !parts.is_empty() => {
                            args.push(CmdArg::Parts(std::mem::take(&mut parts)))
                        }
                        None => {}
                    }
                    if t.kind == TokenKind::CmdSep {
                        continue;
                    }
                    if args.is_empty() {
                        let label = match t.kind {
                            TokenKind::CmdPipe => "no command before this `|`",
                            _ if commands.is_empty() => "no command in here",
                            _ => "no command after the last `|`",
                        };
                        let at = if t.kind == TokenKind::CmdPipe {
                            t.span
                        } else {
                            open.to(t.span)
                        };
                        return Err(self.error(
                            Diagnostic::new("E0015", "malformed command", at)
                                .label(label)
                                .help("write the program and its arguments: `$(ls -l)`"),
                        ));
                    }
                    commands.push(std::mem::take(&mut args));
                    if t.kind == TokenKind::CmdEnd {
                        break t.span;
                    }
                }
                // The lexer always closes a command; anything else is a bug.
                other => {
                    return Err(self.error(Diagnostic::new(
                        "E0101",
                        format!("unexpected {} in a command", other.describe()),
                        t.span,
                    )));
                }
            }
        };
        Ok(Expr {
            id: self.id(),
            span: open.to(end),
            kind: ExprKind::Command {
                background,
                commands,
            },
        })
    }

    /// An interpolated `value` with the format spec that follows it, if any.
    fn formatted(&mut self, value: Expr) -> PResult<Expr> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Format(spec) => {
                self.bump();
                Ok(Expr {
                    id: self.id(),
                    span: value.span.to(t.span),
                    kind: ExprKind::Format {
                        value: Box::new(value),
                        spec,
                        spec_span: t.span,
                    },
                })
            }
            TokenKind::Colon => Err(self.error(bad_format(t.span))),
            _ => Ok(value),
        }
    }

    /// `(first,` … (S14, C0): the rest of a tuple, whose `(` is at `open`; the
    /// current token is the comma.
    fn tuple(&mut self, open: Span, first: Expr) -> PResult<Expr> {
        let mut items = vec![first];
        while self.peek().kind == TokenKind::Comma {
            self.bump();
            if self.peek().kind == TokenKind::RParen {
                break;
            }
            items.push(self.expr(0)?);
        }
        let close =
            self.close_bracket(open, &TokenKind::RParen, "`,` or `)`", "a tuple element")?;
        Ok(Expr {
            id: self.id(),
            span: open.to(close),
            kind: ExprKind::Tuple(items),
        })
    }

    /// Prefix position: literals, `()`, names, `-x`, `not x`, `if`,
    /// `assert`, parenthesised groups, lambdas.
    /// EXTEND: strings (M7) and list literals (M8) start here.
    fn prefix(&mut self) -> PResult<Expr> {
        let t = self.bump();
        match t.kind {
            TokenKind::Int(n) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::Int(n),
            }),
            TokenKind::Float(x) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::Float(x),
            }),
            TokenKind::Kw(kw @ (Keyword::True | Keyword::False)) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::Bool(kw == Keyword::True),
            }),
            // `x => body`: a one-parameter lambda (S3, 2-token lookahead).
            TokenKind::Ident(name) if self.peek().kind == TokenKind::FatArrow => {
                let param = Param {
                    id: self.id(),
                    name,
                    span: t.span,
                    ann: None,
                    default: None,
                };
                self.lambda_rest(t.span, vec![param])
            }
            TokenKind::Ident(name) if self.peek().kind == TokenKind::ColonColon => {
                let path = self.path(name, t.span)?;
                Ok(Expr {
                    id: self.id(),
                    span: path.span(),
                    kind: ExprKind::Path(path),
                })
            }
            TokenKind::Ident(name) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::Name(name),
            }),
            // The hidden parameter of the method around (E0702 elsewhere).
            TokenKind::Kw(Keyword::SelfValue) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::Name(SELF.to_string()),
            }),
            TokenKind::Kw(Keyword::Not) => {
                let operand = self.expr(PREFIX_NOT_BP)?;
                Ok(Expr {
                    id: self.id(),
                    span: t.span.to(operand.span),
                    kind: ExprKind::Not(Box::new(operand)),
                })
            }
            TokenKind::Kw(Keyword::If) => self.if_expr(t),
            TokenKind::Kw(Keyword::Match) => self.match_expr(t),
            TokenKind::Kw(Keyword::With) => self.with_expr(t),
            TokenKind::Kw(Keyword::Defer) => self.defer_expr(t),
            TokenKind::Kw(Keyword::On) => self.on_expr(t),
            TokenKind::StrStart => self.string(t.span),
            TokenKind::CmdStart(background) => self.command(t.span, background),
            TokenKind::Regex(text) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::Regex(text),
            }),
            TokenKind::LBracket => self.list(t.span),
            TokenKind::LBrace => self.dict(t.span),
            TokenKind::Kw(Keyword::None) => Ok(Expr {
                id: self.id(),
                span: t.span,
                kind: ExprKind::None,
            }),
            // `assert e` (plan D29): an expression of type `()`.
            TokenKind::Kw(Keyword::Assert) => {
                let e = self.expr(0)?;
                Ok(Expr {
                    id: self.id(),
                    span: t.span.to(e.span),
                    kind: ExprKind::Assert(Box::new(e)),
                })
            }
            TokenKind::Minus => {
                let operand = self.expr(PREFIX_NEG_BP)?;
                let span = t.span.to(operand.span);
                Ok(Expr {
                    id: self.id(),
                    span,
                    kind: ExprKind::Unary {
                        op: UnaryOp::Neg,
                        operand: Box::new(operand),
                    },
                })
            }
            // `(a, b) => body`, `() => body`: a lambda (S3). Decided by scanning
            // to the matching `)` and looking at the token after it.
            TokenKind::LParen if self.paren_lambda_ahead() => {
                let params = self.lambda_params()?;
                self.lambda_rest(t.span, params)
            }
            // `()`: the unit value.
            TokenKind::LParen if self.peek().kind == TokenKind::RParen => {
                let close = self.bump();
                Ok(Expr {
                    id: self.id(),
                    span: t.span.to(close.span),
                    kind: ExprKind::Unit,
                })
            }
            TokenKind::LParen => {
                // Grouping: parse the inside at the lowest binding power.
                // No AST node is created for the parentheses themselves; the
                // tree shape already records the grouping.
                let mut inner = self.expr(0)?;
                if self.peek().kind == TokenKind::Comma {
                    return self.tuple(t.span, inner);
                }
                let close =
                    self.close_bracket(t.span, &TokenKind::RParen, "`)`", "the expression")?;
                inner.span = t.span.to(close);
                Ok(inner)
            }
            // Valid syntax of later milestones: report "not supported yet".
            TokenKind::Kw(Keyword::Test | Keyword::Mock) => Err(self.error(
                Diagnostic::new(
                    "E0009",
                    format!("`{}` is not supported yet", t.kind),
                    t.span,
                )
                .label("not implemented in this version of valo"),
            )),
            other => {
                // Do not swallow line structure while reporting: step back so
                // `sync_line` sees the NEWLINE/INDENT/DEDENT we just consumed.
                if matches!(
                    other,
                    TokenKind::Newline | TokenKind::Eof | TokenKind::Dedent | TokenKind::Indent
                ) {
                    self.pos -= usize::from(other != TokenKind::Eof);
                }
                Err(self.error(
                    Diagnostic::new(
                        "E0101",
                        format!("expected an expression, found {}", other.describe()),
                        t.span,
                    )
                    .label("expected an expression here"),
                ))
            }
        }
    }
}

/// E0101 for `in` or `\?` chained with a comparison or another such test.
fn unchained(op: &str, at: Span) -> Diagnostic {
    Diagnostic::new(
        "E0101",
        format!("`{op}` cannot be chained with another comparison"),
        at,
    )
    .label("add parentheses to say which test comes first")
    .help(match op {
        "in" => "write e.g. `(x in xs) == ok` or `x in xs and xs == ys`",
        _ => "write e.g. `(s \\? p) == found` or `s \\? p and s \\? q`",
    })
}

/// E0101 for a text operator at the end of a line.
fn backslash_at_end(at: Span) -> Diagnostic {
    Diagnostic::new("E0101", "expected an expression, found end of line", at)
        .label("the right operand is missing")
        .help("a `\\` does not continue a line; put the expression in brackets, or start the next line with `|>`")
}

/// Whether `s` can be the name of a local.
fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    let start = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_');
    start
        && s != "_"
        && chars.all(|c| c.is_alphanumeric() || c == '_')
        && Keyword::lookup(s).is_none()
}

/// A named group of a regex.
struct Group {
    name: String,
    /// Byte offset of the name.
    start: usize,
    number: usize,
    /// It may take no part in a match.
    optional: bool,
}

/// The named groups of a regex, in order.
fn named_groups(source: &str) -> Vec<Group> {
    fn walk(ast: &Ast, optional: bool, out: &mut Vec<Group>) {
        match ast {
            Ast::Repetition(r) => {
                let least = match &r.op.kind {
                    RepetitionKind::ZeroOrOne | RepetitionKind::ZeroOrMore => 0,
                    RepetitionKind::OneOrMore => 1,
                    RepetitionKind::Range(
                        RepetitionRange::Exactly(n)
                        | RepetitionRange::AtLeast(n)
                        | RepetitionRange::Bounded(n, _),
                    ) => *n,
                };
                walk(&r.ast, optional || least == 0, out);
            }
            Ast::Group(g) => {
                if let GroupKind::CaptureName { name, .. } = &g.kind {
                    out.push(Group {
                        name: name.name.clone(),
                        start: name.span.start.offset,
                        number: name.index as usize,
                        optional,
                    });
                }
                walk(&g.ast, optional, out);
            }
            Ast::Alternation(a) => a.asts.iter().for_each(|x| walk(x, true, out)),
            Ast::Concat(c) => c.asts.iter().for_each(|x| walk(x, optional, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Ok(ast) = regex_syntax::ast::parse::Parser::new().parse(source) {
        walk(&ast, false, &mut out);
    }
    out
}

// Tests: `cargo test -p valo-compiler parser`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ast, lexer};

    /// Parse and return the S-expression dump; panics on any error.
    fn parse_ok(src: &str) -> String {
        let l = lexer::lex(src);
        assert!(l.diags.is_empty(), "{:?}", l.diags);
        let (p, d) = parse(&l.tokens);
        assert!(d.is_empty(), "{d:?}");
        ast::dump(&p)
    }

    /// Error codes for a source.
    fn parse_codes(src: &str) -> Vec<&'static str> {
        let l = lexer::lex(src);
        parse(&l.tokens).1.iter().map(|d| d.code).collect()
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__precedence_and_associativity.snap
    #[test]
    fn precedence_and_associativity() {
        insta::assert_snapshot!(parse_ok(
            "1 + 2 * 3\n(1 + 2) * 3\n10 - 4 - 3\n2 ** 3 ** 2\n-2 ** 2\n2 ** -1\n-7 // 2 % 3\n- - 1\n2 ** -1 * 3"
        ));
    }

    #[test]
    fn imports() {
        assert_eq!(
            parse_ok(
                "import fs\n\nimport ./lib/json as j\nimport ../up\nimport ../../a/test as t\n\
                 from ./a import b, c as d,\nprint(1)\n"
            ),
            "(import fs)\n(import ./lib/json as j)\n(import ../up)\n(import ../../a/test as t)\n\
             (from ./a import b (c as d))\n(expr (call print 1))\n"
        );
    }

    #[test]
    fn matches() {
        assert_eq!(
            parse_ok(
                "match f(x):\n    -1 ~> a\n    n: int | none if n > 2 ~> b\n    ok(err(_: str)) ~>\n        \
                 let y = 1\n        y\n    _ ~> c\nd\n"
            ),
            "(expr (match (call f x) (arm (neg 1) a) (arm (n : (| int none)) (if (> n 2)) b) \
             (arm (ok (err (_ : str))) (block (let y 1) (expr y))) (arm _ c)))\n(expr d)\n"
        );
    }

    #[test]
    fn clauses() {
        assert_eq!(
            parse_ok(
                "fn f(a: int, b: int, k: int = 1) -> int\n    | 0, _ ~> 1\n    | a, n: int if n > k ~>\n        \
                 let y = a\n        y\n\nf(1, 2)\n"
            ),
            "(fn f ((a : int) (b : int) (k : int = 1)) -> int (clauses a b (arm 0 _ 1) \
             (arm a (n : int) (if (> n k)) (block (let y a) (expr y)))))\n(expr (call f 1 2))\n"
        );
    }

    #[test]
    fn errors_recover_per_line() {
        assert_eq!(parse_codes("1 +\n2 2\n3\n(1"), ["E0101", "E0101", "E0103"]);
        assert_eq!(parse_codes("  1"), ["E0101"]);
        assert_eq!(
            parse_codes("{1}\nx.1\n[a for (a, b) in y]"),
            ["E0101", "E0101", "E0009"]
        );
        assert_eq!(
            parse_codes("let = 1\nlet x 1\nlet y: = 2\n1 + let"),
            ["E0101"; 4]
        );
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__logic_and_comparisons.snap
    #[test]
    fn logic_and_comparisons() {
        insta::assert_snapshot!(parse_ok(
            "not a < b and c or d\na or b and c\n0 < x <= 10 != y\nnot not true\n\
             1 + 2 == 3 * 1\nx == y == z\n-1.5 * 2.0 >= 3e2"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__conditionals_and_blocks.snap
    #[test]
    fn conditionals_and_blocks() {
        insta::assert_snapshot!(parse_ok(
            "if a then 1 else if b then 2 else 3\n\
             if a: 1\nelif b: 2\nelse: 3\n\
             let v = if a:\n    let t = 1\n    t + 1\nelse:\n    if b: 2\n    else: 3\n\
             assert v == 2\nassert not false\nv"
        ));
    }

    /// `elif`/`else` lines indented deeper than the line holding the `if`
    /// (a readability indent) mean the same as lined-up ones.
    #[test]
    fn indented_elif_else() {
        let cases = [
            // `let`, one-line arms, inside a block.
            (
                "fn f(a: bool, b: bool) -> int\n  let top = if a: 1\n    elif b: 2\n    else: 3\n  top\n",
                "fn f(a: bool, b: bool) -> int\n  let top = if a: 1\n  elif b: 2\n  else: 3\n  top\n",
            ),
            // A bare expression line at the top level; the next line is not
            // joined to the chain (`-1` is its own line).
            ("if a: 1\n    else: 2\n-1\n", "if a: 1\nelse: 2\n-1\n"),
            // A `=` body, on the header line and alone below it.
            (
                "fn f(a: bool) -> int = if a: 1\n  else: 2\nfn g(a: bool) -> int =\n  if a: 1\n    else: 2\ng(true)\n",
                "fn f(a: bool) -> int = if a: 1\nelse: 2\nfn g(a: bool) -> int =\n  if a: 1\n  else: 2\ng(true)\n",
            ),
            // Block arms: the continuation lies between the `if` line and the
            // arm bodies.
            (
                "let y = if a:\n    f()\n  elif b: 1\n  else:\n    2\ny\n",
                "let y = if a:\n    f()\nelif b: 1\nelse:\n    2\ny\n",
            ),
            (
                "let y = if a:\n    if c:\n        1\n    else: 2\n  elif b:\n    3\n  else: 4\ny\n",
                "let y = if a:\n    if c:\n        1\n    else: 2\nelif b:\n    3\nelse: 4\ny\n",
            ),
            // Nested chains, each with its own continuation.
            (
                "let y = if a:\n    let z = if c: 1\n      else: 2\n    z\n  else: 3\ny\n",
                "let y = if a:\n    let z = if c: 1\n    else: 2\n    z\nelse: 3\ny\n",
            ),
            // An indented `else` belongs to the innermost `if`.
            (
                "if a: 1\nelif b: if c: 2\n  else: 3\nelse: 4\n",
                "if a: 1\nelif b: if c: 2 else: 3\nelse: 4\n",
            ),
            // The value of a `match` arm.
            (
                "match x:\n  1 ~> if a: 2\n    else: 3\n  _ ~> 4\n",
                "match x:\n  1 ~> if a: 2\n  else: 3\n  _ ~> 4\n",
            ),
        ];
        for (indented, aligned) in cases {
            assert_eq!(parse_ok(indented), parse_ok(aligned), "{indented}");
        }
    }

    #[test]
    fn indented_elif_else_errors() {
        for (src, want) in [
            // Continuation lines of one chain line up.
            (
                "if a: 1\n  elif b: 2\n    else: 3\n4 4",
                &["E0101", "E0101"][..],
            ),
            ("if a: 1\n  elif b: 2\nelse: 3\n4 4", &["E0101", "E0101"]),
            (
                "if a: 1\n    elif b: 2\n  else: 3\n4 4",
                &["E0101", "E0101"],
            ),
            (
                "if a: 1\n    elif b: 2\n  else:\n      3\n4 4",
                &["E0101", "E0101"],
            ),
            ("if a: 1\nelif b: 2\n  else: 3\n4 4", &["E0101", "E0101"]),
            (
                "if a:\n    1\n  elif b:\n    2\n   else: 3\n4 4",
                &["E0101", "E0101"],
            ),
            // Only `elif`/`else` lines continue the chain.
            ("if a: 1\n  else: 2\n  3\n4 4", &["E0101", "E0101"]),
            (
                "if a:\n    1\n  else:\n    2\n  3\n4 4",
                &["E0101", "E0101"],
            ),
            // A missing `else` is still E0102; the next line parses.
            ("let x = if a: 1\n  elif b: 2\nx x", &["E0102", "E0101"]),
            // No `if` to continue.
            ("let x = 1\n  else: 2\n3 3", &["E0101", "E0101"]),
            (
                "fn f() -> int\n    g()\n  else: 2\n3 3",
                &["E0101", "E0101"],
            ),
            // Indented like the arm's body: a line of that block.
            ("if a:\n    1\n    else: 2\nelse: 3", &["E0101"]),
            // The inline form does not continue on the next line.
            ("if a then 1\n  else 2", &["E0102", "E0101"]),
        ] {
            assert_eq!(parse_codes(src), want, "{src}");
        }
    }

    #[test]
    fn nesting_limit() {
        // At the limit: fine (and must not overflow the 2 MiB test-thread
        // stack in later passes either; see codegen's `deep_nesting_compiles`).
        let n = MAX_DEPTH as usize / 2 - 1;
        let ok = format!("{}1{}", "(1 + ".repeat(n), ")".repeat(n));
        assert!(parse_codes(&ok).is_empty());
        let deep = format!("{}1{}", "(1 + ".repeat(n + 2), ")".repeat(n + 2));
        assert_eq!(parse_codes(&deep), ["E0105"]);
        let deep_ty = format!("let x: {}int{} = 1", "(".repeat(250), ")".repeat(250));
        assert_eq!(parse_codes(&deep_ty), ["E0105"]);
    }

    #[test]
    fn conditional_errors() {
        // E0102: missing else (both forms); the next line still parses.
        assert_eq!(parse_codes("if a then 1\n1 +"), ["E0102", "E0101"]);
        assert_eq!(parse_codes("if a: 1\n2\n1 +"), ["E0102", "E0101"]);
        assert_eq!(parse_codes("if a:\n    1\n2 2"), ["E0102", "E0101"]);
        // E0104: block ends with a binding; recovery continues after it.
        assert_eq!(
            parse_codes("let v = if a:\n    let t = 1\nelse: 2\n1 +"),
            ["E0104", "E0101"]
        );
        // Errors inside a block are reported line by line.
        assert_eq!(
            parse_codes("if a:\n    1 +\n    2 2\n    3\nelse: 4\n5 5"),
            ["E0101", "E0101", "E0101"]
        );
        assert_eq!(parse_codes("if a 1 else 2"), ["E0101"]);
        assert_eq!(parse_codes("else: 1"), ["E0101"]);
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__let_and_annotations.snap
    #[test]
    fn let_and_annotations() {
        insta::assert_snapshot!(parse_ok(
            "let a = 1\nlet b: int = a + 2\nlet xs: list<int> = b\nlet r: int | none ! err = a\n\
             let f: (int, int) -> int = a\nlet g: () -> str = a\nlet h: int -> int -> int = a\n\
             let t: (int, dict<str, (int,)>) = a\na * b"
        ));
        assert_eq!(parse_codes("(1 2)"), ["E0101"]);
    }

    #[test]
    fn angle_type_arguments() {
        // Nested `>>`, `->` inside the arguments, a trailing comma, and a
        // `>=` that is the closing `>` and the `=` of the binding.
        assert_eq!(
            parse_ok(
                "let a: dict<str, list<int>> = x\nlet b: list<int -> int> = x\n\
                 let c: tuple<int, str,> = x\nlet d: list<int>= x\nfn f<T, U,>(x: T) -> list<U> = x\n\
                 a < b > c"
            ),
            "(let a : (dict str (list int)) x)\n(let b : (list (-> (int) int)) x)\n\
             (let c : (tuple int str) x)\n(let d : (list int) x)\n\
             (fn f [T U] ((x : T)) -> (list U) x)\n(expr (chain a < b > c))\n"
        );
        // The spelling before `<…>` is refused with a hint.
        for src in [
            "let x: list[int] = 1",
            "fn f[T](x: T) -> T = x",
            "def p[T] as\n    x: T\n",
        ] {
            let l = lexer::lex(src);
            let diags = parse(&l.tokens).1;
            assert_eq!(diags[0].code, "E0101", "{src}");
            assert!(
                diags[0].message.contains("`<…>`"),
                "{src}: {}",
                diags[0].message
            );
        }
        assert_eq!(parse_codes("let x: list<int = 1"), ["E0101"]);
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__lambdas_and_local_fns.snap
    #[test]
    fn lambdas_and_local_fns() {
        insta::assert_snapshot!(parse_ok(
            "x => x + 1\n(a, b: int) => a * b |> f\n() => read_line()\n(x) => (y) => x\n\
             map(xs, x => x * 2)\n(1 + 2)\n(a)\n\
             let sq = x =>\n    let y = x * x\n    y\n\
             fn outer(a: int) -> int\n    fn inner(b: int) -> int = a + b\n    inner(1)"
        ));
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__strings.snap
    #[test]
    fn strings() {
        insta::assert_snapshot!(parse_ok(
            "'plain'\n''\n'{x}'\n'a {x + 1} b {f('in {y}')}'\nr'{raw}' + 's'"
        ));
    }

    #[test]
    fn none_and_try() {
        // `?` is as tight as a call: it applies to `f(x)`, not to `1 + …`;
        // in a pipe it ends the stage (moved by desugar.rs).
        assert_eq!(
            parse_ok("none\n1 + f(x)?\nx |> f(a)?\nf()?(1)?"),
            "(expr none)\n(expr (+ 1 (? (call f x))))\n(expr (|> x (? (call f a))))\n\
             (expr (? (call (? (call f)) 1)))\n"
        );
    }

    #[test]
    fn lists_indexing_membership() {
        assert_eq!(
            parse_ok("[]\n[1, 2,]\n[\n  1,\n  [2],\n]\nxs[0][i + 1]\nf(x)[0]?\n-xs[0]"),
            "(expr (list))\n(expr (list 1 2))\n(expr (list 1 (list 2)))\n\
             (expr (index (index xs 0) (+ i 1)))\n(expr (? (index (call f x) 0)))\n\
             (expr (neg (index xs 0)))\n"
        );
        // `in` sits at comparison level: below `+`, above `not` and `and`.
        assert_eq!(
            parse_ok("x + 1 in xs\nnot x in xs\nx not in xs and y in ys\n(a < b) in c"),
            "(expr (in (+ x 1) xs))\n(expr (not (in x xs)))\n\
             (expr (and (not-in x xs) (in y ys)))\n(expr (in (< a b) c))\n"
        );
        assert_eq!(
            parse_ok(
                "[x * 2 for x in xs]\n[(x, y) => x for x in a if x > 0 if p(x) for y in f(x)]"
            ),
            "(expr (comp (* x 2) (for x xs)))\n\
             (expr (comp (lambda ((x) (y)) x) (for x a) (if (> x 0)) (if (call p x)) (for y (call f x))))\n"
        );
    }

    #[test]
    fn type_definitions() {
        assert_eq!(
            parse_ok(
                "def ids as list<int> | none\npub def disk as\n    host: str\n\n    used: int = 1 + 1\n\
                 disk(**d, used=2)"
            ),
            "(def ids (| (list int) none))\n\
             (pub (def disk (record (host : str) (used : int = (+ 1 1)))))\n\
             (expr (call disk **d used=2))\n"
        );
        // Type variables (S36), also of the methods, before their own.
        assert_eq!(
            parse_ok(
                "def box<T> as\n    v: T\n    fn map<U>(f: T -> U) -> box<U> = box(v=f(self.v))"
            ),
            "(def box [T] (record (v : T)) (fn map [T U] ((self : (box T)) (f : (-> (T) U))) -> (box U) (call box v=(call f (. self v)))))\n"
        );
        // The line after a broken def is parsed normally.
        for src in [
            "def f as\n    | up(x: int)\n    | down\n",
            "def f as up(x: int) | down\n",
        ] {
            assert_eq!(
                parse_codes(&format!("{src}1 +")),
                ["E0009", "E0101"],
                "{src}"
            );
        }
        for src in [
            "def\n",
            "def 1 as int\n",
            "def f\n",
            "def f as\n",
            "def f as\n    1\n",
        ] {
            assert_eq!(
                parse_codes(&format!("{src}1 +")),
                ["E0101", "E0101"],
                "{src}"
            );
        }
        assert_eq!(
            parse_codes("def f as\n    x\n    y = 1\n"),
            ["E0410", "E0410"]
        );
        assert_eq!(parse_codes("let x = def\n"), ["E0101"]);
        assert_eq!(
            parse_ok(
                "def f as\n    x: int\n    fn m(n: int) -> int\n        self.x\n    fn k() -> int = 1\n\
                 def g as list<int>\n    fn m() -> int = self[0]\n1\na->b(1)->c().d\nx |> a->b(_, k=2)"
            ),
            "(def f (record (x : int)) (fn m ((self : f) (n : int)) -> int (block (expr (. self x)))) \
             (fn k ((self : f)) -> int 1))\n\
             (def g (class (list int)) (fn m ((self : g)) -> int (index self 0)))\n(expr 1)\n\
             (expr (. (-> (-> a b 1) c) d))\n(expr (|> x (-> a b _ k=2)))\n"
        );
        for (src, codes) in [
            (
                "def f as int\n    x: int\n    fn m() -> int = 1\n",
                &["E0101"][..],
            ),
            ("def f as int\n    pub fn m() -> int = 1\n", &["E0101"]),
            ("def f as int\n    overload fn m() -> int = 1\n", &["E0603"]),
            (
                "def f as int\n    fn m(self, n: int) -> int = 1\n",
                &["E0702"],
            ),
            (
                "def f as int\n    fn m() -> int:\n        1\n    fn k() -> int = 1 +\n",
                &["E0101", "E0101"],
            ),
            ("a->b\na->1()\n", &["E0101", "E0101"]),
        ] {
            let mut want = codes.to_vec();
            want.push("E0101");
            assert_eq!(parse_codes(&format!("{src}1 +")), want, "{src}");
        }
    }

    #[test]
    fn decorators() {
        assert_eq!(
            parse_ok(
                "@tail\n\n# c\npub fn f() -> int = 1\ndef a as int\n    @tail\n    fn m() -> int = 1\n\
                 fn g() -> int\n    @tail\n    fn h() -> int = 1\n    h()"
            ),
            "(pub (@tail (fn f () -> int 1)))\n(def a (class int) (@tail (fn m ((self : a)) -> int 1)))\n\
             (fn g () -> int (block (@tail (fn h () -> int 1)) (expr (call h))))\n"
        );
        assert_eq!(
            parse_ok("@tail\n@acc(a = 0,\n     b: list<int> = [a],)\nfn f() -> int = a"),
            "(@acc ((a = 0) (b : (list int) = (list a))) (@tail (fn f () -> int a)))\n"
        );
        for (src, codes) in [
            ("@tail", &["E0803"][..]),
            ("@", &["E0803"]),
            ("@tail\nimport fs", &["E0803"]),
            ("@tail(\n  1)\nfn f() -> int = 1 +", &["E0803", "E0101"]),
            ("@foo(1\nfn f() -> int = 1", &["E0803", "E0803"]),
            ("if true:\n    @tail\nelse: 1\n1 +", &["E0803", "E0101"]),
        ] {
            assert_eq!(parse_codes(src), codes, "{src}");
        }
    }

    #[test]
    fn tuples_dicts_and_fields() {
        assert_eq!(
            parse_ok(
                "(1,)\n(1, (2))\n((a, b) => a, c)\n{}\n{'a': 1, k: {},}\n{k: v for k in ks if k}"
            ),
            "(expr (tuple 1))\n(expr (tuple 1 2))\n(expr (tuple (lambda ((a) (b)) a) c))\n\
             (expr (dict))\n(expr (dict 'a': 1 k: (dict)))\n\
             (expr (dict-comp k: v (for k ks) (if k)))\n"
        );
        assert_eq!(
            parse_ok("a.b.match[0].c(1).d?\n-a.b\nx |> a.f(1)\n'{a.b}{{}}{{1: '}'}}'"),
            "(expr (? (. (call (. (index (. (. a b) match) 0) c) 1) d)))\n(expr (neg (. a b)))\n\
             (expr (|> x (call (. a f) 1)))\n\
             (expr (interp (. a b) (dict) (dict 1: '\\}')))\n"
        );
        assert_eq!(parse_codes("{1: 2"), ["E0103"]);
        assert_eq!(parse_codes("{1"), ["E0103"]);
        assert_eq!(parse_codes("{1: 2, **d}"), ["E0101"]);
        assert_eq!(parse_codes("{1: 2, 3: 4 for x in xs}"), ["E0101"]);
        assert_eq!(parse_codes("(1, 2"), ["E0103"]);
        assert_eq!(parse_codes("(1, 2]"), ["E0101"]);
        assert_eq!(parse_codes("(,)"), ["E0101"]);
        assert_eq!(parse_codes("x."), ["E0101"]);
        assert_eq!(parse_codes("x.'a'"), ["E0101"]);
    }

    #[test]
    fn list_errors() {
        assert_eq!(parse_codes("[1, 2"), ["E0103"]);
        assert_eq!(parse_codes("[1 2]"), ["E0101"]);
        assert_eq!(parse_codes("xs[1"), ["E0103"]);
        assert_eq!(parse_codes("[x for 1 in xs]"), ["E0101"]);
        assert_eq!(parse_codes("[x for x xs]"), ["E0101"]);
        // `in` does not chain with comparisons (Python's chaining is not
        // supported): parentheses are required.
        assert_eq!(parse_codes("a in b == c"), ["E0101"]);
        assert_eq!(parse_codes("a < b in c"), ["E0101"]);
        assert_eq!(parse_codes("a in b in c"), ["E0101"]);
    }

    #[test]
    fn lambda_errors() {
        assert_eq!(parse_codes("(x = 1) => x"), ["E0101"]);
        assert_eq!(parse_codes("(x, 1) => x"), ["E0101"]);
    }

    // Snapshot: src/snapshots/valo_compiler__parser__tests__functions_and_calls.snap
    #[test]
    fn functions_and_calls() {
        insta::assert_snapshot!(parse_ok(
            "fn add(x: int, y: int) -> int = x + y\n\
             fn fact(n: int) -> int\n    if n <= 1: 1\n    else: n * fact(n - 1)\n\
             fn first<T, U>(xs: list<T>, f: T -> U,) -> T | none =\n    g(xs)\n\
             fn unit() -> () = ()\n\
             f()\nf(1)(2, 3,)\n-f(x) ** 2\nadd(\n    1,\n    2,\n)\n\
             x |> f |> g(1) |> h(k=2)\n\
             1 + 2 |> f\n  |> g\n\
             f(a, _, b=1)"
        ));
    }

    #[test]
    fn function_errors() {
        // Missing annotations are reported, and parsing goes on.
        assert_eq!(
            parse_codes("fn f(x, y: int)\n    x\nfn g(a: int) = a\n1 +"),
            ["E0410", "E0410", "E0410", "E0101"]
        );
        assert_eq!(parse_codes("fn (x: int) -> int = x"), ["E0101"]);
        assert_eq!(parse_codes("fn f(x: int) -> int x"), ["E0101"]);
        assert_eq!(parse_codes("fn f(1) -> int = 1"), ["E0101"]);
        assert_eq!(parse_codes("fn f() -> int =\n    1\n    2"), ["E0101"]);
        // `:` after the header is reserved (S2): one error, and the body is
        // still parsed, so the lines below do not cascade.
        assert_eq!(
            parse_codes("fn f() -> int:\n    let a = 1\n    a\n1 +"),
            ["E0101", "E0101"]
        );
        assert_eq!(parse_codes("fn f() -> int: 1\nf()"), ["E0101"]);
        assert_eq!(parse_codes("fn f():\n    1"), ["E0410", "E0101"]);
        // A header without a body (reserved for declarations).
        assert_eq!(parse_codes("fn f() -> int\nf()"), ["E0101"]);
        assert_eq!(parse_codes("fn f() -> int"), ["E0101"]);
        // A missing return type is reported when the body starts below.
        assert_eq!(parse_codes("fn f(x: int)\n    x"), ["E0410"]);
        assert_eq!(parse_codes("f(1 2)"), ["E0101"]);
        assert_eq!(parse_codes("f(a=1, 2)"), ["E0101"]);
        assert_eq!(parse_codes("f(1"), ["E0103"]);
        // Defaulted parameters come last (S19).
        assert_eq!(
            parse_codes("fn f(a: int = 1, b: int) -> int = a\n1 +"),
            ["E0423", "E0101"]
        );
        assert!(parse_codes("fn f(a: int, b: int = a + 1, c: int = 2,) -> int = a").is_empty());
        assert_eq!(
            parse_codes("let v = if a:\n    fn f() -> int = 1\nelse: 2"),
            ["E0104"]
        );
    }
}
