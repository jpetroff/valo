//! # Processes (`process.rs`, S37, 9.3–9.4)
//! **What this file is:** how `StdHost` runs the commands of `$(…)` and
//! `$&(…)`. A command is a pipeline of one or more programs with their
//! arguments; no shell is involved (S23). Each program's standard error and
//! the last one's standard output are read by threads of their own into
//! buffers, so a full pipe never blocks a program.
//!
//! - `run` (`$(…)`): start, feed `stdin`, wait (with a time limit), collect.
//! - `Table` (`$&(…)`): pipelines in the background, by number. `poll` looks
//!   without waiting, `wait` waits, `terminate` ends one (SIGTERM, then
//!   SIGKILL after a second), `shutdown` ends all at the end of the program.
//!
//! The code of a pipeline is that of its last program that failed (bash
//! `pipefail`); a program ended by signal `n` has code `128 + n`; a program
//! that cannot start gives an error from `run`, and code 127 in the
//! background (as a shell reports it).

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How `run` runs a command.
#[derive(Debug, Default)]
pub struct Options<'a> {
    /// Stop it after this long (`None`: no limit).
    pub timeout: Option<Duration>,
    /// Text for the first program's standard input (`None`: nothing).
    pub stdin: Option<&'a str>,
    /// Extra environment variables.
    pub env: Vec<(String, String)>,
    /// Environment variables the programs do not get (`env::set(n, none)`,
    /// 11.1).
    pub remove: Vec<String>,
    /// Working directory (`None`: the program's).
    pub cwd: Option<&'a str>,
}

/// How a pipeline ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// Exit code (pipefail).
    pub code: i64,
    /// Standard output of the last program.
    pub stdout: String,
    /// Standard error of all programs.
    pub stderr: String,
    /// Seconds from start to end.
    pub duration: f64,
}

/// A background pipeline at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Process id of the last program (0 if it could not start).
    pub pid: i64,
    /// Standard output so far.
    pub stdout: String,
    /// Standard error so far.
    pub stderr: String,
    /// Whether a program of it still runs.
    pub running: bool,
    /// Exit code once it ended.
    pub code: Option<i64>,
}

/// A lock that a thread which panicked while holding it left usable.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A started pipeline.
struct Pipeline {
    children: Vec<Child>,
    /// Exit codes of the children that ended.
    codes: Vec<Option<i64>>,
    out: Arc<Mutex<Vec<u8>>>,
    err: Arc<Mutex<Vec<u8>>>,
    readers: Vec<JoinHandle<()>>,
    started: Instant,
    /// Seconds it took, once ended.
    duration: Option<f64>,
}

/// A thread that copies `from` into `to` until the end.
fn reader(mut from: impl Read + Send + 'static, to: Arc<Mutex<Vec<u8>>>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = from.read(&mut buf) {
            if n == 0 {
                break;
            }
            lock(&to).extend_from_slice(&buf[..n]);
        }
    })
}

/// The exit code of a status: a signal `n` gives `128 + n`.
fn code_of(status: ExitStatus) -> i64 {
    if let Some(c) = status.code() {
        return c.into();
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return 128 + i64::from(sig);
        }
    }
    -1
}

/// Why `argv` could not start.
fn cannot_run(argv: &[String], e: &io::Error) -> io::Error {
    let name = argv.first().map_or("", String::as_str);
    let why = match e.kind() {
        io::ErrorKind::NotFound => "no such program".to_string(),
        io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        _ => e.to_string(),
    };
    // `Other`: the message says it all (callers may word known kinds).
    io::Error::other(format!("cannot run `{name}`: {why}"))
}

impl Pipeline {
    /// Start every program of `cmds`, each reading the previous one's output.
    fn start(cmds: &[Vec<String>], opts: &Options<'_>) -> io::Result<Pipeline> {
        let out = Arc::new(Mutex::new(Vec::new()));
        let err = Arc::new(Mutex::new(Vec::new()));
        let mut p = Pipeline {
            children: Vec::new(),
            codes: Vec::new(),
            out: Arc::clone(&out),
            err: Arc::clone(&err),
            readers: Vec::new(),
            started: Instant::now(),
            duration: None,
        };
        let mut previous: Option<std::process::ChildStdout> = None;
        for (i, argv) in cmds.iter().enumerate() {
            let Some((program, args)) = argv.split_first() else {
                p.kill_all();
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "an empty command",
                ));
            };
            let mut c = Command::new(program);
            for name in &opts.remove {
                c.env_remove(name);
            }
            c.args(args).envs(opts.env.iter().map(|(k, v)| (k, v)));
            if let Some(dir) = opts.cwd {
                c.current_dir(dir);
            }
            c.stdin(match previous.take() {
                Some(o) => Stdio::from(o),
                None if i == 0 && opts.stdin.is_some() => Stdio::piped(),
                None => Stdio::null(),
            });
            c.stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = match c.spawn() {
                Ok(child) => child,
                Err(e) => {
                    p.kill_all();
                    return Err(cannot_run(argv, &e));
                }
            };
            if let Some(e) = child.stderr.take() {
                p.readers.push(reader(e, Arc::clone(&err)));
            }
            if i + 1 < cmds.len() {
                previous = child.stdout.take();
            } else if let Some(o) = child.stdout.take() {
                p.readers.push(reader(o, Arc::clone(&out)));
            }
            if let (0, Some(text), Some(mut input)) = (i, opts.stdin, child.stdin.take()) {
                let text = text.to_string();
                // A program that does not read its input closes the pipe:
                // the write error is not the program's error.
                std::thread::spawn(move || {
                    let _ = input.write_all(text.as_bytes());
                });
            }
            p.children.push(child);
            p.codes.push(None);
        }
        Ok(p)
    }

    /// Ask every child that ended for its code; whether all have ended.
    fn check(&mut self) -> bool {
        for (child, code) in self.children.iter_mut().zip(self.codes.iter_mut()) {
            if code.is_none() {
                if let Ok(Some(status)) = child.try_wait() {
                    *code = Some(code_of(status));
                }
            }
        }
        let done = self.codes.iter().all(Option::is_some);
        if done && self.duration.is_none() {
            self.duration = Some(self.started.elapsed().as_secs_f64());
            // The programs ended: their pipes give the rest of the output.
            for r in self.readers.drain(..) {
                let _ = r.join();
            }
        }
        done
    }

    /// The code of the pipeline: its last failing program's, else 0.
    fn code(&self) -> Option<i64> {
        let codes: Option<Vec<i64>> = self.codes.iter().copied().collect();
        codes.map(|cs| cs.into_iter().rev().find(|c| *c != 0).unwrap_or(0))
    }

    /// Wait until every program ended, or until `deadline`; whether they did.
    fn wait_until(&mut self, deadline: Option<Instant>) -> bool {
        let mut pause = Duration::from_micros(200);
        loop {
            if self.check() {
                return true;
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                return false;
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(10));
        }
    }

    /// SIGTERM to every running program; SIGKILL to those still running a
    /// second later.
    fn terminate(&mut self) {
        self.ask_to_end();
        if !self.wait_until(Some(Instant::now() + Duration::from_secs(1))) {
            self.kill_all();
        }
    }

    /// SIGTERM to every running program (elsewhere: SIGKILL).
    fn ask_to_end(&mut self) {
        if self.check() {
            return;
        }
        for (child, code) in self.children.iter_mut().zip(&self.codes) {
            if code.is_some() {
                continue;
            }
            #[cfg(all(unix, feature = "rustix"))]
            {
                let pid = i32::try_from(child.id())
                    .ok()
                    .and_then(rustix::process::Pid::from_raw);
                if let Some(pid) = pid {
                    let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
                }
            }
            #[cfg(not(all(unix, feature = "rustix")))]
            let _ = child.kill();
        }
    }

    /// SIGKILL to every child, and wait for them.
    fn kill_all(&mut self) {
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.check();
    }

    fn snapshot(&mut self) -> Snapshot {
        let running = !self.check();
        Snapshot {
            pid: self.children.last().map_or(0, |c| c.id().into()),
            stdout: String::from_utf8_lossy(&lock(&self.out)).into_owned(),
            stderr: String::from_utf8_lossy(&lock(&self.err)).into_owned(),
            running,
            code: self.code(),
        }
    }

    fn output(&mut self) -> Output {
        let s = self.snapshot();
        Output {
            code: s.code.unwrap_or(-1),
            stdout: s.stdout,
            stderr: s.stderr,
            duration: self
                .duration
                .unwrap_or_else(|| self.started.elapsed().as_secs_f64()),
        }
    }
}

/// Whether this build runs commands (12.8). Without them the compiler drops
/// what follows a call of this.
#[inline(always)]
fn compiled() -> io::Result<()> {
    match cfg!(feature = "proc") {
        true => Ok(()),
        false => Err(crate::host::unsupported("this build runs no programs")),
    }
}

/// Run a pipeline to its end (`$(…)`). An error if a program cannot start
/// or the time runs out (the programs are then ended).
pub fn run(cmds: &[Vec<String>], opts: &Options<'_>) -> io::Result<Output> {
    compiled()?;
    let mut p = Pipeline::start(cmds, opts)?;
    let deadline = opts.timeout.map(|t| p.started + t);
    if !p.wait_until(deadline) {
        p.terminate();
        let secs = opts.timeout.unwrap_or_default().as_secs_f64();
        let name = cmds
            .first()
            .and_then(|c| c.first())
            .map_or("", String::as_str);
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("`{name}` did not end within {secs} s"),
        ));
    }
    Ok(p.output())
}

/// A background pipeline: running, or one that could not start.
enum Entry {
    Started(Pipeline),
    Failed(String),
}

/// The background pipelines of a run (`$&(…)`), shared by the main thread
/// and the tasks.
#[derive(Default)]
pub struct Table {
    next: i64,
    entries: HashMap<i64, Arc<Mutex<Entry>>>,
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Table({} processes)", self.entries.len())
    }
}

/// The shared table.
pub type Shared = Arc<Mutex<Table>>;

/// Start `cmds` in the background; its number. A program that cannot
/// start is a pipeline that ended with code 127 and says why on stderr.
pub fn start(table: &Shared, cmds: &[Vec<String>], opts: &Options<'_>) -> io::Result<i64> {
    compiled()?;
    let entry = match Pipeline::start(cmds, opts) {
        Ok(p) => Entry::Started(p),
        Err(e) => Entry::Failed(format!("{e}\n")),
    };
    let mut t = lock(table);
    let id = t.next;
    t.next += 1;
    t.entries.insert(id, Arc::new(Mutex::new(entry)));
    Ok(id)
}

fn entry(table: &Shared, id: i64) -> io::Result<Arc<Mutex<Entry>>> {
    let t = lock(table);
    t.entries
        .get(&id)
        .cloned()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("there is no process {id}")))
}

/// The state of background pipeline `id`; never waits.
pub fn poll(table: &Shared, id: i64) -> io::Result<Snapshot> {
    compiled()?;
    let e = entry(table, id)?;
    let mut e = lock(&e);
    Ok(match &mut *e {
        Entry::Started(p) => p.snapshot(),
        Entry::Failed(why) => Snapshot {
            pid: 0,
            stdout: String::new(),
            stderr: why.clone(),
            running: false,
            code: Some(127),
        },
    })
}

/// Wait for background pipeline `id` to end.
pub fn wait(table: &Shared, id: i64) -> io::Result<Output> {
    compiled()?;
    let e = entry(table, id)?;
    let mut pause = Duration::from_micros(200);
    loop {
        {
            let mut e = lock(&e);
            match &mut *e {
                Entry::Started(p) => {
                    if p.check() {
                        return Ok(p.output());
                    }
                }
                Entry::Failed(why) => {
                    return Ok(Output {
                        code: 127,
                        stdout: String::new(),
                        stderr: why.clone(),
                        duration: 0.0,
                    });
                }
            }
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(10));
    }
}

/// End background pipeline `id` (nothing if it has ended).
pub fn terminate(table: &Shared, id: i64) -> io::Result<()> {
    compiled()?;
    let e = entry(table, id)?;
    if let Entry::Started(p) = &mut *lock(&e) {
        p.terminate();
    }
    Ok(())
}

/// End every background pipeline still running (the end of a program):
/// SIGTERM to all, then SIGKILL to those still running a second later.
pub fn shutdown(table: &Shared) {
    if compiled().is_err() {
        return;
    }
    let entries: Vec<_> = lock(table).entries.values().cloned().collect();
    for e in &entries {
        if let Entry::Started(p) = &mut *lock(e) {
            p.ask_to_end();
        }
    }
    let deadline = Instant::now() + Duration::from_secs(1);
    for e in &entries {
        if let Entry::Started(p) = &mut *lock(e) {
            if !p.wait_until(Some(deadline)) {
                p.kill_all();
            }
        }
    }
}
