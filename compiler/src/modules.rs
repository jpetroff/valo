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
//! **Textbook chapter:** `docs/impl/04-syntax-analysis.md` (*Modules*).
//!
//! ## Rules (S26)
//!
//! - `import ./a/b` names the file `a/b.vl`, relative to the importing file.
//!   `import name` names a standard module (`fs`, `io`), else a library file
//!   `name.vl` (S35): see [`Libraries`]. Standard modules and built-in types
//!   always win.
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
//! | change where libraries are searched     | `Libraries`                      |
//! | read files from somewhere else          | implement `Loader`               |
//! | add a standard module                   | a `NativeDef` called `module::name` (`vm/src/builtins.rs`); see `native_modules`; with valo code, `headers.rs` |
//! | change E0501 / E0502                    | `Walk::not_found`, `Walk::cycle` |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `&dyn Loader` — a trait object: the caller chooses the implementation
//!   at run time (*Traits, impl and derive*).
//! - `HashMap<String, State>` — the colours of a depth-first search (*Structs*).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};

use valo_vm::builtins::NATIVES;
use valo_vm::suggest::suggest;

use crate::ast::{self, Import};
use crate::diagnostic::Diagnostic;
use crate::interface::{self, Interface};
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
    /// The library file that `import name` names in a program whose main file
    /// is `main` (S35).
    fn library(&self, _main: &Located, _name: &str) -> Option<Located> {
        None
    }
    /// The files `library` looks at, the first one first, whether they exist
    /// or not.
    fn library_paths(&self, _main: &Located, _name: &str) -> Vec<PathBuf> {
        Vec::new()
    }
    /// The places `library` searches, for E0501.
    fn searched(&self) -> Option<String> {
        None
    }
    /// The declarations of a module that the application offers (12.3).
    fn interface(&self, _name: &str) -> Option<&Interface> {
        None
    }
    /// The names of those modules, for E0501.
    fn interface_names(&self) -> Vec<&str> {
        Vec::new()
    }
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

/// Where library files are (S35), in the order of the search: the folders of
/// `--lib`, those of `VALO_PATH`, then `libs/` in the folder of the main file
/// and in each of its parents.
#[derive(Debug, Clone, Default)]
pub struct Libraries {
    /// The folders of `--lib` and `VALO_PATH`.
    paths: Vec<PathBuf>,
    /// The last folder above the main file whose `libs/` counts (12.5);
    /// without one, all of them do.
    root: Option<PathBuf>,
}

impl Libraries {
    /// The given folders (`--lib`), then those of `VALO_PATH`.
    pub fn new(mut paths: Vec<PathBuf>) -> Libraries {
        if let Some(list) = std::env::var_os("VALO_PATH") {
            paths.extend(std::env::split_paths(&list));
        }
        // `VALO_PATH=` and `a::b` hold empty folder names.
        paths.retain(|p| !p.as_os_str().is_empty());
        Libraries { paths, root: None }
    }

    /// Only the given folders and those inside `root`: what is found does not
    /// depend on the machine (12.5).
    pub fn within(paths: Vec<PathBuf>, root: PathBuf) -> Libraries {
        Libraries {
            paths,
            root: Some(root),
        }
    }

    /// The files that library `name` may be, the first one first.
    pub fn candidates(&self, main: &Located, name: &str) -> Vec<PathBuf> {
        let file = format!("{name}.vl");
        let mut out: Vec<PathBuf> = self.paths.iter().map(|p| p.join(&file)).collect();
        let main = Path::new(&main.key);
        // A key that is no full path is no file (an unsaved new document).
        if main.is_absolute() {
            let inside = |dir: &Path| self.root.as_ref().is_none_or(|r| dir.starts_with(r));
            let above = main.ancestors().skip(1).enumerate();
            // The folder of the main file counts wherever it is.
            let folders = above.filter(|(i, dir)| *i == 0 || inside(dir));
            let folders = folders.map(|(_, dir)| dir);
            out.extend(folders.map(|dir| dir.join("libs").join(&file)));
        }
        out
    }

    /// The places, for E0501.
    pub fn places(&self) -> String {
        let paths = self.paths.iter().map(|p| format!("{}, ", p.display()));
        let mut out: String = paths.collect();
        out.push_str("`libs` next to the main file and in the folders above");
        out
    }
}

/// Files on disk.
pub struct DiskLoader {
    /// Where bare imports are searched.
    pub libraries: Libraries,
}

impl DiskLoader {
    /// Libraries from the folders `paths` (`--lib`) and `VALO_PATH`.
    pub fn new(paths: Vec<PathBuf>) -> DiskLoader {
        DiskLoader {
            libraries: Libraries::new(paths),
        }
    }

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
        // name follows how the program was started (`valo main.vl`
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

    fn library(&self, main: &Located, name: &str) -> Option<Located> {
        let found = self.libraries.candidates(main, name);
        let path = found.into_iter().find(|p| p.is_file())?;
        let key = canonical(&path);
        // As short as the name of the main file: `../libs/term.vl`.
        let up = Path::new(&main.key).ancestors().skip(1);
        let short = up.zip(0..).find_map(|(dir, n)| {
            let rel = format!("./{}libs/{name}", "../".repeat(n));
            let here = path.parent() == Some(&dir.join("libs"));
            here.then(|| import_path(Path::new(&main.name), &rel))
        });
        let shown = match short {
            // Not through a symlink in the name of the main file.
            Some(p) if canonical(&p) == key => p,
            _ => path,
        };
        Some(Located {
            key: key.display().to_string(),
            name: shown.display().to_string(),
        })
    }

    fn library_paths(&self, main: &Located, name: &str) -> Vec<PathBuf> {
        self.libraries.candidates(main, name)
    }

    fn searched(&self) -> Option<String> {
        Some(self.libraries.places())
    }
}

/// Something on disk that the result of a compilation depends on (12.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A file that was read.
    Read {
        /// Its full path.
        path: PathBuf,
        /// Its text.
        text: String,
    },
    /// A file that was looked for, and would have been taken.
    Missing {
        /// Its full path.
        path: PathBuf,
    },
    /// A path that led to a file with another one, through a link (12.10).
    Link {
        /// The path as it was made from the import.
        path: PathBuf,
        /// The full path of the file.
        to: PathBuf,
    },
}

impl Input {
    /// A file that was read.
    pub fn read(path: &Path, text: &str) -> Input {
        Input::Read {
            path: path.to_path_buf(),
            text: text.to_string(),
        }
    }
}

/// A loader that remembers what it was asked for: to know when a program has
/// to be compiled again.
pub struct Recording<'a> {
    loader: &'a dyn Loader,
    // RUST: a `RefCell` can be changed through `&self`, as `Loader` has it.
    inputs: RefCell<Vec<Input>>,
}

impl<'a> Recording<'a> {
    /// Record what `loader` does.
    pub fn new(loader: &'a dyn Loader) -> Recording<'a> {
        Recording {
            loader,
            inputs: RefCell::default(),
        }
    }

    /// What was read and looked for, in that order, each once.
    pub fn into_inputs(self) -> Vec<Input> {
        self.inputs.into_inner()
    }

    /// `path` was taken for the file `at`.
    fn led(&self, path: PathBuf, at: &Located) {
        let to = PathBuf::from(&at.key);
        if path != to {
            self.add(Input::Link { path, to });
        }
    }

    fn add(&self, input: Input) {
        let mut inputs = self.inputs.borrow_mut();
        if !inputs.contains(&input) {
            inputs.push(input);
        }
    }
}

impl Loader for Recording<'_> {
    fn resolve(&self, from: &Located, rel: &str) -> Located {
        let at = self.loader.resolve(from, rel);
        self.led(import_path(Path::new(&from.key), rel), &at);
        at
    }

    fn load(&self, file: &Located) -> io::Result<String> {
        let path = Path::new(&file.key);
        let result = self.loader.load(file);
        self.add(match &result {
            Ok(text) => Input::read(path, text),
            Err(_) => Input::Missing {
                path: path.to_path_buf(),
            },
        });
        result
    }

    fn library(&self, main: &Located, name: &str) -> Option<Located> {
        let found = self.loader.library(main, name);
        for path in self.loader.library_paths(main, name) {
            let taken = |at: &Located| canonical(&path) == Path::new(&at.key);
            if let Some(at) = found.as_ref().filter(|at| taken(at)) {
                self.led(path, at);
                break;
            }
            self.add(Input::Missing { path });
        }
        found
    }

    fn library_paths(&self, main: &Located, name: &str) -> Vec<PathBuf> {
        self.loader.library_paths(main, name)
    }

    fn searched(&self) -> Option<String> {
        self.loader.searched()
    }

    fn interface(&self, name: &str) -> Option<&Interface> {
        self.loader.interface(name)
    }

    fn interface_names(&self) -> Vec<&str> {
        self.loader.interface_names()
    }

    fn std_name(&self, module: &str) -> String {
        self.loader.std_name(module)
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

/// Namespaces of natives that only the compiler calls (`state::new`, S38):
/// they cannot be imported.
const INTERNAL: &[&str] = &["state"];

/// The standard modules, with valo code or without: the namespaces of built-in functions that are not
/// built-in types.
pub fn native_modules() -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for n in NATIVES {
        if let (Some(ns), _) = n.path() {
            if !resolve::is_builtin_type(ns) && !INTERNAL.contains(&ns) && !out.contains(&ns) {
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
    /// Declared by the application (12.3): its functions have no body.
    pub app: bool,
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
        main: located.clone(),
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
    /// Libraries are searched from here.
    main: Located,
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
            app: false,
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
        if !path.is_file() && self.loader.interface(&path.text).is_some() {
            return self.app_module(import);
        }
        let mut at = if path.is_file() {
            self.loader.resolve(from, &path.text)
        } else {
            if let Some(n) = native_modules().into_iter().find(|n| *n == path.text) {
                return Some(Target::Native(n));
            }
            match self.library(&path.text) {
                Some(at) => at,
                None => {
                    self.unknown_std(from, import);
                    return None;
                }
            }
        };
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

    /// The library file `import name` names. Not one called like a built-in
    /// type: `str::` would mean two things.
    fn library(&self, name: &str) -> Option<Located> {
        match resolve::is_builtin_type(name) {
            true => None,
            false => self.loader.library(&self.main, name),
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

    /// A module that the application declares (12.3).
    fn app_module(&mut self, import: &Import) -> Option<Target> {
        let path = &import.path;
        let i = self.loader.interface(&path.text)?;
        // No path is like this.
        let key = format!("<app>/{}", path.text);
        match self.state.get(&key) {
            Some(State::Done(i)) => return Some(Target::File(*i)),
            Some(_) => return None,
            None => {}
        }
        if let Some(at) = self.library(&path.text) {
            self.state.insert(key, State::Failed);
            let d = Diagnostic::new(
                "E0504",
                format!(
                    "`{}` is a module of the application and a library",
                    path.text
                ),
                path.span,
            );
            self.diags.push(
                d.label("which one?")
                    .help(format!("rename one of them; the library is {}", at.name)),
            );
            return None;
        }
        let taken = self.sm.files().iter().any(|f| f.name == i.file);
        let shown = if taken { key.clone() } else { i.file.clone() };
        let file = self.sm.add(shown, i.text.as_str());
        let lexed = lexer::lex_file(&self.sm.files()[file]);
        let (program, diags) = parser::parse_std(&lexed.tokens, self.next_id);
        self.next_id = program.next_id;
        let mut all = lexed.diags;
        if all.is_empty() {
            all = diags;
        }
        if all.is_empty() {
            all = interface::check(&program);
        }
        if !all.is_empty() {
            self.diags.extend(all);
            self.state.insert(key, State::Failed);
            return None;
        }
        self.modules.push(Module {
            file,
            name: Some(path.text.clone()),
            std: false,
            app: true,
            program,
            targets: Vec::new(),
        });
        let index = self.modules.len() - 1;
        self.state.insert(key, State::Done(index));
        Some(Target::File(index))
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

    /// E0501 for a name that is neither a standard module nor a library.
    fn unknown_std(&mut self, from: &Located, import: &Import) {
        let path = &import.path;
        let mut d = Diagnostic::new(
            "E0501",
            format!("there is no standard module or library `{}`", path.text),
            path.span,
        )
        .label("not found");
        let local = format!("./{}", path.text);
        // What an import can name: modules of natives, and those written in
        // valo only (`dom`, `tree`).
        let mut names = native_modules();
        for m in crate::headers::module_names() {
            if !names.contains(m) {
                names.push(m);
            }
        }
        names.extend(self.loader.interface_names());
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
        if !resolve::is_builtin_type(&path.text) {
            if let Some(places) = self.loader.searched() {
                d = d.help(format!("looked for {}.vl in {places}", path.text));
            }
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

// Tests: `cargo test -p valo-compiler modules` (goldens: `tests/golden/modules/imports`).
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

    /// A fresh folder for a test, with these (empty) files in it.
    fn folder(test: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("valo-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in files {
            let f = dir.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "").unwrap();
        }
        canonical(&dir)
    }

    #[test]
    fn libraries_are_searched_in_order() {
        let dir = folder(
            "libraries",
            &[
                "p/q/main.vl",
                "a/one.vl",
                "b/one.vl",
                "b/two.vl",
                "p/q/libs/one.vl",
                "p/q/libs/two.vl",
                "p/q/libs/three.vl",
                "p/libs/three.vl",
                "libs/four.vl",
                // A folder is no library.
                "a/three.vl/x",
            ],
        );
        // As `--lib a`, `VALO_PATH=b:` would give.
        let libraries = Libraries {
            root: None,
            paths: vec![dir.join("a"), dir.join("b")],
        };
        let loader = DiskLoader { libraries };
        let main = DiskLoader::locate(&dir.join("p/q/main.vl"));
        let find = |name| loader.library(&main, name).map(|l| l.key);
        let at = |file: &str| Some(dir.join(file).display().to_string());
        assert_eq!(find("one"), at("a/one.vl"));
        assert_eq!(find("two"), at("b/two.vl"));
        assert_eq!(find("three"), at("p/q/libs/three.vl"));
        assert_eq!(find("four"), at("libs/four.vl"));
        assert_eq!(find("five"), None);

        // Names as short as the one of the main file.
        let name = |main_name: &str, lib| {
            let main = Located {
                name: main_name.to_string(),
                ..main.clone()
            };
            loader.library(&main, lib).unwrap().name
        };
        let shown = dir.display().to_string();
        assert_eq!(
            name(&format!("{shown}/p/q/main.vl"), "four"),
            format!("{shown}/libs/four.vl")
        );
        assert_eq!(
            name(&format!("{shown}/p/q/main.vl"), "two"),
            format!("{shown}/b/two.vl")
        );
        // A relative name that does not lead there is not used.
        assert_eq!(name("main.vl", "four"), format!("{shown}/libs/four.vl"));

        let places = loader.libraries.places();
        assert_eq!(
            places,
            format!("{shown}/a, {shown}/b, `libs` next to the main file and in the folders above")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unsaved_document_has_no_folder() {
        let main = Located {
            key: "untitled:Untitled-1".into(),
            name: "untitled:Untitled-1".into(),
        };
        assert!(Libraries::default().candidates(&main, "x").is_empty());
    }

    /// Standard modules and built-in types hide libraries; one file is one
    /// module, whether it is imported by name or by path.
    #[test]
    fn libraries_and_other_modules() {
        struct Lib(Files);
        impl Loader for Lib {
            fn resolve(&self, from: &Located, rel: &str) -> Located {
                self.0.resolve(from, rel)
            }
            fn load(&self, file: &Located) -> io::Result<String> {
                self.0.load(file)
            }
            fn library(&self, main: &Located, name: &str) -> Option<Located> {
                let at = self.0.resolve(main, &format!("./libs/{name}"));
                self.0.load(&at).is_ok().then_some(at)
            }
        }
        let files = Lib(Files(&[
            ("libs/fs.vl", "a syntax error"),
            ("libs/json.vl", "syntax error"),
            ("libs/str.vl", "syntax error"),
            ("libs/term.vl", "import ./util\n"),
            ("libs/util.vl", "pub let x = 1\n"),
            // Searched from the main file, not from `sub`.
            ("sub/a.vl", "import util\n"),
        ]));
        let program = "import io\nimport json\nimport term\nimport ./libs/term as t\n\
                       import util\nimport ./sub/a\n";
        let mut sm = SourceMap::new("main.vl", program);
        let modules = load(&mut sm, "main.vl", &files).unwrap();
        use Target::{File, Native};
        let main = modules.last().unwrap();
        assert_eq!(
            main.targets,
            [Native("io"), File(0), File(2), File(2), File(1), File(3)]
        );
        assert_eq!(modules[2].targets, [File(1)]);
        assert_eq!(modules[3].targets, [File(1)]);

        let mut sm = SourceMap::new("main.vl", "import str\n");
        let errors = load(&mut sm, "main.vl", &files).unwrap_err();
        assert_eq!(errors[0].code, "E0501");

        // A library may import itself: a cycle like any other.
        let mut sm = SourceMap::new("libs/util.vl", "import util\n");
        let main = Located {
            key: "libs/util.vl".into(),
            name: "libs/util.vl".into(),
        };
        struct Own(Located);
        impl Loader for Own {
            fn resolve(&self, _: &Located, _: &str) -> Located {
                self.0.clone()
            }
            fn load(&self, _: &Located) -> io::Result<String> {
                Err(io::ErrorKind::NotFound.into())
            }
            fn library(&self, _: &Located, _: &str) -> Option<Located> {
                Some(self.0.clone())
            }
        }
        let errors = load(&mut sm, "libs/util.vl", &Own(main)).unwrap_err();
        assert_eq!(errors[0].code, "E0502");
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
            ("a.vl", "import ./base\nimport io\n"),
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
        assert_eq!(modules[1].targets, [File(0), Native("io")]);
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
