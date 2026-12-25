//! # `valo_compiler` — from valo source (`.vl`) to bytecode
//!
//! This crate turns source text into a `valo_vm::chunk::Program` that the VM
//! crate executes. It also contains the `valo` command-line tool
//! (`src/main.rs`).
//!
//! ## The pipeline (plan §1.1)
//!
//! ```text
//!  source text ──lexer──▶ tokens ──parser──▶ AST ──desugar──▶ AST ──resolve──▶ (names) ──codegen──▶ Program
//!   span.rs      lexer.rs  token.rs  parser.rs ast.rs desugar.rs     resolve.rs           codegen.rs   (valo_vm)
//!                   └──────────── errors: diagnostic.rs (Diagnostic, E#### codes) ───────────┘
//! ```
//!
//! `modules.rs` runs the stages up to desugar for every file of the program;
//! resolve and codegen see all files at once.
//!
//! Each stage returns *all* the errors it found; the pipeline stops after the
//! first stage that reported any (see `parse_source` and `compile_modules`
//! below), because later stages would only produce confusing follow-up errors.
//!
//! ## Map of the crate
//!
//! | File              | Contents                                                     | Chapter in `docs/` |
//! |-------------------|--------------------------------------------------------------|--------------------|
//! | [`span`]          | byte ranges (`Span`), source text + line index (`SourceMap`)  | 02-source-text-and-spans |
//! | [`token`]         | token kinds (`TokenKind`, `Keyword`)                          | 03-lexical-analysis |
//! | [`lexer`]         | text → tokens, indentation → INDENT/DEDENT                    | 03-lexical-analysis |
//! | [`ast`]           | syntax tree (`Program`, `Item`, `Expr`, `BinOp`)              | 04-syntax-analysis |
//! | [`parser`]        | tokens → AST (recursive descent + Pratt)                     | 04-syntax-analysis |
//! | [`modules`]       | finds and parses every imported file, dependency order       | 04-syntax-analysis |
//! | [`desugar`]       | rewrites pipes into calls                                    | 04-syntax-analysis |
//! | [`resolve`]       | names and scopes: which binding a name refers to             | 11-roadmap |
//! | [`headers`]       | types and docs of the built-ins (`std/*.vl`)                 | 07-virtual-machine |
//! | [`overload`]      | compares the members of an overload family                   | 06-code-generation |
//! | [`pattern`]       | which arms of a `match` are covered by earlier ones          | 06-code-generation |
//! | [`codegen`]       | AST → register bytecode                                      | 06-code-generation |
//! | [`capabilities`]  | what a program needs of its target: files, network, …        | 06-code-generation |
//! | [`embed`]         | what a `build.rs` calls to compile programs (12.5)           | 16-embedding       |
//! | [`interface`]     | modules that a Rust application declares (12.3)             | 16-embedding       |
//! | [`diagnostic`]    | error type and pretty printing                               | 08-errors-and-diagnostics |
//! | [`format`](mod@format) | `valo fmt`: re-indents a source text, keeps the rest    | 12-editor-tooling |
//! | `main.rs`         | the `valo` CLI: `run`, `check`, `fmt`, `build`               | 09-driver-and-cli |
//! | `tests/golden.rs` | runs every program in `tests/golden/` and compares output    | 10-testing |
//!
//! Comment conventions (`// RUST:`, `// EXTEND:`) are described in the
//! `valo_vm` crate docs (`vm/src/lib.rs`).

pub mod ast;
#[cfg(feature = "cache")]
pub mod cache;
pub mod capabilities;
pub mod codegen;
pub mod desugar;
pub mod diagnostic;
pub mod embed;
pub mod format;
pub mod headers;
pub mod interface;
pub mod lexer;
pub mod modules;
pub mod overload;
pub mod parser;
pub mod pattern;
pub mod resolve;
pub mod span;
pub mod token;
pub mod types;

// RUST: `use` brings names into scope so we can write `Diagnostic` instead of
// `diagnostic::Diagnostic`.
use capabilities::Target;
use diagnostic::Diagnostic;
use modules::{Loader, Module, NoLoader};
use span::SourceMap;
use valo_vm::chunk::Program;

/// Version of this crate, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Options for [`compile_source`].
/// EXTEND: compiler flags (e.g. optimisation switches) go here.
#[derive(Debug, Clone, Copy, Default)]
pub struct CompileOptions {
    /// Print the value of every top-level expression (`valo --echo`).
    pub echo: bool,
    /// Where the program will run (12.8): using something that is missing
    /// there is E0508.
    pub target: Target,
}

impl CompileOptions {
    /// For a program that will run in this process, on a `StdHost`.
    pub fn native() -> CompileOptions {
        CompileOptions {
            target: Target::native(),
            ..CompileOptions::default()
        }
    }
}

/// Lex and parse the main file; stops at the first stage with errors.
///
/// RUST: the return type `Result<A, B>` means "either `Ok(A)` or `Err(B)`".
/// Here: the syntax tree, or the list of errors.
pub fn parse_source(sm: &SourceMap) -> Result<ast::Program, Vec<Diagnostic>> {
    let lexed = lexer::lex_file(sm.main());
    if !lexed.diags.is_empty() {
        return Err(lexed.diags);
    }
    let (program, diags) = parser::parse(&lexed.tokens);
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(program)
}

/// Compile the parsed files of a program (`modules::load`).
///
/// EXTEND: a new compiler pass (e.g. type checking, M10) is one more line
/// between `resolve` and `codegen`.
pub fn compile_modules(
    modules: &[Module],
    sm: &SourceMap,
    opts: CompileOptions,
) -> Result<Program, Vec<Diagnostic>> {
    // RUST: `?` returns early with the `Err` if a stage failed.
    let resolved = resolve::resolve(modules)?;
    let mut program =
        codegen::compile(modules, &resolved, sm, codegen::Options { echo: opts.echo })?;
    capabilities::check(&mut program, opts.target)?;
    // What the VM checks when it reads a program from bytes (12.5).
    debug_assert_eq!(valo_vm::verify::verify(&program), Ok(()));
    Ok(program)
}

/// What a check of a program found, errors or not (for the language server).
#[derive(Debug)]
pub struct Checked {
    /// The parsed files and what their names refer to; `None` after syntax
    /// or import errors.
    pub resolved: Option<(Vec<Module>, resolve::Resolved)>,
    /// All errors.
    pub diags: Vec<Diagnostic>,
}

/// Check a program like [`compile_program`], and keep what is known about
/// it. It may use everything valo has; see [`check_program_for`].
pub fn check_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Checked {
    check_program_for(sm, main_key, loader, Target::ANY)
}

/// [`check_program`] for a program that will run on `target` (12.8).
pub fn check_program_for(
    sm: &mut SourceMap,
    main_key: &str,
    loader: &dyn Loader,
    target: Target,
) -> Checked {
    let modules = match modules::load(sm, main_key, loader) {
        Ok(modules) => modules,
        Err(diags) => {
            return Checked {
                resolved: None,
                diags,
            };
        }
    };
    let (resolved, mut diags) = resolve::resolve_all(&modules);
    if diags.is_empty() {
        let compiled = codegen::compile(&modules, &resolved, sm, codegen::Options::default());
        if let Err(d) = compiled.and_then(|mut p| capabilities::check(&mut p, target)) {
            diags = d;
        }
    }
    Checked {
        resolved: Some((modules, resolved)),
        diags,
    }
}

/// Full pipeline: the main file of `sm`, and the files it imports, to
/// bytecode. The imported files are added to `sm`, which is complete (for
/// printing the errors) whatever the result.
///
/// `main_key` is the main file's identity (`modules::Located::key`).
pub fn compile_program(
    sm: &mut SourceMap,
    main_key: &str,
    loader: &dyn Loader,
    opts: CompileOptions,
) -> Result<Program, Vec<Diagnostic>> {
    let modules = modules::load(sm, main_key, loader)?;
    compile_modules(&modules, sm, opts)
}

/// Full pipeline for a program in one file: `import ./file` is E0501.
pub fn compile_source(sm: &SourceMap, opts: CompileOptions) -> Result<Program, Vec<Diagnostic>> {
    compile_program(&mut sm.clone(), &sm.main().name, &NoLoader, opts)
}
