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

use std::collections::{HashMap, VecDeque};
use std::io::{self, BufWriter, IsTerminal, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::event::{Event, Notifier, SCRIPT_EPOCH, Script};
use crate::{process, tty};

/// Side effects the VM may perform.
pub trait Host {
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
    /// window size, a task that ended. Output written so far goes out first.
    /// This default knows only tasks and time.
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
}

/// How long `StdHost::next_event` waits before it looks at the window size
/// again (there is no signal handler for SIGWINCH).
const SIZE_CHECK: Duration = Duration::from_millis(100);

impl StdHost {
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
    #[cfg(unix)]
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

    #[cfg(not(unix))]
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

/// Shows the cursor and ends colours, whatever the program printed in raw
/// mode.
const RESET: &str = "\x1b[?25h\x1b[0m";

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
        std::env::var_os(name).map(|v| v.to_string_lossy().into_owned())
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
        if !self.is_terminal(Stream::Input) {
            return Err(not_a_terminal());
        }
        self.input()?.enter_raw()
    }

    fn leave_raw(&mut self) -> io::Result<()> {
        if !self.is_raw() {
            return Ok(());
        }
        // The terminal is restored even if nothing can be written.
        let shown = match self.is_terminal(Stream::Output) {
            true => self.out().write_all(RESET.as_bytes()),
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
                Some(left) if left.is_zero() => return Ok(Event::Timeout),
                None if !keys && self.tasks.running() == 0 => return Ok(Event::End),
                _ => {}
            }
            let slice = left.map_or(SIZE_CHECK, |l| l.min(SIZE_CHECK));
            if let Some(event) = self.poll_slice(slice, keys)? {
                return Ok(event);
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
        process::run(cmds, opts)
    }

    fn start_command(&mut self, cmds: &[Vec<String>]) -> io::Result<i64> {
        self.out().flush()?;
        Ok(process::start(&self.procs, cmds))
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
}

/// The real output with scripted keys, window size and time
/// (`valo run --events FILE`, 10.1): for golden tests of programs that wait.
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
    /// A host playing `script`.
    pub fn new(script: Script) -> ScriptHost {
        let input = TestHost {
            size: Some((80, 24)),
            script,
            ..TestHost::default()
        };
        ScriptHost {
            out: StdHost::new(),
            input,
        }
    }
}

impl Host for ScriptHost {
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
