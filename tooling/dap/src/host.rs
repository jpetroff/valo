//! # The debug console as a host (`host.rs`)
//!
//! **What this file is:** a `valo_vm::host::Host` whose output goes to the
//! Debug Console. Under the debugger the adapter's stdout belongs to the
//! protocol, so the program cannot print there; each `print` becomes a DAP
//! `output` event instead. This is the payoff of routing every effect through
//! one door (`vm/src/host.rs`): the VM needs no change to be run by the
//! debugger.
//!
//! **Textbook chapter:** `docs/impl/13-debugger.md` (§13.5).
//!
//! ## Where to change things
//!
//! | I want to…                                   | Look at                                    |
//! |----------------------------------------------|--------------------------------------------|
//! | support a new effect                         | a new `Host` method → implement it here too |
//! | give the program real stdin                  | `read_line` (now: end of input; D6)         |
//! | give the program a terminal (`tty`, S35)     | the `Host` methods that are not here (D6)   |
//! | send output to the integrated terminal       | `runInTerminal` reverse request (README, D6) |
//! | change what tasks and commands do (S37)       | `share`, the `*_command` methods            |
//!
//! Tasks (`import task`) run in VMs of their own on worker threads; `share`
//! gives each a handle that prints to the same console. Only the main VM is
//! debugged: a breakpoint in code a task runs does not stop.

use std::io;
use std::sync::Arc;

use valo_vm::event::Notifier;
use valo_vm::host::Host;
use valo_vm::process;

use crate::protocol::Outbox;

/// Sends the program's output to the client as `output` events.
pub struct DapHost {
    out: Arc<Outbox>,
    /// Background commands (`$&(…)`), shared with the tasks' handles.
    procs: process::Shared,
    /// A task's handle: it does not end the background commands.
    worker: bool,
    /// Tasks that ended, for `next_event` (10.1): timers and tasks work
    /// under the debugger, keys do not.
    tasks: Notifier,
}

impl DapHost {
    /// A host writing through `out`.
    pub fn new(out: Arc<Outbox>) -> DapHost {
        DapHost {
            out,
            procs: process::Shared::default(),
            worker: false,
            tasks: Notifier::default(),
        }
    }
}

impl Drop for DapHost {
    fn drop(&mut self) {
        if !self.worker {
            process::shutdown(&self.procs);
        }
    }
}

impl Host for DapHost {
    fn write_stdout(&mut self, s: &str) -> io::Result<()> {
        self.out.output("stdout", s);
        Ok(())
    }

    fn write_stderr(&mut self, s: &str) -> io::Result<()> {
        self.out.output("stderr", s);
        Ok(())
    }

    /// The adapter's stdin carries the protocol, so there is no input for
    /// the program yet: `read_line` reports end of input. D6 runs the
    /// program in the integrated terminal instead (`runInTerminal`).
    fn read_line(&mut self) -> io::Result<Option<String>> {
        if self.worker {
            return Err(valo_vm::host::input_on_worker());
        }
        Ok(None)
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

    fn run_command(
        &mut self,
        cmds: &[Vec<String>],
        opts: &process::Options<'_>,
    ) -> io::Result<process::Output> {
        process::run(cmds, opts)
    }

    fn start_command(&mut self, cmds: &[Vec<String>]) -> io::Result<i64> {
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
        Some(Box::new(DapHost {
            out: Arc::clone(&self.out),
            procs: Arc::clone(&self.procs),
            worker: true,
            tasks: Notifier::default(),
        }))
    }

    fn notifier(&mut self) -> Option<Notifier> {
        Some(self.tasks.clone())
    }
}
