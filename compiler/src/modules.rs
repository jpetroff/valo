//! # Modules (`modules.rs`)
//!
//! **What this file is:** finds and reads every file of a program. Starting
//! at the main file it follows the `import` lines (S26), parses each imported
//! file once and returns all of them in *dependency order*: a module comes
//! after the modules it imports, the main file comes last. Name resolution,
//! code generation and the VM (module initialisation) use that order as is.
//!
//! **Pipeline position:** `SourceMap` with the main file in → parsed and
//! desugared `Vec<Module>` out → `resolve.rs`. Entry point: `load`.
//!
//! **Textbook chapter:** `docs/04-syntax-analysis.md` (*Modules*).
//!
//! ## Rules (S26)
//!
//! - `import ./a/b` names the file `a/b.vl`, relative to the importing file.
//!   `import name` names a standard module (`fs`, `io`).
//! - A file is one module, however it is written: `Located::key` (the
//!   canonical path) decides. It is parsed once and, later, runs once.
//! - Errors: E0501 module not found, E0502 import cycle. Errors in several
//!   files are all reported.
//!
//! Where files come from is up to a [`Loader`]: the disk ([`DiskLoader`]), or
//! the editor's unsaved texts (`tooling/lsp`).
//!
//! ## Where to change things
//!
//! | I want to…                              | Look at                          |
//! |-----------------------------------------|----------------------------------|
//! | change which file an import names       | `Loader::resolve`, `import_path` |
//! | read files from somewhere else          | implement `Loader`               |
//! | add a standard module                   | a `NativeDef` called `module::name` (`vm/src/builtins.rs`); see `native_modules`; with valo code, `headers.rs` |
//! | change E0501 / E0502                    | `Walk::not_found`, `Walk::cycle` |
//!
//! ## Rust features used here (see `docs/01-rust-primer.md`)
//!
//! - `&dyn Loader` — a trait object: the caller chooses the implementation
//!   at run time (*Traits, impl and derive*).
//! - `HashMap<String, State>` — the colours of a depth-first search (*Structs*).

use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};

use valo_vm::builtins::NATIVES;
use valo_vm::suggest::suggest;

use crate::ast::{self, Import};
use crate::diagnostic::Diagnostic;
use crate::resolve;
use crate::span::{SourceMap, Span};
use crate::{desugar, headers, lexer, parser};

/// A source file a [`Loader`] can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// Identity: two imports with the same key are the same module.
    pub key: String,
    /// Name in messages (`SourceFile::name`).
    pub name: String,
}

/// Where source files come from.
pub trait Loader {
    /// The file that `import rel` (`./lib/json`) in the file `from` names. It
    /// need not exist.
    fn resolve(&self, from: &Located, rel: &str) -> Located;
    /// Its text.
    fn load(&self, file: &Located) -> io::Result<String>;
    /// What a standard module is called in messages.
    fn std_name(&self, module: &str) -> String {
        format!("<std>/{module}.vl")
    }
}

/// No files besides the main one (tests, `compile_source`).
pub struct NoLoader;

impl Loader for NoLoader {
    fn resolve(&self, _from: &Located, rel: &str) -> Located {
        Located {
            key: rel.to_string(),
            name: format!("{rel}.vl"),
        }
    }

    fn load(&self, _file: &Located) -> io::Result<String> {
        Err(io::ErrorKind::NotFound.into())
    }
}

/// Files on disk.
pub struct DiskLoader;

impl DiskLoader {
    /// The file at `path`, as given on the command line.
    pub fn locate(path: &Path) -> Located {
        Located {
            key: canonical(path).display().to_string(),
            name: path.display().to_string(),
        }
    }
}

impl Loader for DiskLoader {
    fn resolve(&self, from: &Located, rel: &str) -> Located {
        // The key is canonical, so `..` never steps out of a symlink; the
        // name follows how the program was started (`valo run main.vl`
        // gives `lib/json.vl`).
        let name = import_path(Path::new(&from.name), rel);
        let path = import_path(Path::new(&from.key), rel);
        Located {
            key: canonical(&path).display().to_string(),
            name: name.display().to_string(),
        }
    }

    fn load(&self, file: &Located) -> io::Result<String> {
        std::fs::read_to_string(&file.key)
    }
}

/// `path` without symlinks, `.` and `..`; unchanged if it does not exist.
pub fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The file that `import rel` in the file `from` names: `lib/json.vl` for
/// `./lib/json` in `main.vl`. `.` and `..` are resolved in the text alone.
pub fn import_path(from: &Path, rel: &str) -> PathBuf {
    let mut out = PathBuf::new();
    let dir = from.parent().unwrap_or(Path::new(""));
    let joined = dir.join(format!("{rel}.vl"));
    for c in joined.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                // `/..` is `/`.
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(".."),
            },
            other => out.push(other),
        }
    }
    out
}

/// The standard modules, with valo code or without: the namespaces of built-in functions that are not
/// built-in types.
pub fn native_modules() -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for n in NATIVES {
        if let (Some(ns), _) = n.path() {
            if !resolve::is_builtin_type(ns) && !out.contains(&ns) {
                out.push(ns);
            }
        }
    }
    out
}

/// What an import names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Another file, or a standard module with valo code: its index in the
    /// `Vec<Module>`.
    File(usize),
    /// A standard module of built-in functions.
    Native(&'static str),
}

/// One file of a program, parsed and desugared.
#[derive(Debug, Clone)]
pub struct Module {
    /// Index in `SourceMap::files`.
    pub file: usize,
    /// The module's own name (file stem); `None` for the main file.
    pub name: Option<String>,
    /// A standard module (`std/json.vl`): its natives belong to it, too.
    pub std: bool,
    /// Its syntax tree.
    pub program: ast::Program,
    /// What each of `program.imports` names.
    pub targets: Vec<Target>,
}

impl Module {
    /// How a top-level name of this module is shown in traces: `json::new`.
    pub fn qualified(&self, name: &str) -> String {
        match &self.name {
            Some(m) => format!("{m}::{name}"),
            None => name.to_string(),
        }
    }
}

/// Parse the main file of `sm` and every file it imports, which are added to
/// `sm`. `main_key` identifies the main file to `loader` (`Located::key`).
/// The main module is the last one.
pub fn load(
    sm: &mut SourceMap,
    main_key: &str,
    loader: &dyn Loader,
) -> Result<Vec<Module>, Vec<Diagnostic>> {
    load_from(sm, 0, main_key, 0, loader)
}

/// [`load`], with file `main` as the main file and `NodeId`s from `first_id`.
pub(crate) fn load_from(
    sm: &mut SourceMap,
    main: usize,
    main_key: &str,
    first_id: u32,
    loader: &dyn Loader,
) -> Result<Vec<Module>, Vec<Diagnostic>> {
    let located = Located {
        key: main_key.to_string(),
        name: sm.files()[main].name.clone(),
    };
    let mut walk = Walk {
        sm,
        loader,
        next_id: first_id,
        state: HashMap::new(),
        stack: Vec::new(),
        modules: Vec::new(),
        diags: Vec::new(),
    };
    walk.visit(main, located, None);
    if walk.diags.is_empty() {
        Ok(walk.modules)
    } else {
        Err(walk.diags)
    }
}

/// How far the search has come with a file.
#[derive(Debug, Clone, Copy)]
enum State {
    /// On `Walk::stack`: importing it now closes a cycle.
    Active,
    /// In `Walk::modules`.
    Done(usize),
    /// An error was reported.
    Failed,
}

/// A file being visited.
struct Active {
    key: String,
    name: String,
    /// Its import line that leads to the next file on the stack.
    import: Span,
}

/// Depth-first search over the imports.
struct Walk<'a> {
    sm: &'a mut SourceMap,
    loader: &'a dyn Loader,
    next_id: u32,
    /// By `Located::key`.
    state: HashMap<String, State>,
    stack: Vec<Active>,
    modules: Vec<Module>,
    diags: Vec<Diagnostic>,
}

impl Walk<'_> {
    /// Parse file `file` of the source map, visit what it imports, then add
    /// it to `modules`.
    fn visit(&mut self, file: usize, at: Located, name: Option<String>) -> Option<usize> {
        let (program, mut ok) = self.parse(file)?;
        self.state.insert(at.key.clone(), State::Active);
        self.stack.push(Active {
            key: at.key.clone(),
            name: at.name.clone(),
            import: Span::default(),
        });
        let mut targets = Vec::new();
        for import in &program.imports {
            if let Some(a) = self.stack.last_mut() {
                a.import = import.path.span;
            }
            targets.extend(self.import(&at, import));
        }
        self.stack.pop();
        ok &= targets.len() == program.imports.len();
        if !ok {
            self.state.insert(at.key, State::Failed);
            return None;
        }
        self.modules.push(Module {
            file,
            name,
            std: self.sm.files()[file].std,
            program,
            targets,
        });
        let index = self.modules.len() - 1;
        self.state.insert(at.key, State::Done(index));
        Some(index)
    }

    /// The syntax tree of a file, and whether it has no errors. After syntax
    /// errors it still lists the imports, so theirs are reported too.
    fn parse(&mut self, file: usize) -> Option<(ast::Program, bool)> {
        let lexed = lexer::lex_file(&self.sm.files()[file]);
        if !lexed.diags.is_empty() {
            self.diags.extend(lexed.diags);
            return None;
        }
        let parse = match self.sm.files()[file].std {
            true => parser::parse_std,
            false => parser::parse_from,
        };
        let (mut program, diags) = parse(&lexed.tokens, self.next_id);
        self.next_id = program.next_id;
        if !diags.is_empty() {
            self.diags.extend(diags);
            return Some((program, false));
        }
        // These are declared by `headers.rs`.
        program
            .items
            .retain(|i| !matches!(i, ast::Item::Fn(d) if d.native));
        let program = desugar::desugar(program);
        self.next_id = program.next_id;
        Some((program, true))
    }

    /// Visit the module an import names; `None` if an error was reported.
    fn import(&mut self, from: &Located, import: &Import) -> Option<Target> {
        let path = &import.path;
        if let (false, Some(text)) = (path.is_file(), headers::module_text(&path.text)) {
            return self.std_module(&path.text, text);
        }
        if !path.is_file() {
            return match native_modules().into_iter().find(|n| *n == path.text) {
                Some(n) => Some(Target::Native(n)),
                None => {
                    self.unknown_std(from, import);
                    None
                }
            };
        }
        let mut at = self.loader.resolve(from, &path.text);
        match self.state.get(&at.key) {
            Some(State::Done(i)) => return Some(Target::File(*i)),
            Some(State::Failed) => return None,
            Some(State::Active) => {
                self.cycle(&at, path.span);
                return None;
            }
            None => {}
        }
        let text = match self.loader.load(&at) {
            Ok(text) => text,
            Err(e) => {
                // Not `Failed`: each import of it is an error of its own.
                self.not_found(&at, import, &e);
                return None;
            }
        };
        // File names tell the files apart in messages (ariadne's ids).
        if self.sm.files().iter().any(|f| f.name == at.name) {
            at.name = at.key.clone();
        }
        let file = self.sm.add(at.name.clone(), text);
        let key = at.key.clone();
        let name = path.module_name().to_string();
        match self.visit(file, at, Some(name)) {
            Some(i) => Some(Target::File(i)),
            None => {
                self.state.insert(key, State::Failed);
                None
            }
        }
    }

    /// A standard module that has valo code.
    fn std_module(&mut self, module: &str, text: &str) -> Option<Target> {
        // No path is like this.
        let key = format!("<std>/{module}");
        if let Some(State::Done(i)) = self.state.get(&key) {
            return Some(Target::File(*i));
        }
        let name = self.loader.std_name(module);
        let file = self.sm.add_std(name.clone(), text);
        let at = Located { key, name };
        self.visit(file, at, Some(module.to_string()))
            .map(Target::File)
    }

    /// E0501 for a file.
    fn not_found(&mut self, at: &Located, import: &Import, e: &io::Error) {
        let path = &import.path;
        let d = if e.kind() == io::ErrorKind::NotFound {
            Diagnostic::new(
                "E0501",
                format!("module `{}` not found", path.text),
                path.span,
            )
            .label(format!("there is no file {}", at.name))
        } else {
            Diagnostic::new(
                "E0501",
                format!("cannot read module `{}`", path.text),
                path.span,
            )
            .label(format!("{}: {e}", at.name))
        };
        self.diags.push(d);
    }

    /// E0501 for a name that is no standard module.
    fn unknown_std(&mut self, from: &Located, import: &Import) {
        let path = &import.path;
        let mut d = Diagnostic::new(
            "E0501",
            format!("there is no standard module `{}`", path.text),
            path.span,
        )
        .label("not found");
        let local = format!("./{}", path.text);
        let names = native_modules();
        if self.loader.load(&self.loader.resolve(from, &local)).is_ok() {
            d = d.help(format!(
                "to import the file next to this one, write `{local}`"
            ));
        } else if resolve::is_builtin_type(&path.text) {
            d = d.help(format!(
                "`{0}` is a built-in type: `{0}::` needs no import",
                path.text
            ));
        } else if let Some(s) = suggest(&path.text, &names) {
            d = d.help(format!("did you mean `{s}`?"));
        } else {
            d = d.help(format!("the standard modules are: {}", names.join(", ")));
        }
        self.diags.push(d);
    }

    /// E0502: `at` is still being loaded.
    fn cycle(&mut self, at: &Located, span: Span) {
        let first = self
            .stack
            .iter()
            .position(|a| a.key == at.key)
            .expect("active files are on the stack");
        let ring = &self.stack[first..];
        let mut names: Vec<&str> = ring.iter().map(|a| a.name.as_str()).collect();
        names.push(names[0]);
        let mut d = Diagnostic::new("E0502", "modules import each other", span)
            .label("this import closes the cycle")
            .help(format!("the cycle is {}", names.join(" → ")));
        for a in &ring[..ring.len() - 1] {
            d = d.with(a.import, "imported here");
        }
        if ring.len() == 1 {
            d.message = "a module imports itself".to_string();
            d.help.clear();
        } else {
            d = d.help("move what both need into a third module");
        }
        self.diags.push(d);
    }
}

// Tests: `cargo test -p valo-compiler modules` (goldens: `tests/golden/i3`).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_paths() {
        let path = |from: &str, rel| import_path(Path::new(from), rel).display().to_string();
        assert_eq!(path("main.vl", "./json"), "json.vl");
        assert_eq!(path("./src/main.vl", "./lib/json"), "src/lib/json.vl");
        assert_eq!(path("src/lib/a.vl", "../b"), "src/b.vl");
        assert_eq!(path("main.vl", "../../b"), "../../b.vl");
        assert_eq!(path("../main.vl", "../b"), "../../b.vl");
        assert_eq!(path("/main.vl", "../b"), "/b.vl");
    }

    /// Files in memory: name → text.
    struct Files(&'static [(&'static str, &'static str)]);

    impl Loader for Files {
        fn resolve(&self, from: &Located, rel: &str) -> Located {
            let key = import_path(Path::new(&from.key), rel).display().to_string();
            Located {
                // Two files that print alike.
                name: key.replace("other/", ""),
                key,
            }
        }

        fn load(&self, file: &Located) -> io::Result<String> {
            let found = self.0.iter().find(|(n, _)| *n == file.key);
            found
                .map(|(_, t)| t.to_string())
                .ok_or(io::ErrorKind::NotFound.into())
        }
    }

    #[test]
    fn dependencies_come_first_and_once() {
        let files = Files(&[
            ("a.vl", "import ./base\nimport fs\n"),
            ("b.vl", "import ./base\nimport ./a\n"),
            ("base.vl", "pub let x = [1, 2] |> len\n"),
            ("other/a.vl", "import ../base\n"),
        ]);
        let mut sm = SourceMap::new(
            "main.vl",
            "import ./b\nimport ./a\nimport ./other/a as c\n1 |> print\n",
        );
        let modules = load(&mut sm, "main.vl", &files).unwrap();
        let names: Vec<_> = modules.iter().map(|m| m.name.as_deref()).collect();
        assert_eq!(names, [Some("base"), Some("a"), Some("b"), Some("a"), None]);
        use Target::{File, Native};
        assert_eq!(modules[1].targets, [File(0), Native("fs")]);
        assert_eq!(modules[2].targets, [File(0), File(1)]);
        assert_eq!(modules[4].targets, [File(2), File(1), File(3)]);
        // Every file has its own name and its own node ids.
        let mut files: Vec<_> = sm.files().iter().map(|f| f.name.as_str()).collect();
        assert_eq!(files.len(), 5);
        files.sort_unstable();
        files.dedup();
        assert_eq!(files.len(), 5);
        crate::compile_modules(&modules, &sm, crate::CompileOptions::default()).unwrap();
    }
}
