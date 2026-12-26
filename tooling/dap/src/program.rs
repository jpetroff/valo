//! # The program thread and its debug hook (`program.rs`)
//!
//! **What this file is:** everything that runs on the thread of the valo
//! program. `run_program` compiles and runs it like `valo FILE`; when
//! debugging, it attaches `DapHook` to the VM. The VM calls the hook at
//! every line start (`valo_vm::debug`); the hook checks for breakpoints and
//! pause requests, and to *stop* it tells the session (`Input::Stopped`) and
//! then blocks, answering `Command`s until one lets the program go on.
//!
//! ```text
//!  session thread                         program thread (VM)
//!   │  setBreakpoints → Shared.breakpoints   │ on_line(view, 3): line 3 has a breakpoint
//!   │ ◀────────── Input::Stopped {breakpoint} │ … blocks on `cmds`
//!   │ ── Command::StackTrace {reply} ───────▶ │ reads VmView, replies with JSON
//!   │ ── Command::Continue ─────────────────▶ │ returns Resume::Continue
//!   │  pause → Shared.pause = true           │ next line start: Input::Stopped {pause}
//!   │ ── Command::Step(Over) ───────────────▶ │ remembers (Over, depth 2), runs on;
//!   │ ◀────────────── Input::Stopped {step} ── │ … stops at the next line start at depth ≤ 2
//!   │ ◀───────── Input::Stopped {exception} ── │ on_error: R0102, frames still intact
//! ```
//!
//! Values in the VM use `Rc`, which cannot cross threads, so the hook turns
//! everything the session asks for into JSON *here*, on the VM's thread.
//!
//! **Textbook chapter:** `docs/impl/13-debugger.md` (§13.5). Roadmap:
//! `tooling/dap/README.md` (D1).
//!
//! ## Where to change things
//!
//! | I want to…                               | Look at                                        |
//! |------------------------------------------|------------------------------------------------|
//! | a new thing to ask a paused program       | a `Command` variant + an arm in `DapHook::wait` |
//! | how values look in the Variables view     | `DapHook::variable_json`; expanded: `inspect.rs` |
//! | a new reason to stop                      | `DapHook::on_line`, `DapHook::on_error`         |
//! | what hovering a name shows               | `DapHook::lookup`                               |
//! | what the exception widget says            | `DapHook::exception`                            |
//! | how stepping decides where to stop        | `Step`, `DapHook::step_done`                    |
//! | how frames look in the Call Stack view    | `DapHook::stack_trace`                          |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `AtomicBool` — a flag two threads may read and write without a lock.
//! - `Mutex<BTreeMap<…>>` — the breakpoint table, replaced by the session
//!   while the program runs.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use valo_compiler::modules::Module;
use valo_compiler::span::{SourceMap, Span};
use valo_compiler::{CompileOptions, compile_modules, diagnostic};
use valo_vm::debug::{DebugHook, LinePos, Resume, Variable, VmView};
use valo_vm::error::{ErrorKind, RuntimeError};
use valo_vm::host::Host;
use valo_vm::runner::render_history;
use valo_vm::value::Value as VmValue;
use valo_vm::vm::{Options as VmOptions, Vm, field, index};

use crate::breakpoints::{Breakpoint, Part, Reached};
use crate::host::DapHost;
use crate::inspect::{self, Cell};
use crate::names::{At, FnId, Names, Path, Step as PathStep};
use crate::protocol::Outbox;
use crate::session::Input;

/// Exit codes, as the `valo` CLI uses them (`docs/impl/09-driver-and-cli.md`),
/// plus 130 for "stopped by the user" (the shell's code for Ctrl+C).
pub const EXIT_RUNTIME: i32 = 1;
pub const EXIT_COMPILE: i32 = 2;
pub const EXIT_INTERRUPTED: i32 = 130;

/// Requests from the session to a stopped program.
#[derive(Debug)]
pub enum Command {
    /// Run on.
    Continue,
    /// Describe frames `start..start + levels` (`levels == 0`: all) as a
    /// DAP `stackTrace` response body.
    StackTrace {
        start: usize,
        levels: usize,
        reply: Sender<Value>,
    },
    /// Run until the step is done (`next`, `stepIn`, `stepOut`).
    Step(StepKind),
    /// The scopes of a frame as a DAP `scopes` response body.
    Scopes { frame: usize, reply: Sender<Value> },
    /// The children of a `variablesReference` (`GLOBALS_REF`,
    /// `locals_ref(frame)` or `captures_ref(frame)`) as a DAP `variables`
    /// response body. `start` and `count` are the page of a big value.
    Variables {
        reference: i64,
        start: usize,
        count: usize,
        reply: Sender<Value>,
    },
    /// Read a path (`names::Path`) in frame `frame` (`None`: globals only).
    /// `at` is where the text stands in the source, if the client knows;
    /// `whole`: do not cut a long value.
    Evaluate {
        frame: Option<usize>,
        text: String,
        at: Option<At>,
        whole: bool,
        reply: Sender<Evaluated>,
    },
    /// End the program (Stop button).
    Abort,
}

/// The answer to `Command::Evaluate`.
#[derive(Debug, Clone, PartialEq)]
pub enum Evaluated {
    /// A DAP `evaluate` response body.
    Value(Value),
    /// A variable of the program that has no value here, and why.
    NoValue(String),
    /// Not a variable, or not a path.
    Unknown(String),
}

/// What reading a path in a paused program gives (as `Evaluated`).
enum Found {
    Value(VmValue),
    /// Why, and a hint what to do about it while the program is stopped.
    NoValue(String, String),
    Unknown(String),
}

/// `variablesReference` of the Globals scope.
pub const GLOBALS_REF: i64 = 1;

/// `variablesReference` of the Globals scope of a frame whose code is in
/// file `file`. A module sees its own globals under their short names.
pub fn globals_ref(file: usize) -> i64 {
    match file {
        0 => GLOBALS_REF,
        _ => LOOP_REF - file as i64,
    }
}

/// `variablesReference` of the Locals scope of frame `i` (innermost = 0).
/// References only need to stay valid while the program is stopped.
pub fn locals_ref(frame: usize) -> i64 {
    2 + 2 * frame as i64
}

/// `variablesReference` of the Closure scope (captured values, M6) of
/// frame `i`.
pub fn captures_ref(frame: usize) -> i64 {
    3 + 2 * frame as i64
}

/// `variablesReference` of the Loop scope: the `with` loop that runs (S38).
pub const LOOP_REF: i64 = LIST_REF_BASE - 1;

/// First `variablesReference` of an expandable value (M8); far above the
/// scope references (`locals_ref` of frame 200 000 is about 400 000).
pub const LIST_REF_BASE: i64 = 1 << 30;

/// The `valueLocationReference` of a position in the source map (`0` means
/// "none" in DAP).
pub fn location_ref(pos: u32) -> i64 {
    i64::from(pos) + 1
}

/// First stack-frame id of the `<native map>` label frames (M8); odd, so
/// `scopes` treats them like the other label frames (no scopes).
const NATIVE_FRAME_ID_BASE: i64 = (1 << 30) + 1;

/// The three DAP steps. All of them stop at a *line start*
/// (`valo_vm::debug`); they differ in which call depths count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// `stepIn`: the next line start anywhere, entering calls.
    In,
    /// `next` (step over): the next line start in this frame or a caller.
    Over,
    /// `stepOut`: the next line start in a caller.
    Out,
}

/// A step in progress: its kind and the call depth when it began.
#[derive(Debug, Clone, Copy)]
struct Step {
    kind: StepKind,
    depth: usize,
}

/// The last line of `text` that is not blank (1-based; 0 for an empty
/// text). Code generation gives the implicit end of `<main>` (`LOADUNIT;
/// RETURN`) a span at the very end of the file, which is a line after
/// this one; the debugger never stops there or places breakpoints there.
pub fn last_code_line(text: &str) -> u32 {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .last()
        .map_or(0, |(i, _)| i as u32 + 1)
}

/// State the session changes while the program runs.
#[derive(Debug, Default)]
pub struct Shared {
    /// Breakpoints and logpoints, by place.
    pub breakpoints: Mutex<BTreeMap<LinePos, Breakpoint>>,
    /// Stop at the next line start (`pause`).
    pub pause: AtomicBool,
    /// End the program at the next line start (`terminate`, `disconnect`).
    pub abort: AtomicBool,
    /// Exception filter `runtime`: stop at runtime errors (except failed
    /// asserts). Off until `setExceptionBreakpoints` turns it on.
    pub break_on_error: AtomicBool,
    /// Exception filter `assert`: stop at failed `assert`s (R0701).
    pub break_on_assert: AtomicBool,
}

/// A runtime error the program stopped at, for the `stopped` event and the
/// `exceptionInfo` request (plain strings: they cross to the session thread).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    /// The error code, `R0102`.
    pub id: String,
    /// The message as `valo FILE` prints it, with notes (`left: …`).
    pub description: String,
    /// The rest of what `valo FILE` prints: where an `err` came from and the
    /// stack trace.
    pub trace: String,
}

/// What to run, and how.
pub struct Launch {
    /// The program's source files; their names (the path as given in
    /// `launch`) are used in error messages.
    pub sm: SourceMap,
    /// The parsed files, the main one last.
    pub modules: Vec<Module>,
    /// The DAP `Source` object of each file, for stack frames: `{name, path}`.
    pub sources: Vec<Value>,
    /// `false` for Run Without Debugging: no hook, full speed.
    pub debug: bool,
    /// Pause before the first line (`stopOnEntry`).
    pub stop_on_entry: bool,
}

/// Compile and run the program, as `valo FILE` does, with output going to
/// the Debug Console. Returns the exit code.
///
/// It compiles again (`launch` compiled once to report errors early): a
/// compiled `Program` holds `Rc` pointers, so it must be built on the thread
/// that runs it.
pub fn run_program(
    launch: Launch,
    out: &Arc<Outbox>,
    shared: &Shared,
    tx: Sender<Input>,
    cmds: Receiver<Command>,
) -> i32 {
    let sm = launch.sm;
    let program = match compile_modules(&launch.modules, &sm, CompileOptions::native()) {
        Ok(p) => p,
        Err(diags) => {
            out.output("stderr", &diagnostic::render(&sm, &diags, false));
            return EXIT_COMPILE;
        }
    };
    let mut module_names = vec![None; sm.files().len()];
    for m in launch.modules {
        module_names[m.file] = m.name;
    }
    let mut hook = DapHook {
        sm: &sm,
        sources: launch.sources,
        module_names,
        names: Names::new(&program),
        last_lines: sm.files().iter().map(|f| last_code_line(&f.text)).collect(),
        shared,
        out,
        tx,
        cmds,
        entry: launch.stop_on_entry,
        step: None,
        expandable: Vec::new(),
    };
    let mut host = DapHost::new(Arc::clone(out));
    let mut vm = Vm::new(&mut host, VmOptions::default());
    if launch.debug {
        vm.set_hook(&mut hook);
    }
    let result = vm.run(&program);
    drop(vm);
    match result {
        Ok(_) => 0,
        Err(err) if err.kind == ErrorKind::Interrupted => EXIT_INTERRUPTED,
        Err(err) if err.exit_code().is_some() => err.exit_code().map_or(0, i32::from),
        Err(err) => {
            let _ = host.write_stderr(&diagnostic::render_runtime(&sm, &err, false));
            EXIT_RUNTIME
        }
    }
}

/// The debugger inside the VM.
struct DapHook<'a> {
    /// For character-based line/column of spans.
    sm: &'a SourceMap,
    /// The DAP `Source` of each file.
    sources: Vec<Value>,
    /// Name of the module in each file (`None`: the main file).
    module_names: Vec<Option<String>>,
    /// Which function each variable belongs to.
    names: Names,
    /// Per file: lines after this one hold no code of the user
    /// (`last_code_line`).
    last_lines: Vec<u32>,
    shared: &'a Shared,
    /// The Debug Console, for logpoints.
    out: &'a Outbox,
    /// To the session: `Input::Stopped`.
    tx: Sender<Input>,
    /// From the session, while stopped.
    cmds: Receiver<Command>,
    /// `stopOnEntry`: stop at the first line of the main file. (Imported
    /// modules run before it.)
    entry: bool,
    /// The step in progress, if any.
    step: Option<Step>,
    /// Values shown during this stop that expand (`inspect::expands`): value
    /// `k` has `variablesReference` `LIST_REF_BASE + k`. Cleared on resume.
    expandable: Vec<(VmValue, Option<String>)>,
}

impl DebugHook for DapHook<'_> {
    fn on_line(&mut self, vm: &VmView<'_>, at: LinePos) -> Resume {
        if self.shared.abort.load(Ordering::SeqCst) {
            return Resume::Abort;
        }
        if at.line > self.last_lines[at.file] {
            return Resume::Continue; // the implicit end of `<main>`
        }
        // Imported modules run first, and cannot call the main file.
        let entry = self.entry && at.file == 0;
        if entry {
            self.entry = false;
        }
        // Reasons in priority order. A breakpoint met while stepping over a
        // call wins, and any stop ends the step (as in every debugger).
        let breakpoint = self
            .shared
            .breakpoints
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(&at)
            .map_or(Reached::Nothing, Breakpoint::reach);
        // A logpoint is no stop: a step or a pause goes on past it.
        if let Reached::Log(message) = &breakpoint {
            self.log(vm, at, message);
        }
        // `swap` also clears a pause request that this stop answers.
        let pause = self.shared.pause.swap(false, Ordering::SeqCst);
        let (reason, hit) = if entry {
            ("entry", None)
        } else if pause {
            ("pause", None)
        } else if let Reached::Stop(id) = breakpoint {
            ("breakpoint", Some(id))
        } else if self.step_done(vm) {
            ("step", None)
        } else {
            return Resume::Continue;
        };
        self.step = None;
        let stopped = Input::Stopped {
            reason,
            hit,
            exception: None,
        };
        if self.tx.send(stopped).is_err() {
            return Resume::Abort; // session gone
        }
        self.wait(vm)
    }

    /// A runtime error, before unwinding (D4): stop if its exception filter
    /// is on. Whatever the user does next (continue, step, stop), the error
    /// then ends the program as usual.
    fn on_error(&mut self, vm: &VmView<'_>, err: &RuntimeError) {
        let filter = if err.kind == ErrorKind::AssertionFailed {
            &self.shared.break_on_assert
        } else {
            &self.shared.break_on_error
        };
        if self.shared.abort.load(Ordering::SeqCst) || !filter.load(Ordering::SeqCst) {
            return;
        }
        self.step = None;
        let stopped = Input::Stopped {
            reason: "exception",
            hit: None,
            exception: Some(self.exception(vm, err)),
        };
        if self.tx.send(stopped).is_ok() {
            self.wait(vm);
        }
    }
}

impl DapHook<'_> {
    /// Write the message of a logpoint, with a link to its line.
    fn log(&self, vm: &VmView<'_>, at: LinePos, message: &[Part]) {
        let mut text = String::new();
        for part in message {
            match part {
                Part::Text(t) => text.push_str(t),
                // As `'{x}'` in valo: a str without quotes.
                Part::Path(path) => match self.read_text(vm, path) {
                    Found::Value(v) => text.push_str(&v.to_string()),
                    Found::NoValue(why, _) | Found::Unknown(why) => {
                        text.push_str(&format!("{{{why}}}"));
                    }
                },
            }
        }
        text.push('\n');
        self.out.event(
            "output",
            json!({ "category": "console", "output": text,
                    "source": self.sources[at.file], "line": at.line }),
        );
    }

    /// The error as `valo FILE` prints its first lines: a failed `assert`
    /// quotes its source text (the span of the failing instruction), and
    /// notes such as `left: 4` follow on their own lines.
    fn exception(&self, vm: &VmView<'_>, err: &RuntimeError) -> Exception {
        let mut description = err.message.clone();
        if err.kind == ErrorKind::AssertionFailed {
            if let Some(f) = vm.frame(0) {
                let span = Span::new(f.span.start as usize, f.span.end as usize);
                description.push_str(": ");
                description.push_str(self.sm.slice(span));
            }
        }
        // R0601 (M7): the err's context chain; its origin is in the trace.
        if let Some(trail) = &err.trail {
            for msg in trail.context.iter().rev() {
                description.push_str(&format!("\ncontext: {msg}"));
            }
        }
        for note in &err.notes {
            description.push('\n');
            description.push_str(note);
        }
        Exception {
            id: err.kind.code().to_string(),
            description,
            trace: self.trace(vm, err),
        }
    }

    /// The history of an error that is about to end the program, in the
    /// words of `valo FILE`, without what `description` says already. The
    /// frames of a task that failed come first (`err.trace`).
    fn trace(&self, vm: &VmView<'_>, err: &RuntimeError) -> String {
        let mut err = err.clone();
        err.trace.extend(vm.trace());
        err.notes.clear();
        if let Some(trail) = &mut err.trail {
            trail.context.clear();
        }
        let mut out = String::new();
        render_history(&mut out, &err, &|pos| {
            let file = self.sm.file_at(pos);
            let (line, col) = file.line_col(pos);
            format!("{}:{line}:{col}", file.name)
        });
        out
    }

    /// Does this line start finish the step in progress?
    ///
    /// | step  | stops where the call depth is…  |
    /// |-------|---------------------------------|
    /// | In    | anything                        |
    /// | Over  | ≤ the depth when it began       |
    /// | Out   | < the depth when it began       |
    ///
    /// A tail call (M5) replaces its frame without changing the depth, so
    /// stepping over one stops in the callee: the caller is really gone.
    fn step_done(&self, vm: &VmView<'_>) -> bool {
        match self.step {
            None => false,
            Some(Step { kind, depth }) => match kind {
                StepKind::In => true,
                StepKind::Over => vm.depth() <= depth,
                StepKind::Out => vm.depth() < depth,
            },
        }
    }

    /// Stopped: serve the session until it lets the program go on.
    fn wait(&mut self, vm: &VmView<'_>) -> Resume {
        let resume = self.serve(vm);
        // Variable references are only valid while stopped.
        self.expandable.clear();
        resume
    }

    /// The command loop of `wait`.
    fn serve(&mut self, vm: &VmView<'_>) -> Resume {
        loop {
            match self.cmds.recv() {
                Ok(Command::Continue) => return Resume::Continue,
                Ok(Command::Step(kind)) => {
                    self.step = Some(Step {
                        kind,
                        depth: vm.depth(),
                    });
                    return Resume::Continue;
                }
                Ok(Command::Variables {
                    reference,
                    start,
                    count,
                    reply,
                }) => {
                    let vars = if reference >= LIST_REF_BASE {
                        self.rows(reference, start, count)
                    } else {
                        self.scope_rows(vm, reference)
                    };
                    let _ = reply.send(json!({ "variables": vars }));
                }
                Ok(Command::Scopes { frame, reply }) => {
                    let _ = reply.send(self.scopes(vm, frame));
                }
                Ok(Command::Evaluate {
                    frame,
                    text,
                    at,
                    whole,
                    reply,
                }) => {
                    let _ = reply.send(self.evaluate(vm, frame, &text, at, whole));
                }
                Ok(Command::StackTrace {
                    start,
                    levels,
                    reply,
                }) => {
                    let _ = reply.send(self.stack_trace(vm, start, levels));
                }
                // `Err`: the session hung up.
                Ok(Command::Abort) | Err(_) => return Resume::Abort,
            }
        }
    }

    /// The scopes of a frame: its locals, what its function captured (M6),
    /// the `with` loop that runs (S38), both only if there are any, and the
    /// globals.
    fn scopes(&self, vm: &VmView<'_>, frame: usize) -> Value {
        let mut scopes = vec![json!({
            "name": "Locals", "presentationHint": "locals",
            "variablesReference": locals_ref(frame), "expensive": false,
        })];
        let mut add = |name: &str, reference: i64| {
            scopes
                .push(json!({ "name": name, "variablesReference": reference, "expensive": false }));
        };
        if !vm.captures(frame).is_empty() {
            add("Closure", captures_ref(frame));
        }
        if !vm.running_loop().is_empty() {
            add("Loop", LOOP_REF);
        }
        add("Globals", globals_ref(self.file_of(vm, Some(frame))));
        json!({ "scopes": scopes })
    }

    /// The file that the code of a frame is in; `None`: the main file.
    fn file_of(&self, vm: &VmView<'_>, frame: Option<usize>) -> usize {
        frame
            .and_then(|i| vm.frame(i))
            .map_or(0, |f| self.sm.file_index(f.span.start))
    }

    /// The file of a `globals_ref`.
    fn globals_file(&self, reference: i64) -> Option<usize> {
        (0..self.module_names.len()).find(|&file| globals_ref(file) == reference)
    }

    /// The globals as the code of a file sees them, its own first. In a
    /// module, `limit` is its own `json::limit`; those of the main file,
    /// which it cannot see, are left out, as they may have the same names.
    fn globals(&self, vm: &VmView<'_>, file: usize) -> Vec<Variable> {
        let (mut others, main): (Vec<_>, Vec<_>) = vm
            .globals()
            .into_iter()
            .partition(|v| v.name.contains("::"));
        let own = match &self.module_names[file] {
            None => main,
            Some(module) => {
                let prefix = format!("{module}::");
                let (own, rest): (Vec<_>, Vec<_>) = others
                    .into_iter()
                    .partition(|v| v.name.starts_with(&prefix));
                others = rest;
                own.into_iter()
                    .map(|v| Variable {
                        name: v.name[prefix.len()..].into(),
                        value: v.value,
                    })
                    .collect()
            }
        };
        own.into_iter().chain(others).collect()
    }

    /// Hover, Watch and the Debug Console: the value of a path.
    fn evaluate(
        &mut self,
        vm: &VmView<'_>,
        frame: Option<usize>,
        text: &str,
        at: Option<At>,
        whole: bool,
    ) -> Evaluated {
        let Some(path) = Path::parse(text) else {
            return Evaluated::Unknown(
                "only names, fields and indexes can be read here (`x`, `x.field`, `x[0]`)".into(),
            );
        };
        match self.read(vm, frame, &path, at) {
            Found::Value(value) => {
                let mut body = self.variable_json(text, &value, Some(text.to_string()));
                body["result"] = body["value"].take();
                if whole {
                    body["result"] = json!(value.repr());
                }
                Evaluated::Value(body)
            }
            Found::NoValue(why, hint) => Evaluated::NoValue(why + &hint),
            Found::Unknown(why) => Evaluated::Unknown(why),
        }
    }

    /// The value of a path in the running function (logpoints).
    fn read_text(&self, vm: &VmView<'_>, path: &str) -> Found {
        match Path::parse(path) {
            Some(path) => self.read(vm, Some(0), &path, None),
            None => Found::Unknown("not a path".into()),
        }
    }

    /// Read a path as the program would, without running any of its code.
    fn read(&self, vm: &VmView<'_>, frame: Option<usize>, path: &Path, at: Option<At>) -> Found {
        let mut value = match self.lookup(vm, frame, &path.name, at) {
            Found::Value(v) => v,
            other => return other,
        };
        for step in &path.steps {
            let next = match step {
                PathStep::Field(name) => field(&value, name),
                PathStep::Index(i) => index(&value, i),
                PathStep::IndexPath(p) => match self.read(vm, frame, p, at) {
                    Found::Value(i) => index(&value, &i),
                    other => return other,
                },
            };
            value = match next {
                Ok(v) => v,
                Err(e) => return Found::NoValue(e.message, String::new()),
            };
        }
        Found::Value(value)
    }

    /// What `name` means in a frame. Names have lexical scope: the function
    /// around the text (`at`; else the frame's) decides whose variable it is.
    ///
    /// | the variable belongs to…       | its value is                         |
    /// |--------------------------------|--------------------------------------|
    /// | the frame's function           | in its locals, once its `let` ran    |
    /// | a function around that         | in its captures, if it uses the name |
    /// | another one (a lambda inside)  | not here                             |
    /// | no function                    | a global                             |
    fn lookup(&self, vm: &VmView<'_>, frame: Option<usize>, name: &str, at: Option<At>) -> Found {
        let find = |all: Vec<Variable>| all.into_iter().find(|v| *v.name == *name);
        let running = frame.and_then(|i| {
            let f = vm.function(i)?;
            Some((i, f, self.names.id(&f.proto)?))
        });
        let mut missing = None;
        if let Some((i, f, here)) = running {
            let from = at.and_then(|at| self.names.fn_at(self.sm, at));
            let owner = self.names.owner(from.unwrap_or(here), name);
            match owner {
                Some(o) if o == here => {
                    if let Some(v) = find(vm.locals(i)) {
                        return Found::Value(v.value);
                    }
                    missing = Some(format!("`{name}` has no value yet"));
                }
                Some(o) if self.names.encloses(o, here) => {
                    return match find(vm.captures(i)) {
                        Some(v) => Found::Value(v.value),
                        None if self.names.is_called(here, name, o) => {
                            Found::Value(VmValue::Closure(Rc::clone(f)))
                        }
                        None => Found::NoValue(
                            format!("`{name}` is not captured by `{}`", f.proto.name),
                            self.where_to_look(vm, o),
                        ),
                    };
                }
                Some(o) => return self.elsewhere(vm, o, name),
                None => {}
            }
        }
        let global = self.global_name(vm, frame, name);
        if let Some(v) = vm.globals().into_iter().find(|v| *v.name == *global) {
            return Found::Value(v.value);
        }
        if vm.declares_global(&global) {
            missing = Some(format!("`{name}` has no value yet"));
        }
        if let Some(why) = missing {
            return Found::NoValue(why, String::new());
        }
        // Without a place in the source: perhaps a variable of a lambda.
        match (running, at) {
            (Some((_, _, here)), None) => match self.names.anywhere(here, name) {
                Some(o) => self.elsewhere(vm, o, name),
                None => Found::Unknown(format!("`{name}` is not defined here")),
            },
            _ => Found::Unknown(format!("`{name}` is not defined here")),
        }
    }

    /// `name` is a variable of function `owner`, not of the frame.
    fn elsewhere(&self, vm: &VmView<'_>, owner: FnId, name: &str) -> Found {
        let hint = self.where_to_look(vm, owner);
        let gone = match hint.is_empty() {
            true => ", which is not running",
            false => "",
        };
        let owner = self.names.name(owner);
        Found::NoValue(format!("`{name}` is a variable of `{owner}`{gone}"), hint)
    }

    /// A hint if function `f` runs in another frame of the stack.
    fn where_to_look(&self, vm: &VmView<'_>, f: FnId) -> String {
        // Deep recursion: the frames a user would scroll to.
        let runs = |i| vm.function(i).and_then(|c| self.names.id(&c.proto)) == Some(f);
        if (0..vm.depth().min(1000)).any(runs) {
            format!(
                ": select `{}` in the Call Stack to see it",
                self.names.name(f)
            )
        } else {
            String::new()
        }
    }

    /// What the global slot of `name` is called, seen from a frame: a
    /// module's own `limit` is `json::limit`.
    fn global_name(&self, vm: &VmView<'_>, frame: Option<usize>, name: &str) -> String {
        match &self.module_names[self.file_of(vm, frame)] {
            Some(m) if !name.contains("::") => format!("{m}::{name}"),
            _ => name.to_string(),
        }
    }

    /// A `stackTrace` response body. Frame `i` (innermost first) gets id
    /// `2i`; a frame that replaced others through tail calls is followed by
    /// a grey label frame (id `2i + 1`), as `valo FILE` prints
    /// "(... N tail calls elided ...)".
    fn stack_trace(&self, vm: &VmView<'_>, start: usize, levels: usize) -> Value {
        let want = if levels == 0 {
            usize::MAX
        } else {
            start.saturating_add(levels)
        };
        let mut shown = Vec::new();
        let mut total = 0;
        let mut natives = 0;
        for i in 0..vm.depth() {
            let Some(f) = vm.frame(i) else { break };
            // Built-ins between a callback and its caller (M8), as grey
            // labels like `valo FILE`'s `<native map>` trace lines.
            for name in vm.natives_called_by(i) {
                total += 1;
                if shown.len() < want {
                    shown.push(json!({
                        "id": NATIVE_FRAME_ID_BASE + 2 * natives,
                        "name": &*name,
                        "line": 0,
                        "column": 0,
                        "presentationHint": "label",
                    }));
                }
                natives += 1;
            }
            total += 1 + usize::from(f.tail_calls > 0);
            if shown.len() >= want {
                continue; // only counting now (deep recursion: 200 000 frames)
            }
            let file = self.sm.file_index(f.span.start);
            let (line, column) = self.sm.files()[file].line_col(f.span.start);
            // `<lambda@3:9> in outer`
            let running = vm.function(i).and_then(|c| self.names.id(&c.proto));
            let name = match running.and_then(|id| self.names.home(id)) {
                Some(home) => format!("{} in {home}", f.name),
                None => f.name.to_string(),
            };
            shown.push(json!({
                "id": 2 * i,
                "name": name,
                "source": self.sources[file],
                "line": line,
                "column": column,
            }));
            if f.tail_calls > 0 {
                let s = if f.tail_calls == 1 { "" } else { "s" };
                shown.push(json!({
                    "id": 2 * i + 1,
                    "name": format!("… {} tail call{s} elided …", f.tail_calls),
                    "line": 0,
                    "column": 0,
                    "presentationHint": "label",
                }));
            }
        }
        let frames: Vec<Value> = shown.into_iter().skip(start).take(want - start).collect();
        json!({ "stackFrames": frames, "totalFrames": total })
    }
}

impl DapHook<'_> {
    /// A DAP `Variable`: name, value as `print` shows it, type name. A value
    /// with parts gets a `variablesReference`, so the UI can expand it; a
    /// function gets a link to its definition (`locations`). `path` is how
    /// source code reads the value (`rows[0].id`), if it can: "Add to Watch"
    /// and "Copy Value" evaluate it.
    fn variable_json(&mut self, name: &str, v: &VmValue, path: Option<String>) -> Value {
        let value = match v {
            // An omitted parameter whose default the prologue has not computed.
            VmValue::Missing => "(default not computed yet)".to_string(),
            // Strings quoted (`'hi'`), as inside other values (M7).
            other => inspect::shown(other),
        };
        // Not every step is a path: a dict may have the key `(1, 2)`.
        let path = path.filter(|p| Path::parse(p).is_some());
        let mut json = json!({
            "name": name,
            "value": value,
            "type": v.type_name(),
            "variablesReference": 0,
        });
        if let Some(path) = &path {
            json["evaluateName"] = json!(path);
        }
        if inspect::expands(v) {
            json["variablesReference"] = json!(LIST_REF_BASE + self.expandable.len() as i64);
            self.expandable.push((v.clone(), path));
        }
        if let Some(parts) = inspect::paged(v) {
            json["indexedVariables"] = json!(parts);
        }
        if let Some(f) = inspect::as_function(v) {
            json["valueLocationReference"] = json!(location_ref(f.proto.def_span.start));
        }
        json
    }

    /// The rows of a scope.
    fn scope_rows(&mut self, vm: &VmView<'_>, reference: i64) -> Vec<Value> {
        let vars = if let Some(file) = self.globals_file(reference) {
            self.globals(vm, file)
        } else {
            match usize::try_from(reference - locals_ref(0)) {
                _ if reference == LOOP_REF => vm.running_loop(),
                Ok(k) if k % 2 == 0 => vm.locals(k / 2),
                Ok(k) => vm.captures(k / 2),
                Err(_) => Vec::new(),
            }
        };
        // What the Loop scope lists are no variables.
        let path = |v: &Variable| (reference != LOOP_REF).then(|| v.name.to_string());
        vars.iter()
            .map(|v| self.variable_json(&v.name, &v.value, path(v)))
            .collect()
    }

    /// The rows under an expanded value (`inspect::children`).
    fn rows(&mut self, reference: i64, start: usize, count: usize) -> Vec<Value> {
        let k = usize::try_from(reference - LIST_REF_BASE).unwrap_or(usize::MAX);
        let Some((v, parent)) = self.expandable.get(k).cloned() else {
            return Vec::new();
        };
        let rows = inspect::children(&v, self.sm, start, count);
        rows.into_iter()
            .map(|row| match row.cell {
                Cell::Value(v) => {
                    let path = parent.as_ref().zip(row.step);
                    let path = path.map(|(parent, step)| format!("{parent}{step}"));
                    self.variable_json(&row.name, &v, path)
                }
                Cell::Text(text) => json!({
                    "name": row.name,
                    "value": text,
                    "variablesReference": 0,
                    "presentationHint": { "kind": "virtual", "attributes": ["readOnly"] },
                }),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::last_code_line;

    #[test]
    fn last_code_line_skips_trailing_blank_lines() {
        assert_eq!(last_code_line(""), 0);
        assert_eq!(last_code_line("a\n"), 1);
        assert_eq!(last_code_line("a\nb"), 2);
        assert_eq!(last_code_line("a\n\n  \n"), 1);
    }
}
