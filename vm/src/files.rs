//! # Files and folders (`files.rs`, 11.2)
//!
//! **What this file is:** the operations of the std module `fs` beyond
//! `read`/`write`, on the real file system: what exists, metadata, folder
//! listings, creating, removing, renaming, copying, permissions, and open
//! files (handles) for reading and writing a line at a time.
//!
//! **Pipeline position:** the natives `fs::*` (`builtins.rs`) build an
//! `FsOp` and give it to `Host::fs`; `StdHost` and the debugger's host call
//! `run` here. `TestHost` keeps its own in-memory version (`host.rs`).
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *The host*).
//!
//! ## Where to change things
//!
//! | I want to…                        | Look at                                   |
//! |-----------------------------------|-------------------------------------------|
//! | add a file operation              | a variant of `FsOp` (and `FsOut` if it returns something new), an arm in `run`, a native in `builtins.rs`, its header in `compiler/src/std/fs.vl` |
//! | change what `stat` reports        | `info`                                    |
//! | change how open files are kept    | `Handles`, `Handle`                       |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `#[cfg(unix)]` — permission bits exist only on Unix; elsewhere only
//!   the read-only flag (*Modules and visibility*).
//! - `BufReader` / `BufWriter` — buffered reading and writing (*Traits*).

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// One file operation of the std module `fs` (11.2).
#[derive(Debug, Clone, Copy)]
pub enum FsOp<'a> {
    /// Whether something exists at the path.
    Exists(&'a str),
    /// What is at the path (`FsOut::Info`); a link is not followed.
    Stat(&'a str),
    /// The names in a folder, sorted; with `recursive` the paths below it,
    /// relative to it, with `/` between the parts.
    List { dir: &'a str, recursive: bool },
    /// Add text at the end of a file, creating it.
    Append { path: &'a str, text: &'a str },
    /// Create a folder (with `parents`, also the folders above it, and no
    /// error if it exists).
    Mkdir { path: &'a str, parents: bool },
    /// Remove a file, or a folder (empty, unless `recursive`).
    Remove { path: &'a str, recursive: bool },
    /// Move or rename.
    Rename { from: &'a str, to: &'a str },
    /// Copy a file.
    Copy { from: &'a str, to: &'a str },
    /// Set the permission bits (`0o644`).
    Chmod { path: &'a str, mode: u32 },
    /// Create an empty file, or set the modification time of one to now.
    Touch(&'a str),
    /// The path from the root of the file system.
    Absolute(&'a str),
    /// The folder for temporary files.
    TempDir,
    /// Open a file: `r` read, `w` write (replace), `a` append
    /// (`FsOut::Handle`).
    Open { path: &'a str, mode: Mode },
    /// The next line of an open file, without its line end (`FsOut::Line`).
    ReadLine(i64),
    /// Write text to an open file.
    Write { id: i64, text: &'a str },
    /// Close an open file; what was written goes out.
    Close(i64),
}

/// How a file is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Read.
    Read,
    /// Write, replacing what the file held.
    Write,
    /// Write at the end.
    Append,
}

impl Mode {
    /// The mode named `r`, `w` or `a`.
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "r" => Some(Mode::Read),
            "w" => Some(Mode::Write),
            "a" => Some(Mode::Append),
            _ => None,
        }
    }
}

/// What a file operation returns.
#[derive(Debug, Clone, PartialEq)]
pub enum FsOut {
    /// Done; nothing to say.
    Done,
    /// A yes or no (`Exists`).
    Bool(bool),
    /// Metadata (`Stat`).
    Info(Info),
    /// Names or paths (`List`).
    Names(Vec<String>),
    /// A path (`Absolute`, `TempDir`).
    Path(String),
    /// The number of an open file (`Open`).
    Handle(i64),
    /// A line, or `None` at the end (`ReadLine`).
    Line(Option<String>),
}

/// What `fs::stat` reports.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    /// `file`, `dir`, `link` or `other`.
    pub kind: &'static str,
    /// Size in bytes.
    pub size: i64,
    /// Last modification, seconds since 1970-01-01 UTC.
    pub modified: f64,
    /// Permission bits (`0o644`); without Unix, `0o444` or `0o644` from the
    /// read-only flag.
    pub mode: i64,
    /// Whether it cannot be written.
    pub readonly: bool,
}

/// Open files, by number; shared by the handles of one host and its tasks.
pub type Handles = Arc<Mutex<Table>>;

/// The open files of a program: file number `n` is `open[n - 1]` (`None`
/// once closed; numbers are never reused). A list, not a map: smaller code.
#[derive(Debug, Default)]
pub struct Table {
    open: Vec<Option<Handle>>,
}

impl Table {
    fn slot(&mut self, id: i64) -> Option<&mut Option<Handle>> {
        let i = usize::try_from(id).ok()?.checked_sub(1)?;
        self.open.get_mut(i)
    }

    fn get(&mut self, id: i64) -> Option<&mut Handle> {
        self.slot(id)?.as_mut()
    }
}

/// An open file.
#[derive(Debug)]
enum Handle {
    Read(BufReader<File>),
    Write(BufWriter<File>),
}

fn lock(h: &Handles) -> MutexGuard<'_, Table> {
    h.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Run `op` on the real file system; open files live in `handles`.
pub fn run(op: FsOp<'_>, handles: &Handles) -> io::Result<FsOut> {
    use FsOut::Done;
    // A build without `fs` (12.8) holds none of the code below.
    if !cfg!(feature = "fs") {
        return Err(crate::host::unsupported("this build has no files"));
    }
    Ok(match op {
        FsOp::Exists(p) => FsOut::Bool(Path::new(p).try_exists().unwrap_or(false)),
        FsOp::Stat(p) => FsOut::Info(info(&fs::symlink_metadata(p)?)),
        FsOp::List { dir, recursive } => {
            let mut names = Vec::new();
            list(Path::new(dir), "", recursive, &mut names)?;
            names.sort_unstable();
            FsOut::Names(names)
        }
        FsOp::Append { path, text } => {
            let mut f = OpenOptions::new().create(true).append(true).open(path)?;
            f.write_all(text.as_bytes())?;
            Done
        }
        FsOp::Mkdir {
            path,
            parents: true,
        } => fs::create_dir_all(path).map(|()| Done)?,
        FsOp::Mkdir { path, .. } => fs::create_dir(path).map(|()| Done)?,
        FsOp::Remove { path, recursive } => {
            let meta = fs::symlink_metadata(path)?;
            match (meta.is_dir(), recursive) {
                (true, true) => fs::remove_dir_all(path)?,
                (true, false) => fs::remove_dir(path)?,
                (false, _) => fs::remove_file(path)?,
            }
            Done
        }
        FsOp::Rename { from, to } => fs::rename(from, to).map(|()| Done)?,
        FsOp::Copy { from, to } => fs::copy(from, to).map(|_| Done)?,
        FsOp::Chmod { path, mode } => {
            fs::set_permissions(path, permissions(path, mode)?)?;
            Done
        }
        FsOp::Touch(p) => {
            let f = OpenOptions::new().create(true).append(true).open(p)?;
            f.set_modified(SystemTime::now())?;
            Done
        }
        FsOp::Absolute(p) => FsOut::Path(text(&std::path::absolute(p)?)),
        FsOp::TempDir => FsOut::Path(text(&std::env::temp_dir())),
        FsOp::Open { path, mode } => {
            let handle = match mode {
                Mode::Read => Handle::Read(BufReader::new(File::open(path)?)),
                Mode::Write => Handle::Write(BufWriter::new(File::create(path)?)),
                Mode::Append => Handle::Write(BufWriter::new(
                    OpenOptions::new().create(true).append(true).open(path)?,
                )),
            };
            let mut t = lock(handles);
            t.open.push(Some(handle));
            FsOut::Handle(i64::try_from(t.open.len()).unwrap_or(i64::MAX))
        }
        FsOp::ReadLine(id) => match lock(handles).get(id) {
            Some(Handle::Read(r)) => {
                let mut line = String::new();
                let n = r.read_line(&mut line)?;
                FsOut::Line((n > 0).then(|| crate::host::strip_line_ending(line)))
            }
            Some(Handle::Write(_)) => return Err(wrong_mode("opened for writing")),
            None => return Err(closed()),
        },
        FsOp::Write { id, text } => match lock(handles).get(id) {
            Some(Handle::Write(w)) => w.write_all(text.as_bytes()).map(|()| Done)?,
            Some(Handle::Read(_)) => return Err(wrong_mode("opened for reading")),
            None => return Err(closed()),
        },
        FsOp::Close(id) => match lock(handles).slot(id).and_then(Option::take) {
            Some(Handle::Write(mut w)) => w.flush().map(|()| Done)?,
            Some(Handle::Read(_)) => Done,
            None => return Err(closed()),
        },
    })
}

/// A path as text (lossy where it is no UTF-8).
fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// `fs::stat` of metadata read without following a link.
fn info(m: &fs::Metadata) -> Info {
    let t = m.file_type();
    let kind = if t.is_symlink() {
        "link"
    } else if t.is_dir() {
        "dir"
    } else if t.is_file() {
        "file"
    } else {
        "other"
    };
    let modified = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    let readonly = m.permissions().readonly();
    Info {
        kind,
        size: i64::try_from(m.len()).unwrap_or(i64::MAX),
        modified: modified.map_or(0.0, |d| d.as_secs_f64()),
        mode: mode_of(m, readonly),
        readonly,
    }
}

#[cfg(unix)]
fn mode_of(m: &fs::Metadata, _readonly: bool) -> i64 {
    use std::os::unix::fs::PermissionsExt;
    i64::from(m.permissions().mode() & 0o7777)
}

#[cfg(not(unix))]
fn mode_of(_m: &fs::Metadata, readonly: bool) -> i64 {
    if readonly { 0o444 } else { 0o644 }
}

#[cfg(unix)]
fn permissions(_path: &str, mode: u32) -> io::Result<fs::Permissions> {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::Permissions::from_mode(mode))
}

/// Without Unix only the read-only flag can change: no write bit → read-only.
#[cfg(not(unix))]
fn permissions(path: &str, mode: u32) -> io::Result<fs::Permissions> {
    let mut p = fs::metadata(path)?.permissions();
    p.set_readonly(mode & 0o222 == 0);
    Ok(p)
}

/// Add the names in `dir` (prefixed by `prefix`) to `out`, and with
/// `recursive` those below its folders. Links are not followed.
fn list(dir: &Path, prefix: &str, recursive: bool, out: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if recursive && entry.file_type()?.is_dir() {
            let below: PathBuf = entry.path();
            list(&below, &format!("{name}/"), true, out)?;
        }
        out.push(name);
    }
    Ok(())
}

fn wrong_mode(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("the file is {why}"))
}

fn closed() -> io::Error {
    io::Error::other("the file is closed")
}
