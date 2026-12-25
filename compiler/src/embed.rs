//! # Compiling in `build.rs` (`embed.rs`, 12.5)
//!
//! **What this file is:** what the build script of a Rust application calls to
//! compile its valo programs into bytecode for `include_bytes!`:
//!
//! ```no_run
//! // build.rs
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     valo_compiler::embed::Builder::new()
//!         .module_file("app", "api/app.vla")
//!         .compile_to_out_dir("scripts/pricing.vl", "pricing.vlc")?;
//!     Ok(())
//! }
//! ```
//!
//! **What a build depends on:** only on files of the application, never on
//! the machine. `VALO_PATH` is ignored; libraries come from the folders given
//! with `library`, and from `libs/` next to the program and in the folders
//! above it, up to the package. Cargo is told every file that was read, and
//! every folder in which a new file would have been taken instead.
//!
//! **Names:** the bytecode names files relative to the package
//! (`scripts/pricing.vl`), so that it is the same on every machine and shows
//! no private paths.
//!
//! **Textbook chapter:** `docs/impl/16-embedding.md`.
//!
//! ## Where to change things
//!
//! | I want to…                              | Look at                       |
//! |-----------------------------------------|-------------------------------|
//! | add an option to builds                 | `Builder`                     |
//! | change when Cargo compiles again        | `Compiled::watch`             |
//! | change the names of files               | `logical`                     |

use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use valo_vm::artifact::{self, ArtifactError};
use valo_vm::capability::{Cap, Caps};
use valo_vm::chunk::Program;

#[cfg(feature = "cache")]
use crate::cache::{Cache, Job};
use crate::capabilities::Target;
use crate::interface::{Interfaces, NameError, WithInterfaces};
use crate::modules::{self, DiskLoader, Input, Libraries, Loader, Located, Recording};
use crate::span::SourceMap;
use crate::{CompileOptions, compile_program, diagnostic};

/// Compiles the programs of an application.
#[derive(Debug, Clone)]
pub struct Builder {
    root: PathBuf,
    modules: Vec<(String, Source)>,
    libraries: Vec<PathBuf>,
    allowed: Caps,
    optional: Caps,
    supported: Caps,
    #[cfg(feature = "cache")]
    cache: Option<Cache>,
}

/// Where the declarations of a module are.
#[derive(Debug, Clone)]
enum Source {
    File(PathBuf),
    Text(String),
}

/// A compiled program.
#[derive(Debug)]
pub struct Compiled {
    /// The program.
    pub program: Program,
    /// It as bytes (`valo_vm::artifact`).
    pub bytes: Vec<u8>,
    /// The files that were read and those that were looked for.
    pub inputs: Vec<Input>,
    root: PathBuf,
}

/// Why a program was not compiled. Its `Debug` text is made for people, too:
/// that is what Cargo shows when `main` of a build script returns it.
pub enum BuildError {
    /// A file cannot be read or written.
    Io(PathBuf, io::Error),
    /// A folder given with `library` does not exist.
    NoLibrary(PathBuf),
    /// A module of the application cannot have this name.
    Module(NameError),
    /// Embedded programs cannot start tasks.
    Tasks,
    /// Errors in the program or a declaration, as valo shows them.
    Compile(String),
    /// The program cannot be written as bytes.
    Artifact(ArtifactError),
    /// `compile_to_out_dir` was called outside of a build script.
    NoOutDir,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Io(path, e) => write!(f, "{}: {e}", path.display()),
            BuildError::NoLibrary(path) => write!(f, "no folder {}", path.display()),
            BuildError::Module(e) => write!(f, "{e}"),
            BuildError::Tasks => f.write_str("programs inside an application cannot use `task`"),
            BuildError::Compile(text) => write!(f, "the program has errors\n\n{text}"),
            BuildError::Artifact(e) => write!(f, "{e}"),
            BuildError::NoOutDir => {
                f.write_str("OUT_DIR is not set: this works only in a build script")
            }
        }
    }
}

impl fmt::Debug for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for BuildError {}

impl Default for Builder {
    fn default() -> Builder {
        Builder::new()
    }
}

impl Builder {
    /// A builder for the package that is being built. Programs may print, and
    /// nothing else (`allow`).
    pub fn new() -> Builder {
        let var = |name| std::env::var_os(name);
        // In a build script the target, otherwise the system we run on.
        let family = std::env::var("CARGO_CFG_TARGET_FAMILY")
            .unwrap_or_else(|_| std::env::consts::FAMILY.into());
        Builder {
            root: var("CARGO_MANIFEST_DIR").map_or_else(|| ".".into(), PathBuf::from),
            modules: Vec::new(),
            libraries: Vec::new(),
            allowed: Caps::NONE,
            optional: Caps::NONE,
            supported: Caps::supported(&family),
            #[cfg(feature = "cache")]
            cache: None,
        }
    }

    /// The folder that paths are relative to, instead of the package.
    pub fn root(mut self, dir: impl Into<PathBuf>) -> Builder {
        self.root = dir.into();
        self
    }

    /// Programs can `import name`, whose functions the application provides.
    /// The file at `path` declares them.
    pub fn module_file(mut self, name: &str, path: impl Into<PathBuf>) -> Builder {
        self.modules.push((name.into(), Source::File(path.into())));
        self
    }

    /// `module_file` with the declarations themselves.
    pub fn module_text(mut self, name: &str, declarations: &str) -> Builder {
        let text = Source::Text(declarations.into());
        self.modules.push((name.into(), text));
        self
    }

    /// Search `import name` in the folder `dir`, before every `libs/`.
    pub fn library(mut self, dir: impl Into<PathBuf>) -> Builder {
        self.libraries.push(dir.into());
        self
    }

    /// Programs may use `cap`. The application has to offer it when it runs
    /// them: the feature of `valo-embed`, and the host.
    pub fn allow(mut self, cap: Cap) -> Builder {
        self.allowed = self.allowed.with(cap);
        self
    }

    /// Programs may use `cap`, and start also where it is missing.
    pub fn optional(mut self, cap: Cap) -> Builder {
        self.optional = self.optional.with(cap);
        self
    }

    /// Keep compiled programs in the folder `dir`, and compile only what has
    /// changed: for applications that load programs while they run (12.10).
    /// The folder must belong to the user, and nobody else may write to it;
    /// otherwise it is not used.
    #[cfg(feature = "cache")]
    pub fn cache(mut self, dir: impl Into<PathBuf>) -> Builder {
        self.cache = Some(Cache::new(dir));
        self
    }

    /// Compile the program `entry` and write it to `output` in `OUT_DIR`.
    /// Returns the path of the file.
    pub fn compile_to_out_dir(
        &self,
        entry: impl AsRef<Path>,
        output: impl AsRef<Path>,
    ) -> Result<PathBuf, BuildError> {
        let out = std::env::var_os("OUT_DIR").ok_or(BuildError::NoOutDir)?;
        let compiled = self.compile(entry)?;
        for path in compiled.watch() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
        let path = Path::new(&out).join(output);
        write_whole(&path, &compiled.bytes).map_err(|e| BuildError::Io(path.clone(), e))?;
        Ok(path)
    }

    /// Compile the program `entry`.
    pub fn compile(&self, entry: impl AsRef<Path>) -> Result<Compiled, BuildError> {
        if self.allowed.or(self.optional).has(Cap::Task) {
            return Err(BuildError::Tasks);
        }
        let root = modules::canonical(&self.root);
        let read = |path: &Path| {
            let text = std::fs::read_to_string(path);
            text.map_err(|e| BuildError::Io(path.to_path_buf(), e))
        };

        let mut libraries = Vec::new();
        for dir in &self.libraries {
            let dir = root.join(dir);
            if !dir.is_dir() {
                return Err(BuildError::NoLibrary(dir));
            }
            libraries.push(modules::canonical(&dir));
        }
        let mut inputs = Vec::new();
        let mut interfaces = Interfaces::new();
        for (name, source) in &self.modules {
            let (file, text) = match source {
                Source::Text(text) => (format!("<{name}>"), text.clone()),
                Source::File(path) => {
                    let path = modules::canonical(&root.join(path));
                    let text = read(&path)?;
                    inputs.push(Input::read(&path, &text));
                    (logical(&root, &path), text)
                }
            };
            interfaces
                .add(name, &file, &text)
                .map_err(BuildError::Module)?;
        }

        let path = modules::canonical(&root.join(entry));
        let text = read(&path)?;
        let disk = PackageLoader {
            disk: DiskLoader {
                libraries: Libraries::within(libraries, root.clone()),
            },
            root: &root,
        };
        let opts = CompileOptions {
            target: Target::embedded(
                self.allowed.or(self.optional).and(self.supported),
                self.optional,
            ),
            ..CompileOptions::default()
        };
        let (name, key) = (logical(&root, &path), path.display().to_string());
        #[cfg(feature = "cache")]
        let (job_text, search) = (
            text.clone(),
            format!("{:?} {:?}", root, disk.disk.libraries),
        );
        #[cfg(feature = "cache")]
        let job = Job {
            name: &name,
            key: &key,
            text: &job_text,
            options: opts,
            interfaces: &interfaces,
            search: &search,
        };
        #[cfg(feature = "cache")]
        if let Some(found) = self.cache.as_ref().and_then(|c| c.find(&job)) {
            let bytes = found.artifact().to_vec();
            inputs.extend(found.inputs);
            return Ok(Compiled {
                program: found.program,
                bytes,
                inputs,
                root,
            });
        }
        let mut read_now = vec![Input::read(&path, &text)];
        let recording = Recording::new(&disk);
        let loader = WithInterfaces {
            loader: &recording,
            interfaces: &interfaces,
        };
        let mut sm = SourceMap::new(name.as_str(), text);
        // Also modules that this program does not import.
        let shown =
            |sm: &SourceMap, diags: &[_]| BuildError::Compile(diagnostic::render(sm, diags, false));
        interfaces.check().map_err(|(sm, d)| shown(&sm, &d))?;
        let program = compile_program(&mut sm, &key, &loader, opts).map_err(|d| shown(&sm, &d))?;
        read_now.extend(recording.into_inputs());
        let bytes = artifact::encode(&program).map_err(BuildError::Artifact)?;
        #[cfg(feature = "cache")]
        if let Some(cache) = &self.cache {
            cache.store(&job, &sm, &read_now, &bytes);
        }
        inputs.extend(read_now);
        Ok(Compiled {
            bytes,
            program,
            inputs,
            root,
        })
    }
}

impl Compiled {
    /// What Cargo has to look at: the files that were read, and folders where a
    /// new file would be found before one of them.
    ///
    /// Cargo looks at everything in a folder, so the folder of the package is
    /// never one of them: `target/` in it changes with every build.
    pub fn watch(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for i in &self.inputs {
            let path = match i {
                Input::Read { path, .. } | Input::Link { path, .. } => path.clone(),
                Input::Missing { path } => {
                    let Some(dir) = path.ancestors().skip(1).find(|d| d.is_dir()) else {
                        continue;
                    };
                    if self.root.starts_with(dir) {
                        continue;
                    }
                    dir.to_path_buf()
                }
            };
            if !out.contains(&path) {
                out.push(path);
            }
        }
        out
    }
}

/// Files on disk, with names relative to the package.
struct PackageLoader<'a> {
    disk: DiskLoader,
    root: &'a Path,
}

impl Loader for PackageLoader<'_> {
    fn resolve(&self, from: &Located, rel: &str) -> Located {
        let mut at = self.disk.resolve(from, rel);
        at.name = logical(self.root, Path::new(&at.key));
        at
    }

    fn load(&self, file: &Located) -> io::Result<String> {
        self.disk.load(file)
    }

    fn library(&self, main: &Located, name: &str) -> Option<Located> {
        let mut at = self.disk.library(main, name)?;
        at.name = logical(self.root, Path::new(&at.key));
        Some(at)
    }

    fn library_paths(&self, main: &Located, name: &str) -> Vec<PathBuf> {
        self.disk.library_paths(main, name)
    }

    fn searched(&self) -> Option<String> {
        self.disk.searched()
    }
}

/// `path` as seen from `root`, with `/`: `scripts/a.vl`, `../shared/b.vl`.
/// Both are full paths.
fn logical(root: &Path, path: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (root.components().collect(), path.components().collect());
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let up = a[same..].iter().map(|_| "..".to_string());
    let down = b[same..].iter().filter_map(|c| match c {
        Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
        _ => None,
    });
    up.chain(down).collect::<Vec<_>>().join("/")
}

/// A number that no other running process has.
#[cfg(not(target_family = "wasm"))]
fn process() -> u128 {
    std::process::id().into()
}

/// WebAssembly has no process ids (asking for one panics): the time will do.
#[cfg(target_family = "wasm")]
fn process() -> u128 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |t| t.as_nanos())
}

/// Write a file so that nobody ever sees half of it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // `-o /dev/stdout`: nothing that could be replaced.
    if std::fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        return std::fs::write(path, bytes);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Threads of one process can write the same file, too.
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{n}.tmp", process()));
    let temporary = path.with_file_name(name);
    let written =
        std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        // (Its error would only hide the first one.)
        let _ = std::fs::remove_file(&temporary);
    }
    written
}
