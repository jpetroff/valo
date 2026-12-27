//! # The terminal (`tty.rs`)
//!
//! **What this file is:** what the std module `tty` needs to know about
//! terminals (S35): which key some bytes are (`decode`), how many columns a
//! text takes (`width`), and standard input with raw mode (`Input`).
//!
//! **Used by:** `host.rs` (`StdHost`) and the natives `tty::…`
//! (`builtins.rs`).
//!
//! **Raw mode:** normally the terminal collects a line, echoes it and turns
//! Ctrl+C into a signal. In raw mode each byte arrives at once and nothing is
//! echoed. Ctrl+C is a key like any other, so no signal ends the program
//! before it has restored the terminal. A `with` loop over `tty::keys()` ends
//! the program when that key comes (`state.rs`, `VmLoop::wait`); readers of
//! `tty::read_key` get it. Output is not changed (`OPOST` stays).
//!
//! Signals from elsewhere (`kill`) would leave the terminal raw. In the `valo`
//! and `valo-vm` commands (`restore_on_signals`) a thread waits for them,
//! restores the terminal and lets the signal end the program as before. An
//! application that embeds Valo keeps its signals to itself.
//!
//! A key is one byte, one UTF-8 character, or a sequence that starts with
//! `ESC`. The key Esc is an `ESC` alone, so after it the next byte is awaited
//! for a tenth of a second (`VTIME`; `poll` does not work for terminals on
//! macOS).
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (*The host*).
//!
//! ## Where to change things
//!
//! | I want to…                        | Look at                                |
//! |-----------------------------------|----------------------------------------|
//! | name another key                  | `sequence`, `control`; `libs/README.md` |
//! | what raw mode switches off        | `Input::enter_raw`                     |
//! | which signals restore the terminal | `restore_on_signals`                  |
//! | which escapes have no width       | `escape_len`                           |
//! | support other systems than Unix   | the `cfg(unix)` items                  |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `#[cfg(unix)]` — compiled only there.
//! - slice patterns `[0x1b, b'[', rest @ ..]` (*Pattern matching*).

use std::io::{self, BufRead, BufReader};
#[cfg(all(unix, feature = "rustix"))]
use std::sync::{Mutex, MutexGuard, PoisonError};
#[cfg(all(unix, feature = "tty"))]
use std::{
    io::IsTerminal,
    sync::{Once, mpsc::channel},
};

use unicode_width::UnicodeWidthStr;

const ESC: u8 = 0x1b;

/// Longer sequences are cut here.
const MAX_SEQUENCE: usize = 256;

// ---- keys -------------------------------------------------------------------

/// What `decode` says for bytes it cannot name.
const UNKNOWN: &str = "unknown";

/// The first key in `bytes` and how many of them it takes. `None`: the key is
/// not complete. If no more bytes will come (`all`), it is taken as it is;
/// then `None` means that there are no bytes.
pub fn decode(bytes: &[u8], all: bool) -> Option<(String, usize)> {
    let key = |name: &str, len: usize| Some((name.to_string(), len));
    match *bytes {
        [] => None,
        [ESC] if all => key("esc", 1),
        [ESC] => None,
        // Esc twice.
        [ESC, ESC, ..] => key("esc", 1),
        [ESC, b'[' | b'O' | b']' | b'P' | b'X' | b'^' | b'_', ..] => {
            match sequence_len(bytes).or(all.then_some(bytes.len())) {
                Some(len) => key(sequence(&bytes[..len]), len),
                None => None,
            }
        }
        // Alt and a key.
        [ESC, ..] => {
            let (_, len) = decode(&bytes[1..], all)?;
            key(UNKNOWN, 1 + len)
        }
        [b @ (0..=0x1f | b' ' | 0x7f), ..] => Some((control(b), 1)),
        _ => character(bytes, all),
    }
}

/// The length of the sequence that `bytes` start with, if it is complete.
fn sequence_len(bytes: &[u8]) -> Option<usize> {
    if !matches!(bytes[1], b'[' | b'O') {
        // Text up to BEL or `ESC \`: an answer of the terminal.
        let end = (2..bytes.len()).find(|&i| bytes[i] == 7 || bytes[i - 1..=i] == [ESC, b'\\']);
        return end.map(|i| i + 1).or(limit(bytes));
    }
    // F1 to F5 of the Linux console: `ESC [ [ A`.
    if let [_, b'[', b'[', rest @ ..] = bytes {
        return (!rest.is_empty()).then_some(4);
    }
    // Parameters, then one final byte. Any other byte cuts the sequence short.
    match (2..bytes.len()).find(|&i| !matches!(bytes[i], 0x20..=0x3f)) {
        Some(end) if matches!(bytes[end], 0x40..=0x7e) => Some(end + 1),
        Some(end) => Some(end),
        None => limit(bytes),
    }
}

fn limit(bytes: &[u8]) -> Option<usize> {
    (bytes.len() >= MAX_SEQUENCE).then_some(MAX_SEQUENCE)
}

/// The key that sends a complete sequence.
fn sequence(bytes: &[u8]) -> &'static str {
    match &bytes[1..] {
        b"[A" | b"OA" => "up",
        b"[B" | b"OB" => "down",
        b"[C" | b"OC" => "right",
        b"[D" | b"OD" => "left",
        b"[H" | b"[1~" | b"OH" => "home",
        b"[F" | b"[4~" | b"OF" => "end",
        b"[5~" => "pgup",
        b"[6~" => "pgdn",
        b"[3~" => "delete",
        b"[Z" => "shift-tab",
        _ => UNKNOWN,
    }
}

/// The key that sends a control character, a space or DEL.
fn control(b: u8) -> String {
    match b {
        b'\r' | b'\n' => "enter".into(),
        b'\t' => "tab".into(),
        b' ' => "space".into(),
        0x7f | 0x08 => "backspace".into(),
        0x01..=0x1a => format!("ctrl-{}", (b'a' + b - 1) as char),
        _ => UNKNOWN.into(),
    }
}

/// The UTF-8 character that `bytes` start with. What is none is `unknown`: up
/// to the first byte that does not belong to it.
fn character(bytes: &[u8], all: bool) -> Option<(String, usize)> {
    let len = match bytes[0] {
        0..=0x7f => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Some((UNKNOWN.into(), 1)),
    };
    let start = &bytes[..len.min(bytes.len())];
    match std::str::from_utf8(start) {
        // U+0080 to U+009F are control characters, too.
        Ok(s) if s.chars().any(char::is_control) => Some((UNKNOWN.into(), len)),
        Ok(s) => Some((s.into(), len)),
        Err(e) => match e.error_len() {
            None if !all => None,
            None => Some((UNKNOWN.into(), start.len())),
            Some(bad) => Some((UNKNOWN.into(), bad)),
        },
    }
}

// ---- the width of a text ----------------------------------------------------

/// How many columns of a terminal `s` takes. Escape sequences and control
/// characters (also `\n` and `\t`) take none.
pub fn width(s: &str) -> usize {
    if !s.contains(char::is_control) {
        return s.width();
    }
    let mut shown = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(char::is_control) {
        shown.push_str(&rest[..at]);
        rest = &rest[at..];
        // A control character may have two bytes.
        let len = rest.chars().next().map_or(0, char::len_utf8);
        rest = &rest[escape_len(rest).unwrap_or(len)..];
    }
    shown.push_str(rest);
    shown.width()
}

/// The length of the escape sequence that `s` starts with.
fn escape_len(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let len = match *bytes {
        // Colours and cursor movements: up to a final byte.
        [ESC, b'[', ref rest @ ..] => {
            let end = rest.iter().position(|b| !matches!(b, 0x20..=0x3f));
            match end {
                Some(i) if matches!(rest[i], 0x40..=0x7e) => 2 + i + 1,
                Some(i) => 2 + i,
                None => bytes.len(),
            }
        }
        // Links and titles: up to BEL or `ESC \`.
        [ESC, b']' | b'P' | b'X' | b'^' | b'_', ..] => {
            let end = (2..bytes.len()).find(|&i| bytes[i] == 7 || bytes[i - 1..=i] == [ESC, b'\\']);
            end.map_or(bytes.len(), |i| i + 1)
        }
        // `ESC ( B`, `ESC 7`, …
        [ESC, ref rest @ ..] => {
            let end = rest.iter().position(|b| !matches!(b, 0x20..=0x2f));
            match end {
                Some(i) if matches!(rest[i], 0x30..=0x7e) => 1 + i + 1,
                _ => 1,
            }
        }
        _ => return None,
    };
    Some(len)
}

// ---- raw mode and signals ---------------------------------------------------

/// Shows the cursor and ends colours, whatever the program printed in raw
/// mode.
pub const RESET: &str = "\x1b[?25h\x1b[0m";

/// The settings to restore if a signal ends the program: those before raw mode
/// while it is on. Whoever changes the terminal holds the lock, so nothing
/// switches raw mode on again after the signal thread restored it.
#[cfg(all(unix, feature = "rustix"))]
static BEFORE_RAW: Mutex<Option<rustix::termios::Termios>> = Mutex::new(None);

#[cfg(all(unix, feature = "rustix"))]
fn before_raw() -> MutexGuard<'static, Option<rustix::termios::Termios>> {
    BEFORE_RAW.lock().unwrap_or_else(PoisonError::into_inner)
}

/// From now on SIGTERM, SIGINT, SIGHUP and SIGQUIT restore the terminal before
/// they end the program, as they do anyway. For a whole process: only its
/// first call does something. If it fails, the signals act as before.
#[cfg(all(unix, feature = "tty"))]
pub fn restore_on_signals() {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    use signal_hook::{iterator::Signals, low_level::emulate_default_handler};
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let (ready, is_ready) = channel();
        // The thread registers the signals itself: without it, nobody would
        // act on them.
        let wait = move || {
            let Ok(mut signals) = Signals::new([SIGTERM, SIGINT, SIGHUP, SIGQUIT]) else {
                return;
            };
            let _ = ready.send(());
            if let Some(signal) = signals.forever().next() {
                // Held until the program is gone.
                let mut before = before_raw();
                if let Some(before) = before.take() {
                    restore_now(&before);
                }
                let _ = emulate_default_handler(signal);
                std::process::exit(128 + signal);
            }
        };
        let thread = std::thread::Builder::new().name("signals".into());
        if thread.spawn(wait).is_ok() {
            // An err: the thread ended without registering them.
            let _ = is_ready.recv();
        }
    });
}

#[cfg(not(all(unix, feature = "tty")))]
pub fn restore_on_signals() {}

/// Restore the terminal while other threads may be doing anything: takes no
/// lock of standard output, and does not wait for a terminal that is stopped.
#[cfg(all(unix, feature = "tty"))]
fn restore_now(before: &rustix::termios::Termios) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::termios::{OptionalActions, tcsetattr};
    let _ = tcsetattr(io::stdin(), OptionalActions::Now, before);
    let out = io::stdout();
    if out.is_terminal() {
        let mut fds = [PollFd::new(&out, PollFlags::OUT)];
        let limit = Timespec {
            tv_sec: 0,
            tv_nsec: 100_000_000,
        };
        if matches!(poll(&mut fds, Some(&limit)), Ok(1)) {
            let _ = rustix::io::write(&out, RESET.as_bytes());
        }
    }
}

// ---- standard input ---------------------------------------------------------

/// Where `Input` reads: file descriptor 0 itself, so that nothing else holds
/// bytes of it.
#[cfg(all(unix, feature = "rustix"))]
type Source = std::fs::File;
#[cfg(not(all(unix, feature = "rustix")))]
type Source = io::Stdin;

#[cfg(all(unix, feature = "rustix"))]
fn open() -> io::Result<Source> {
    use std::os::fd::AsFd;
    Ok(io::stdin().as_fd().try_clone_to_owned()?.into())
}
#[cfg(not(all(unix, feature = "rustix")))]
fn open() -> io::Result<Source> {
    Ok(io::stdin())
}

/// Standard input, by lines and by keys. Both share one buffer, so what was
/// typed ahead is not lost when a program changes from one to the other.
#[derive(Debug)]
pub struct Input {
    source: BufReader<Source>,
    /// Bytes of a key that was not complete; they come before `source`.
    pending: Vec<u8>,
    /// A line may also end with `\r`: in raw mode the terminal does not
    /// change the Enter key to `\n`, and a line may have been typed then.
    cr: bool,
    /// The settings to restore after raw mode.
    #[cfg(all(unix, feature = "rustix"))]
    saved: Option<rustix::termios::Termios>,
}

impl Input {
    /// Standard input of this process.
    pub fn new() -> io::Result<Input> {
        Ok(Input {
            source: BufReader::new(open()?),
            pending: Vec::new(),
            cr: false,
            #[cfg(all(unix, feature = "rustix"))]
            saved: None,
        })
    }

    /// The next line with its line ending; `None` at the end.
    pub fn read_line(&mut self) -> io::Result<Option<String>> {
        let cr = self.cr;
        let is_end = |b: &u8| *b == b'\n' || cr && *b == b'\r';
        let mut line = std::mem::take(&mut self.pending);
        if let Some(i) = line.iter().position(is_end) {
            self.pending = line.split_off(i + 1);
        } else if !cr {
            self.source.read_until(b'\n', &mut line)?;
        } else {
            loop {
                let bytes = match self.source.fill_buf() {
                    Ok(bytes) => bytes,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                let end = bytes.iter().position(is_end).map(|i| i + 1);
                let len = end.unwrap_or(bytes.len());
                line.extend_from_slice(&bytes[..len]);
                self.source.consume(len);
                if end.is_some() || len == 0 {
                    break;
                }
            }
        }
        if cr && line.last() == Some(&b'\r') {
            line.pop();
            line.push(b'\n');
        }
        if line.is_empty() {
            return Ok(None);
        }
        let invalid = |_| io::Error::new(io::ErrorKind::InvalidData, "not valid UTF-8");
        String::from_utf8(line).map(Some).map_err(invalid)
    }
}

#[cfg(all(unix, feature = "rustix"))]
impl Input {
    /// Whether raw mode is on.
    pub fn is_raw(&self) -> bool {
        self.saved.is_some()
    }

    /// Whether bytes were read ahead and wait in the buffer: then `poll`
    /// on the file descriptor would not see them (10.1).
    pub fn buffered(&self) -> bool {
        !self.pending.is_empty() || !self.source.buffer().is_empty()
    }

    /// The file descriptor read, for `poll` (10.1).
    pub fn fd(&self) -> std::os::fd::BorrowedFd<'_> {
        use std::os::fd::AsFd;
        self.source.get_ref().as_fd()
    }

    /// Switch raw mode on.
    pub fn enter_raw(&mut self) -> io::Result<()> {
        use rustix::termios::{InputModes, LocalModes, tcgetattr};
        if self.is_raw() {
            return Ok(());
        }
        let saved = tcgetattr(self.source.get_ref())?;
        let mut raw = saved.clone();
        raw.local_modes -=
            LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG | LocalModes::IEXTEN;
        raw.input_modes -= InputModes::IXON | InputModes::ICRNL;
        self.cr |= saved.input_modes.contains(InputModes::ICRNL);
        *before_raw() = Some(saved.clone());
        self.saved = Some(saved);
        // Also if it fails: it may have changed some settings.
        let set = self.set(&mut raw, Wait::Forever);
        if set.is_err() {
            let _ = self.leave_raw();
        }
        set
    }

    /// Put the terminal back into the state before `enter_raw`.
    pub fn leave_raw(&mut self) -> io::Result<()> {
        use rustix::termios::{OptionalActions, tcsetattr};
        match self.saved.take() {
            // `Now`: `Flush` would lose what was typed ahead.
            Some(t) => {
                let mut before = before_raw();
                *before = None;
                Ok(tcsetattr(self.source.get_ref(), OptionalActions::Now, &t)?)
            }
            None => Ok(()),
        }
    }

    /// The next key; `None` at the end of input. Raw mode must be on.
    pub fn read_key(&mut self) -> io::Result<Option<String>> {
        let mut all = false;
        let mut wait = Wait::Forever;
        let key = loop {
            if let Some((key, len)) = decode(&self.pending, all) {
                self.pending.drain(..len);
                break Some(key);
            }
            if all {
                break None;
            }
            let buffered = self.source.buffer().first().copied();
            let next = match buffered {
                Some(b) => {
                    self.source.consume(1);
                    Some(b)
                }
                None => {
                    // In the middle of a key the rest comes at once.
                    if !self.pending.is_empty() && wait == Wait::Forever {
                        wait = Wait::Short;
                        self.wait(wait)?;
                    }
                    self.read_byte()?
                }
            };
            match next {
                Some(b) => self.pending.push(b),
                None => all = true,
            }
        };
        if wait == Wait::Short {
            self.wait(Wait::Forever)?;
        }
        Ok(key)
    }

    /// One byte, not more: what follows belongs to whoever reads next, also
    /// after this program. `None` at the end of input or after `Wait::Short`.
    fn read_byte(&mut self) -> io::Result<Option<u8>> {
        use std::io::Read;
        let mut byte = [0];
        loop {
            return match self.source.get_mut().read(&mut byte) {
                Ok(0) => Ok(None),
                Ok(_) => Ok(Some(byte[0])),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                // The terminal was closed.
                Err(e) if e.raw_os_error() == Some(rustix::io::Errno::IO.raw_os_error()) => {
                    Ok(None)
                }
                Err(e) => Err(e),
            };
        }
    }

    /// How long `read_byte` waits.
    fn wait(&mut self, wait: Wait) -> io::Result<()> {
        let mut raw = rustix::termios::tcgetattr(self.source.get_ref())?;
        self.set(&mut raw, wait)
    }

    fn set(&mut self, raw: &mut rustix::termios::Termios, wait: Wait) -> io::Result<()> {
        use rustix::termios::{OptionalActions, SpecialCodeIndex, tcsetattr};
        let (min, time) = match wait {
            Wait::Forever => (1, 0),
            Wait::Short => (0, 1),
        };
        raw.special_codes[SpecialCodeIndex::VMIN] = min;
        raw.special_codes[SpecialCodeIndex::VTIME] = time;
        let _before = before_raw();
        Ok(tcsetattr(self.source.get_ref(), OptionalActions::Now, raw)?)
    }
}

/// How long `Input::read_byte` waits for a byte.
#[cfg(all(unix, feature = "rustix"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wait {
    Forever,
    /// A tenth of a second.
    Short,
}

/// Columns and rows of the terminal that standard output is.
#[cfg(all(unix, feature = "rustix"))]
pub fn size() -> Option<(u16, u16)> {
    let size = rustix::termios::tcgetwinsize(io::stdout()).ok()?;
    // Some terminals do not know their size.
    (size.ws_col > 0 && size.ws_row > 0).then_some((size.ws_col, size.ws_row))
}

/// Without raw mode: not supported on this system yet.
#[cfg(not(all(unix, feature = "rustix")))]
impl Input {
    pub fn is_raw(&self) -> bool {
        false
    }

    pub fn buffered(&self) -> bool {
        false
    }

    pub fn enter_raw(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn leave_raw(&mut self) -> io::Result<()> {
        Ok(())
    }

    pub fn read_key(&mut self) -> io::Result<Option<String>> {
        Ok(None)
    }
}

#[cfg(not(all(unix, feature = "rustix")))]
pub fn size() -> Option<(u16, u16)> {
    None
}

// Tests: `cargo test -p valo-vm tty` (with a real terminal:
// `compiler/tests/tty.rs`).
#[cfg(test)]
mod tests {
    use super::*;

    /// Every key of the table in `libs/README.md`.
    const KEYS: &[(&[u8], &str)] = &[
        (b"\x1b[A", "up"),
        (b"\x1bOA", "up"),
        (b"\x1b[B", "down"),
        (b"\x1bOB", "down"),
        (b"\x1b[C", "right"),
        (b"\x1bOC", "right"),
        (b"\x1b[D", "left"),
        (b"\x1bOD", "left"),
        (b"\x1b[H", "home"),
        (b"\x1b[1~", "home"),
        (b"\x1bOH", "home"),
        (b"\x1b[F", "end"),
        (b"\x1b[4~", "end"),
        (b"\x1bOF", "end"),
        (b"\x1b[5~", "pgup"),
        (b"\x1b[6~", "pgdn"),
        (b"\x1b[3~", "delete"),
        (b"\x1b[Z", "shift-tab"),
        (b"\r", "enter"),
        (b"\n", "enter"),
        (b" ", "space"),
        (b"\t", "tab"),
        (b"\x7f", "backspace"),
        (b"\x08", "backspace"),
        (b"\x01", "ctrl-a"),
        (b"\x03", "ctrl-c"),
        (b"\x1a", "ctrl-z"),
        (b"a", "a"),
        (b"Z", "Z"),
        (b"~", "~"),
        ("é".as_bytes(), "é"),
        ("日".as_bytes(), "日"),
        ("😀".as_bytes(), "😀"),
        // Unknown ones, swallowed whole.
        (b"\x00", "unknown"),
        (b"\x1c", "unknown"),
        (b"\x1b[1;5A", "unknown"),
        (b"\x1b[15~", "unknown"),
        (b"\x1b[?1;2c", "unknown"),
        (b"\x1b[[A", "unknown"),
        (b"\x1bOP", "unknown"),
        (b"\x1b]11;rgb:0/0/0\x07", "unknown"),
        (b"\x1b]11;rgb:0/0/0\x1b\\", "unknown"),
        (b"\x1bP1$r0m\x1b\\", "unknown"),
        (b"\x1bx", "unknown"),
        (b"\x1b\r", "unknown"),
        (b"\x1b\xc3\xa9", "unknown"),
        (b"\xc2\x9b", "unknown"),
        (b"\xff", "unknown"),
        (b"\x80", "unknown"),
    ];

    /// The keys in `bytes`, if nothing follows them.
    fn keys(mut bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        while let Some((key, len)) = decode(bytes, true) {
            out.push(key);
            bytes = &bytes[len..];
        }
        assert!(bytes.is_empty(), "{bytes:?} gives no key");
        out
    }

    #[test]
    fn every_key() {
        for (bytes, name) in KEYS {
            let whole = Some((name.to_string(), bytes.len()));
            assert_eq!(decode(bytes, false), whole, "{bytes:?}");
            // Nothing that follows is part of it.
            for next in [&b"x"[..], b"\x1b[B", b" ", "é".as_bytes()] {
                let both = [*bytes, next].concat();
                assert_eq!(decode(&both, false), whole, "{both:?}");
            }
        }
        for b in 1..=26u8 {
            let name = decode(&[b], false).unwrap().0;
            match b {
                8 | 9 | 10 | 13 => assert!(!name.starts_with("ctrl")),
                _ => assert_eq!(name, format!("ctrl-{}", (b'a' + b - 1) as char)),
            }
        }
    }

    /// However a key is split, it is not complete before its last byte.
    #[test]
    fn split_keys() {
        for (bytes, _) in KEYS {
            for n in 0..bytes.len() {
                assert_eq!(decode(&bytes[..n], false), None, "{:?}", &bytes[..n]);
            }
        }
    }

    #[test]
    fn all_keys_in_a_row() {
        let bytes: Vec<u8> = KEYS.iter().flat_map(|(b, _)| b.iter().copied()).collect();
        let names: Vec<&str> = KEYS.iter().map(|(_, n)| *n).collect();
        assert_eq!(keys(&bytes), names);
    }

    #[test]
    fn nothing_follows() {
        assert_eq!(decode(b"", true), None);
        assert_eq!(keys(b"\x1b"), ["esc"]);
        assert_eq!(keys(b"\x1b\x1b"), ["esc", "esc"]);
        assert_eq!(keys(b"\x1b\x1b[A"), ["esc", "up"]);
        // Cut short.
        for cut in [
            &b"\x1b["[..],
            b"\x1b[1;",
            b"\x1bO",
            b"\x1b]0;x",
            b"\xe6\x97",
            b"\x1b\xe6",
        ] {
            assert_eq!(keys(cut), ["unknown"], "{cut:?}");
        }
    }

    #[test]
    fn broken_input() {
        // A key is not lost in what comes before it.
        assert_eq!(keys(b"\xc3A"), ["unknown", "A"]);
        assert_eq!(keys(b"\xe6\x97\x1b[A"), ["unknown", "up"]);
        assert_eq!(keys(b"\x1b[1\x1b[A"), ["unknown", "up"]);
        assert_eq!(keys(b"\x1b[1\x03"), ["unknown", "ctrl-c"]);
        assert_eq!(keys(b"\xed\xa0\x80"), ["unknown"; 3]);
        // Without end.
        let long = [&b"\x1b["[..], &[b'1'; 1000]].concat();
        assert_eq!(decode(&long, false), Some(("unknown".into(), MAX_SEQUENCE)));
        let long = [&b"\x1b]"[..], &[b'1'; 1000]].concat();
        assert_eq!(decode(&long, false), Some(("unknown".into(), MAX_SEQUENCE)));
    }

    #[test]
    fn widths() {
        let cases = [
            ("", 0),
            ("abc", 3),
            ("日本", 4),
            ("é", 1),
            ("e\u{301}", 1),
            ("😀", 2),
            // A family: one emoji of three. A flag: one of two.
            ("👨\u{200d}👩\u{200d}👧", 2),
            ("🇩🇪", 2),
            ("❤\u{fe0f}", 2),
            ("─│╭…", 4),
            ("\x1b[31mred\x1b[0m", 3),
            ("\x1b[38;2;1;2;3m日\x1b[39m本", 4),
            ("\x1b[2K\x1b[3A\r", 0),
            ("\x1b]8;;https://x.y\x1b\\link\x1b]8;;\x07", 4),
            ("\x1b(Bx\x1b7", 1),
            ("a\nb\tc", 3),
            ("\u{9b}x", 1),
            // Not complete, or none at all.
            ("a\x1b", 1),
            ("a\x1b[31", 1),
            ("a\x1b]0;title", 1),
            ("a\x1b[\nb", 2),
            ("a\x1bé", 2),
            ("a\x1b[é", 2),
        ];
        for (s, n) in cases {
            assert_eq!(width(s), n, "{s:?}");
        }
    }
}
