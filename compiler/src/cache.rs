//! # Compiled programs kept between runs (`cache.rs`, 12.10)
//!
//! **What this file is:** a folder of compiled programs. `valo FILE` and
//! applications that load scripts while they run (`Builder::cache`) look here
//! first, and compile only what is new or has changed.
//!
//! **Textbook chapter:** `docs/impl/09-driver-and-cli.md`.
//!
//! ## Where to change things
//!
//! | I want to…                               | Look at                       |
//! |------------------------------------------|-------------------------------|
//! | make something else decide what is found | `Job::entry` (names an entry) or `modules::Input` (is checked) |
//! | change the file                          | `Cache::store` and `Cache::find`; count `FORMAT` up |
//! | change where the folder is               | `Cache::of_user`              |
//! | change how much is kept                  | `LIMIT`, `sweep`              |
//!
//! ## How it works
//!
//! The *name* of an entry is a hash of what is known before compiling: the
//! compiler, the main file's path, the options, the folders that are searched
//! and the declarations of the application. A changed program therefore
//! replaces its old entry.
//!
//! An entry lists its *inputs*: files that were read, with hashes of their
//! contents, files that were looked for and did not exist, and where links
//! led. `find` checks all of them. Times of files do not count: they can stay
//! the same when a file changes.
//!
//! Whatever is wrong with an entry, the program is compiled again. Nothing here
//! is ever an error for the user.
//!
//! **Trust.** The VM trusts bytecode, so an entry must come from this user: the
//! folder is not used if anyone else can write to it (`is_ours`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha1_smol::{DIGEST_LENGTH, Sha1};
use valo_vm::artifact;
use valo_vm::chunk::{FileDesc, Program};

use crate::embed::write_whole;
use crate::interface::Interfaces;
use crate::modules::{Input, canonical};
use crate::span::{SourceFile, SourceMap};
use crate::{CompileOptions, headers};

/// The version of the files here.
const FORMAT: &[u8] = b"valo cache 1";
/// Entries end with this; nothing else in the folder is touched.
const EXTENSION: &str = "vlcache";
/// Above this many bytes the oldest entries go, down to half of it.
const LIMIT: u64 = 64 << 20;

type Hash = [u8; DIGEST_LENGTH];

fn hash(bytes: &[u8]) -> Hash {
    Sha1::from(bytes).digest().bytes()
}

/// A folder with compiled programs.
#[derive(Debug, Clone)]
pub struct Cache {
    // RUST: `Arc`, so that a clone is cheap and can go to another thread.
    dir: Arc<Path>,
}

/// A program to compile, and everything that its bytecode depends on except the
/// files it imports.
#[derive(Debug)]
pub struct Job<'a> {
    /// The name of the main file in messages.
    pub name: &'a str,
    /// Its full path (`Located::key`).
    pub key: &'a str,
    /// Its text.
    pub text: &'a str,
    /// The options of the compiler.
    pub options: CompileOptions,
    /// The modules of the application.
    pub interfaces: &'a Interfaces,
    /// Where imports are searched, in any form that differs when that does.
    pub search: &'a str,
}

/// A compiled program that was found.
#[derive(Debug)]
pub struct Found {
    /// The program.
    pub program: Program,
    /// The files it was made from, the main file first.
    pub inputs: Vec<Input>,
    /// The entry, and where the program begins in it.
    entry: Vec<u8>,
    at: usize,
    /// The text of every file of the source map.
    texts: Vec<Text>,
}

/// The text of a file: in an entry as a tag and an index.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Text {
    /// That of this input.
    Input(usize),
    /// The declarations of a module of the application.
    Interface(String),
    /// That of the standard module with this name.
    Std(&'static str),
}

impl Job<'_> {
    /// The file name of the entry.
    fn entry(&self) -> String {
        // Every field is preceded by its length, so that two different jobs
        // never give the same bytes.
        let mut all = Sha1::new();
        let mut add = |bytes: &[u8]| {
            all.update(&(bytes.len() as u64).to_le_bytes());
            all.update(bytes);
        };
        add(FORMAT);
        // A hash of the sources of the compiler (build.rs), and the VM.
        add(env!("VALO_BUILD_SOURCES").as_bytes());
        add(valo_vm::VERSION.as_bytes());
        add(&artifact::core().to_le_bytes());
        add(self.name.as_bytes());
        add(self.key.as_bytes());
        // RUST: taking the struct apart makes a new option an error here
        // instead of a wrong hit.
        let CompileOptions { echo, target } = self.options;
        let crate::capabilities::Target {
            available,
            optional,
            exports,
        } = target;
        add(&[u8::from(echo), u8::from(exports)]);
        add(&available.bits().to_le_bytes());
        add(&optional.bits().to_le_bytes());
        add(self.search.as_bytes());
        for i in self.interfaces.iter() {
            add(i.module.as_bytes());
            add(i.file.as_bytes());
            add(i.text.as_bytes());
        }
        format!("{}.{EXTENSION}", all.digest())
    }

    /// Where the text of `file` comes from, as in an entry.
    fn text(&self, file: &SourceFile, inputs: &[Input]) -> Option<(u8, usize)> {
        // Any input with this text will do: all of them are unchanged when the
        // entry is used.
        if file.std {
            let mut all = headers::module_names().iter();
            let i = all.position(|n| headers::module_text(n) == Some(&file.text));
            return i.map(|i| (2, i));
        }
        let read = |i: &Input| matches!(i, Input::Read { text, .. } if *text == file.text);
        if let Some(i) = inputs.iter().position(read) {
            return Some((0, i));
        }
        let i = self.interfaces.iter().position(|i| i.text == file.text);
        i.map(|i| (1, i))
    }
}

impl Cache {
    /// Keep compiled programs in `dir`, which is made when it is needed. On
    /// Unix it must belong to the user, and nobody else may write to it.
    pub fn new(dir: impl Into<PathBuf>) -> Cache {
        Cache {
            dir: dir.into().into(),
        }
    }

    /// The user's folder: `VALO_CACHE` (`off` for none), or `valo` in the
    /// system's folder for caches.
    pub fn of_user() -> Option<Cache> {
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
        if let Some(dir) = var("VALO_CACHE") {
            return (dir != "off").then(|| Cache::new(dir));
        }
        let base = if cfg!(windows) {
            PathBuf::from(var("LOCALAPPDATA")?)
        } else {
            // Relative paths there do not count, says the XDG specification.
            let xdg = var("XDG_CACHE_HOME").map(PathBuf::from);
            let home = || var("HOME").map(|h| Path::new(&h).join(".cache"));
            let base = xdg.filter(|p| p.is_absolute()).or_else(home)?;
            // `sudo valo` with the user's HOME must not leave files of root.
            let there = base.ancestors().find(|p| p.is_dir())?;
            if !is_ours(there) {
                return None;
            }
            base
        };
        Some(Cache::new(base.join("valo")))
    }

    /// The compiled program, if it is here and nothing it was made from has
    /// changed.
    pub fn find(&self, job: &Job<'_>) -> Option<Found> {
        if !is_ours(&self.dir) {
            return None;
        }
        let entry = std::fs::read(self.dir.join(job.entry())).ok()?;
        let mut r = Reader { rest: &entry };
        if r.take(DIGEST_LENGTH)? != hash(r.rest) {
            return None;
        }
        let mut inputs = Vec::new();
        for n in 0..r.number()? {
            let tag = r.take(1)?[0];
            let path = PathBuf::from(r.text()?);
            inputs.push(match tag {
                0 => {
                    // The main file has been read already.
                    let text = match n {
                        0 => job.text.to_string(),
                        _ => std::fs::read_to_string(&path).ok()?,
                    };
                    if r.take(DIGEST_LENGTH)? != hash(text.as_bytes()) {
                        return None;
                    }
                    Input::Read { path, text }
                }
                1 if !path.is_file() => Input::Missing { path },
                2 => {
                    let to = PathBuf::from(r.text()?);
                    if canonical(&path) != to {
                        return None;
                    }
                    Input::Link { path, to }
                }
                _ => return None,
            });
        }
        let mut texts = Vec::new();
        for _ in 0..r.number()? {
            let tag = r.take(1)?[0];
            let i = r.number()? as usize;
            texts.push(match tag {
                0 => Text::Input(i),
                1 => Text::Interface(job.interfaces.iter().nth(i)?.text.clone()),
                2 => Text::Std(headers::module_names().get(i)?),
                _ => return None,
            });
        }
        let at = entry.len() - r.rest.len();
        let program = artifact::decode(r.rest).ok()?;
        (texts.len() == program.files.len()).then_some(Found {
            program,
            inputs,
            entry,
            at,
            texts,
        })
    }

    /// Keep a program that was just compiled. `inputs` are the main file and
    /// what `Recording` noticed, `artifact` is the program as bytes.
    pub fn store(&self, job: &Job<'_>, sm: &SourceMap, inputs: &[Input], artifact: &[u8]) {
        // Without an entry the next run compiles again: no reason to complain.
        if let Some(entry) = encode(job, sm, inputs, artifact) {
            let name = job.entry();
            if self.prepare().is_ok_and(|()| is_ours(&self.dir))
                && write_whole(&self.dir.join(&name), &entry).is_ok()
                // Looking at every file takes time, so not on every write.
                && name.starts_with('0')
            {
                sweep(&self.dir, LIMIT);
            }
        }
    }

    /// Make the folder, for this user alone.
    fn prepare(&self) -> io::Result<()> {
        if self.dir.is_dir() {
            return Ok(());
        }
        let mut make = std::fs::DirBuilder::new();
        make.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
        make.create(&self.dir)
    }
}

/// An entry as bytes; `None` for paths that are not Unicode.
fn encode(job: &Job<'_>, sm: &SourceMap, inputs: &[Input], artifact: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![0; DIGEST_LENGTH];
    let number = |out: &mut Vec<u8>, n: usize| {
        out.extend(u32::try_from(n).ok()?.to_le_bytes());
        Some(())
    };
    let path = |out: &mut Vec<u8>, p: &Path| {
        let text = p.to_str()?;
        number(out, text.len())?;
        out.extend(text.as_bytes());
        Some(())
    };
    // `find` takes the text of the first one from the job.
    let main = matches!(inputs.first(), Some(Input::Read { text, .. }) if text == job.text);
    if !main {
        return None;
    }
    number(&mut out, inputs.len())?;
    for input in inputs {
        match input {
            Input::Read { path: p, text } => {
                out.push(0);
                path(&mut out, p)?;
                out.extend(hash(text.as_bytes()));
            }
            Input::Missing { path: p } => {
                out.push(1);
                path(&mut out, p)?;
            }
            Input::Link { path: p, to } => {
                out.push(2);
                path(&mut out, p)?;
                path(&mut out, to)?;
            }
        }
    }
    number(&mut out, sm.files().len())?;
    for file in sm.files() {
        let (tag, i) = job.text(file, inputs)?;
        out.push(tag);
        number(&mut out, i)?;
    }
    out.extend(artifact);
    let sum = hash(&out[DIGEST_LENGTH..]);
    out[..DIGEST_LENGTH].copy_from_slice(&sum);
    Some(out)
}

impl Found {
    /// The program as bytes (`valo_vm::artifact`).
    pub fn artifact(&self) -> &[u8] {
        &self.entry[self.at..]
    }

    /// The program, and what is needed to show an error in it.
    pub fn into_parts(self) -> (Program, Sources) {
        let files = self.program.files.clone();
        let sources = Sources {
            files,
            texts: self.texts,
            inputs: self.inputs,
        };
        (self.program, sources)
    }
}

/// The files of a program that was found.
#[derive(Debug)]
pub struct Sources {
    files: Vec<FileDesc>,
    texts: Vec<Text>,
    inputs: Vec<Input>,
}

impl Sources {
    /// The source map that compiling made.
    pub fn source_map(&self) -> SourceMap {
        let mut sm: Option<SourceMap> = None;
        for (file, text) in self.files.iter().zip(&self.texts) {
            let text = match text {
                Text::Input(i) => match self.inputs.get(*i) {
                    Some(Input::Read { text, .. }) => text.as_str(),
                    _ => "",
                },
                Text::Interface(text) => text,
                Text::Std(name) => headers::module_text(name).unwrap_or(""),
            };
            match &mut sm {
                None => sm = Some(SourceMap::new(&*file.name, text)),
                Some(sm) if file.std => drop(sm.add_std(&*file.name, text)),
                Some(sm) => drop(sm.add(&*file.name, text)),
            }
        }
        // There is always a main file.
        sm.unwrap_or_else(|| SourceMap::new("", ""))
    }
}

/// The rest of an entry. Everything is `None` at its end.
struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (part, rest) = self.rest.split_at_checked(n)?;
        self.rest = rest;
        Some(part)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<&'a str> {
        let n = self.number()? as usize;
        std::str::from_utf8(self.take(n)?).ok()
    }
}

/// Whether the folder belongs to this user and nobody else can write to it.
#[cfg(unix)]
fn is_ours(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(dir).is_ok_and(|m| {
        m.is_dir() && m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o022 == 0
    })
}

/// Elsewhere the user's folders are private anyway.
#[cfg(not(unix))]
fn is_ours(dir: &Path) -> bool {
    dir.is_dir()
}

/// If the entries in `dir` take more than `limit` bytes, remove the oldest
/// ones until they take half of it.
fn sweep(dir: &Path, limit: u64) {
    let Ok(files) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = files
        .flatten()
        .filter(|f| {
            Path::new(&f.file_name())
                .extension()
                .is_some_and(|e| e == EXTENSION)
        })
        .filter_map(|f| {
            let m = f.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), f.path()))
        })
        .collect();
    let mut size: u64 = entries.iter().map(|e| e.1).sum();
    if size <= limit {
        return;
    }
    entries.sort();
    for (_, len, path) in entries {
        if size <= limit / 2 {
            break;
        }
        // (Another process may have been faster.)
        let _ = std::fs::remove_file(path);
        size -= len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_entries_go() {
        let dir = std::env::temp_dir().join(format!("valo-sweep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..6_u64 {
            let file = std::fs::File::create(dir.join(format!("{i}.{EXTENSION}"))).unwrap();
            file.set_len(100).unwrap();
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i);
            file.set_modified(time).unwrap();
        }
        std::fs::write(dir.join("other"), [0; 1000]).unwrap();
        let left = || {
            let mut names: Vec<_> = (std::fs::read_dir(&dir).unwrap().flatten())
                .map(|f| f.file_name().into_string().unwrap())
                .collect();
            names.sort();
            names.join(" ")
        };
        sweep(&dir, 600);
        assert_eq!(left().split(' ').count(), 7);
        sweep(&dir, 599);
        assert_eq!(left(), "4.vlcache 5.vlcache other");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
