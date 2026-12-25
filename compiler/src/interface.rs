//! # Modules of an application (`interface.rs`, 12.3)
//!
//! **What this file is:** how a Rust application that runs valo programs says
//! which of its own functions they can call. It writes a declaration file per
//! module, valo syntax without bodies like the headers in `std/`:
//!
//! ```text
//! ## Twice as much.                       api/app.vla, for the module `app`
//! pub fn double(n: int) -> int
//!
//! import app                              pricing.vl
//! pub fn price(x: int) -> int = app::double(x)
//! ```
//!
//! **How it works:** [`Interfaces`] holds the files, [`WithInterfaces`] is the
//! `Loader` that offers them, and `modules.rs` makes each imported one a module
//! of the program whose functions have no body (`FnDef::native`). So calls are
//! checked, completed and reported like calls of any other function. Codegen
//! lists the functions that are used in `Program::imports`; the application
//! provides them when it loads the program (12.4).
//!
//! **What may cross:** `()`, `bool`, `int`, `float`, `str`, `list<T>`,
//! `T | none`, and `T ! err` as a result. Anything else is E0509.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.
//!
//! ## Where to change things
//!
//! | I want to…                          | Look at                          |
//! |-------------------------------------|----------------------------------|
//! | allow another type                  | `boundary`, and the conversions in `embed/` |
//! | allow more in a declaration         | `check`                          |

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::ast::{FnDef, Item, Param, Program, TypeExpr, TypeKind};
use crate::diagnostic::Diagnostic;
use crate::lexer;
use crate::modules::{Loader, Located, NoLoader, native_modules};
use crate::resolve::is_builtin_type;
use crate::span::{SourceMap, Span};
use crate::token::TokenKind;
use crate::{CompileOptions, compile_program, headers};

/// The most parameters a function of an application can have.
pub const MAX_PARAMS: usize = 8;

/// The declarations of one module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    /// The name programs import it by.
    pub module: String,
    /// The name of the file, for messages.
    pub file: String,
    /// Its text.
    pub text: String,
}

/// The modules an application offers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Interfaces(Vec<Interface>);

/// Why a module cannot have a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    /// Not a name in valo.
    Invalid(String),
    /// A standard module or a built-in type has it.
    Reserved(String),
    /// Two modules of the application have it.
    Duplicate(String),
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameError::Invalid(n) => write!(f, "`{n}` cannot be the name of a module"),
            NameError::Reserved(n) => write!(f, "valo has a module or type `{n}` of its own"),
            NameError::Duplicate(n) => write!(f, "there are two modules `{n}`"),
        }
    }
}

impl std::error::Error for NameError {}

/// Whether `name` is one name (`app`), as `import` takes it.
fn is_name(name: &str) -> bool {
    let lexed = lexer::lex(name);
    let first = lexed.tokens.first();
    lexed.diags.is_empty()
        && first.is_some_and(|t| {
            matches!(&t.kind, TokenKind::Ident(n) if n == name) && t.span.start == 0
        })
}

impl Interfaces {
    /// No modules.
    pub fn new() -> Interfaces {
        Interfaces::default()
    }

    /// Offer the module `module`, declared in `text`; `file` is its name in
    /// messages.
    pub fn add(&mut self, module: &str, file: &str, text: &str) -> Result<(), NameError> {
        let name = module.to_string();
        if !is_name(module) {
            return Err(NameError::Invalid(name));
        }
        if is_builtin_type(module)
            || native_modules().contains(&module)
            || headers::module_names().contains(&module)
        {
            return Err(NameError::Reserved(name));
        }
        if self.get(module).is_some() {
            return Err(NameError::Duplicate(name));
        }
        self.0.push(Interface {
            module: name,
            file: file.to_string(),
            text: text.to_string(),
        });
        Ok(())
    }

    /// The module `module`.
    pub fn get(&self, module: &str) -> Option<&Interface> {
        self.0.iter().find(|i| i.module == module)
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = &Interface> {
        self.0.iter()
    }

    /// The errors in the declarations, also of modules that no program
    /// imports, with what is needed to show them.
    pub fn check(&self) -> Result<(), (SourceMap, Vec<Diagnostic>)> {
        let imports: String = (self.iter().map(|i| format!("import {}\n", i.module))).collect();
        let mut sm = SourceMap::new("<interfaces>", imports);
        let loader = WithInterfaces {
            loader: &NoLoader,
            interfaces: self,
        };
        match compile_program(&mut sm, "", &loader, CompileOptions::default()) {
            Ok(_) => Ok(()),
            Err(diags) => Err((sm, diags)),
        }
    }
}

/// A loader that also offers the modules of an application.
pub struct WithInterfaces<'a> {
    /// Where files come from.
    pub loader: &'a dyn Loader,
    /// The modules.
    pub interfaces: &'a Interfaces,
}

impl Loader for WithInterfaces<'_> {
    fn resolve(&self, from: &Located, rel: &str) -> Located {
        self.loader.resolve(from, rel)
    }

    fn load(&self, file: &Located) -> io::Result<String> {
        self.loader.load(file)
    }

    fn library(&self, main: &Located, name: &str) -> Option<Located> {
        self.loader.library(main, name)
    }

    fn library_paths(&self, main: &Located, name: &str) -> Vec<PathBuf> {
        self.loader.library_paths(main, name)
    }

    fn searched(&self) -> Option<String> {
        self.loader.searched()
    }

    fn std_name(&self, module: &str) -> String {
        self.loader.std_name(module)
    }

    fn interface(&self, name: &str) -> Option<&Interface> {
        self.interfaces.get(name)
    }

    fn interface_names(&self) -> Vec<&str> {
        self.interfaces.iter().map(|i| i.module.as_str()).collect()
    }
}

/// E0509 for everything in a declaration file that is not the declaration of a
/// function which can be called across the border.
pub(crate) fn check(program: &Program) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for i in &program.imports {
        out.push(not_here("an import", i.path.span));
    }
    for item in &program.items {
        match item {
            Item::Fn(d) => function(d, &mut out),
            Item::Def(d) => out.push(not_here("a type", d.name_span)),
            Item::Let(b) => out.push(not_here("a value", b.name_span)),
            Item::Expr(e) => out.push(not_here("an expression", e.span)),
        }
    }
    out
}

fn error(message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::new("E0509", message, span)
}

fn not_here(what: &str, span: Span) -> Diagnostic {
    error(
        format!("{what} in the declarations of an application module"),
        span,
    )
    .label("not allowed here")
    .help("this file only declares functions: `pub fn double(n: int) -> int`")
}

fn function(d: &FnDef, out: &mut Vec<Diagnostic>) {
    let name = &d.name;
    let at = d.name_span;
    if !d.native {
        let e = error(format!("fn `{name}` has a body"), at);
        out.push(e.label("the application implements it").help(
            "leave out `=` and what follows; code in valo belongs in a file that programs import",
        ));
    } else if !d.public {
        let e = error(format!("fn `{name}` is private"), at);
        out.push(e.label("no program can call it").help("write `pub fn`"));
    }
    if let Some((var, span)) = d.type_params.first() {
        let e = error(format!("fn `{name}` is generic"), *span);
        out.push(
            e.label(format!("type variable `{var}`"))
                .help("write the types out"),
        );
    }
    if let Some(span) = d.overload.or(d.tail).or(d.acc_span) {
        out.push(
            error(
                format!("fn `{name}` is declared with more than its types"),
                span,
            )
            .label("not allowed here"),
        );
    }
    if let Some(p) = d.params.get(MAX_PARAMS) {
        out.push(
            error(format!("fn `{name}` has too many parameters"), p.span)
                .label(format!("at most {MAX_PARAMS}")),
        );
    }
    for p in &d.params {
        param(p, out);
    }
    match &d.ret {
        Some(TypeExpr {
            kind: TypeKind::Result(ok, err),
            ..
        }) => {
            boundary(ok, out);
            if !matches!(&err.kind, TypeKind::Name(n) if n == "err") {
                out.push(type_error(err, "write `T ! err`"));
            }
        }
        Some(t) => boundary(t, out),
        None => {}
    }
}

fn param(p: &Param, out: &mut Vec<Diagnostic>) {
    if let Some(d) = &p.default {
        let e = error(format!("parameter `{}` has a default", p.name), d.span);
        out.push(e.label("not allowed here").help(
            "the application needs every argument; for one that may be missing use `T | none`",
        ));
    }
    if let Some(t) = &p.ann {
        boundary(t, out);
    }
}

fn type_error(t: &TypeExpr, help: &str) -> Diagnostic {
    error(
        "values of this type cannot be passed to or from an application",
        t.span,
    )
    .label("not one of the types that can")
    .help(help)
}

/// E0509 unless Rust and valo can exchange values of type `t`.
fn boundary(t: &TypeExpr, out: &mut Vec<Diagnostic>) {
    const TYPES: &str =
        "use `()`, `bool`, `int`, `float`, `str`, `list<T>`, `T | none`, or `T ! err` as a result";
    match &t.kind {
        TypeKind::Unit => {}
        TypeKind::Name(n) if matches!(n.as_str(), "bool" | "int" | "float" | "str") => {}
        TypeKind::Generic(n, args) if n == "list" && args.len() == 1 => boundary(&args[0], out),
        TypeKind::Union(a, b) => {
            let is_none = |t: &TypeExpr| matches!(&t.kind, TypeKind::Name(n) if n == "none");
            // `none | none` and `(T | none) | none` have no Rust type.
            let one = |t: &TypeExpr| {
                !is_none(t) && !matches!(t.kind, TypeKind::Union(..) | TypeKind::Unit)
            };
            match (is_none(a), is_none(b)) {
                (false, true) if one(a) => boundary(a, out),
                (true, false) if one(b) => boundary(b, out),
                _ => out.push(type_error(t, TYPES)),
            }
        }
        _ => out.push(type_error(t, TYPES)),
    }
}
