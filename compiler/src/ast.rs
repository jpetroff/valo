//! # Abstract syntax tree (`ast.rs`)
//!
//! **What this file is:** the tree-shaped representation of a program after
//! parsing. `1 + 2 * 3` becomes `Binary(+, Int 1, Binary(*, Int 2, Int 3))`:
//! parentheses, spaces and comments are gone; operator precedence is now
//! explicit in the shape of the tree.
//!
//! **Pipeline position:** built by `parser.rs`, read by `resolve.rs` and
//! `codegen.rs`. Printed as S-expressions by `valo check --dump ast`.
//!
//! **Textbook chapter:** `docs/impl/04-syntax-analysis.md`.
//!
//! ## Structure (M8)
//!
//! ```text
//! Program { imports: Vec<Import>, items: Vec<Item> }
//! Import { path: ImportPath, what }      `import ./a/b as c`, `from a import x as y` (I3)
//! Item::Expr(Expr)                       an expression line
//!     ::Let(Binding)                     `let name (: type)? = init`
//!     ::Fn(FnDef)                        `fn name<T>(p: type, …) -> type` + `= expr` or indented body
//! Binding { id, name, name_span, ann: Option<TypeExpr>, init: Expr, public }
//!     ::Def(TypeDef)                     `def name as type`, or indented fields (C1)
//! TypeDef { id, name, body: DefBody::{Alias(TypeExpr), Record(Vec<Param>), Class(Param)},
//!           methods: Vec<FnDef>, span, public }
//! FnDef { id, name, type_params, params: Vec<Param>, ret, body: Expr, span, public,
//!         tail: Option<Span>,            `@tail` above it (S31)
//!         accs: Vec<Param> }             `@acc(a = 0)` above it (S31)
//! Param { id, name, span, ann: Option<TypeExpr>, default: Option<Expr> }
//! Expr { id: NodeId, span: Span, kind: ExprKind }
//! ExprKind::Int(i64) | Float(f64) | Bool(bool) | Unit
//!         ::Name(String)                 a reference to a binding
//!         ::Path(Path)                   `namespace::name` (I2)
//!         ::Unary  { op: UnaryOp, operand }          `-x`
//!         ::Not(operand)                             `not x`
//!         ::Binary { op: BinOp, op_span, lhs, rhs }  arithmetic
//!         ::Logic  { op: LogicOp, op_span, lhs, rhs } `and` / `or`
//!         ::Compare { first, rest: Vec<CmpLink> }    `a < b <= c` (one node per chain)
//!         ::If { cond, then_br, else_br }            both forms; `elif` = nested If
//!         ::Match(Match { subjects, arms })          `match x:` + arms `pattern ~> body` (O2)
//!         ::Block(Vec<Item>)                         indented block; last item is an Expr
//!         ::Assert(expr)                             `assert e`, value `()`
//!         ::Call { callee, args: Vec<Arg>, piped }   `f(a, k=b)`
//!         ::MethodCall { recv, name, args, piped }   `x->f(a)` (C2)
//!         ::Pipe { lhs, rhs }                        `x |> f(a)`; rewritten to a
//!                                                    `Call` by `desugar.rs`
//!         ::Lambda(Lambda{params, body, origin})     `x => e`, `(a, b) => e` (M6)
//!         ::Str(String)                              `'text'` (M7)
//!         ::Interp(Vec<StrPart>)                     `'a {x} b'`: Text / Expr parts (M7)
//!         ::None | Try(expr)                         `none`, postfix `e?` (M7)
//!         ::List(Vec<Expr>) | Index { base, index }  `[a, b]`, `xs[i]` (M8)
//!         ::In { item, coll, negated }               `x in xs`, `x not in xs` (M8)
//!         ::Comprehension { key, elem, clauses }     `[e for x in xs if c]` (M8), `{k: e for …}` (C0)
//!         ::Tuple(Vec<Expr>) | Dict(Vec<(Expr, Expr)>)  `(a, b)`, `{k: v}` (C0)
//!         ::Field { base, name, name_span }          `d.key` (C0)
//!         ::Builtin(id)                              a built-in by id (desugar only)
//! Arg::Positional(Expr) | Keyword { name, value } | Placeholder (`_`, M6) | Spread (`**e`, C1)
//! TypeExpr { span, kind: TypeKind }      annotations (checked from M10)
//! ```
//!
//! ## Where to change things
//!
//! | I want to…                              | Look at                                                       |
//! |-----------------------------------------|---------------------------------------------------------------|
//! | add an expression form (names, `if`, calls) | new variant in `ExprKind`; then `impl fmt::Display for Expr` (S-expr), `parser.rs`, `codegen.rs` — the Rust compiler lists every `match` you must extend |
//! | add a top-level form (`fn`, `def`)       | new variant in `enum Item`; then `dump`, `parser.rs` (`Parser::item`), `resolve.rs`, `codegen.rs` (`compile`) |
//! | add a type form                          | `TypeKind` + its `Display`, `Parser::type_expr`  |
//! | add an operator                          | `BinOp` / `UnaryOp` + `BinOp::as_str`                         |
//!
//! It is a plain `Box` tree (plan §1.1). Every expression carries a `NodeId`,
//! so later passes (resolve, type checks) can attach side tables keyed by id,
//! and a `Span` for diagnostics and the bytecode span table.
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `Box<Expr>` — a heap pointer; needed because a type cannot contain
//!   itself directly (it would have infinite size) (*Ownership and borrowing*).
//! - struct-like enum variants `Binary { op, lhs, rhs }` (*Enums*).
//! - newtype `struct NodeId(pub u32)` (*Structs*).

use std::fmt::{self, Write as _};

use crate::span::Span;
use valo_vm::text::{HoleType, Re, TextPattern};
use valo_vm::value::quote;

/// Unique id of an AST node within one program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// A whole source file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// Imports in source order (they come first in the file, S26).
    pub imports: Vec<Import>,
    /// Top-level items in source order.
    pub items: Vec<Item>,
    /// The next unused `NodeId` (every id in the tree is smaller), so
    /// `desugar.rs` can create new nodes.
    pub next_id: u32,
}

/// A top-level item.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// An expression evaluated for its effect; its value is discarded
    /// (shown with `valo run --echo`).
    Expr(Expr),
    /// An immutable binding (syntax.md S5).
    Let(Binding),
    /// A named function definition (syntax.md S2).
    Fn(FnDef),
    /// A type definition (syntax.md S8, C1).
    Def(TypeDef),
}

/// `def name as …` (S8): only at the top level of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDef {
    /// Node id; the resolver records the constructor's global slot under it.
    pub id: NodeId,
    /// Type name.
    pub name: String,
    /// Span of the name.
    pub name_span: Span,
    /// Declared type variables (S36): `def tree<T> as`. The methods have them
    /// too, before their own.
    pub type_params: Vec<(String, Span)>,
    /// What it is.
    pub body: DefBody,
    /// From `def` to the end.
    pub span: Span,
    /// Its methods (C2, S30).
    pub methods: Vec<FnDef>,
    /// Exported from its module (`pub def`, S26).
    pub public: bool,
    /// `@state(keep=n)` above it (S38): its constructor makes a state.
    pub state: Option<StateDecl>,
}

/// The decorator `@state(keep=n)` of a type (S38, 10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateDecl {
    /// How many older values a state keeps (0…1024).
    pub keep: u16,
    /// The decorator.
    pub span: Span,
}

/// What a `def` defines.
#[derive(Debug, Clone, PartialEq)]
pub enum DefBody {
    /// `def ids as list<int>`: another name for a type.
    Alias(TypeExpr),
    /// Indented fields `name: type (= default)?`: a record. A field's `ann` is
    /// `None` only after E0410 was reported.
    Record(Vec<Param>),
    /// `def json as dict<str, any>` with methods below it (S30, C2): a type of
    /// its own that wraps a value. The parameter of its constructor.
    Class(Param),
}

impl DefBody {
    /// The parameters of the constructor; `None` for an alias.
    pub fn params(&self) -> Option<&[Param]> {
        match self {
            DefBody::Alias(_) => None,
            DefBody::Record(fields) => Some(fields),
            DefBody::Class(p) => Some(std::slice::from_ref(p)),
        }
    }
}

/// `import path (as name)?` or `from path import a, b as c` (S26, I3).
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    /// The whole line.
    pub span: Span,
    /// Which module.
    pub path: ImportPath,
    /// What the line makes visible.
    pub what: ImportWhat,
}

/// The module an import names.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPath {
    /// As written: `./lib/json` (a file, relative to the importing one) or
    /// `fs` (a standard module, or a library, S35).
    pub text: String,
    /// Source range.
    pub span: Span,
}

impl ImportPath {
    /// Names a file (`./a`, `../a`), not a standard module or library.
    pub fn is_file(&self) -> bool {
        self.text.starts_with('.')
    }

    /// The module's own name: the last part of the path.
    pub fn module_name(&self) -> &str {
        self.text.rsplit('/').next().unwrap_or(&self.text)
    }
}

/// What an import makes visible.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportWhat {
    /// `import path (as alias)?`: the module, for `name::member`.
    Module {
        /// The name after `as`.
        alias: Option<(String, Span)>,
    },
    /// `from path import …`: some of its names.
    Names(Vec<ImportName>),
}

/// One name of a `from … import` line.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportName {
    /// Name in the module.
    pub name: String,
    /// Its span.
    pub span: Span,
    /// The name after `as`.
    pub alias: Option<(String, Span)>,
}

impl ImportName {
    /// The name this file uses, and where it is written.
    pub fn local(&self) -> (&str, Span) {
        match &self.alias {
            Some((a, s)) => (a, *s),
            None => (&self.name, self.span),
        }
    }
}

impl fmt::Display for Import {
    /// `(import ./lib/json as j)`, `(from fs import read (write as w))`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.what {
            ImportWhat::Module { alias: None } => write!(f, "(import {})", self.path.text),
            ImportWhat::Module {
                alias: Some((a, _)),
            } => {
                write!(f, "(import {} as {a})", self.path.text)
            }
            ImportWhat::Names(names) => {
                write!(f, "(from {} import", self.path.text)?;
                for n in names {
                    match &n.alias {
                        Some((a, _)) => write!(f, " ({} as {a})", n.name)?,
                        None => write!(f, " {}", n.name)?,
                    }
                }
                write!(f, ")")
            }
        }
    }
}

/// `fn name<T, …>(params) -> ret` followed by `= expr` or an indented block
/// on the next lines (no `:`, syntax.md S2).
#[derive(Debug, Clone, PartialEq)]
pub struct FnDef {
    /// Node id; the resolver records the function's global slot under it.
    pub id: NodeId,
    /// Function name.
    pub name: String,
    /// Span of the name.
    pub name_span: Span,
    /// Declared type variables (S20), with their spans.
    pub type_params: Vec<(String, Span)>,
    /// Parameters in order.
    pub params: Vec<Param>,
    /// Return type. Required (S13); `None` only after E0410 was reported.
    pub ret: Option<TypeExpr>,
    /// Body; its value is the function's result.
    pub body: Expr,
    /// From `fn` to the end of the body.
    pub span: Span,
    /// Exported from its module (`pub fn`, S26).
    pub public: bool,
    /// Span of `overload` (O1, S29): a further member of the family of the
    /// `fn` of this name.
    pub overload: Option<Span>,
    /// Span of the decorator `@tail` (S31): every own call must be a tail call.
    pub tail: Option<Span>,
    /// The accumulators (S31): private values that only the fn reads and sets.
    /// The start value is in `default`.
    pub accs: Vec<Param>,
    /// Span of the decorator `@acc`.
    pub acc_span: Option<Span>,
    /// Without a body (only in the files of `std/`): declares a function
    /// written in Rust. `body` is a placeholder.
    pub native: bool,
}

impl FnDef {
    /// Whether this is a method of a `def` (C2). Its first parameter is the
    /// hidden `self`, added by the parser.
    pub fn is_method(&self) -> bool {
        self.params.first().is_some_and(|p| p.name == SELF)
    }

    /// The name a method is found by (S36): its name, except for `fn -()`,
    /// unary minus, which may stand beside `fn -(other)`.
    pub fn method_key(&self) -> &str {
        match (self.name.as_str(), &self.params[..]) {
            ("-", [p]) if p.name == SELF => NEG_METHOD,
            (name, _) => name,
        }
    }
}

pub use valo_vm::builtins::{INDEX_METHOD, NEG_METHOD};

/// Name of the hidden parameter of a method. A keyword, so that nothing else
/// has this name.
pub const SELF: &str = "self";

/// One function parameter `name: type (= default)?`.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// Node id; the resolver records the parameter's local binding under it.
    pub id: NodeId,
    /// Name.
    pub name: String,
    /// Span of the name.
    pub span: Span,
    /// Type. Required (S13); `None` only after E0410 was reported.
    pub ann: Option<TypeExpr>,
    /// Default value (keyword-only parameter, S19; M4b).
    pub default: Option<Expr>,
}

/// One argument of a call.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// `f(x)`.
    Positional(Expr),
    /// `f(name=x)` (S19; M4b).
    Keyword {
        /// Parameter name.
        name: String,
        /// Span of the name.
        name_span: Span,
        /// Value.
        value: Expr,
    },
    /// `f(_)`: placeholder for partial application (S1; M6).
    Placeholder(Span),
    /// `disk(**d)`: the fields of a record (S17; C1).
    Spread {
        /// From `**` to the end.
        span: Span,
        /// The record.
        value: Expr,
    },
}

impl Arg {
    /// Its value; a placeholder has none.
    pub fn value(&self) -> Option<&Expr> {
        match self {
            Arg::Positional(x) | Arg::Keyword { value: x, .. } | Arg::Spread { value: x, .. } => {
                Some(x)
            }
            Arg::Placeholder(_) => None,
        }
    }
}

/// An anonymous function (S3). The enclosing `Expr`'s id keys the
/// resolver's capture list for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Lambda {
    /// Parameters (annotations optional, never a default).
    pub params: Vec<Param>,
    /// Body; its value is the result.
    pub body: Expr,
    /// Written in the source, or made by `desugar.rs` (decides its display
    /// name, plan D23).
    pub origin: LambdaOrigin,
}

/// `with a as x, b as y while c: body` (S38, 10.4). `desugar.rs` turns
/// `cond` and `body` into lambdas (`LambdaOrigin::Loop`) whose parameters
/// are the names of the states: the loop calls them every frame.
#[derive(Debug, Clone, PartialEq)]
pub struct With {
    /// `value as name`, in order.
    pub heads: Vec<WithHead>,
    /// `key=k`: a child loop (10.8) whose key changes is mounted afresh.
    pub key: Option<Expr>,
    /// `while c`.
    pub cond: Option<Expr>,
    /// The body.
    pub body: Expr,
}

/// `value as name` in a `with` header.
#[derive(Debug, Clone, PartialEq)]
pub struct WithHead {
    /// The state.
    pub value: Expr,
    /// The name it has in the loop.
    pub name: String,
    /// Span of the name.
    pub name_span: Span,
}

/// `defer(after=t, key=k) e` (S38, 10.4). `desugar.rs` turns `body` into a
/// lambda of the states of the `with` around (`LambdaOrigin::Loop`), and
/// sets `state` to the first of them, which names the loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Defer {
    /// The keyword.
    pub kw: Span,
    /// `after=`: seconds.
    pub after: Option<Expr>,
    /// `key=`: replaces a pending item with an equal key.
    pub key: Option<Expr>,
    /// `when=`: a task; the work is a function of its result (10.7).
    pub when: Option<Expr>,
    /// What runs.
    pub body: Expr,
    /// The first state of the `with` around; `None` outside of one (E0907).
    pub state: Option<Expr>,
    /// Directly in a loop body, outside `on` and deferred work: it would
    /// run every frame (E0910). Set by `desugar.rs`.
    pub in_body: bool,
}

/// `on` lines and their body (S38, 10.5).
#[derive(Debug, Clone, PartialEq)]
pub struct On {
    /// One per stacked line; the body runs if any of them fires.
    pub lines: Vec<OnLine>,
    /// The body.
    pub body: Expr,
}

/// `on s.a, t.b if g:` — fires when all the fields changed in the last
/// frame and `g` is true.
#[derive(Debug, Clone, PartialEq)]
pub struct OnLine {
    /// The keyword.
    pub kw: Span,
    /// Field paths: `s`, `s.a`, `s.a.b`.
    pub paths: Vec<Expr>,
    /// `if g`.
    pub guard: Option<Expr>,
}

/// Where a lambda comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LambdaOrigin {
    /// Written in the source: named after its `let`, else `<lambda@l:c>`.
    Source,
    /// A `_` partial of the named function (or `<expr>`): `<partial f@l:c>`.
    Partial(String),
    /// A step of a list comprehension (M8): `<comprehension@l:c>`. A `?`
    /// directly inside one is E0208.
    Comprehension,
    /// The body, `while` condition or deferred work of a loop (S38): its
    /// parameters are the open states of the `with`.
    Loop,
    /// The value of a field in a `set` inside a loop (S38): evaluated when
    /// the change is applied, its parameter the state built so far.
    Change,
}

/// One clause of a list comprehension (S15).
#[derive(Debug, Clone, PartialEq)]
pub enum Clause {
    /// `for var in iter`.
    For {
        /// Loop variable (`_` allowed).
        var: String,
        /// Its span.
        var_span: Span,
        /// The list iterated over.
        iter: Expr,
    },
    /// `if cond`: keep only elements for which `cond` is true.
    If(Expr),
}

/// `let name (: type)? = init`.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// Node id; the resolver records which slot the binding defines.
    pub id: NodeId,
    /// Bound name; `_` binds nothing (the value is discarded).
    pub name: String,
    /// Span of the name.
    pub name_span: Span,
    /// Optional annotation (parsed and stored; checked at runtime from M10).
    pub ann: Option<TypeExpr>,
    /// Initialiser.
    pub init: Expr,
    /// Exported from its module (`pub let`, S26).
    pub public: bool,
}

/// A type annotation (syntax.md S4, S9, S10, S20).
#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    /// Source range.
    pub span: Span,
    /// Which form.
    pub kind: TypeKind,
}

/// Type annotation forms.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeKind {
    /// `int`, `str`, `none`, a type variable `T`, …
    Name(String),
    /// `json::value`: a type of a module (S26).
    Path(Path),
    /// `list<int>`, `dict<str, int>`, `tree<int>` (S36).
    Generic(String, Vec<TypeExpr>),
    /// `shapes::pair<int, str>`: a generic type of a module (S36).
    PathGeneric(Path, Vec<TypeExpr>),
    /// `()`.
    Unit,
    /// `(A, B)`.
    Tuple(Vec<TypeExpr>),
    /// `A | B` (optional: `T | none`).
    Union(Box<TypeExpr>, Box<TypeExpr>),
    /// `T ! E` (result).
    Result(Box<TypeExpr>, Box<TypeExpr>),
    /// `A -> B`, `(A, B) -> C`, `() -> C`.
    Fn(Vec<TypeExpr>, Box<TypeExpr>),
}

/// `namespace::name` (S26): a name of a module or of a built-in type. Looked
/// up apart from values, so no `let` can hide it.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// The part before `::`.
    pub namespace: String,
    /// Span of the part before `::`.
    pub namespace_span: Span,
    /// The part after `::`.
    pub name: String,
    /// Span of the part after `::`.
    pub name_span: Span,
}

impl Path {
    /// From the first to the last character.
    pub fn span(&self) -> Span {
        self.namespace_span.to(self.name_span)
    }
}

impl fmt::Display for Path {
    /// As in the source.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}::{}", self.namespace, self.name)
    }
}

/// `match x:` and its arms, or the clauses of a fn. The first arm whose patterns fit and whose guard
/// is true is taken; R0210 if there is none.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    /// The values matched: one in a `match`, the required parameters (as
    /// names) in a fn with clauses.
    pub subjects: Vec<Expr>,
    /// The arms in source order.
    pub arms: Vec<Arm>,
    /// The body of a fn written as clauses (`| pattern, … ~> body`, O3), not a
    /// `match` expression. Only R0210 says so.
    pub clauses: bool,
}

/// `pattern (if guard)? ~> body`.
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    /// One pattern per subject.
    pub patterns: Vec<Pattern>,
    /// Must be a bool at run time.
    pub guard: Option<Expr>,
    /// Value of the match if the arm is taken.
    pub body: Expr,
}

impl Arm {
    /// From the first to the last pattern.
    pub fn span(&self) -> Span {
        let spans = self.patterns.iter().map(|p| p.span);
        spans.reduce(Span::to).unwrap_or(self.body.span)
    }
}

/// A pattern (S7, S29).
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    /// Node id; the resolver records the local that the pattern binds.
    pub id: NodeId,
    /// Source range.
    pub span: Span,
    /// Which form.
    pub kind: PatternKind,
}

/// Pattern forms.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    /// `_`: any value.
    Wild,
    /// `n`: any value, bound to a new name (never compared with an old one).
    Bind(String),
    /// A value of the same type that is equal: `1`, `-2.5`, `'a'`, `true`,
    /// `none`, `()`.
    Literal(Expr),
    /// `n: int`, `_: int | none`: a value of that type.
    Type {
        /// The name it is bound to (`None`: `_`).
        name: Option<String>,
        /// Span of the name or `_`.
        name_span: Span,
        /// The type.
        ty: TypeExpr,
    },
    /// `ok(p)`: an ok whose value fits `p`.
    Ok(Box<Pattern>),
    /// `err(p)`: an err whose payload fits `p`.
    Err(Box<Pattern>),
    /// `'GET {path}'`, `re'(?<n>\d+)'`: a str of this form (S34).
    Text(TextPat),
}

/// A text pattern.
#[derive(Debug, Clone, PartialEq)]
pub struct TextPat {
    /// What the text must look like.
    pub source: TextSource,
    /// The holes, or the named groups of a regex, in order.
    pub holes: Vec<Hole>,
}

/// What a text pattern is written as.
#[derive(Debug, Clone, PartialEq)]
pub enum TextSource {
    /// The fixed texts around the holes (one more than the holes).
    Texts(Vec<String>),
    /// A regex, and the numbers of its named groups.
    Regex(String, Vec<usize>),
}

/// A part of a text that a pattern takes out.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// Node id; the resolver records the local that the hole binds.
    pub id: NodeId,
    /// Span of the name or `_`.
    pub span: Span,
    /// The name it is bound to (`None`: `_`).
    pub name: Option<String>,
    /// What the text must be.
    pub ty: HoleType,
    /// A group that may take no part in a match: then the value is `none`.
    pub optional: bool,
}

impl TextPat {
    /// The pattern as the VM matches it (`None` after E0011).
    pub fn compile(&self) -> Option<TextPattern> {
        Some(match &self.source {
            TextSource::Texts(texts) => TextPattern::Holes {
                texts: texts.clone(),
                holes: self.holes.iter().map(|h| h.ty).collect(),
            },
            TextSource::Regex(source, groups) => TextPattern::Regex {
                re: Re::new(source).ok()?,
                groups: groups.clone(),
            },
        })
    }
}

impl fmt::Display for TextPat {
    /// `(text 'GET ' path ' HTTP/' (v : float))`, `(text re'(?<n>a)' n)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hole = |h: &Hole| {
            let name = h.name.as_deref().unwrap_or("_");
            match h.ty {
                HoleType::Str => name.to_string(),
                HoleType::Int => format!("({name} : int)"),
                HoleType::Float => format!("({name} : float)"),
            }
        };
        f.write_str("(text")?;
        match &self.source {
            TextSource::Texts(texts) => {
                for (i, t) in texts.iter().enumerate() {
                    if !t.is_empty() {
                        write!(f, " {}", quote(t))?;
                    }
                    if let Some(h) = self.holes.get(i) {
                        write!(f, " {}", hole(h))?;
                    }
                }
            }
            TextSource::Regex(source, _) => {
                write!(f, " re'{source}'")?;
                for h in &self.holes {
                    write!(f, " {}", hole(h))?;
                }
            }
        }
        f.write_str(")")
    }
}

impl fmt::Display for Pattern {
    /// `_`, `n`, `1`, `(n : int)`, `(ok n)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            PatternKind::Wild => f.write_str("_"),
            PatternKind::Bind(n) => f.write_str(n),
            PatternKind::Literal(e) => write!(f, "{e}"),
            PatternKind::Type { name, ty, .. } => {
                write!(f, "({} : {ty})", name.as_deref().unwrap_or("_"))
            }
            PatternKind::Ok(p) => write!(f, "(ok {p})"),
            PatternKind::Err(p) => write!(f, "(err {p})"),
            PatternKind::Text(t) => write!(f, "{t}"),
        }
    }
}

impl fmt::Display for Match {
    /// `(match x (arm 1 'one') (arm n (if (> n 1)) 'more'))`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.clauses { "(clauses" } else { "(match" })?;
        for s in &self.subjects {
            write!(f, " {s}")?;
        }
        for a in &self.arms {
            f.write_str(" (arm")?;
            for p in &a.patterns {
                write!(f, " {p}")?;
            }
            if let Some(g) = &a.guard {
                write!(f, " (if {g})")?;
            }
            write!(f, " {})", a.body)?;
        }
        f.write_str(")")
    }
}

/// An expression node.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    /// Node id.
    pub id: NodeId,
    /// Source range (includes surrounding parentheses).
    pub span: Span,
    /// What kind of expression.
    pub kind: ExprKind,
}

/// Expression kinds.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// Integer literal.
    Int(i64),
    /// Float literal.
    Float(f64),
    /// `true` / `false`.
    Bool(bool),
    /// The unit value `()`.
    Unit,
    /// A name reference (resolved by `resolve.rs`).
    Name(String),
    /// `int::parse` (S26).
    Path(Path),
    /// `not x` (bool only).
    Not(Box<Expr>),
    /// Short-circuit `and` / `or` (bool operands only, syntax.md S11).
    Logic {
        /// Operator.
        op: LogicOp,
        /// Span of the operator keyword.
        op_span: Span,
        /// Left operand (always evaluated).
        lhs: Box<Expr>,
        /// Right operand (evaluated only if needed).
        rhs: Box<Expr>,
    },
    /// A comparison chain `first op1 x1 op2 x2 …` (Python): every operand
    /// is evaluated at most once, and evaluation stops at the first false link.
    Compare {
        /// Leftmost operand.
        first: Box<Expr>,
        /// One entry per operator (at least one).
        rest: Vec<CmpLink>,
    },
    /// Conditional expression (both forms of syntax.md S6; `elif` is a
    /// nested `If` in `else_br`). Both branches are required (D22).
    If {
        /// Condition (must be a bool at runtime).
        cond: Box<Expr>,
        /// Value when true.
        then_br: Box<Expr>,
        /// Value when false.
        else_br: Box<Expr>,
    },
    /// `match x:` and its arms (S7, O2).
    Match(Box<Match>),
    /// An indented block: bindings and expressions; its value is the last
    /// item, which the parser guarantees is an `Item::Expr` (E0104).
    Block(Vec<Item>),
    /// `assert e`: runtime error R0701 if `e` is false; value `()` (D29).
    Assert(Box<Expr>),
    /// A call `callee(args)` (syntax.md S1). `piped` marks calls made from a
    /// pipe by `desugar.rs`: the argument at that index (the piped value) is
    /// evaluated before the callee and the other arguments (Q17).
    Call {
        /// The function.
        callee: Box<Expr>,
        /// Arguments in source order.
        args: Vec<Arg>,
        /// Built from `lhs |> …`: index of the piped argument.
        piped: Option<usize>,
    },
    /// `recv->name(args)` (S30, C2): a method, found through the type of
    /// `recv`. `piped` as in `Call`; it is evaluated before `recv`.
    MethodCall {
        /// The receiver: `self` in the method.
        recv: Box<Expr>,
        /// Method name.
        name: String,
        /// Span of the name.
        name_span: Span,
        /// Arguments in source order, without the receiver.
        args: Vec<Arg>,
        /// Index of the piped argument.
        piped: Option<usize>,
    },
    /// A lambda `x => e`, `(a, b: int) => e`, `() => e` (syntax.md S3; M6).
    Lambda(Box<Lambda>),
    /// `with a as x, b as y while c: body`: a loop over states (S38, 10.4).
    With(Box<With>),
    /// `defer(after=t, key=k) e`: work for the end of the frame (S38, 10.4).
    Defer(Box<Defer>),
    /// `on s.a, t.b if g:` (stacked lines) and a body (S38, 10.5).
    /// `desugar.rs` turns one standing directly in a `with` body into an `if`
    /// of `Changed` tests; anywhere else it stays, and is E0909.
    On(Box<On>),
    /// Whether the field `path` of the open state `state` changed in the
    /// last frame (any field for an empty path). Made by `desugar.rs` for
    /// `on`.
    Changed {
        /// The state.
        state: Box<Expr>,
        /// Field names, outermost first, with their spans.
        path: Vec<(String, Span)>,
    },
    /// `re'…'` (S24): a valid regex.
    Regex(String),
    /// A string literal without interpolation (escapes decoded; M7).
    Str(String),
    /// The empty value `none` (S9, M7).
    None,
    /// Postfix `e?` (S10, M7): the value inside an `ok`, or return the
    /// `err` from the enclosing fn or lambda.
    Try(Box<Expr>),
    /// An interpolated string `'a {x} b'` (S12, M7): text and expressions
    /// in order; each expression is converted to text when it runs.
    Interp(Vec<StrPart>),
    /// A command `$(ls -l {dir})` or, in the background, `$&(…)` (S37): a
    /// pipeline of one or more commands, each a list of arguments. Only the
    /// parser produces it; `desugar.rs` rewrites it into a call of the std
    /// module `proc` before name resolution.
    Command {
        /// `$&(…)`.
        background: bool,
        /// The commands of the pipeline (`a | b`), in order.
        commands: Vec<Vec<CmdArg>>,
    },
    /// `lhs |> rhs` (S1). Only the parser produces it; `desugar.rs`
    /// rewrites it into a `Call` before name resolution.
    Pipe {
        /// Span of the `|>` token.
        op_span: Span,
        /// The value fed in.
        lhs: Box<Expr>,
        /// A call (the value becomes its first argument) or any function.
        rhs: Box<Expr>,
    },
    /// A list literal `[a, b, c]` (S14, M8).
    List(Vec<Expr>),
    /// `base[index]` (S14, M8).
    Index {
        /// The indexed value.
        base: Box<Expr>,
        /// The index.
        index: Box<Expr>,
    },
    /// A tuple literal `(a, b)`, `(a,)`: at least one element (S14, C0).
    Tuple(Vec<Expr>),
    /// A dict literal `{k: v, …}` (S14, C0).
    Dict(Vec<(Expr, Expr)>),
    /// `base.name` (S14, C0): data only, never a method.
    Field {
        /// The dict.
        base: Box<Expr>,
        /// The key.
        name: String,
        /// Span of the key.
        name_span: Span,
    },
    /// `item in coll` / `item not in coll` (S14, M8); `desugar.rs` turns it
    /// into a call of the `contains` built-in.
    In {
        /// Span of `in` (or `not in`).
        op_span: Span,
        /// The value looked for (evaluated first).
        item: Box<Expr>,
        /// The list, tuple, dict or str searched.
        coll: Box<Expr>,
        /// `not in`.
        negated: bool,
    },
    /// `[elem for x in xs if c …]` (S15, M8) or `{key: elem for …}` (C0);
    /// `desugar.rs` turns it into `map`/`filter`/`flat_map` calls. The first
    /// clause is a `For`.
    Comprehension {
        /// The key expression of a dict comprehension.
        key: Option<Box<Expr>>,
        /// The element (or value) expression.
        elem: Box<Expr>,
        /// Clauses in source order.
        clauses: Vec<Clause>,
    },
    /// The built-in `NATIVES[id]`, whatever its name is bound to (only made
    /// by `desugar.rs`, so user code that shadows `map` cannot break a
    /// comprehension; plan D14).
    Builtin(u16),
    /// Prefix operator.
    Unary {
        /// Operator.
        op: UnaryOp,
        /// Operand.
        operand: Box<Expr>,
    },
    /// `x[a:b]` (S34), where `a` and `b` may be left out; only before
    /// desugaring.
    Slice {
        /// What is cut.
        base: Box<Expr>,
        /// Where the slice starts.
        from: Option<Box<Expr>>,
        /// Where it ends (exclusive).
        to: Option<Box<Expr>>,
    },
    /// `x:spec` in `'{x:>8}'` (S34); only before desugaring.
    Format {
        /// The value.
        value: Box<Expr>,
        /// A valid spec.
        spec: String,
        /// Where it is, with its `:`.
        spec_span: Span,
    },
    /// Text operator `s \ p` (S34); only before desugaring.
    Text {
        /// Operator.
        op: TextOp,
        /// Span of the operator.
        op_span: Span,
        /// Left operand.
        lhs: Box<Expr>,
        /// Right operand.
        rhs: Box<Expr>,
    },
    /// Infix operator.
    Binary {
        /// Operator.
        op: BinOp,
        /// Span of the operator token.
        op_span: Span,
        /// Left operand.
        lhs: Box<Expr>,
        /// Right operand.
        rhs: Box<Expr>,
    },
}

/// One argument of a command (S37).
#[derive(Debug, Clone, PartialEq)]
pub enum CmdArg {
    /// Text and `{expr}` pieces written together: one argument.
    Parts(Vec<StrPart>),
    /// `{*xs}`: every element of a list, each one argument.
    Spread(Expr),
}

/// A piece of an interpolated string.
#[derive(Debug, Clone, PartialEq)]
pub enum StrPart {
    /// Literal text.
    Text(String),
    /// `{expr}`.
    Expr(Expr),
}

/// One `op operand` step of a comparison chain.
#[derive(Debug, Clone, PartialEq)]
pub struct CmpLink {
    /// Operator.
    pub op: CmpOp,
    /// Span of the operator token.
    pub op_span: Span,
    /// Right operand.
    pub rhs: Expr,
}

/// Comparison operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
}

impl CmpOp {
    /// Source spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            CmpOp::Eq => "==",
            CmpOp::Ne => "!=",
            CmpOp::Lt => "<",
            CmpOp::Le => "<=",
            CmpOp::Gt => ">",
            CmpOp::Ge => ">=",
        }
    }
}

/// Short-circuit logic operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicOp {
    /// `and`
    And,
    /// `or`
    Or,
}

/// Prefix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// `-x`
    Neg,
}

/// Infix operators (syntax.md S11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/` (true division, float result; M3)
    Div,
    /// `//`
    IDiv,
    /// `%`
    Mod,
    /// `**`
    Pow,
}

/// Text operators (S34). `desugar.rs` makes them calls of built-ins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOp {
    /// `\\`
    Split,
    /// `\\*`
    Join,
    /// `\\?`
    Found,
    /// `\\??`
    FindAll,
    /// `\\-`
    Remove,
    /// `\\/`
    Replace,
}

impl TextOp {
    /// Source spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            TextOp::Split => "\\",
            TextOp::Join => "\\*",
            TextOp::Found => "\\?",
            TextOp::FindAll => "\\??",
            TextOp::Remove => "\\-",
            TextOp::Replace => "\\/",
        }
    }
}

impl BinOp {
    /// Source spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::IDiv => "//",
            BinOp::Mod => "%",
            BinOp::Pow => "**",
        }
    }
}

impl Expr {
    /// Call `f` for the expressions directly inside. Lambdas and local fns are
    /// left out: their code belongs to another function.
    pub fn children(&self, f: &mut dyn FnMut(&Expr)) {
        match &self.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Name(_)
            | ExprKind::Path(_)
            | ExprKind::Str(_)
            | ExprKind::Regex(_)
            | ExprKind::None
            | ExprKind::Lambda(_)
            | ExprKind::Builtin(_) => {}
            ExprKind::Unary { operand: x, .. }
            | ExprKind::Not(x)
            | ExprKind::Assert(x)
            | ExprKind::Try(x)
            | ExprKind::Format { value: x, .. }
            | ExprKind::Field { base: x, .. } => f(x),
            ExprKind::Binary { lhs: a, rhs: b, .. }
            | ExprKind::Logic { lhs: a, rhs: b, .. }
            | ExprKind::Pipe { lhs: a, rhs: b, .. }
            | ExprKind::Text { lhs: a, rhs: b, .. }
            | ExprKind::Index { base: a, index: b }
            | ExprKind::In {
                item: a, coll: b, ..
            } => {
                f(a);
                f(b);
            }
            ExprKind::Slice { base, from, to } => {
                f(base);
                from.iter().chain(to).for_each(|b| f(b));
            }
            ExprKind::Compare { first, rest } => {
                f(first);
                rest.iter().for_each(|l| f(&l.rhs));
            }
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => {
                f(cond);
                f(then_br);
                f(else_br);
            }
            ExprKind::Match(m) => {
                m.subjects.iter().for_each(&mut *f);
                for arm in &m.arms {
                    arm.guard.iter().for_each(&mut *f);
                    f(&arm.body);
                }
            }
            ExprKind::With(w) => {
                w.heads.iter().for_each(|h| f(&h.value));
                w.key.iter().for_each(&mut *f);
                w.cond.iter().for_each(&mut *f);
                f(&w.body);
            }
            ExprKind::On(o) => {
                for l in &o.lines {
                    l.paths.iter().for_each(&mut *f);
                    l.guard.iter().for_each(&mut *f);
                }
                f(&o.body);
            }
            ExprKind::Changed { state, .. } => f(state),
            ExprKind::Defer(d) => {
                d.state.iter().for_each(&mut *f);
                d.after.iter().for_each(&mut *f);
                d.key.iter().for_each(&mut *f);
                d.when.iter().for_each(&mut *f);
                f(&d.body);
            }
            ExprKind::Block(items) => {
                for item in items {
                    match item {
                        Item::Expr(x) => f(x),
                        Item::Let(b) => f(&b.init),
                        Item::Fn(_) | Item::Def(_) => {}
                    }
                }
            }
            ExprKind::Call { callee, args, .. } => {
                f(callee);
                args.iter().filter_map(Arg::value).for_each(f);
            }
            ExprKind::MethodCall { recv, args, .. } => {
                f(recv);
                args.iter().filter_map(Arg::value).for_each(f);
            }
            ExprKind::Interp(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        f(x);
                    }
                }
            }
            ExprKind::Command { commands, .. } => {
                for arg in commands.iter().flatten() {
                    match arg {
                        CmdArg::Spread(x) => f(x),
                        CmdArg::Parts(parts) => {
                            for p in parts {
                                if let StrPart::Expr(x) = p {
                                    f(x);
                                }
                            }
                        }
                    }
                }
            }
            ExprKind::List(items) | ExprKind::Tuple(items) => items.iter().for_each(f),
            ExprKind::Dict(entries) => {
                for (k, v) in entries {
                    f(k);
                    f(v);
                }
            }
            ExprKind::Comprehension { key, elem, clauses } => {
                key.iter().for_each(|k| f(k));
                f(elem);
                for c in clauses {
                    match c {
                        Clause::For { iter, .. } => f(iter),
                        Clause::If(x) => f(x),
                    }
                }
            }
        }
    }
}

impl fmt::Display for Expr {
    /// S-expression form used by `--dump ast` and snapshots.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ExprKind::Int(n) => write!(f, "{n}"),
            ExprKind::Float(x) => write!(f, "{x:?}"),
            ExprKind::Bool(b) => write!(f, "{b}"),
            ExprKind::Unit => f.write_str("()"),
            ExprKind::Name(n) => f.write_str(n),
            ExprKind::Path(p) => write!(f, "{p}"),
            ExprKind::Call {
                callee,
                args,
                piped,
            } => {
                write!(
                    f,
                    "({} {callee}",
                    if piped.is_some() { "pcall" } else { "call" }
                )?;
                for a in args {
                    write!(f, " {a}")?;
                }
                f.write_str(")")
            }
            ExprKind::MethodCall {
                recv,
                name,
                args,
                piped,
                ..
            } => {
                write!(
                    f,
                    "({} {recv} {name}",
                    if piped.is_some() { "p->" } else { "->" }
                )?;
                for a in args {
                    write!(f, " {a}")?;
                }
                f.write_str(")")
            }
            ExprKind::Pipe { lhs, rhs, .. } => write!(f, "(|> {lhs} {rhs})"),
            ExprKind::Text { op, lhs, rhs, .. } => write!(f, "({} {lhs} {rhs})", op.as_str()),
            ExprKind::Str(text) => f.write_str(&quote(text)),
            ExprKind::Regex(text) => write!(f, "re'{text}'"),
            ExprKind::None => f.write_str("none"),
            ExprKind::Try(e) => write!(f, "(? {e})"),
            ExprKind::Format { value, spec, .. } => write!(f, "(format {value} {})", quote(spec)),
            ExprKind::Interp(parts) => {
                f.write_str("(interp")?;
                for p in parts {
                    match p {
                        StrPart::Text(t) => write!(f, " {}", quote(t))?,
                        StrPart::Expr(e) => write!(f, " {e}")?,
                    }
                }
                f.write_str(")")
            }
            ExprKind::Command {
                background,
                commands,
            } => {
                f.write_str(if *background { "(command&" } else { "(command" })?;
                for (i, cmd) in commands.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" |")?;
                    }
                    for arg in cmd {
                        match arg {
                            CmdArg::Spread(e) => write!(f, " (* {e})")?,
                            CmdArg::Parts(parts) => {
                                f.write_str(" (arg")?;
                                for p in parts {
                                    match p {
                                        StrPart::Text(t) => write!(f, " {}", quote(t))?,
                                        StrPart::Expr(e) => write!(f, " {e}")?,
                                    }
                                }
                                f.write_str(")")?;
                            }
                        }
                    }
                }
                f.write_str(")")
            }
            ExprKind::Lambda(l) => {
                f.write_str("(lambda ")?;
                match &l.origin {
                    LambdaOrigin::Source => {}
                    LambdaOrigin::Partial(n) => write!(f, "partial:{n} ")?,
                    LambdaOrigin::Comprehension => f.write_str("comp ")?,
                    LambdaOrigin::Loop => f.write_str("loop ")?,
                    LambdaOrigin::Change => f.write_str("change ")?,
                }
                f.write_str("(")?;
                for (i, p) in l.params.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ") {})", l.body)
            }
            ExprKind::Not(e) => write!(f, "(not {e})"),
            ExprKind::Logic { op, lhs, rhs, .. } => {
                let op = match op {
                    LogicOp::And => "and",
                    LogicOp::Or => "or",
                };
                write!(f, "({op} {lhs} {rhs})")
            }
            // One link prints like a binary operator; longer chains list
            // operands and operators in source order.
            ExprKind::Compare { first, rest } if rest.len() == 1 => {
                write!(f, "({} {first} {})", rest[0].op.as_str(), rest[0].rhs)
            }
            ExprKind::Compare { first, rest } => {
                write!(f, "(chain {first}")?;
                for l in rest {
                    write!(f, " {} {}", l.op.as_str(), l.rhs)?;
                }
                f.write_str(")")
            }
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => write!(f, "(if {cond} {then_br} {else_br})"),
            ExprKind::Match(m) => write!(f, "{m}"),
            ExprKind::Block(items) => {
                f.write_str("(block")?;
                for i in items {
                    write!(f, " {i}")?;
                }
                f.write_str(")")
            }
            ExprKind::Assert(e) => write!(f, "(assert {e})"),
            ExprKind::With(w) => {
                f.write_str("(with")?;
                for h in &w.heads {
                    write!(f, " ({} as {})", h.value, h.name)?;
                }
                if let Some(k) = &w.key {
                    write!(f, " key={k}")?;
                }
                if let Some(c) = &w.cond {
                    write!(f, " while {c}")?;
                }
                write!(f, " {})", w.body)
            }
            ExprKind::On(o) => {
                f.write_str("(on")?;
                for l in &o.lines {
                    f.write_str(" (")?;
                    for (i, p) in l.paths.iter().enumerate() {
                        if i > 0 {
                            f.write_str(" ")?;
                        }
                        write!(f, "{p}")?;
                    }
                    if let Some(g) = &l.guard {
                        write!(f, " if {g}")?;
                    }
                    f.write_str(")")?;
                }
                write!(f, " {})", o.body)
            }
            ExprKind::Changed { state, path } => {
                write!(f, "(changed {state}")?;
                for (p, _) in path {
                    write!(f, ".{p}")?;
                }
                f.write_str(")")
            }
            ExprKind::Defer(d) => {
                f.write_str("(defer")?;
                if let Some(a) = &d.after {
                    write!(f, " after={a}")?;
                }
                if let Some(k) = &d.key {
                    write!(f, " key={k}")?;
                }
                if let Some(t) = &d.when {
                    write!(f, " when={t}")?;
                }
                write!(f, " {})", d.body)
            }
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => write!(f, "(neg {operand})"),
            ExprKind::Binary { op, lhs, rhs, .. } => write!(f, "({} {lhs} {rhs})", op.as_str()),
            ExprKind::List(items) => {
                f.write_str("(list")?;
                for i in items {
                    write!(f, " {i}")?;
                }
                f.write_str(")")
            }
            ExprKind::Index { base, index } => write!(f, "(index {base} {index})"),
            ExprKind::Slice { base, from, to } => {
                write!(f, "(slice {base}")?;
                for bound in [from, to] {
                    match bound {
                        Some(b) => write!(f, " {b}")?,
                        None => f.write_str(" -")?,
                    }
                }
                f.write_str(")")
            }
            ExprKind::In {
                item,
                coll,
                negated,
                ..
            } => write!(
                f,
                "({} {item} {coll})",
                if *negated { "not-in" } else { "in" }
            ),
            ExprKind::Tuple(items) => {
                f.write_str("(tuple")?;
                for i in items {
                    write!(f, " {i}")?;
                }
                f.write_str(")")
            }
            ExprKind::Dict(entries) => {
                f.write_str("(dict")?;
                for (k, v) in entries {
                    write!(f, " {k}: {v}")?;
                }
                f.write_str(")")
            }
            ExprKind::Field { base, name, .. } => write!(f, "(. {base} {name})"),
            ExprKind::Comprehension { key, elem, clauses } => {
                match key {
                    Some(k) => write!(f, "(dict-comp {k}: {elem}")?,
                    None => write!(f, "(comp {elem}")?,
                }
                for c in clauses {
                    match c {
                        Clause::For { var, iter, .. } => write!(f, " (for {var} {iter})")?,
                        Clause::If(cond) => write!(f, " (if {cond})")?,
                    }
                }
                f.write_str(")")
            }
            ExprKind::Builtin(id) => {
                let name = valo_vm::builtins::NATIVES
                    .get(*id as usize)
                    .map_or("?", |n| n.name);
                write!(f, "(builtin {name})")
            }
        }
    }
}

impl fmt::Display for TypeExpr {
    /// S-expression form: `(list int)`, `(| int none)`, `(-> (int int) int)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            TypeKind::Name(n) => f.write_str(n),
            TypeKind::Path(p) => write!(f, "{p}"),
            TypeKind::Generic(n, args) => {
                write!(f, "({n}")?;
                for a in args {
                    write!(f, " {a}")?;
                }
                f.write_str(")")
            }
            TypeKind::PathGeneric(p, args) => {
                write!(f, "({p}")?;
                for a in args {
                    write!(f, " {a}")?;
                }
                f.write_str(")")
            }
            TypeKind::Unit => f.write_str("()"),
            TypeKind::Tuple(ts) => {
                f.write_str("(tuple")?;
                for t in ts {
                    write!(f, " {t}")?;
                }
                f.write_str(")")
            }
            TypeKind::Union(a, b) => write!(f, "(| {a} {b})"),
            TypeKind::Result(a, b) => write!(f, "(! {a} {b})"),
            TypeKind::Fn(params, ret) => {
                f.write_str("(-> (")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ") {ret})")
            }
        }
    }
}

impl fmt::Display for Arg {
    /// `x`, `name=x` or `_`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Arg::Positional(e) => write!(f, "{e}"),
            Arg::Keyword { name, value, .. } => write!(f, "{name}={value}"),
            Arg::Placeholder(_) => f.write_str("_"),
            Arg::Spread { value, .. } => write!(f, "**{value}"),
        }
    }
}

impl fmt::Display for Param {
    /// `(x : int)`, `(x : int = 1)`, `(x)` when the type is missing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}", self.name)?;
        if let Some(t) = &self.ann {
            write!(f, " : {t}")?;
        }
        if let Some(d) = &self.default {
            write!(f, " = {d}")?;
        }
        f.write_str(")")
    }
}

impl fmt::Display for FnDef {
    /// `(fn name [T] ((x : int)) -> int body)`; `(@tail (fn …))`,
    /// `(@acc ((a = 0)) (fn …))`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.accs.is_empty() {
            f.write_str("(@acc (")?;
            for (i, p) in self.accs.iter().enumerate() {
                write!(f, "{}{p}", if i > 0 { " " } else { "" })?;
            }
            f.write_str(") ")?;
        }
        if self.tail.is_some() {
            f.write_str("(@tail ")?;
        }
        if self.overload.is_some() {
            f.write_str("(overload ")?;
        }
        write!(f, "(fn {}", self.name)?;
        if !self.type_params.is_empty() {
            let names: Vec<&str> = self.type_params.iter().map(|(n, _)| n.as_str()).collect();
            write!(f, " [{}]", names.join(" "))?;
        }
        f.write_str(" (")?;
        for (i, p) in self.params.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{p}")?;
        }
        f.write_str(")")?;
        if let Some(r) = &self.ret {
            write!(f, " -> {r}")?;
        }
        write!(f, " {})", self.body)?;
        for _ in [self.overload, self.tail, self.acc_span]
            .into_iter()
            .flatten()
        {
            f.write_str(")")?;
        }
        Ok(())
    }
}

impl fmt::Display for TypeDef {
    /// `(def ids (list int))`, `(def disk (record (host : str)))`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(s) = self.state {
            write!(f, "(@state keep={} ", s.keep)?;
        }
        write!(f, "(def {} ", self.name)?;
        if !self.type_params.is_empty() {
            let vars: Vec<&str> = self.type_params.iter().map(|(v, _)| v.as_str()).collect();
            write!(f, "[{}] ", vars.join(" "))?;
        }
        match &self.body {
            DefBody::Alias(t) => write!(f, "{t}")?,
            DefBody::Record(fields) => {
                f.write_str("(record")?;
                for p in fields {
                    write!(f, " {p}")?;
                }
                f.write_str(")")?;
            }
            DefBody::Class(p) => match &p.ann {
                Some(t) => write!(f, "(class {t})")?,
                None => f.write_str("(class)")?,
            },
        }
        for m in &self.methods {
            write!(f, " {m}")?;
        }
        f.write_str(")")?;
        if self.state.is_some() {
            f.write_str(")")?;
        }
        Ok(())
    }
}

impl fmt::Display for Item {
    /// `(expr …)`, `(let name : type init)` or `(fn …)`; `(pub …)` around an
    /// exported one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let public = match self {
            Item::Expr(_) => false,
            Item::Fn(d) => d.public,
            Item::Let(b) => b.public,
            Item::Def(d) => d.public,
        };
        if public {
            f.write_str("(pub ")?;
        }
        match self {
            Item::Expr(e) => write!(f, "(expr {e})")?,
            Item::Fn(d) => write!(f, "{d}")?,
            Item::Def(d) => write!(f, "{d}")?,
            Item::Let(b) => match &b.ann {
                Some(t) => write!(f, "(let {} : {t} {})", b.name, b.init)?,
                None => write!(f, "(let {} {})", b.name, b.init)?,
            },
        }
        if public {
            f.write_str(")")?;
        }
        Ok(())
    }
}

/// One line per item, for `--dump ast`.
pub fn dump(p: &Program) -> String {
    let mut out = String::new();
    for import in &p.imports {
        let _ = writeln!(out, "{import}");
    }
    for item in &p.items {
        let _ = writeln!(out, "{item}");
    }
    out
}
