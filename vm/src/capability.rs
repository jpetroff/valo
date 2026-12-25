//! # Capabilities (`capability.rs`, 12.8)
//!
//! **What this file is:** the names of the parts of the standard library that
//! a build, a target or a host may lack: files, the network, tasks, …. Every
//! built-in that needs one says so (`NativeDef::cap`).
//!
//! **One rule, three places** — a program that uses something missing is
//! refused as early as possible:
//!
//! 1. *Compiling:* the target lacks it: E0508 at the line that uses it
//!    (`compiler/src/capabilities.rs`).
//! 2. *Loading:* this binary was built without it, or the host does not offer
//!    it (`Host::capabilities`): [`missing`], before any code runs.
//! 3. *Calling:* only for a capability the program declares optional
//!    (`Needs::optional`): R0502 (`Vm::call`).
//!
//! What needs no capability: output, everything pure (`fs::join`,
//! `tty::width`, `time::iso`), questions with a true answer everywhere
//! (`tty::size`, `js::available`) and `env::exit`. A capability says that the
//! function works, not that it succeeds: `tty::raw` without a terminal is
//! still an `err`.
//!
//! ## Where to change things
//!
//! | I want to…                     | Look at                                     |
//! |--------------------------------|---------------------------------------------|
//! | add a capability               | `caps!` below, a feature of the same name in the three `Cargo.toml` files |
//! | say what a system cannot do    | `Caps::supported`                           |
//! | say what a host offers         | `Host::capabilities` (`host.rs`)            |
//! | change which built-in needs what | the `cap` of its `NativeDef` (`builtins.rs`) |

use std::fmt;

use serde::{Deserialize, Serialize};

// RUST: a macro, so that a capability, its name and its Cargo feature are
// written once and cannot disagree.
macro_rules! caps {
    ($($(#[$doc:meta])* $cap:ident = $name:tt, $what:literal;)*) => {
        /// A part of the standard library that may be missing.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Cap {
            $($(#[$doc])* $cap,)*
        }

        impl Cap {
            /// Every capability.
            pub const ALL: &'static [Cap] = &[$(Cap::$cap,)*];

            /// Its name, also that of its Cargo feature.
            pub const fn name(self) -> &'static str {
                match self { $(Cap::$cap => $name,)* }
            }

            /// What it is, for messages.
            pub const fn what(self) -> &'static str {
                match self { $(Cap::$cap => $what,)* }
            }

            /// Whether this binary was built with it.
            pub const fn compiled(self) -> bool {
                match self { $(Cap::$cap => cfg!(feature = $name),)* }
            }
        }
    };
}

// The order is part of the bytecode format (`Caps` is a set of bits): add new
// ones at the end.
caps! {
    /// Reading standard input (`io::read_line`).
    Stdin = "stdin", "standard input";
    /// Files and folders.
    Fs = "fs", "files";
    /// Environment variables, arguments, the process.
    Env = "env", "the environment";
    /// Raw mode and keys.
    Tty = "tty", "terminal keys";
    /// Commands (`$(…)`, `proc`).
    Proc = "proc", "commands";
    /// Tasks on worker threads.
    Task = "task", "tasks";
    /// Servers and WebSockets.
    Net = "net", "the network";
    /// JavaScript.
    Js = "js", "JavaScript";
    /// The clock, and waiting.
    Time = "time", "time";
    /// Random numbers.
    Random = "random", "random numbers";
    /// JSON.
    Json = "json", "JSON";
}

impl fmt::Display for Cap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

/// A set of capabilities.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Caps(u32);

impl Caps {
    /// No capability.
    pub const NONE: Caps = Caps(0);
    /// Every capability.
    pub const ALL: Caps = Caps((1 << Cap::ALL.len()) - 1);

    /// The set of these.
    pub const fn of(caps: &[Cap]) -> Caps {
        // RUST: a `const fn` has no iterators yet, hence the counting loop.
        let mut set = Caps::NONE;
        let mut i = 0;
        while i < caps.len() {
            set = set.with(caps[i]);
            i += 1;
        }
        set
    }

    /// This set and `cap`.
    pub const fn with(self, cap: Cap) -> Caps {
        Caps(self.0 | 1 << cap as u8)
    }

    /// Whether `cap` is in the set.
    pub const fn has(self, cap: Cap) -> bool {
        self.0 & 1 << cap as u8 != 0
    }

    /// What is in both sets.
    pub const fn and(self, other: Caps) -> Caps {
        Caps(self.0 & other.0)
    }

    /// What is in either set.
    pub const fn or(self, other: Caps) -> Caps {
        Caps(self.0 | other.0)
    }

    /// This set without what is in `other`.
    pub const fn minus(self, other: Caps) -> Caps {
        Caps(self.0 & !other.0)
    }

    /// Whether the set is empty.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Its members, in the order of `Cap::ALL`.
    pub fn iter(self) -> impl Iterator<Item = Cap> {
        Cap::ALL.iter().copied().filter(move |c| self.has(*c))
    }

    /// The set as bits, for the header of a bytecode file.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// The set of these bits; `None` if one stands for no capability.
    pub const fn from_bits(bits: u32) -> Option<Caps> {
        if bits & !Caps::ALL.0 == 0 {
            Some(Caps(bits))
        } else {
            None
        }
    }

    /// The capabilities named in `list`, separated by commas; `Err` is a name
    /// that is none.
    pub fn parse(list: &str) -> Result<Caps, String> {
        let names = list.split(',').map(str::trim).filter(|n| !n.is_empty());
        names
            .map(|n| {
                let cap = Cap::ALL.iter().find(|c| c.name() == n);
                cap.copied().ok_or_else(|| n.to_string())
            })
            .try_fold(Caps::NONE, |set, cap| Ok(set.with(cap?)))
    }

    /// What this binary was built with.
    pub const fn compiled() -> Caps {
        let mut set = Caps::NONE;
        let mut i = 0;
        while i < Cap::ALL.len() {
            if Cap::ALL[i].compiled() {
                set = set.with(Cap::ALL[i]);
            }
            i += 1;
        }
        set
    }

    /// What valo can do on a system, named as in `cfg(target_family)`: a
    /// build script passes `CARGO_CFG_TARGET_FAMILY`. WebAssembly has no
    /// processes, no threads and no sockets valo can use.
    pub fn supported(family: &str) -> Caps {
        match family.split(',').any(|f| f == "wasm") {
            true => Caps::ALL.minus(Caps::of(&[Cap::Proc, Cap::Task, Cap::Net])),
            false => Caps::ALL,
        }
    }

    /// What this binary can do on this system. `js` is among it: whether
    /// there is JavaScript, the host knows.
    pub fn here() -> Caps {
        let family = if cfg!(target_family = "wasm") {
            "wasm"
        } else {
            ""
        };
        Caps::compiled().and(Caps::supported(family))
    }
}

impl fmt::Display for Caps {
    /// `fs, net`, or `none`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("none");
        }
        for (i, cap) in self.iter().enumerate() {
            let sep = if i == 0 { "" } else { ", " };
            write!(f, "{sep}{cap}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Caps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Caps({self})")
    }
}

/// What a program needs, recorded by the compiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Needs {
    /// It does not start without these.
    pub required: Caps,
    /// It starts without these; a call that needs one is then R0502.
    pub optional: Caps,
}

/// Who lacks a capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lacks {
    /// This binary was built without it, or the system cannot do it.
    Build,
    /// The host does not offer it.
    Host,
}

/// A capability that a program needs and does not get.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing {
    /// Which.
    pub cap: Cap,
    /// Why.
    pub lacks: Lacks,
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (cap, what) = (self.cap, self.cap.what());
        match self.lacks {
            Lacks::Build => write!(f, "this build of valo has no {} (`{cap}`)", bare(what)),
            Lacks::Host => write!(f, "the host does not offer {what} (`{cap}`)"),
        }
    }
}

/// `what` after "no": `no network`.
fn bare(what: &str) -> &str {
    what.strip_prefix("the ").unwrap_or(what)
}

/// What of `required` a program does not get from a host that offers
/// `offered`.
pub fn missing(required: Caps, offered: Caps) -> Vec<Missing> {
    let here = Caps::here();
    required
        .minus(here.and(offered))
        .iter()
        .map(|cap| Missing {
            cap,
            lacks: match here.has(cap) {
                true => Lacks::Host,
                false => Lacks::Build,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets() {
        let set = Caps::of(&[Cap::Net, Cap::Fs]);
        assert_eq!(set.to_string(), "fs, net");
        assert_eq!(Caps::parse(" net,fs,"), Ok(set));
        assert_eq!(Caps::parse("fs,nets"), Err("nets".into()));
        assert!(set.has(Cap::Fs) && !set.has(Cap::Tty));
        assert_eq!(set.minus(Caps::of(&[Cap::Fs])).to_string(), "net");
        assert_eq!(Caps::ALL.iter().count(), Cap::ALL.len());
        assert_eq!(Caps::NONE.to_string(), "none");
        assert_eq!(Caps::from_bits(set.bits()), Some(set));
        assert_eq!(Caps::from_bits(1 << 31), None);
    }

    /// The bits are written into bytecode files: they must not move.
    #[test]
    fn bits_are_stable() {
        let names: Vec<&str> = Cap::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(
            names,
            [
                "stdin", "fs", "env", "tty", "proc", "task", "net", "js", "time", "random", "json"
            ]
        );
    }

    #[test]
    fn who_lacks_it() {
        assert!(missing(Caps::NONE, Caps::NONE).is_empty());
        for m in missing(Caps::ALL, Caps::NONE) {
            let lacks = if Caps::here().has(m.cap) {
                Lacks::Host
            } else {
                Lacks::Build
            };
            assert_eq!(m.lacks, lacks, "{}", m.cap);
        }
        let net = |lacks| {
            let cap = Cap::Net;
            Missing { cap, lacks }.to_string()
        };
        assert_eq!(
            net(Lacks::Build),
            "this build of valo has no network (`net`)"
        );
        assert_eq!(
            net(Lacks::Host),
            "the host does not offer the network (`net`)"
        );
    }

    #[test]
    fn webassembly() {
        assert_eq!(
            Caps::ALL.minus(Caps::supported("wasm")).to_string(),
            "proc, task, net"
        );
        assert_eq!(Caps::supported("unix"), Caps::ALL);
    }
}
