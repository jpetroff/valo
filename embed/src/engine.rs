//! # Loading and calling programs (`engine.rs`, 12.6)
//!
//! ```text
//! bytes ─ Script::decode ─► Script ─┐
//! Module ─ Engine::register ► Engine ┴ load ─► Instance ─ call, call, … ─ finish
//! ```
//!
//! A [`Script`] can be shared by many instances of one thread. An
//! [`Instance`] has its own state: its top-level code ran once, for it alone.

use std::fmt;
use std::io;
use std::rc::Rc;

use valo_vm::artifact;
use valo_vm::chunk::{Program, Type};
use valo_vm::error::mismatch_text;
use valo_vm::host::Host;
use valo_vm::link::Binding;
use valo_vm::signature::TypeEnv;
use valo_vm::value::Value;
use valo_vm::vm::{Options, Phase, Vm, find_mismatch};

use crate::convert::{IntoArgs, Returned};
use crate::error::{CallError, Fault, LoadError, RegistrationError};
use crate::module::{Module, check_module};

/// How deep functions like `map` can be nested by default (`Engine::nesting`):
/// what fits, with room to spare, on a thread with the 2 MiB of stack Rust
/// gives it. A level takes about 3.5 KiB, in a build without optimisation
/// 48 KiB (`examples/stack.rs`).
pub const NESTING: usize = if cfg!(debug_assertions) { 25 } else { 200 };

/// A compiled program, decoded and checked. Cloning it is cheap. It stays on
/// its thread; others decode the same bytes.
#[derive(Clone)]
pub struct Script(Rc<Program>);

impl Script {
    /// Read the bytes that `valo_compiler::embed::Builder` or `valo build`
    /// wrote. They are not needed afterwards.
    pub fn decode(bytes: &[u8]) -> Result<Script, LoadError> {
        let program = artifact::decode(bytes).map_err(LoadError::Artifact)?;
        Ok(Script(Rc::new(program)))
    }

    /// Compile the program `entry`, for applications whose programs can change
    /// while they run. With `Builder::cache` only the first time and after a
    /// change; the files are read every time, so keep the `Script` while they
    /// need not be looked at.
    #[cfg(feature = "compile")]
    pub fn compile(
        builder: &valo_compiler::embed::Builder,
        entry: impl AsRef<std::path::Path>,
    ) -> Result<Script, valo_compiler::embed::BuildError> {
        Ok(Script(Rc::new(builder.compile(entry)?.program)))
    }

    /// The public functions, in the order of the source.
    pub fn exports(&self) -> Vec<Export> {
        let all = self.0.exports.iter();
        all.filter_map(|e| {
            let f = self.0.function(e.slot)?;
            Some(Export {
                name: e.name.to_string(),
                required: f.required.into(),
                arity: f.arity.into(),
                signatures: (f.sigs.iter())
                    .map(|s| s.as_type(s.params.len()).to_string())
                    .collect(),
            })
        })
        .collect()
    }

    /// The functions it calls and the application has to register:
    /// `app::double` and its type.
    pub fn imports(&self) -> Vec<(String, String)> {
        let all = self.0.imports.iter();
        all.map(|i| {
            (
                i.name.to_string(),
                i.sig.as_type(i.sig.params.len()).to_string(),
            )
        })
        .collect()
    }
}

impl fmt::Debug for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Script({})", self.0.files[0].name)
    }
}

/// A public function of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// Its name.
    pub name: String,
    /// The number of arguments a call needs.
    pub required: usize,
    /// The number of arguments a call can have: the others have defaults.
    pub arity: usize,
    /// Its type, `int -> int`; one for each member of an overloaded function.
    pub signatures: Vec<String>,
}

/// What an application offers to the programs it loads.
pub struct Engine<'h> {
    modules: Vec<String>,
    bindings: Vec<Binding<'h>>,
    nesting: usize,
}

impl Default for Engine<'_> {
    fn default() -> Self {
        Engine::new()
    }
}

impl<'h> Engine<'h> {
    /// An engine without modules.
    pub fn new() -> Engine<'h> {
        Engine {
            modules: Vec::new(),
            bindings: Vec::new(),
            nesting: NESTING,
        }
    }

    /// Offer a module. A program may use any part of it, or nothing.
    pub fn register(&mut self, module: Module<'h>) -> Result<(), RegistrationError> {
        check_module(&module.name)?;
        if self.modules.contains(&module.name) {
            return Err(RegistrationError::Duplicate(module.name));
        }
        self.modules.push(module.name);
        self.bindings.extend(module.functions);
        Ok(())
    }

    /// How deep calls through built-ins can be nested: a `map` whose function
    /// calls `map`, and so on. Each level takes stack of the thread; a program
    /// that needs more levels than allowed fails with R0301. The default is
    /// `NESTING`: all 200 that valo allows in an optimised build, and fewer in
    /// a debug build, where a thread with `STACK_BYTES` has room for 200. Allow
    /// fewer on a thread with a small stack: overflowing it ends the process.
    pub fn nesting(&mut self, levels: usize) {
        self.nesting = levels;
    }

    /// Decode a program and start it. The host does what the standard library
    /// asks for: printing, files, …
    pub fn load(self, host: &'h mut dyn Host, bytes: &[u8]) -> Result<Instance<'h>, LoadError> {
        self.load_script(host, &Script::decode(bytes)?)
    }

    /// Start a program: compare what it needs with what there is, then run
    /// its top-level code.
    pub fn load_script(
        self,
        host: &'h mut dyn Host,
        script: &Script,
    ) -> Result<Instance<'h>, LoadError> {
        let program = Rc::clone(&script.0);
        let options = Options {
            nesting: Some(self.nesting),
            ..Options::default()
        };
        let mut vm = Vm::new(host, options);
        for b in self.bindings {
            vm.bind(b);
        }
        let missing = vm.missing(&program);
        if !missing.is_empty() {
            return Err(LoadError::Capabilities(missing));
        }
        let unlinked = vm.link_errors(&program);
        if !unlinked.is_empty() {
            return Err(LoadError::Link(unlinked));
        }
        match vm.init(&program) {
            Ok(()) => Ok(Instance { vm, program }),
            Err(e) => Err(match e.exit_code() {
                Some(code) => LoadError::Exit(code),
                None => LoadError::Fault(Fault::new(&e, &program)),
            }),
        }
    }
}

/// A program that is running: its public functions can be called.
pub struct Instance<'h> {
    vm: Vm<'h>,
    program: Rc<Program>,
}

impl fmt::Debug for Instance<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Instance({})", self.program.files[0].name)
    }
}

impl Instance<'_> {
    /// The program.
    pub fn script(&self) -> Script {
        Script(Rc::clone(&self.program))
    }

    /// Call the public function `name`. `args` is a tuple: `(1, "a")`, `(1,)`,
    /// `()`. Missing arguments at its end get their defaults.
    ///
    /// The type of the result says what it must be: `i64` for an `int`,
    /// `ValoResult<i64>` for an `int ! err`.
    pub fn call<A: IntoArgs, R: Returned>(&mut self, name: &str, args: A) -> Result<R, CallError> {
        if self.vm.phase() != Phase::Ready {
            return Err(CallError::Closed);
        }
        let export = self.program.exports.iter().find(|e| *e.name == *name);
        let slot = export.ok_or_else(|| CallError::Unknown(name.into()))?.slot;
        let result = self.vm.invoke(slot, args.into_args());
        let value = result.map_err(|e| match e.exit_code() {
            Some(code) => CallError::Exit(code),
            None => CallError::Fault(Fault::new(&e, &self.program)),
        })?;
        R::from_result(&value, &self.program).ok_or_else(|| CallError::Type {
            function: name.into(),
            message: mismatch(name, &R::valo_type(), &value),
        })
    }

    /// Write out what the host still holds back, and end the program. Dropping
    /// an instance ends it, too, but nobody learns of an error.
    pub fn finish(mut self) -> io::Result<()> {
        self.vm.flush()
    }
}

/// `result of f: expected int, got str ('a')`.
fn mismatch(name: &str, ty: &Type, v: &Value) -> String {
    let mut path = Vec::new();
    let bad = find_mismatch(v, ty, TypeEnv::EMPTY, &mut path).unwrap_or(v);
    mismatch_text(&format!("result of {name}"), ty, bad, &path)
}
