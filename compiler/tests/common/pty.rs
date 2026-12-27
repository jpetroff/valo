//! # A terminal for tests (`common/pty.rs`, Linux)
//!
//! **What this file is:** [`Pty`], a pseudo-terminal (the kernel's terminal
//! without a screen). A program runs in it as in a window: the test presses
//! keys, reads what is shown, changes the window size, and compares the
//! settings of the terminal before and after.
//!
//! ```text
//! let mut t = Pty::open(80, 24);
//! t.valo("name", "import tty\n…");   // `valo FILE` with this program
//! t.expect("ready");                  // fails after TIMEOUT
//! t.send("\x1b[A");
//! assert_eq!(t.wait(), Some(0));      // the exit code
//! ```
//!
//! Nothing blocks: output is read by a thread, and whatever does not come
//! within `TIMEOUT` fails the test, showing the output so far. A program that
//! still runs when the `Pty` is dropped is killed.
//!
//! **Keys:** send them only after the program has shown something in raw mode
//! (it prints, then calls `tty::read_key`). Esc alone is told from a sequence
//! by a pause: send nothing else with it.
//!
//! **Textbook chapter:** `docs/impl/10-testing.md`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use rustix::pty::{OpenptFlags, grantpt, ioctl_tiocgptpeer, openpt, unlockpt};
use rustix::termios::{Termios, Winsize, tcgetattr, tcsetattr, tcsetwinsize};

use super::set_env;

/// How long anything may take.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// A terminal, and the program that runs in it.
pub struct Pty {
    /// The side of the window.
    master: File,
    /// The side of the program. Kept open: the terminal stays alive when the
    /// program ends.
    slave: OwnedFd,
    /// What the program writes.
    output: Receiver<Vec<u8>>,
    /// Output that `expect` has not passed yet.
    unread: String,
    /// The rest of a chunk that ends inside a UTF-8 character.
    cut: Vec<u8>,
    /// All output, for messages.
    all: String,
    child: Option<Child>,
}

impl Pty {
    /// A terminal of this size. 0 × 0 is one that does not know its size.
    pub fn open(columns: u16, rows: u16) -> Pty {
        let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
        let master = openpt(flags).expect("open a pty");
        grantpt(&master).expect("grantpt");
        unlockpt(&master).expect("unlockpt");
        let slave = ioctl_tiocgptpeer(&master, flags).expect("open its other side");
        let master = File::from(master);
        let mut reader = master.try_clone().expect("clone the pty");
        let (tx, output) = channel();
        // Ends with an error when the other side is closed.
        thread::spawn(move || {
            let mut chunk = [0; 4096];
            while let Ok(n @ 1..) = reader.read(&mut chunk) {
                if tx.send(chunk[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let mut pty = Pty {
            master,
            slave,
            output,
            unread: String::new(),
            cut: Vec::new(),
            all: String::new(),
            child: None,
        };
        pty.resize(columns, rows);
        pty
    }

    /// Start a program whose three streams are this terminal.
    pub fn spawn(&mut self, cmd: &mut Command) {
        assert!(self.child.is_none(), "one program at a time");
        let end = || self.slave.try_clone().expect("clone the pty");
        cmd.stdin(end()).stdout(end()).stderr(end());
        self.child = Some(cmd.spawn().expect("start the program"));
        // `cmd` holds copies of the terminal until it is dropped.
        cmd.stdin(std::process::Stdio::null());
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::null());
    }

    /// Start `valo FILE` with this program, in a folder of its own.
    pub fn valo(&mut self, test: &str, program: &str) {
        let mut cmd = valo(test, program);
        self.spawn(&mut cmd);
    }

    /// Press keys.
    pub fn send(&mut self, keys: &str) {
        self.send_bytes(keys.as_bytes());
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        self.master.write_all(bytes).expect("send keys");
    }

    /// Change the window size.
    pub fn resize(&mut self, columns: u16, rows: u16) {
        let size = Winsize {
            ws_col: columns,
            ws_row: rows,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        tcsetwinsize(&self.master, size).expect("set the window size");
    }

    /// Wait until `text` is shown, after what earlier calls passed. Returns
    /// what came before it.
    pub fn expect(&mut self, text: &str) -> String {
        let end = Instant::now() + TIMEOUT;
        loop {
            if let Some(at) = self.unread.find(text) {
                let rest = self.unread.split_off(at + text.len());
                let mut before = std::mem::replace(&mut self.unread, rest);
                before.truncate(at);
                return before;
            }
            if !self.receive(end.saturating_duration_since(Instant::now())) {
                panic!("`{text}` was not shown. Output:\n{:?}", self.all);
            }
        }
    }

    /// Send the program a signal, as `kill` does.
    pub fn signal(&self, signal: rustix::process::Signal) {
        let child = self.child.as_ref().expect("a program runs");
        let pid = rustix::process::Pid::from_child(child);
        rustix::process::kill_process(pid, signal).expect("send a signal");
    }

    /// Wait until the program ends: its exit code (`None`: a signal).
    pub fn wait(&mut self) -> Option<i32> {
        let end = Instant::now() + TIMEOUT;
        let mut child = self.child.take().expect("a program runs");
        loop {
            if let Some(status) = child.try_wait().expect("wait for the program") {
                return status.code();
            }
            if Instant::now() > end {
                let _ = child.kill();
                let _ = child.wait();
                while self.receive(Duration::from_millis(50)) {}
                panic!("the program did not end. Output:\n{:?}", self.all);
            }
            self.receive(Duration::from_millis(10));
        }
    }

    /// After `wait`: what `expect` has not passed.
    pub fn rest(&mut self) -> String {
        while self.receive(Duration::from_millis(100)) {}
        std::mem::take(&mut self.unread)
    }

    /// The settings of the terminal, as text: equal if all of them are.
    pub fn settings(&self) -> String {
        format!("{:?}", self.termios())
    }

    /// The settings of the terminal.
    pub fn termios(&self) -> Termios {
        tcgetattr(&self.slave).expect("tcgetattr")
    }

    /// Change the settings of the terminal.
    pub fn set_termios(&self, t: &Termios) {
        tcsetattr(&self.slave, rustix::termios::OptionalActions::Now, t).expect("tcsetattr");
    }

    /// Take output that is there or comes within `wait`.
    fn receive(&mut self, wait: Duration) -> bool {
        match self.output.recv_timeout(wait) {
            Ok(chunk) => {
                self.cut.extend(chunk);
                let whole = match std::str::from_utf8(&self.cut) {
                    Err(e) if e.error_len().is_none() => e.valid_up_to(),
                    _ => self.cut.len(),
                };
                let bytes: Vec<u8> = self.cut.drain(..whole).collect();
                let text = String::from_utf8_lossy(&bytes);
                self.unread.push_str(&text);
                self.all.push_str(&text);
                true
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => false,
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// `valo FILE` with this program, in a folder of its own.
pub fn valo(test: &str, program: &str) -> Command {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("pty")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create a folder");
    fs::write(dir.join("main.vl"), program).expect("write the program");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_valo"));
    set_env(&mut cmd);
    cmd.env("TERM", "xterm-256color");
    cmd.args(["main.vl"]).current_dir(&dir);
    cmd
}
