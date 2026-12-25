//! # A host that offers only what it is told to (`restricted.rs`, 12.8)
//!
//! **What this file is:** the [`Host`] for programs inside another
//! application. By default a program can compute and nothing else: what it
//! prints is dropped, standard input is at its end, and there are no files,
//! commands, network, keys, waits or tasks. The application allows more, one
//! capability at a time:
//!
//! ```
//! use valo_vm::capability::Cap;
//! use valo_vm::restricted::{Output, RestrictedHost};
//!
//! let host = RestrictedHost::new()
//!     .allow(Cap::Fs)
//!     .stdout(Output::capture(64 * 1024));
//! ```
//!
//! What is allowed is done by a [`StdHost`]. The clock (`Host::now`) works
//! without `time`, since loops read it; only the program cannot ask for it.
//! The host does not hand out copies of itself, so there are no tasks even
//! with `task` allowed.
//!
//! This decides what the *standard library* may do. It is no sandbox for
//! hostile code: nothing limits time and memory.

use std::io;

use crate::capability::{Cap, Caps};
use crate::event::Event;
use crate::files::{FsOp, FsOut};
use crate::host::{Host, JsOp, StdHost, Stream, unsupported};
use crate::net::{NetOp, NetOut};
use crate::process;

/// Where an output stream goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Output {
    /// Nowhere.
    #[default]
    Discard,
    /// To the stream of this process.
    Inherit,
    /// Into memory.
    Capture {
        /// What was written so far.
        text: String,
        /// At most this many bytes are kept.
        limit: usize,
        /// More was written than was kept.
        cut: bool,
    },
}

impl Output {
    /// Keep the first `limit` bytes.
    pub fn capture(limit: usize) -> Output {
        Output::Capture {
            text: String::new(),
            limit,
            cut: false,
        }
    }

    /// What was captured.
    pub fn text(&self) -> &str {
        match self {
            Output::Capture { text, .. } => text,
            Output::Discard | Output::Inherit => "",
        }
    }

    /// Keep `s`; whether the stream of the process gets it instead.
    fn takes(&mut self, s: &str) -> bool {
        match self {
            Output::Discard => false,
            Output::Inherit => true,
            Output::Capture { text, limit, cut } => {
                let room = limit.saturating_sub(text.len());
                if *cut || s.len() > room {
                    // Never in the middle of a character, and nothing after
                    // the first gap.
                    let end = if *cut { 0 } else { floor(s, room) };
                    text.push_str(&s[..end]);
                    *cut = true;
                } else {
                    text.push_str(s);
                }
                false
            }
        }
    }
}

/// The last place in `s` at or before `at` where a character starts.
fn floor(s: &str, at: usize) -> usize {
    (0..=at.min(s.len()))
        .rev()
        .find(|i| s.is_char_boundary(*i))
        .unwrap_or(0)
}

/// A host that offers only what it is told to.
#[derive(Debug, Default)]
pub struct RestrictedHost {
    allowed: Caps,
    out: Output,
    err: Output,
    inner: StdHost,
}

impl RestrictedHost {
    /// A host that offers nothing and drops the output.
    pub fn new() -> RestrictedHost {
        RestrictedHost::default()
    }

    /// Offer `cap`, too.
    pub fn allow(mut self, cap: Cap) -> RestrictedHost {
        self.allowed = self.allowed.with(cap);
        self
    }

    /// Where standard output goes.
    pub fn stdout(mut self, to: Output) -> RestrictedHost {
        self.out = to;
        self
    }

    /// Where standard error goes.
    pub fn stderr(mut self, to: Output) -> RestrictedHost {
        self.err = to;
        self
    }

    /// What `env::script()` and `env::args()` say, with `env` allowed.
    pub fn program(mut self, file: impl Into<String>, args: Vec<String>) -> RestrictedHost {
        self.inner = self.inner.with_program(file, args);
        self
    }

    /// What standard output captured.
    pub fn captured(&self) -> &Output {
        &self.out
    }

    /// What standard error captured.
    pub fn captured_err(&self) -> &Output {
        &self.err
    }

    /// The real host, if `cap` is allowed.
    fn with(&mut self, cap: Cap) -> io::Result<&mut StdHost> {
        match self.allowed.has(cap) {
            true => Ok(&mut self.inner),
            false => Err(unsupported(&format!("this host does not offer `{cap}`"))),
        }
    }
}

impl Host for RestrictedHost {
    fn capabilities(&self) -> Caps {
        // `StdHost` has no JavaScript, and this host is not shared.
        self.allowed.minus(Caps::of(&[Cap::Js, Cap::Task]))
    }

    fn write_stdout(&mut self, s: &str) -> io::Result<()> {
        match self.out.takes(s) {
            true => self.inner.write_stdout(s),
            false => Ok(()),
        }
    }

    fn write_stderr(&mut self, s: &str) -> io::Result<()> {
        match self.err.takes(s) {
            true => self.inner.write_stderr(s),
            false => Ok(()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        match self.allowed.has(Cap::Stdin) {
            true => self.inner.read_line(),
            false => Ok(None),
        }
    }

    fn read_file(&mut self, path: &str) -> io::Result<String> {
        self.with(Cap::Fs)?.read_file(path)
    }

    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()> {
        self.with(Cap::Fs)?.write_file(path, content)
    }

    fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut> {
        self.with(Cap::Fs)?.fs(op)
    }

    fn net(&mut self, op: NetOp<'_>) -> io::Result<NetOut> {
        self.with(Cap::Net)?.net(op)
    }

    fn js(&mut self, op: JsOp<'_>) -> io::Result<String> {
        self.with(Cap::Js)?.js(op)
    }

    fn env(&self, name: &str) -> Option<String> {
        self.allowed.has(Cap::Env).then(|| self.inner.env(name))?
    }

    fn vars(&self) -> Vec<(String, String)> {
        match self.allowed.has(Cap::Env) {
            true => self.inner.vars(),
            false => Vec::new(),
        }
    }

    fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()> {
        self.with(Cap::Env)?.set_env(name, value)
    }

    fn main_file(&self) -> Option<String> {
        self.allowed.has(Cap::Env).then(|| self.inner.main_file())?
    }

    fn args(&self) -> Vec<String> {
        match self.allowed.has(Cap::Env) {
            true => self.inner.args(),
            false => Vec::new(),
        }
    }

    fn pid(&self) -> i64 {
        match self.allowed.has(Cap::Env) {
            true => self.inner.pid(),
            false => 0,
        }
    }

    fn cwd(&self) -> io::Result<String> {
        match self.allowed.has(Cap::Env) {
            true => self.inner.cwd(),
            false => Err(unsupported("this host does not offer `env`")),
        }
    }

    fn is_terminal(&self, stream: Stream) -> bool {
        // Captured or dropped output is no terminal, whatever the process has.
        let ours = stream == Stream::Input || self.out == Output::Inherit;
        ours && self.allowed.has(Cap::Tty) && self.inner.is_terminal(stream)
    }

    fn size(&self) -> Option<(u16, u16)> {
        let ours = self.out == Output::Inherit && self.allowed.has(Cap::Tty);
        ours.then(|| self.inner.size())?
    }

    fn is_raw(&self) -> bool {
        self.inner.is_raw()
    }

    fn enter_raw(&mut self) -> io::Result<()> {
        self.with(Cap::Tty)?.enter_raw()
    }

    fn leave_raw(&mut self) -> io::Result<()> {
        self.inner.leave_raw()
    }

    fn read_key(&mut self) -> io::Result<Option<String>> {
        self.with(Cap::Tty)?.read_key()
    }

    fn sleep(&mut self, seconds: f64) {
        if self.allowed.has(Cap::Time) {
            self.inner.sleep(seconds);
        }
    }

    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event> {
        match (self.allowed.has(Cap::Time), timeout) {
            // Never a wait the application did not allow.
            (false, Some(t)) if t > 0.0 => {
                Err(unsupported("this host does not offer `time`: no waiting"))
            }
            _ => self.inner.next_event(timeout),
        }
    }

    fn run_command(
        &mut self,
        cmds: &[Vec<String>],
        opts: &process::Options<'_>,
    ) -> io::Result<process::Output> {
        self.with(Cap::Proc)?.run_command(cmds, opts)
    }

    fn start_command(&mut self, cmds: &[Vec<String>]) -> io::Result<i64> {
        self.with(Cap::Proc)?.start_command(cmds)
    }

    fn poll_command(&mut self, id: i64) -> io::Result<process::Snapshot> {
        self.with(Cap::Proc)?.poll_command(id)
    }

    fn wait_command(&mut self, id: i64) -> io::Result<process::Output> {
        self.with(Cap::Proc)?.wait_command(id)
    }

    fn end_command(&mut self, id: i64) -> io::Result<()> {
        self.with(Cap::Proc)?.end_command(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_offered() {
        let mut h = RestrictedHost::new();
        assert!(h.capabilities().is_empty());
        assert!(h.read_file("Cargo.toml").is_err());
        assert!(h.fs(FsOp::TempDir).is_err());
        assert!(
            h.run_command(&[vec!["ls".into()]], &Default::default())
                .is_err()
        );
        assert!(h.next_event(Some(1000.0)).is_err());
        assert_eq!(h.read_line().unwrap(), None);
        assert_eq!((h.env("PATH"), h.pid(), h.args()), (None, 0, vec![]));
        assert!(h.share().is_none());
        h.sleep(1000.0);
        h.write_stdout("dropped").unwrap();
        assert_eq!(h.captured().text(), "");
    }

    #[test]
    fn never_tasks_or_javascript() {
        let h = Cap::ALL
            .iter()
            .fold(RestrictedHost::new(), |h, c| h.allow(*c));
        assert_eq!(Caps::ALL.minus(h.capabilities()).to_string(), "task, js");
    }

    #[cfg(feature = "fs")]
    #[test]
    fn what_is_allowed_works() {
        let mut h = RestrictedHost::new().allow(Cap::Fs);
        assert!(h.read_file("Cargo.toml").unwrap().contains("valo-vm"));
    }

    #[test]
    fn capture_stops_at_the_limit() {
        let mut h = RestrictedHost::new().stdout(Output::capture(5));
        h.write_stdout("abc").unwrap();
        h.write_stdout("dé").unwrap();
        // `é` takes two bytes: five in all do not hold it... but `d` fits.
        assert_eq!(h.captured().text(), "abcd");
        h.write_stdout("x").unwrap();
        assert_eq!(h.captured().text(), "abcd");
        assert!(matches!(h.captured(), Output::Capture { cut: true, .. }));
    }
}
