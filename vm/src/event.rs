//! # Events from outside the program (`event.rs`, 10.1)
//!
//! **What this file is:** what a host reports while a program waits
//! (`Host::next_event`): a key, a new window size, a task that ended, or
//! nothing within the time given. The loops of `with` blocks (S38, phase 10)
//! sleep on it between frames; `tty::wait_key(ms)` is its first user
//! (live-output V2).
//!
//! ```text
//!   task thread ──Notifier::done(id)──► inbox (ids + wake pipe)
//!                                           │
//!   stdin (raw) ──poll──► StdHost::next_event(timeout) ──► Event
//!   size change ─────────┘
//!   .events script ──► Script (virtual clock) ──► TestHost::next_event
//! ```
//! - **Notifier:** shared between the main thread and the task runtime
//!   (`task.rs`); counts running tasks and queues the ids of those that
//!   ended. On Unix it also writes a byte into a pipe, so a `poll` on the
//!   keyboard wakes up when a task ends.
//! - **Script:** timed events for tests (`<name>.events` in goldens,
//!   `valo --events FILE`), on a **virtual clock**: waiting moves the
//!   clock instead of sleeping, so tests run at once and the same every time.
//!   Tasks take no virtual time: while one runs, the clock stands still and
//!   the wait blocks (in real time) until it ends.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *The host*).
//!
//! ## Where to change things
//! | I want to…                               | Look at                            |
//! |------------------------------------------|------------------------------------|
//! | add a kind of event                      | `Event`, `Script::parse`, the hosts |
//! | change how tasks wake a waiting host     | `Notifier`                         |
//! | change the script format                 | `Script::parse`                    |

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Something that happened outside the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A key was pressed (in raw mode), by its name (`libs/README.md`).
    Key(String),
    /// The terminal has a new size: columns, rows.
    Resize(u16, u16),
    /// Task number `id` ended (S37).
    TaskDone(i64),
    /// Nothing happened within the time given.
    Timeout,
    /// Raw mode is on and the input has ended: no key will come.
    InputEnd,
    /// The wait had no time limit, and nothing can happen any more: no keys
    /// are read and no task runs.
    End,
}

/// A lock that a thread which panicked while holding it left usable.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the task runtime tells a waiting host: shared by the main thread
/// and the task threads. Clones share one inbox.
#[derive(Debug, Clone, Default)]
pub struct Notifier(Arc<Inbox>);

#[derive(Debug, Default)]
struct Inbox {
    state: Mutex<InboxState>,
    /// Signalled when a task ends.
    changed: Condvar,
    /// A pipe that gets a byte when a task ends, made by the first host that
    /// polls it together with the keyboard.
    #[cfg(all(unix, feature = "rustix"))]
    pipe: std::sync::OnceLock<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)>,
}

#[derive(Debug, Default)]
struct InboxState {
    /// Tasks that ended and were not reported yet, oldest first.
    done: VecDeque<i64>,
    /// Tasks started and not ended.
    running: usize,
}

impl Notifier {
    /// A task was started.
    pub fn started(&self) {
        lock(&self.0.state).running += 1;
    }

    /// Task `id` ended.
    pub fn done(&self, id: i64) {
        {
            let mut state = lock(&self.0.state);
            state.done.push_back(id);
            state.running = state.running.saturating_sub(1);
        }
        self.0.changed.notify_all();
        #[cfg(all(unix, feature = "rustix"))]
        if let Some((_, write)) = self.0.pipe.get() {
            // Full pipe: a byte is waiting already, which is enough.
            let _ = rustix::io::write(write, &[1]);
        }
    }

    /// The oldest ended task not reported yet.
    pub fn take(&self) -> Option<i64> {
        lock(&self.0.state).done.pop_front()
    }

    /// The number of tasks running.
    pub fn running(&self) -> usize {
        lock(&self.0.state).running
    }

    /// Wait up to `timeout` (`None`: no limit) for a task to end: its id.
    /// `None` after the timeout, or at once if no task runs.
    pub fn wait(&self, timeout: Option<Duration>) -> Option<i64> {
        let deadline = timeout.map(|t| Instant::now() + t);
        let mut state = lock(&self.0.state);
        loop {
            if let Some(id) = state.done.pop_front() {
                return Some(id);
            }
            if state.running == 0 {
                // Nothing can end; a timed wait still takes its time.
                drop(state);
                if let Some(d) = deadline {
                    std::thread::sleep(d.saturating_duration_since(Instant::now()));
                }
                return None;
            }
            state = match deadline {
                None => self
                    .0
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(d) => {
                    let left = d.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return None;
                    }
                    let (s, _) = self
                        .0
                        .changed
                        .wait_timeout(state, left)
                        .unwrap_or_else(PoisonError::into_inner);
                    s
                }
            };
        }
    }

    /// The end of the pipe that becomes readable when a task ends; made on
    /// the first call. Before polling it, look at `take` (a task that ended
    /// before the pipe existed wrote nothing).
    #[cfg(all(unix, feature = "rustix"))]
    pub fn wake_fd(&self) -> std::io::Result<std::os::fd::BorrowedFd<'_>> {
        use std::os::fd::AsFd;
        if self.0.pipe.get().is_none() {
            let (read, write) = rustix::pipe::pipe()?;
            rustix::io::ioctl_fionbio(&read, true)?;
            rustix::io::ioctl_fionbio(&write, true)?;
            // Another thread may have been first: then these are dropped.
            let _ = self.0.pipe.set((read, write));
        }
        let (read, _) = self.0.pipe.get().expect("set above");
        Ok(read.as_fd())
    }

    /// Empty the pipe of `wake_fd`.
    #[cfg(all(unix, feature = "rustix"))]
    pub fn drain(&self) {
        if let Some((read, _)) = self.0.pipe.get() {
            let mut buf = [0; 64];
            while matches!(rustix::io::read(read, &mut buf), Ok(n) if n > 0) {}
        }
    }
}

/// Timed events on a virtual clock (tests, `valo --events`).
#[derive(Debug, Clone, Default)]
pub struct Script {
    /// Seconds since the start of the run.
    pub clock: f64,
    /// Events not yet delivered, with their time in seconds, in order.
    pub events: VecDeque<(f64, Event)>,
    /// What clients do to the program's HTTP servers (11.5), with their
    /// time, in order: `net::Fake` delivers them.
    pub net: VecDeque<(f64, NetLine)>,
}

/// A client's action in a script (11.5): a line `<ms> request …`,
/// `socket …`, `message …` or `close …`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetLine {
    /// A request; `socket`: one that asks to become a WebSocket.
    Request {
        method: String,
        target: String,
        body: String,
        socket: bool,
    },
    /// A text message on WebSocket `socket` (the number of its request).
    Message { socket: i64, text: String },
    /// The client closes WebSocket `socket`.
    Close { socket: i64 },
}

/// The time `Script` calls its start, in seconds since 1970 (2026-01-01
/// 00:00 UTC): `time::now()` on a virtual clock is the same in every run.
pub const SCRIPT_EPOCH: f64 = 1_767_225_600.0;

impl Script {
    /// Read a script: one event per line, `<ms> key <name>` or
    /// `<ms> resize <columns> <rows>`, where `<ms>` is the time in
    /// milliseconds since the start; and what HTTP clients do (11.5):
    /// `<ms> request <METHOD> <path> [body…]`, `<ms> socket <path>`,
    /// `<ms> message <n> <text…>`, `<ms> close <n>` (`n`: the number of the
    /// request that became the WebSocket). Times may not go back. Empty
    /// lines and lines starting with `#` are skipped. The error names the
    /// line.
    pub fn parse(text: &str) -> Result<Script, String> {
        let mut events = VecDeque::new();
        let mut net = VecDeque::new();
        let mut last = 0.0;
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |why: &str| format!("line {}: {why}: `{line}`", i + 1);
            let words: Vec<&str> = line.split_whitespace().collect();
            let ms: u64 = words[0]
                .parse()
                .map_err(|_| bad("expected the time in milliseconds"))?;
            let at = ms as f64 / 1000.0;
            if at < last {
                return Err(bad("the time goes back"));
            }
            last = at;
            // The rest of the line after `skip` words, spaces kept.
            let rest = |skip: usize| {
                let mut r = line;
                for _ in 0..skip {
                    r = r.trim_start();
                    r = &r[r.find(char::is_whitespace).unwrap_or(r.len())..];
                }
                r.trim_start().to_string()
            };
            let number = |w: &str| {
                w.parse::<i64>()
                    .map_err(|_| bad("expected a socket number"))
            };
            let client = match words[1..] {
                ["request", method, target, ..] => Some(NetLine::Request {
                    method: method.to_string(),
                    target: target.to_string(),
                    body: rest(4),
                    socket: false,
                }),
                ["socket", target] => Some(NetLine::Request {
                    method: "GET".into(),
                    target: target.to_string(),
                    body: String::new(),
                    socket: true,
                }),
                ["message", n, ..] => Some(NetLine::Message {
                    socket: number(n)?,
                    text: rest(3),
                }),
                ["close", n] => Some(NetLine::Close { socket: number(n)? }),
                _ => None,
            };
            if let Some(c) = client {
                net.push_back((at, c));
                continue;
            }
            let event = match words[1..] {
                ["key", name] => Event::Key(name.to_string()),
                ["resize", c, r] => match (c.parse(), r.parse()) {
                    (Ok(c), Ok(r)) => Event::Resize(c, r),
                    _ => return Err(bad("expected `resize <columns> <rows>`")),
                },
                _ => {
                    return Err(bad(
                        "expected `key`, `resize`, `request`, `socket`, `message` or `close`",
                    ));
                }
            };
            events.push_back((at, event));
        }
        Ok(Script {
            clock: 0.0,
            events,
            net,
        })
    }

    /// The next client action within `timeout` seconds (`None`: no limit),
    /// at its time; `None` when none comes in time (the clock moves to the
    /// end of the wait) or none is left.
    pub fn next_net(&mut self, timeout: Option<f64>) -> Option<NetLine> {
        let due = timeout.map(|t| self.clock + t.max(0.0));
        match self.net.front() {
            Some(&(at, _)) if due.is_none_or(|d| at <= d) => {
                let (at, line) = self.net.pop_front().expect("looked at above");
                self.clock = self.clock.max(at);
                Some(line)
            }
            _ => {
                if let Some(d) = due {
                    self.clock = self.clock.max(d);
                }
                None
            }
        }
    }

    /// Move the clock `seconds` on.
    pub fn sleep(&mut self, seconds: f64) {
        if seconds > 0.0 && seconds.is_finite() {
            self.clock += seconds;
        }
    }

    /// The next key, at its time; `None` when no key is left. Other events
    /// before it are skipped.
    pub fn read_key(&mut self) -> Option<String> {
        while let Some((at, event)) = self.events.pop_front() {
            self.clock = self.clock.max(at);
            if let Event::Key(k) = event {
                return Some(k);
            }
        }
        None
    }

    /// The next event within `timeout` seconds (`None`: no limit). Tasks
    /// come first and take no virtual time; keys only in raw mode (`raw`),
    /// and after the last one the input has ended.
    pub fn next_event(&mut self, timeout: Option<f64>, raw: bool, tasks: &Notifier) -> Event {
        if let Some(id) = tasks.take() {
            return Event::TaskDone(id);
        }
        if tasks.running() > 0 {
            if let Some(id) = tasks.wait(None) {
                return Event::TaskDone(id);
            }
        }
        let due = timeout.map(|t| self.clock + t.max(0.0));
        // Keys before raw mode was on were typed ahead: they wait for it.
        let next = self
            .events
            .iter()
            .position(|(_, e)| raw || !matches!(e, Event::Key(_)));
        if let Some(i) = next {
            let at = self.events[i].0;
            if due.is_none_or(|d| at <= d) {
                let (at, event) = self.events.remove(i).expect("found above");
                self.clock = self.clock.max(at);
                return event;
            }
        } else if raw {
            return Event::InputEnd;
        }
        match due {
            Some(d) => {
                self.clock = self.clock.max(d);
                Event::Timeout
            }
            None => Event::End,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(text: &str) -> Script {
        Script::parse(text).expect("parses")
    }

    #[test]
    fn parse_and_errors() {
        let s = script("# c\n100 key a\n\n250 resize 100 30\n");
        let want = [
            (0.1, Event::Key("a".into())),
            (0.25, Event::Resize(100, 30)),
        ];
        assert_eq!(s.events, want);
        assert!(Script::parse("x key a").unwrap_err().starts_with("line 1"));
        assert!(
            Script::parse("5 key a\n1 key b")
                .unwrap_err()
                .contains("back")
        );
        assert!(Script::parse("5 jump").is_err());
        let s = script(
            "1 request POST /a?x=1 {\"a\": 1}\n2 socket /ws\n3 message 2 hi  there\n4 close 2\n",
        );
        assert_eq!(s.net.len(), 4);
        assert_eq!(
            s.net[0].1,
            NetLine::Request {
                method: "POST".into(),
                target: "/a?x=1".into(),
                body: "{\"a\": 1}".into(),
                socket: false
            }
        );
        assert_eq!(
            s.net[2].1,
            NetLine::Message {
                socket: 2,
                text: "hi  there".into()
            }
        );
        assert!(Script::parse("5 close x").is_err());
        assert!(Script::parse("5 resize a b").is_err());
    }

    #[test]
    fn virtual_clock() {
        let n = Notifier::default();
        let mut s = script("100 key a\n300 key b\n");
        assert_eq!(s.next_event(Some(0.05), true, &n), Event::Timeout);
        assert!((s.clock - 0.05).abs() < 1e-9);
        assert_eq!(s.next_event(Some(1.0), true, &n), Event::Key("a".into()));
        assert!((s.clock - 0.1).abs() < 1e-9);
        s.sleep(0.5);
        // Late: delivered at once, the clock does not go back.
        assert_eq!(s.next_event(Some(0.0), true, &n), Event::Key("b".into()));
        assert!((s.clock - 0.6).abs() < 1e-9);
        assert_eq!(s.next_event(None, true, &n), Event::InputEnd);
        assert_eq!(s.next_event(None, false, &n), Event::End);
        assert_eq!(s.next_event(Some(2.0), false, &n), Event::Timeout);
    }

    #[test]
    fn keys_wait_for_raw_mode() {
        let n = Notifier::default();
        let mut s = script("10 key a\n20 resize 1 2\n");
        assert_eq!(s.next_event(None, false, &n), Event::Resize(1, 2));
        assert_eq!(s.next_event(None, true, &n), Event::Key("a".into()));
    }

    #[test]
    fn tasks_take_no_virtual_time() {
        let n = Notifier::default();
        let mut s = script("100 key a\n");
        n.started();
        let m = n.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            m.done(7);
        });
        assert_eq!(s.next_event(Some(1.0), true, &n), Event::TaskDone(7));
        assert_eq!(s.clock, 0.0);
        t.join().expect("thread");
        assert_eq!(n.running(), 0);
        assert_eq!(s.next_event(Some(1.0), true, &n), Event::Key("a".into()));
    }

    #[test]
    fn notifier_wait() {
        let n = Notifier::default();
        assert_eq!(n.wait(None), None);
        n.started();
        n.done(3);
        assert_eq!(n.wait(Some(Duration::ZERO)), Some(3));
        n.started();
        assert_eq!(n.wait(Some(Duration::from_millis(5))), None);
    }

    #[cfg(all(unix, feature = "rustix"))]
    #[test]
    fn wake_pipe() {
        use rustix::event::{PollFd, PollFlags, poll};
        let n = Notifier::default();
        let fd = n.wake_fd().expect("pipe");
        let ready = |fd| {
            let mut fds = [PollFd::new(&fd, PollFlags::IN)];
            poll(&mut fds, Some(&rustix::event::Timespec::default())).expect("poll")
        };
        assert_eq!(ready(fd), 0);
        n.started();
        n.done(1);
        assert_eq!(ready(n.wake_fd().expect("pipe")), 1);
        n.drain();
        assert_eq!(ready(n.wake_fd().expect("pipe")), 0);
        assert_eq!(n.take(), Some(1));
    }
}
