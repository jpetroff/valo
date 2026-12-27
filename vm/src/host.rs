//! # The host interface (`host.rs`)
//!
//! **What this file is:** the single door between a running valo program and
//! the outside world. The VM never prints, reads files or runs processes
//! itself; it asks a `Host` to do it. Swapping the host changes what effects
//! *mean*: the real process streams (`StdHost`), an in-memory recorder for
//! tests (`TestHost`) and, later, `--dry-run` / `--record` / `--replay`
//! handlers (the feasibility report's "effects through one door").
//!
//! **Pipeline position:** passed to `Vm::new` by the CLI
//! (`compiler/src/main.rs`) or by tests.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *The host*).
//!
//! ## Where to change things
//!
//! | I want to…                              | Look at                                          |
//! |-----------------------------------------|--------------------------------------------------|
//! | add a new effect (processes, clock…)    | add a method to `trait Host`, implement it for `StdHost`, `TestHost` and `DapHost` (`tooling/dap/src/host.rs`) |
//! | capture output differently in tests     | `TestHost`                                       |
//! | change keys, raw mode, reading stdin    | `tty.rs`                                         |
//! | change waiting for keys, tasks, time    | `next_event` here, `event.rs` (10.1)             |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `trait` — an interface; `impl Host for StdHost` implements it (*Traits, impl and derive*).
//! - `&mut dyn Host` in `vm.rs` — "some value implementing Host", chosen at runtime.
//! - `io::Result<()>` — success with no value, or an I/O error (*Option and Result*).

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{self, BufWriter, IsTerminal, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::capability::{Cap, Caps};
use crate::event::{Event, Notifier, SCRIPT_EPOCH, Script};
use crate::files::{self, FsOp, FsOut, Info};
use crate::net::{self, NetOp, NetOut};
use crate::{process, tty};

/// One operation of the std module `js` (11.6). A path is a chain of
/// property names from `globalThis`, separated by dots: `document.title`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsOp<'a> {
    /// The value at a path.
    Get(&'a str),
    /// Set the value at a path to a JSON text.
    Set(&'a str, &'a str),
    /// Call the function at a path (its object is `this`) with a JSON array
    /// of arguments.
    Call(&'a str, &'a str),
    /// Run code (indirect `eval`): the value of its last expression.
    Eval(&'a str),
}

/// Side effects the VM may perform.
pub trait Host {
    /// What this host offers (12.8): the program gets a capability only if
    /// the host names it here. Nothing by default, so that a new host never
    /// allows an effect by accident. Offering one does not promise that it
    /// succeeds: `tty` without a terminal is an err the program can handle.
    fn capabilities(&self) -> Caps {
        Caps::NONE
    }
    /// Write text to standard output.
    fn write_stdout(&mut self, s: &str) -> io::Result<()>;
    /// Write text to standard error (diagnostic output such as `--trace-exec`).
    fn write_stderr(&mut self, s: &str) -> io::Result<()>;
    /// Read one line of standard input without its line ending (`\n` or
    /// `\r\n`); `None` at end of input (M7). Buffered output is flushed
    /// first, so a prompt printed before the read is visible.
    fn read_line(&mut self) -> io::Result<Option<String>>;
    /// The whole content of a UTF-8 text file (M7).
    fn read_file(&mut self, path: &str) -> io::Result<String>;
    /// Create or replace a file with `content` (M7).
    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()>;
    /// The environment variable `name` (S35).
    fn env(&self, _name: &str) -> Option<String> {
        None
    }
    /// Every environment variable, in any order (`env::vars` sorts them,
    /// 11.1).
    fn vars(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Set (`Some`) or remove (`None`) an environment variable for the
    /// program and the commands it runs (`env::set`, 11.1).
    fn set_env(&mut self, _name: &str, _value: Option<&str>) -> io::Result<()> {
        Err(unsupported("this host cannot change the environment"))
    }
    /// The file the program runs, as it was named to `valo FILE` (11.1);
    /// `None` when the host runs no file.
    fn main_file(&self) -> Option<String> {
        None
    }
    /// The program's arguments: what follows the file (`env::args`, 11.1).
    fn args(&self) -> Vec<String> {
        Vec::new()
    }
    /// The id of the process the program runs in; 0 where there is none
    /// (`env::pid`, 11.1).
    fn pid(&self) -> i64 {
        0
    }
    /// The working directory (`env::cwd`, 11.1).
    fn cwd(&self) -> io::Result<String> {
        Err(unsupported("this host has no working directory"))
    }
    /// A file operation of the std module `fs` beyond `read`/`write`
    /// (11.2, `files.rs`).
    fn fs(&mut self, _op: FsOp<'_>) -> io::Result<FsOut> {
        Err(unsupported("this host has no file system"))
    }
    /// An operation of the std module `http`: servers and WebSockets (11.4,
    /// `net.rs`).
    fn net(&mut self, _op: NetOp<'_>) -> io::Result<NetOut> {
        Err(unsupported("this host has no network"))
    }
    /// An operation of the std module `js` (11.6): JavaScript, where the
    /// program runs in a browser or another JavaScript host. Values go
    /// both ways as JSON text; the result is `null` for `undefined`.
    fn js(&mut self, _op: JsOp<'_>) -> io::Result<String> {
        Err(unsupported(
            "there is no JavaScript here: `js` works in a browser",
        ))
    }
    /// A seed for the std module `random` (11.7): another in every run (and
    /// in every VM of a run, for tasks).
    fn seed(&self) -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static VMS: AtomicU64 = AtomicU64::new(0);
        let n = VMS.fetch_add(1, Ordering::Relaxed);
        self.now().to_bits()
            ^ (self.pid() as u64).rotate_left(32)
            ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }
    /// The operating system, as Rust names it in `std::env::consts::OS`
    /// (`env::platform`, 11.1).
    fn platform(&self) -> &'static str {
        // `consts::OS` is empty on WASI and on bare wasm.
        match std::env::consts::OS {
            "" if cfg!(target_os = "wasi") => "wasi",
            "" => "unknown",
            os => os,
        }
    }
    /// Whether a stream is a terminal (S35). Like the methods below, by
    /// default there is none.
    fn is_terminal(&self, _stream: Stream) -> bool {
        false
    }
    /// Columns and rows of the terminal.
    fn size(&self) -> Option<(u16, u16)> {
        None
    }
    /// Whether raw mode is on (`tty.rs`).
    fn is_raw(&self) -> bool {
        false
    }
    /// Switch raw mode on: keys arrive at once and are not echoed. An error
    /// if standard input is not a terminal.
    fn enter_raw(&mut self) -> io::Result<()> {
        Err(not_a_terminal())
    }
    /// Put the terminal back into its state before `enter_raw`.
    fn leave_raw(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// The name of the next key (`libs/README.md`), in raw mode; `None` at
    /// end of input. Buffered output is flushed first.
    fn read_key(&mut self) -> io::Result<Option<String>> {
        Ok(None)
    }
    /// Push buffered output out. The CLI calls it when the program ends,
    /// normally or with an error.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Seconds since 1970-01-01 UTC (`time::now`, 9.2).
    fn now(&self) -> f64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.map_or(0.0, |d| d.as_secs_f64())
    }

    /// Wait `seconds` (`time::sleep`, 9.2); output written so far goes out
    /// first.
    fn sleep(&mut self, seconds: f64) {
        let _ = self.flush();
        if seconds > 0.0 && seconds.is_finite() {
            std::thread::sleep(Duration::from_secs_f64(seconds.min(1e9)));
        }
    }

    /// Wait up to `timeout` seconds (`None`: no limit) for something to
    /// happen outside the program (10.1): a key (only in raw mode), a new
    /// window size, a task that ended. With a limit of 0, what is there
    /// already. Output written so far goes out first. This default knows
    /// only tasks and time.
    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event> {
        let _ = self.flush();
        let timeout = timeout.map(seconds);
        match self.notifier() {
            Some(n) => Ok(match n.wait(timeout) {
                Some(id) => Event::TaskDone(id),
                None if timeout.is_some() => Event::Timeout,
                None => Event::End,
            }),
            None => Ok(match timeout {
                Some(t) => {
                    std::thread::sleep(t);
                    Event::Timeout
                }
                None => Event::End,
            }),
        }
    }

    /// Where the task runtime reports tasks that end, so that `next_event`
    /// wakes for them (10.1). `None`: this host does not wait for tasks.
    fn notifier(&mut self) -> Option<Notifier> {
        None
    }

    /// Run a pipeline of programs to its end (`$(…)`, S37).
    fn run_command(
        &mut self,
        _cmds: &[Vec<String>],
        _opts: &process::Options<'_>,
    ) -> io::Result<process::Output> {
        Err(no_processes())
    }

    /// Start a pipeline in the background (`$&(…)`); its number.
    fn start_command(&mut self, _cmds: &[Vec<String>]) -> io::Result<i64> {
        Err(no_processes())
    }

    /// The state of background pipeline `id`, without waiting.
    fn poll_command(&mut self, _id: i64) -> io::Result<process::Snapshot> {
        Err(no_processes())
    }

    /// Wait for background pipeline `id` to end.
    fn wait_command(&mut self, _id: i64) -> io::Result<process::Output> {
        Err(no_processes())
    }

    /// End background pipeline `id`.
    fn end_command(&mut self, _id: i64) -> io::Result<()> {
        Err(no_processes())
    }

    /// Another handle to this host, for a task's VM on a worker thread
    /// (S37, 9.1): its output goes where this host's goes, in order, but it
    /// reads no input (only the main thread does). `None` if this host
    /// cannot be shared: then there are no tasks.
    fn share(&mut self) -> Option<Box<dyn Host + Send>> {
        None
    }
}

/// A wait of `s` seconds; negative and NaN are none, very long ones are
/// cut to 30 years.
pub fn seconds(s: f64) -> Duration {
    if s > 0.0 {
        Duration::from_secs_f64(s.min(1e9))
    } else {
        Duration::ZERO
    }
}

/// An effect this host does not have.
pub fn unsupported(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, what.to_string())
}

/// A host that runs no programs.
fn no_processes() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "this host runs no programs")
}

/// Why a task cannot read input (S37): only the main thread reads.
pub fn input_on_worker() -> io::Error {
    io::Error::other("only the main thread reads input, not a task")
}

/// The streams a program can ask about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Standard input.
    Input,
    /// Standard output.
    Output,
}

/// Why `enter_raw` fails.
fn not_a_terminal() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "standard input is not a terminal",
    )
}

/// The real process streams. Standard output is buffered (one system call
/// per few kilobytes instead of one per `print`), so it must be flushed:
/// before anything goes to stderr (keeps a terminal readable) and at exit.
/// Raw mode ends at the latest when the host is dropped, also by a panic.
///
/// Tasks (S37) get their own `StdHost` from `share`: all handles write into
/// one buffer behind a lock, so lines of different threads never mix and
/// keep their order. Only the main handle reads input, so a main thread
/// waiting for a key never holds the lock that tasks need for output.
#[derive(Debug)]
pub struct StdHost {
    // RUST: `BufWriter` collects writes in memory and passes them on in
    // large chunks. `Arc<Mutex<…>>` lets several threads use one of them,
    // one at a time.
    out: Arc<Mutex<BufWriter<io::Stdout>>>,
    /// Standard input, once the program reads it.
    input: Option<tty::Input>,
    /// A handle of a task: reads no input.
    worker: bool,
    /// Programs started in the background (`$&(…)`), shared by all handles;
    /// the main handle ends those still running when it is dropped.
    procs: process::Shared,
    /// Tasks that ended, for `next_event` (10.1).
    tasks: Notifier,
    /// The window size `next_event` saw last; `None` before its first call.
    seen_size: Option<Option<(u16, u16)>>,
    /// The input ended while reading keys.
    input_ended: bool,
    /// Signals restore the terminal from the first raw mode on.
    signals: bool,
    /// The file and arguments of `valo FILE` (11.1), shared with tasks.
    program: Arc<Invocation>,
    /// Environment variables the program set or removed (`env::set`,
    /// 11.1), shared with tasks; they go to every command it runs.
    overlay: Overlay,
    /// Open files (`fs::open`, 11.2), shared with tasks.
    files: files::Handles,
    /// HTTP servers (`http::listen`, 11.4), shared with tasks.
    servers: net::Servers,
}

/// The file a program runs and its arguments (11.1).
#[derive(Debug, Default)]
pub struct Invocation {
    /// The file as it was named (`None`: no file).
    pub file: Option<String>,
    /// The arguments after the file.
    pub args: Vec<String>,
}

/// Changes to the environment, one per name: `Some(value)` set, `None`
/// removed (11.1). The process's own environment never changes
/// (`std::env::set_var` is `unsafe`). A list, not a map: programs set few
/// variables, and a map type costs kilobytes of machine code.
type Overlay = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// How long `StdHost::next_event` waits before it looks at the window size
/// again (there is no signal handler for SIGWINCH).
const SIZE_CHECK: Duration = Duration::from_millis(100);

impl StdHost {
    /// Everything but JavaScript.
    pub const CAPABILITIES: Caps = Caps::ALL.minus(Caps::of(&[Cap::Js]));

    /// A host writing to this process's stdout/stderr.
    pub fn new() -> StdHost {
        StdHost {
            out: Arc::new(Mutex::new(BufWriter::new(io::stdout()))),
            input: None,
            worker: false,
            procs: process::Shared::default(),
            tasks: Notifier::default(),
            seen_size: None,
            input_ended: false,
            signals: false,
            program: Arc::default(),
            overlay: Overlay::default(),
            files: files::Handles::default(),
            servers: net::Servers::default(),
        }
    }

    /// This host running `file` with `args` (`env::script`, `env::args`,
    /// 11.1).
    pub fn with_program(mut self, file: impl Into<String>, args: Vec<String>) -> StdHost {
        self.program = Arc::new(Invocation {
            file: Some(file.into()),
            args,
        });
        self
    }

    /// This host in a program of its own (`valo`, `valo-vm`): if a signal such
    /// as SIGTERM ends it in raw mode, the terminal is restored first. Not for
    /// an application that embeds Valo: it changes how the process takes
    /// signals (`tty::restore_on_signals`).
    pub fn restoring_on_signals(mut self) -> StdHost {
        self.signals = true;
        self
    }

    /// The overlay, also after a thread panicked while holding it.
    fn overlay(&self) -> MutexGuard<'_, Vec<(String, Option<String>)>> {
        self.overlay.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `opts` with the overlay's variables in front of its own (11.1).
    fn command_options<'o>(&self, opts: &process::Options<'o>) -> process::Options<'o> {
        let mut env = Vec::new();
        let mut remove = opts.remove.clone();
        for (k, v) in self.overlay().iter() {
            match v {
                Some(v) => env.push((k.clone(), v.clone())),
                None => remove.push(k.clone()),
            }
        }
        // A variable the command is given wins over one the program removed.
        remove.retain(|k| !opts.env.iter().any(|(e, _)| e == k));
        env.extend(opts.env.iter().cloned());
        process::Options {
            timeout: opts.timeout,
            stdin: opts.stdin,
            env,
            remove,
            cwd: opts.cwd,
        }
    }

    /// The new window size, if it changed since the last call.
    fn size_changed(&mut self) -> Option<(u16, u16)> {
        let now = self.size();
        let before = self.seen_size.replace(now);
        match (before, now) {
            (Some(before), Some(now)) if before != Some(now) => Some(now),
            _ => None,
        }
    }

    /// Wait at most `slice` for a key or a task; `None` if neither came.
    #[cfg(all(unix, feature = "rustix"))]
    fn poll_slice(&mut self, slice: Duration, keys: bool) -> io::Result<Option<Event>> {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let timeout = Timespec::try_from(slice).unwrap_or_default();
        let (key_ready, task_ready) = {
            let wake = self.tasks.wake_fd()?;
            let mut fds = vec![PollFd::new(&wake, PollFlags::IN)];
            let input = self.input.as_ref().filter(|_| keys);
            if let Some(input) = input {
                fds.push(PollFd::from_borrowed_fd(input.fd(), PollFlags::IN));
            }
            match poll(&mut fds, Some(&timeout)) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => return Ok(None),
                Err(e) => return Err(e.into()),
            }
            let ready = |fd: &PollFd<'_>| !fd.revents().is_empty();
            (fds.get(1).is_some_and(ready), ready(&fds[0]))
        };
        if task_ready {
            self.tasks.drain();
        }
        if key_ready {
            return self.next_key().map(Some);
        }
        Ok(None)
    }

    #[cfg(not(all(unix, feature = "rustix")))]
    fn poll_slice(&mut self, slice: Duration, _keys: bool) -> io::Result<Option<Event>> {
        Ok(self.tasks.wait(Some(slice)).map(Event::TaskDone))
    }

    /// The next key as an event; the end of input is remembered.
    fn next_key(&mut self) -> io::Result<Event> {
        match self.input()?.read_key()? {
            Some(key) => Ok(Event::Key(key)),
            None => {
                self.input_ended = true;
                Ok(Event::InputEnd)
            }
        }
    }

    /// The output buffer. A thread that panicked while writing left it
    /// usable: take it anyway.
    fn out(&self) -> MutexGuard<'_, BufWriter<io::Stdout>> {
        self.out.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn input(&mut self) -> io::Result<&mut tty::Input> {
        if self.worker {
            return Err(input_on_worker());
        }
        let input = match self.input.take() {
            Some(input) => input,
            None => tty::Input::new()?,
        };
        Ok(self.input.insert(input))
    }
}

impl Drop for StdHost {
    fn drop(&mut self) {
        // Nobody is left to hear about an error.
        let _ = self.leave_raw();
        if !self.worker {
            process::shutdown(&self.procs);
        }
    }
}

impl Default for StdHost {
    fn default() -> StdHost {
        StdHost::new()
    }
}

impl Host for StdHost {
    fn capabilities(&self) -> Caps {
        StdHost::CAPABILITIES
    }

    fn write_stdout(&mut self, s: &str) -> io::Result<()> {
        // `write_all` returns `Err` if the pipe is closed, which the VM
        // reports as R0501.
        self.out().write_all(s.as_bytes())
    }

    fn write_stderr(&mut self, s: &str) -> io::Result<()> {
        // Held while writing stderr too, so stdout cannot slip in between.
        let mut out = self.out();
        out.flush()?;
        io::stderr().lock().write_all(s.as_bytes())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out().flush()
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.worker {
            return Err(input_on_worker());
        }
        // Flushed, and the lock let go, before the wait for input.
        self.out().flush()?;
        Ok(self.input()?.read_line()?.map(strip_line_ending))
    }

    fn read_file(&mut self, path: &str) -> io::Result<String> {
        std::fs::read_to_string(path)
    }

    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()> {
        std::fs::write(path, content)
    }

    fn env(&self, name: &str) -> Option<String> {
        if let Some((_, value)) = self.overlay().iter().find(|(k, _)| k == name) {
            return value.clone();
        }
        std::env::var_os(name).map(|v| v.to_string_lossy().into_owned())
    }

    fn vars(&self) -> Vec<(String, String)> {
        let lossy = |s: std::ffi::OsString| s.to_string_lossy().into_owned();
        let mut vars: Vec<(String, String)> = std::env::vars_os()
            .map(|(k, v)| (lossy(k), lossy(v)))
            .collect();
        for (k, v) in self.overlay().iter() {
            vars.retain(|(name, _)| name != k);
            if let Some(v) = v {
                vars.push((k.clone(), v.clone()));
            }
        }
        vars
    }

    fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()> {
        let mut overlay = self.overlay();
        overlay.retain(|(k, _)| k != name);
        overlay.push((name.to_string(), value.map(str::to_string)));
        Ok(())
    }

    fn main_file(&self) -> Option<String> {
        self.program.file.clone()
    }

    fn args(&self) -> Vec<String> {
        self.program.args.clone()
    }

    fn pid(&self) -> i64 {
        // WASI has no process ids (`std::process::id` panics there).
        #[cfg(not(target_family = "wasm"))]
        return i64::from(std::process::id());
        #[cfg(target_family = "wasm")]
        return 0;
    }

    fn cwd(&self) -> io::Result<String> {
        std::env::current_dir().map(|d| d.to_string_lossy().into_owned())
    }

    fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut> {
        files::run(op, &self.files)
    }

    fn net(&mut self, op: NetOp<'_>) -> io::Result<NetOut> {
        // What was printed shows before the program waits for a request.
        if matches!(op, NetOp::Next { .. }) {
            self.out().flush()?;
        }
        net::run(op, &self.servers)
    }

    fn is_terminal(&self, stream: Stream) -> bool {
        match stream {
            Stream::Input => io::stdin().is_terminal(),
            Stream::Output => io::stdout().is_terminal(),
        }
    }

    fn size(&self) -> Option<(u16, u16)> {
        tty::size()
    }

    fn is_raw(&self) -> bool {
        self.input.as_ref().is_some_and(tty::Input::is_raw)
    }

    fn enter_raw(&mut self) -> io::Result<()> {
        if !cfg!(feature = "tty") || !self.is_terminal(Stream::Input) {
            return Err(not_a_terminal());
        }
        if self.signals {
            tty::restore_on_signals();
        }
        self.input()?.enter_raw()
    }

    fn leave_raw(&mut self) -> io::Result<()> {
        if !self.is_raw() {
            return Ok(());
        }
        // The terminal is restored even if nothing can be written.
        let shown = match self.is_terminal(Stream::Output) {
            true => self.out().write_all(tty::RESET.as_bytes()),
            false => Ok(()),
        };
        let flushed = self.out().flush();
        self.input()?.leave_raw()?;
        shown.and(flushed)
    }

    fn read_key(&mut self) -> io::Result<Option<String>> {
        if self.worker {
            return Err(input_on_worker());
        }
        self.out().flush()?;
        self.input()?.read_key()
    }

    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event> {
        self.out().flush()?;
        let deadline = timeout.map(|t| Instant::now() + seconds(t));
        let keys = !self.worker && self.is_raw();
        if self.seen_size.is_none() {
            self.seen_size = Some(self.size());
        }
        loop {
            if let Some(id) = self.tasks.take() {
                return Ok(Event::TaskDone(id));
            }
            if keys && self.input_ended {
                return Ok(Event::InputEnd);
            }
            if let Some((columns, rows)) = self.size_changed() {
                return Ok(Event::Resize(columns, rows));
            }
            if keys && self.input.as_ref().is_some_and(tty::Input::buffered) {
                return self.next_key();
            }
            let left = deadline.map(|d| d.saturating_duration_since(Instant::now()));
            match left {
                Some(left) if left.is_zero() && !keys => return Ok(Event::Timeout),
                None if !keys && self.tasks.running() == 0 => return Ok(Event::End),
                _ => {}
            }
            let slice = left.map_or(SIZE_CHECK, |l| l.min(SIZE_CHECK));
            if let Some(event) = self.poll_slice(slice, keys)? {
                return Ok(event);
            }
            // Only now: a key that is there comes also with no time left.
            if left.is_some_and(|l| l.is_zero()) {
                return Ok(Event::Timeout);
            }
        }
    }

    fn notifier(&mut self) -> Option<Notifier> {
        Some(self.tasks.clone())
    }

    fn run_command(
        &mut self,
        cmds: &[Vec<String>],
        opts: &process::Options<'_>,
    ) -> io::Result<process::Output> {
        // What the program printed so far comes before what the command does.
        self.out().flush()?;
        process::run(cmds, &self.command_options(opts))
    }

    fn start_command(&mut self, cmds: &[Vec<String>]) -> io::Result<i64> {
        self.out().flush()?;
        let opts = self.command_options(&process::Options::default());
        process::start(&self.procs, cmds, &opts)
    }

    fn poll_command(&mut self, id: i64) -> io::Result<process::Snapshot> {
        process::poll(&self.procs, id)
    }

    fn wait_command(&mut self, id: i64) -> io::Result<process::Output> {
        process::wait(&self.procs, id)
    }

    fn end_command(&mut self, id: i64) -> io::Result<()> {
        process::terminate(&self.procs, id)
    }

    fn share(&mut self) -> Option<Box<dyn Host + Send>> {
        Some(Box::new(StdHost {
            out: Arc::clone(&self.out),
            input: None,
            worker: true,
            procs: Arc::clone(&self.procs),
            tasks: Notifier::default(),
            seen_size: None,
            input_ended: false,
            signals: false,
            program: Arc::clone(&self.program),
            overlay: Arc::clone(&self.overlay),
            files: Arc::clone(&self.files),
            servers: Arc::clone(&self.servers),
        }))
    }
}

/// `line` without a trailing `\n` or `\r\n`.
pub fn strip_line_ending(mut line: String) -> String {
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    line
}

/// Captures output in memory and serves scripted input and an in-memory
/// file system; used by tests.
#[derive(Debug, Default)]
pub struct TestHost {
    /// Everything written to stdout.
    pub stdout: String,
    /// Everything written to stderr.
    pub stderr: String,
    /// Lines `read_line` returns, front first.
    pub stdin: VecDeque<String>,
    /// Files by path.
    pub files: HashMap<String, String>,
    /// Environment variables.
    pub env: HashMap<String, String>,
    /// The file and arguments of the program (11.1).
    pub program: Invocation,
    /// The working directory (`None`: there is none).
    pub cwd: Option<String>,
    /// Folders, for `fs` operations (11.2): a path in `files` is a file, one
    /// here a folder. Folders above a file need not be listed.
    pub dirs: HashSet<String>,
    /// The size of the terminal; `None`: both streams are none.
    pub size: Option<(u16, u16)>,
    /// Names of the keys `read_key` returns, front first.
    pub keys: VecDeque<String>,
    /// Whether raw mode is on.
    pub raw: bool,
    /// How often raw mode was switched on.
    pub entered: usize,
    /// Timed events and the virtual clock (10.1): `now`, `sleep` and
    /// `next_event` use it; `read_key` takes its keys after `keys`.
    pub script: Script,
    /// Tasks that ended (no task runs on a `TestHost` itself; see
    /// `ScriptHost`).
    pub tasks: Notifier,
    /// A network played from `script` (11.5); `None`: no network.
    pub net: Option<net::Fake>,
}

impl TestHost {
    /// `op` on the scripted network: the result, and a line for the output.
    fn fake_net(&mut self, op: NetOp<'_>) -> io::Result<(NetOut, Option<String>)> {
        match &mut self.net {
            Some(fake) => fake.run(op, &mut self.script),
            None => Err(unsupported("this host has no network")),
        }
    }
}

impl TestHost {
    /// A host whose standard input is `text`, split into lines.
    pub fn with_stdin(text: &str) -> TestHost {
        TestHost {
            stdin: text.lines().map(str::to_string).collect(),
            ..TestHost::default()
        }
    }

    /// A host with a terminal of 80 columns and 24 rows, where these keys
    /// (names separated by spaces) are pressed.
    pub fn with_keys(keys: &str) -> TestHost {
        TestHost {
            size: Some((80, 24)),
            keys: keys.split_whitespace().map(str::to_string).collect(),
            ..TestHost::default()
        }
    }
}

impl Host for TestHost {
    /// No commands, tasks or JavaScript; a network if `net` plays one.
    fn capabilities(&self) -> Caps {
        let never = Caps::of(&[Cap::Proc, Cap::Task, Cap::Js]);
        let net = Caps::of(&[Cap::Net]);
        match self.net {
            Some(_) => Caps::ALL.minus(never),
            None => Caps::ALL.minus(never.or(net)),
        }
    }

    fn write_stdout(&mut self, s: &str) -> io::Result<()> {
        self.stdout.push_str(s);
        Ok(())
    }

    fn write_stderr(&mut self, s: &str) -> io::Result<()> {
        self.stderr.push_str(s);
        Ok(())
    }

    fn read_line(&mut self) -> io::Result<Option<String>> {
        Ok(self.stdin.pop_front())
    }

    fn read_file(&mut self, path: &str) -> io::Result<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No such file or directory"))
    }

    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()> {
        self.files.insert(path.to_string(), content.to_string());
        Ok(())
    }

    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }

    fn vars(&self) -> Vec<(String, String)> {
        self.env.clone().into_iter().collect()
    }

    fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()> {
        match value {
            Some(v) => self.env.insert(name.to_string(), v.to_string()),
            None => self.env.remove(name),
        };
        Ok(())
    }

    fn main_file(&self) -> Option<String> {
        self.program.file.clone()
    }

    fn args(&self) -> Vec<String> {
        self.program.args.clone()
    }

    fn cwd(&self) -> io::Result<String> {
        self.cwd
            .clone()
            .ok_or_else(|| unsupported("this host has no working directory"))
    }

    /// An in-memory file system: files and folders, no handles, links or
    /// permissions.
    fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut> {
        let missing = || io::Error::new(io::ErrorKind::NotFound, "No such file or directory");
        let is_dir = |h: &TestHost, p: &str| {
            h.dirs.contains(p) || h.files.keys().any(|f| f.starts_with(&format!("{p}/")))
        };
        Ok(match op {
            FsOp::Exists(p) => FsOut::Bool(self.files.contains_key(p) || is_dir(self, p)),
            FsOp::Stat(p) => {
                let (kind, size) = match self.files.get(p) {
                    Some(text) => ("file", text.len()),
                    None if is_dir(self, p) => ("dir", 0),
                    None => return Err(missing()),
                };
                FsOut::Info(Info {
                    kind,
                    size: i64::try_from(size).unwrap_or(i64::MAX),
                    modified: 0.0,
                    mode: 0o644,
                    readonly: false,
                })
            }
            FsOp::List { dir, recursive } => {
                if !is_dir(self, dir) {
                    return Err(missing());
                }
                let prefix = format!("{dir}/");
                let mut names: Vec<String> = (self.files.keys())
                    .chain(self.dirs.iter())
                    .filter_map(|p| p.strip_prefix(&prefix))
                    .filter(|rest| recursive || !rest.contains('/'))
                    .map(str::to_string)
                    .collect();
                names.sort_unstable();
                names.dedup();
                FsOut::Names(names)
            }
            FsOp::Append { path, text } => {
                self.files
                    .entry(path.to_string())
                    .or_default()
                    .push_str(text);
                FsOut::Done
            }
            FsOp::Touch(path) => {
                self.files.entry(path.to_string()).or_default();
                FsOut::Done
            }
            FsOp::Mkdir { path, .. } => {
                self.dirs.insert(path.to_string());
                FsOut::Done
            }
            FsOp::Remove { path, .. } => {
                if self.files.remove(path).is_none() && !self.dirs.remove(path) {
                    return Err(missing());
                }
                FsOut::Done
            }
            FsOp::Rename { from, to } | FsOp::Copy { from, to } => {
                let text = self.files.get(from).cloned().ok_or_else(missing)?;
                if matches!(op, FsOp::Rename { .. }) {
                    self.files.remove(from);
                }
                self.files.insert(to.to_string(), text);
                FsOut::Done
            }
            _ => return Err(unsupported("the test host has no such file operation")),
        })
    }

    fn is_terminal(&self, _stream: Stream) -> bool {
        self.size.is_some()
    }

    fn size(&self) -> Option<(u16, u16)> {
        self.size
    }

    fn is_raw(&self) -> bool {
        self.raw
    }

    fn enter_raw(&mut self) -> io::Result<()> {
        if self.size.is_none() {
            return Err(not_a_terminal());
        }
        self.raw = true;
        self.entered += 1;
        Ok(())
    }

    fn leave_raw(&mut self) -> io::Result<()> {
        self.raw = false;
        Ok(())
    }

    fn read_key(&mut self) -> io::Result<Option<String>> {
        Ok(self.keys.pop_front().or_else(|| self.script.read_key()))
    }

    fn now(&self) -> f64 {
        SCRIPT_EPOCH + self.script.clock
    }

    fn sleep(&mut self, seconds: f64) {
        self.script.sleep(seconds);
    }

    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event> {
        if self.raw {
            if let Some(key) = self.keys.pop_front() {
                return Ok(Event::Key(key));
            }
        }
        let event = self.script.next_event(timeout, self.raw, &self.tasks);
        if let Event::Resize(columns, rows) = event {
            self.size = Some((columns, rows));
        }
        Ok(event)
    }

    fn notifier(&mut self) -> Option<Notifier> {
        Some(self.tasks.clone())
    }

    fn net(&mut self, op: NetOp<'_>) -> io::Result<NetOut> {
        let (out, line) = self.fake_net(op)?;
        self.stdout.push_str(line.as_deref().unwrap_or(""));
        Ok(out)
    }

    /// The same numbers in every run (11.7).
    fn seed(&self) -> u64 {
        0x5eed
    }
}

/// The real output with scripted keys, window size and time
/// (`valo --events FILE`, 10.1): for golden tests of programs that wait.
/// Writing, files, the environment, commands and tasks go to a `StdHost`;
/// the terminal (80 × 24 until a `resize`), keys, `time::now`,
/// `time::sleep` and `next_event` to a `TestHost` with the script. Tasks run
/// in real time, but take no virtual time (`event.rs`).
#[derive(Debug)]
pub struct ScriptHost {
    out: StdHost,
    input: TestHost,
}

impl ScriptHost {
    /// This host running `file` with `args` (11.1).
    pub fn with_program(mut self, file: impl Into<String>, args: Vec<String>) -> ScriptHost {
        self.out = self.out.with_program(file, args);
        self
    }

    /// A host playing `script`.
    pub fn new(script: Script) -> ScriptHost {
        let input = TestHost {
            size: Some((80, 24)),
            script,
            net: Some(net::Fake::default()),
            ..TestHost::default()
        };
        ScriptHost {
            out: StdHost::new(),
            input,
        }
    }
}

impl Host for ScriptHost {
    fn capabilities(&self) -> Caps {
        self.out.capabilities()
    }
    fn write_stdout(&mut self, s: &str) -> io::Result<()> {
        self.out.write_stdout(s)
    }
    fn write_stderr(&mut self, s: &str) -> io::Result<()> {
        self.out.write_stderr(s)
    }
    fn read_line(&mut self) -> io::Result<Option<String>> {
        self.out.read_line()
    }
    fn read_file(&mut self, path: &str) -> io::Result<String> {
        self.out.read_file(path)
    }
    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()> {
        self.out.write_file(path, content)
    }
    fn env(&self, name: &str) -> Option<String> {
        self.out.env(name)
    }
    fn vars(&self) -> Vec<(String, String)> {
        self.out.vars()
    }
    fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()> {
        self.out.set_env(name, value)
    }
    fn main_file(&self) -> Option<String> {
        self.out.main_file()
    }
    fn args(&self) -> Vec<String> {
        self.out.args()
    }
    fn pid(&self) -> i64 {
        self.out.pid()
    }
    fn cwd(&self) -> io::Result<String> {
        self.out.cwd()
    }
    fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut> {
        self.out.fs(op)
    }
    fn net(&mut self, op: NetOp<'_>) -> io::Result<NetOut> {
        let (out, line) = self.input.fake_net(op)?;
        if let Some(line) = line {
            self.out.write_stdout(&line)?;
        }
        Ok(out)
    }
    fn is_terminal(&self, stream: Stream) -> bool {
        self.input.is_terminal(stream)
    }
    fn size(&self) -> Option<(u16, u16)> {
        self.input.size()
    }
    fn is_raw(&self) -> bool {
        self.input.is_raw()
    }
    fn enter_raw(&mut self) -> io::Result<()> {
        self.input.enter_raw()
    }
    fn leave_raw(&mut self) -> io::Result<()> {
        self.input.leave_raw()
    }
    fn read_key(&mut self) -> io::Result<Option<String>> {
        self.out.flush()?;
        self.input.read_key()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
    fn now(&self) -> f64 {
        self.input.now()
    }
    fn sleep(&mut self, seconds: f64) {
        let _ = self.out.flush();
        self.input.sleep(seconds);
    }
    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event> {
        self.out.flush()?;
        self.input.next_event(timeout)
    }
    fn seed(&self) -> u64 {
        self.input.seed()
    }
    fn notifier(&mut self) -> Option<Notifier> {
        self.input.notifier()
    }
    fn run_command(
        &mut self,
        cmds: &[Vec<String>],
        opts: &process::Options<'_>,
    ) -> io::Result<process::Output> {
        self.out.run_command(cmds, opts)
    }
    fn start_command(&mut self, cmds: &[Vec<String>]) -> io::Result<i64> {
        self.out.start_command(cmds)
    }
    fn poll_command(&mut self, id: i64) -> io::Result<process::Snapshot> {
        self.out.poll_command(id)
    }
    fn wait_command(&mut self, id: i64) -> io::Result<process::Output> {
        self.out.wait_command(id)
    }
    fn end_command(&mut self, id: i64) -> io::Result<()> {
        self.out.end_command(id)
    }
    fn share(&mut self) -> Option<Box<dyn Host + Send>> {
        self.out.share()
    }
}
