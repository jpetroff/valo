//! # What a program needs (`capabilities.rs`, 12.8)
//!
//! **What this file does:** finds the capabilities (files, network, tasks, …:
//! `valo_vm::capability`) that a compiled program uses, compares them with
//! what its target offers, and reports E0508 at each line that uses something
//! the target lacks. What is left goes into `Program::needs`, for the VM.
//!
//! **Pipeline position:** after `codegen.rs`, on the finished `Program`: by
//! then every built-in a program can reach is a `GETGLOBAL` of its slot,
//! whether it was written as `fs::read`, `$(ls)` or in a standard module.
//!
//! **What counts:** what the program can reach. The search starts at the
//! top-level code of every file, and at the `pub fn`s of the main file if an
//! application calls them (`Target::exports`), and follows global functions, functions
//! inside functions, and the methods of every type that is made on the way.
//! So `import http` alone needs nothing, and `http::json(…)` needs `json` but
//! no network. It does not look at conditions: `if cond: fs::read(…)` needs
//! `fs`.
//!
//! ## Where to change things
//!
//! | I want to…                               | Look at                       |
//! |------------------------------------------|-------------------------------|
//! | change what a target offers              | `Target`                      |
//! | change E0508                             | `Search::report`              |
//! | say what a built-in needs                | `NativeDef::cap` (vm)         |

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use valo_vm::builtins::NATIVES;
use valo_vm::capability::{Cap, Caps, Needs};
use valo_vm::chunk::{GlobalKind, NativeId, Program, Proto, SrcSpan, TypeId};
use valo_vm::host::StdHost;
use valo_vm::opcode::OpCode;

use crate::diagnostic::Diagnostic;
use crate::span::Span;

/// Where a program is meant to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// What programs may use there.
    pub available: Caps,
    /// What they may use although it can be missing: the program starts
    /// without it, and a call that needs it is then R0502.
    pub optional: Caps,
    /// Whether something calls the `pub fn`s of the main file (12.1): what
    /// they use then counts, too.
    pub exports: bool,
}

impl Target {
    /// Everything: nothing is reported. For editors, which do not know where
    /// a program will run, and the default of the library.
    pub const ANY: Target = Target {
        available: Caps::ALL,
        optional: Caps::NONE,
        exports: true,
    };

    /// A web page (`tooling/web`).
    pub const BROWSER: Target = Target {
        available: Caps::ALL.minus(Caps::of(&[Cap::Proc, Cap::Task, Cap::Net])),
        optional: Caps::NONE,
        exports: false,
    };

    /// A Rust application that allows its scripts these capabilities. Tasks
    /// do not run there.
    pub const fn embedded(available: Caps, optional: Caps) -> Target {
        let tasks = Caps::of(&[Cap::Task]);
        Target {
            available: available.minus(tasks),
            optional: optional.minus(tasks),
            exports: true,
        }
    }

    /// This process: what valo was built with. JavaScript is optional, so
    /// that one program can run in a browser and here (`js::available`).
    pub fn native() -> Target {
        Target {
            available: Caps::here().and(StdHost::CAPABILITIES),
            optional: Caps::of(&[Cap::Js]),
            exports: false,
        }
    }

    /// This target without `denied`.
    pub const fn without(self, denied: Caps) -> Target {
        Target {
            available: self.available.minus(denied),
            optional: self.optional.minus(denied),
            ..self
        }
    }
}

impl Default for Target {
    fn default() -> Target {
        Target::ANY
    }
}

/// Record in `program` what it needs, or report what `target` does not have.
pub fn check(program: &mut Program, target: Target) -> Result<(), Vec<Diagnostic>> {
    let search = Search::new(program, target);
    let (used, diags) = search.run();
    if !diags.is_empty() {
        return Err(diags);
    }
    program.needs = Needs {
        required: used.minus(target.optional),
        optional: used.and(target.optional),
    };
    Ok(())
}

/// Something an instruction refers to.
#[derive(Clone, Copy)]
enum Use {
    /// The global in this slot.
    Global(u32),
    /// It makes a value of this type.
    Makes(TypeId),
}

/// The search through a program.
struct Search<'p> {
    program: &'p Program,
    target: Target,
    /// The functions in global slots, by slot (`CLOSURE` + `SETGLOBAL` in the
    /// top-level code of a file).
    functions: HashMap<u32, Rc<Proto>>,
    /// The `CLOSURE`s among them, by the address of the top-level code and
    /// the index of the instruction: they define a function and use none.
    definitions: HashSet<(*const Proto, usize)>,
    /// The built-ins with a capability that a function of a standard module
    /// reaches, by slot; filled on demand.
    through: HashMap<u32, Rc<BTreeSet<u16>>>,
    used: Caps,
    diags: Vec<Diagnostic>,
}

impl<'p> Search<'p> {
    fn new(program: &'p Program, target: Target) -> Search<'p> {
        let mut functions = HashMap::new();
        let mut definitions = HashSet::new();
        for (slot, f, (top, pc)) in program.functions() {
            functions.insert(slot, Rc::clone(f));
            definitions.insert((Rc::as_ptr(top), pc));
        }
        Search {
            program,
            target,
            functions,
            definitions,
            through: HashMap::new(),
            used: Caps::NONE,
            diags: Vec::new(),
        }
    }

    /// Whether a position is in a file that is part of valo.
    fn is_std(&self, span: SrcSpan) -> bool {
        self.program.files[self.program.file_at(span.start)].std
    }

    /// The capability of the built-in in `slot`, if it needs one.
    fn native(&self, slot: u32) -> Option<(u16, Cap)> {
        match self.program.globals.get(slot as usize)?.kind {
            GlobalKind::Native(NativeId(i)) => Some((i, NATIVES.get(i as usize)?.cap?)),
            GlobalKind::User | GlobalKind::Host(_) => None,
        }
    }

    /// What `proto` and the functions inside it refer to, with where.
    fn uses(&self, proto: &Rc<Proto>) -> Vec<(Use, SrcSpan)> {
        let mut out = Vec::new();
        let mut todo = vec![Rc::clone(proto)];
        while let Some(p) = todo.pop() {
            for (pc, instr) in p.code.iter().enumerate() {
                let span = p.spans.get(pc).copied().unwrap_or(p.def_span);
                match instr.op() {
                    Ok(OpCode::GETGLOBAL) => out.push((Use::Global(instr.bx().into()), span)),
                    Ok(OpCode::NEWOBJ) => out.push((Use::Makes(TypeId(instr.bx().into())), span)),
                    Ok(OpCode::CLOSURE) if !self.definitions.contains(&(Rc::as_ptr(&p), pc)) => {
                        todo.extend(p.protos.get(instr.bx() as usize).cloned());
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// The slots a use leads to: itself, or the methods of the type.
    fn slots(&self, u: Use) -> Vec<u32> {
        match u {
            Use::Global(slot) => vec![slot],
            Use::Makes(id) => {
                let ty = self.program.types.get(id.0 as usize);
                let methods = ty.and_then(|t| t.body.own()).map(|t| &t.methods);
                methods.into_iter().flatten().map(|(_, s)| *s).collect()
            }
        }
    }

    /// The built-ins with a capability that the function in `slot`, which
    /// belongs to a standard module, reaches.
    fn through(&mut self, slot: u32) -> Rc<BTreeSet<u16>> {
        if let Some(known) = self.through.get(&slot) {
            return Rc::clone(known);
        }
        let mut found = BTreeSet::new();
        let mut seen = HashSet::from([slot]);
        let mut todo = vec![slot];
        while let Some(slot) = todo.pop() {
            if let Some((native, _)) = self.native(slot) {
                found.insert(native);
            }
            let Some(f) = self.functions.get(&slot) else {
                continue;
            };
            for (u, _) in self.uses(f) {
                todo.extend(self.slots(u).into_iter().filter(|s| seen.insert(*s)));
            }
        }
        let found = Rc::new(found);
        self.through.insert(slot, Rc::clone(&found));
        found
    }

    /// Follow the program's own code; what it uses, and the errors in the
    /// order of the source.
    fn run(mut self) -> (Caps, Vec<Diagnostic>) {
        let program = self.program;
        let mut todo: Vec<Rc<Proto>> = Vec::new();
        todo.extend(program.inits.iter().cloned());
        todo.push(Rc::clone(&program.main));
        if self.target.exports {
            let slots = program.exports.iter().map(|e| e.slot);
            todo.extend(slots.filter_map(|s| self.functions.get(&s).cloned()));
        }
        let mut seen: HashSet<*const Proto> = todo.iter().map(Rc::as_ptr).collect();
        while let Some(p) = todo.pop() {
            for (u, span) in self.uses(&p) {
                for slot in self.slots(u) {
                    if let Some((native, cap)) = self.native(slot) {
                        self.found(cap, native, slot, span);
                        continue;
                    }
                    let Some(f) = self.functions.get(&slot).cloned() else {
                        continue;
                    };
                    if self.is_std(f.def_span) {
                        for &native in self.through(slot).iter() {
                            if let Some(cap) = NATIVES[native as usize].cap {
                                self.found(cap, native, slot, span);
                            }
                        }
                    } else if seen.insert(Rc::as_ptr(&f)) {
                        todo.push(f);
                    }
                }
            }
        }
        self.diags.sort_by_key(|d| (d.primary.start, d.primary.end));
        self.diags
            .dedup_by(|a, b| a.primary == b.primary && a.message == b.message);
        (self.used, self.diags)
    }

    /// `span` uses `native`, directly or through the function in `slot`.
    fn found(&mut self, cap: Cap, native: u16, slot: u32, span: SrcSpan) {
        self.used = self.used.with(cap);
        if !self.target.available.or(self.target.optional).has(cap) {
            self.report(cap, native, slot, span);
        }
    }

    fn report(&mut self, cap: Cap, native: u16, slot: u32, span: SrcSpan) {
        let name = &self.program.globals[slot as usize].name;
        let direct = self.native(slot).is_some();
        let uses = match direct {
            true => String::new(),
            false => format!(" (through `{}`)", NATIVES[native as usize].name),
        };
        let offers = self.target.available;
        // One error per capability and place, not one per built-in behind it.
        let span = Span {
            start: span.start,
            end: span.end,
        };
        let message = format!("`{name}` is not available here: it needs {}", cap.what());
        if self
            .diags
            .iter()
            .any(|d| d.primary == span && d.message == message)
        {
            return;
        }
        self.diags.push(
            Diagnostic::new("E0508", message, span)
                .label(format!("needs the capability `{cap}`{uses}"))
                .help(format!("the target of this program offers: {offers}")),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::SourceMap;
    use crate::{CompileOptions, compile_source};

    fn needs(text: &str) -> Needs {
        let program = compile_source(&SourceMap::new("t.vl", text), CompileOptions::default());
        program.expect("compiles").needs
    }

    fn required(text: &str) -> String {
        needs(text).required.to_string()
    }

    fn errors(text: &str, target: Target) -> Vec<String> {
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        match compile_source(&SourceMap::new("t.vl", text), opts) {
            Ok(_) => Vec::new(),
            Err(d) => (d.iter())
                .map(|d| {
                    format!(
                        "{} {}: {}",
                        d.code,
                        &text[d.primary.start as usize..d.primary.end as usize],
                        d.label
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn only_what_is_reached_counts() {
        assert_eq!(required("print(1 + 2)\n"), "none");
        assert_eq!(required("import http\nimport fs\nimport task\n"), "none");
        assert_eq!(required("import fs\nprint(fs::join(['a', 'b']))\n"), "none");
        assert_eq!(
            required("import fs\nfn f() -> any = fs::read('x')\n"),
            "none"
        );
        assert_eq!(
            required("import fs\nfn f() -> any = fs::read('x')\nf()?\n"),
            "fs"
        );
        assert_eq!(required("import fs\nlet f = p => fs::read(p)\n"), "none");
        assert_eq!(required("import fs\nprint(map(['x'], fs::read))\n"), "fs");
        assert_eq!(required("import http\nprint(http::json(1))\n"), "json");
        assert_eq!(required("import http\nprint(http::file('x'))\n"), "fs");
        assert_eq!(required("print($(ls))\n"), "proc");
        assert_eq!(
            required("import task\nprint(task::map([1], x => x))\n"),
            "task"
        );
        assert_eq!(required("import env\nenv::exit(3)\n"), "none");
    }

    #[test]
    fn methods_of_types_that_are_made() {
        let def = "import fs\ndef a as\n    x: str\n    fn load() -> any = fs::read(self.x)\n";
        assert_eq!(required(def), "none");
        assert_eq!(required(&format!("{def}print(a(x='x').x)\n")), "fs");
        // `http::listen` makes a server, whose requests parse JSON.
        assert_eq!(
            required("import http\nprint(http::listen(0))\n"),
            "net, json"
        );
    }

    #[test]
    fn what_the_target_lacks_is_an_error() {
        let text = "import fs\nimport http\nfn f(p: str) -> any = fs::lines(p)\nprint(f('x'))\nprint(http::text('a'))\nprint($(ls))\n";
        assert_eq!(
            errors(text, Target::embedded(Caps::NONE, Caps::NONE)),
            [
                "E0508 fs::lines: needs the capability `fs` (through `fs::read`)",
                "E0508 $(ls: needs the capability `proc` (through `proc::exec`)",
            ]
        );
        assert_eq!(errors(text, Target::ANY), [""; 0]);
    }

    #[test]
    fn optional_is_no_error() {
        let js = Caps::of(&[Cap::Js]);
        let opts = CompileOptions {
            target: Target::embedded(Caps::NONE, js),
            ..CompileOptions::default()
        };
        let text = "import js\nif js::available(): print(js::eval('1'))\nelse: print(0)\n";
        let program = compile_source(&SourceMap::new("t.vl", text), opts).expect("compiles");
        assert_eq!(
            (program.needs.required, program.needs.optional),
            (Caps::NONE, js)
        );
    }

    #[test]
    fn exports_count_where_they_are_called() {
        let text = "import fs\npub fn f() -> any = fs::read('x')\nfn g() -> any = $(ls)\n";
        assert_eq!(required(text), "fs");
        let none = Target::embedded(Caps::NONE, Caps::NONE);
        assert_eq!(errors(text, none).len(), 1);
        let target = Target {
            exports: false,
            ..none
        };
        assert_eq!(errors(text, target), [""; 0]);
    }

    /// Tasks are never available in an application (12.8).
    #[test]
    fn no_tasks_when_embedded() {
        let all = Target::embedded(Caps::ALL, Caps::ALL);
        let text = "import task\nprint(task::spawn(() => 1))\n";
        assert_eq!(errors(text, all).len(), 1);
    }
}
