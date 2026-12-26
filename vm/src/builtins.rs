//! # Native functions (`builtins.rs`)
//!
//! **What this file is:** the table of built-in functions implemented in
//! Rust and callable from valo (`print`, `int`, `float`; later `len`, `map`,
//! `fs::read`, …). Each entry is a [`NativeDef`] (plan D14).
//!
//! **How they are wired in:** the compiler seeds one global slot per entry
//! (slots `0..NATIVES.len()`, in table order) and resolves the names like any
//! other global, so user code may shadow them. Before `<main>` runs, the VM
//! fills those slots with `Value::Native(id)`. `CALL` on such a value checks
//! the argument count and calls `f` with the arguments moved off the stack.
//! Natives that touch the outside world (`effect: true`) go through
//! `host::Host`, which is what makes `--dry-run` / `--replay` possible later.
//!
//! **Milestones:** M4 (`print`, `int`, `float`), M7a (`str`, `print(end=…)`), M7b (`none`/Result helpers, files, stdin),
//! M8 (`len`, `get`, `range`, `map`, `filter`, `reduce`, `flat_map`, `each`),
//! C0 (`dict`), C3 (methods: `str->trim`, …), L1 (`env`, `tty`). See
//! `.memory/plan-mvp.md`.
//!
//! **Callbacks (M8, plan D7):** `map`, `filter`, … call valo functions with
//! `Vm::call_value`, which runs them in a nested dispatch loop. A list
//! argument that nothing else holds is consumed in place (`Rc::try_unwrap`,
//! `Rc::make_mut`), so `->append` on a fresh list does not copy it.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *Calls*).
//!
//! ## Where to change things
//!
//! | I want to…                    | Look at                                                     |
//! |-------------------------------|-------------------------------------------------------------|
//! | add a built-in                | write `fn native_x(vm, args)`, append a `NativeDef` to `NATIVES` (append only: ids are table positions), declare it in `compiler/src/std/` |
//! | give a built-in a keyword parameter with a default | `ParamSpec { has_default: true }`; the function then receives `Value::Missing` when it is omitted (M4b) |
//! | say that a built-in needs files, the network, … | its `cap`, and `gate` around its function (12.8, `capability.rs`) |
//! | report a wrong argument type  | `arg_type_error` (R0206)                                    |
//! | call a valo function from a built-in | `vm.call_value(f, args)` (see `native_map`)          |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - function pointers `fn(&mut Vm<'_>, Vec<Value>) -> …` stored in a struct (*Closures and iterators*).
//! - a `static` table (`pub static NATIVES: &[NativeDef]`) (*Structs*).
//! - `f64::trunc`, range checks before an `as i64` cast (*Integer types and casts*).

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use crate::capability::Cap;
use crate::chunk::NativeId;
use crate::collect;
use crate::error::RuntimeError;
use crate::event::Event;
use crate::files::{FsOp, FsOut, Mode};
use crate::format;
use crate::host::{JsOp, Stream};
use crate::json;
use crate::net::{NetEvent, NetOp, NetOut, Response};
use crate::text;
use crate::tty;
use crate::value::{Dict, ErrVal, Key, Value, quote};
use crate::vm::{Vm, dict_key, values_equal};

/// One parameter of a built-in function.
/// The name of the method behind `v[k]`: `fn [](k)` (S36).
pub const INDEX_METHOD: &str = "[]";

/// The name unary minus is found by: `fn -()` (S36). Binary minus is `-`.
pub const NEG_METHOD: &str = "-()";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamSpec {
    /// Name, for keyword arguments and messages.
    pub name: &'static str,
    /// May be omitted (S19). Receives `Value::Missing` when the caller
    /// omits it (M4b).
    pub has_default: bool,
    /// An omittable parameter that is passed by position, not by name:
    /// only for the positional overloads of a few built-ins (`range(n)` /
    /// `range(a, b)`, Q26). User fns cannot declare these.
    pub positional: bool,
}

/// Signature of a native implementation: the VM (for the host) and the
/// arguments, owned, in parameter order.
pub type NativeFn = fn(&mut Vm<'_>, Vec<Value>) -> Result<Value, RuntimeError>;

/// A built-in function.
#[derive(Debug, Clone, Copy)]
pub struct NativeDef {
    /// Name as written in a program: a prelude name (`print`), or a path
    /// into a built-in type (`int::parse`, I2) or a standard module, which
    /// must be imported (`fs::read`, I3). Or a method of a built-in type
    /// (`str->trim`, C3): its first parameter is `self`.
    pub name: &'static str,
    /// Parameters (required ones first).
    pub params: &'static [ParamSpec],
    /// Performs I/O through the host (S22 effect seed; not checked yet).
    pub effect: bool,
    /// What a build and a host must offer for it to work (12.8).
    pub cap: Option<Cap>,
    /// Implementation.
    pub f: NativeFn,
}

impl NativeDef {
    /// Number of arguments that must be passed.
    pub fn required(&self) -> usize {
        self.params.iter().filter(|p| !p.has_default).count() - self.hidden()
    }

    /// Number of arguments that may be passed.
    pub fn arity(&self) -> usize {
        self.params.len() - self.hidden()
    }

    /// The `self` of a method is not counted as an argument.
    pub fn hidden(&self) -> usize {
        usize::from(self.method().is_some())
    }

    /// For a method: the type it belongs to, and its name.
    pub fn method(&self) -> Option<(&'static str, &'static str)> {
        self.name.split_once("->")
    }
}

const fn req(name: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        has_default: false,
        positional: false,
    }
}

/// A keyword-only parameter with a default (S19).
const fn opt(name: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        has_default: true,
        positional: false,
    }
}

/// A trailing positional parameter that may be omitted (Q26).
const fn pos_opt(name: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        has_default: true,
        positional: true,
    }
}

impl NativeDef {
    /// Namespace (`None` = prelude) and name within it.
    pub fn path(&self) -> (Option<&'static str>, &'static str) {
        match self.name.split_once("::") {
            Some((namespace, name)) => (Some(namespace), name),
            None => (None, self.name),
        }
    }
}

/// The id of the built-in called `name` (desugarings refer to `map`,
/// `contains`, … by id, so user code that shadows the name cannot break
/// them, plan D14).
pub fn native_id(name: &str) -> Option<NativeId> {
    NATIVES
        .iter()
        .position(|n| n.name == name)
        .map(|i| NativeId(i as u16))
}

/// The method `name` of the built-in type `ty` (C3).
pub fn native_method(ty: &str, name: &str) -> Option<NativeId> {
    static METHODS: OnceLock<HashMap<(&str, &str), NativeId>> = OnceLock::new();
    let methods = METHODS.get_or_init(|| {
        let all = NATIVES.iter().enumerate();
        all.filter_map(|(i, n)| Some((n.method()?, NativeId(i as u16))))
            .collect()
    });
    methods.get(&(ty, name)).copied()
}

/// The names of the methods of the built-in type `ty`.
pub fn native_methods(ty: &str) -> Vec<&'static str> {
    let methods = NATIVES.iter().filter_map(NativeDef::method);
    methods.filter(|(t, _)| *t == ty).map(|(_, n)| n).collect()
}

/// `f` in a build with the capability `cap`, else a stand-in, so that the
/// linker leaves out `f` and what only it uses. The entry itself stays in
/// every build: a `NativeId` must mean the same to a compiler and a VM that
/// were built with different features.
const fn gate(cap: Cap, f: NativeFn) -> NativeFn {
    if cap.compiled() { f } else { left_out }
}

/// What stands for a built-in this build does not have; `Vm::call` refuses
/// the call before (R0502).
fn left_out(_vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Err(RuntimeError::internal(
        "a built-in this build does not have",
    ))
}

/// Every built-in, indexed by `NativeId`. Append only. Types and docs are in
/// the compiler's headers (`compiler/src/std/*.vl`).
pub static NATIVES: &[NativeDef] = &[
    NativeDef {
        name: "print",
        params: &[req("x"), opt("end")],
        effect: true,
        cap: None,
        f: native_print,
    },
    NativeDef {
        name: "int",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: native_int,
    },
    NativeDef {
        name: "float",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: native_float,
    },
    // ---- M7a: text ----
    NativeDef {
        name: "str",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: native_str,
    },
    NativeDef {
        name: "str->len",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_len,
    },
    NativeDef {
        name: "str->trim",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_trim,
    },
    // ---- M7b: none, results, input, files ----
    NativeDef {
        name: "ok",
        params: &[req("value")],
        effect: false,
        cap: None,
        f: native_ok,
    },
    NativeDef {
        name: "err",
        params: &[req("error")],
        effect: false,
        cap: None,
        f: native_err,
    },
    NativeDef {
        name: "context",
        params: &[req("r"), req("msg")],
        effect: false,
        cap: None,
        f: native_context,
    },
    NativeDef {
        name: "is_ok",
        params: &[req("r")],
        effect: false,
        cap: None,
        f: native_is_ok,
    },
    NativeDef {
        name: "is_err",
        params: &[req("r")],
        effect: false,
        cap: None,
        f: native_is_err,
    },
    NativeDef {
        name: "unwrap",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: native_unwrap,
    },
    NativeDef {
        name: "or_else",
        params: &[req("x"), req("default")],
        effect: false,
        cap: None,
        f: native_or_else,
    },
    NativeDef {
        name: "int::parse",
        params: &[req("s")],
        effect: false,
        cap: None,
        f: native_parse_int,
    },
    NativeDef {
        name: "float::parse",
        params: &[req("s")],
        effect: false,
        cap: None,
        f: native_parse_float,
    },
    NativeDef {
        name: "io::read_line",
        params: &[],
        effect: true,
        cap: Some(Cap::Stdin),
        f: gate(Cap::Stdin, native_read_line),
    },
    NativeDef {
        name: "fs::read",
        params: &[req("path")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_read_file),
    },
    NativeDef {
        name: "fs::write",
        params: &[req("path"), req("content")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_write_file),
    },
    // ---- M8: lists and higher-order functions (data first, D21) ----
    NativeDef {
        name: "len",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: native_len,
    },
    NativeDef {
        name: "get",
        params: &[req("xs"), req("i")],
        effect: false,
        cap: None,
        f: native_get,
    },
    NativeDef {
        name: "range",
        params: &[req("a"), pos_opt("b"), opt("step")],
        effect: false,
        cap: None,
        f: native_range,
    },
    NativeDef {
        name: "map",
        params: &[req("xs"), req("f")],
        effect: false,
        cap: None,
        f: native_map,
    },
    NativeDef {
        name: "filter",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: native_filter,
    },
    NativeDef {
        name: "reduce",
        params: &[req("xs"), req("init"), req("f")],
        effect: false,
        cap: None,
        f: native_reduce,
    },
    NativeDef {
        name: "flat_map",
        params: &[req("xs"), req("f")],
        effect: false,
        cap: None,
        f: native_flat_map,
    },
    NativeDef {
        name: "each",
        params: &[req("xs"), req("f")],
        effect: false,
        cap: None,
        f: native_each,
    },
    NativeDef {
        name: "list->contains",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: native_contains,
    },
    NativeDef {
        name: "list->append",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: native_append,
    },
    NativeDef {
        name: "list->reverse",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_reverse,
    },
    NativeDef {
        name: "str->lines",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_lines,
    },
    NativeDef {
        name: "str->split",
        params: &[req("self"), req("sep")],
        effect: false,
        cap: None,
        f: text::split,
    },
    NativeDef {
        name: "list->join",
        params: &[req("self"), req("sep")],
        effect: false,
        cap: None,
        f: text::join,
    },
    // ---- I4: type tests ----
    NativeDef {
        name: "int::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Int(_))),
    },
    NativeDef {
        name: "float::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Float(_))),
    },
    NativeDef {
        name: "bool::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Bool(_))),
    },
    NativeDef {
        name: "str::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Str(_))),
    },
    NativeDef {
        name: "list::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::List(_))),
    },
    // ---- C0: dicts and tuples ----
    NativeDef {
        name: "dict",
        params: &[req("pairs")],
        effect: false,
        cap: None,
        f: native_dict,
    },
    NativeDef {
        name: "dict->keys",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_keys,
    },
    NativeDef {
        name: "dict->values",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_values,
    },
    NativeDef {
        name: "dict::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Dict(_))),
    },
    NativeDef {
        name: "tuple::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Tuple(_))),
    },
    // ---- C3: methods of the built-in types (the older ones are above) ----
    NativeDef {
        name: "str->contains",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: native_contains,
    },
    NativeDef {
        name: "list->len",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_len,
    },
    NativeDef {
        name: "list->get",
        params: &[req("self"), req("i")],
        effect: false,
        cap: None,
        f: native_get,
    },
    NativeDef {
        name: "tuple->len",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_len,
    },
    NativeDef {
        name: "tuple->get",
        params: &[req("self"), req("i")],
        effect: false,
        cap: None,
        f: native_get,
    },
    NativeDef {
        name: "tuple->contains",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: native_contains,
    },
    NativeDef {
        name: "dict->len",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_len,
    },
    NativeDef {
        name: "dict->get",
        params: &[req("self"), req("key")],
        effect: false,
        cap: None,
        f: native_get,
    },
    NativeDef {
        name: "dict->contains",
        params: &[req("self"), req("key")],
        effect: false,
        cap: None,
        f: native_contains,
    },
    // ---- C4: the Rust part of the std module `json` ----
    NativeDef {
        name: "json::parse",
        params: &[req("text")],
        effect: false,
        cap: Some(Cap::Json),
        f: gate(Cap::Json, native_json_parse),
    },
    NativeDef {
        name: "json::encode",
        params: &[req("x"), opt("indent"), opt("sort_keys"), opt("ascii")],
        effect: false,
        cap: Some(Cap::Json),
        f: gate(Cap::Json, native_json_encode),
    },
    // ---- T1: text operators and methods (S34, `text.rs`) ----
    NativeDef {
        name: "str->matches",
        params: &[req("self"), req("p")],
        effect: false,
        cap: None,
        f: text::matches,
    },
    NativeDef {
        name: "str->find_all",
        params: &[req("self"), req("p")],
        effect: false,
        cap: None,
        f: text::find_all,
    },
    NativeDef {
        name: "list->matches",
        params: &[req("self"), req("p")],
        effect: false,
        cap: None,
        f: text::matches,
    },
    NativeDef {
        name: "list->find_all",
        params: &[req("self"), req("p")],
        effect: false,
        cap: None,
        f: text::find_all,
    },
    NativeDef {
        name: "str->remove",
        params: &[req("self"), req("p")],
        effect: false,
        cap: None,
        f: text::remove,
    },
    NativeDef {
        name: "str->rewrite",
        params: &[req("self"), req("rules")],
        effect: false,
        cap: None,
        f: text::rewrite,
    },
    NativeDef {
        name: "str->replace",
        params: &[req("self"), req("p"), req("to")],
        effect: false,
        cap: None,
        f: text::replace,
    },
    NativeDef {
        name: "str->words",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: text::words,
    },
    NativeDef {
        name: "str->upper",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: text::upper,
    },
    NativeDef {
        name: "str->lower",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: text::lower,
    },
    NativeDef {
        name: "str->starts_with",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: text::starts_with,
    },
    NativeDef {
        name: "str->ends_with",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: text::ends_with,
    },
    // ---- T2: regex (S24) ----
    NativeDef {
        name: "regex::is",
        params: &[req("x")],
        effect: false,
        cap: None,
        f: |_, args| is(matches!(args[0], Value::Regex(_))),
    },
    NativeDef {
        name: "regex::new",
        params: &[req("source")],
        effect: false,
        cap: None,
        f: native_regex_new,
    },
    NativeDef {
        name: "str->captures",
        params: &[req("self"), req("r")],
        effect: false,
        cap: None,
        f: text::captures,
    },
    // ---- T3: slices ----
    NativeDef {
        name: "list->slice",
        params: &[req("self"), req("a"), req("b")],
        effect: false,
        cap: None,
        f: text::slice,
    },
    NativeDef {
        name: "str->slice",
        params: &[req("self"), req("a"), req("b")],
        effect: false,
        cap: None,
        f: text::slice,
    },
    // ---- T5: format specs ----
    NativeDef {
        name: "str::format",
        params: &[req("x"), req("spec")],
        effect: false,
        cap: None,
        f: format::format,
    },
    // ---- L1: the std modules `env` and `tty` (S35) ----
    NativeDef {
        name: "env::get",
        params: &[req("name")],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_get),
    },
    NativeDef {
        name: "tty::input",
        params: &[],
        effect: true,
        cap: None,
        f: |vm, _| is(vm.host().is_terminal(Stream::Input)),
    },
    NativeDef {
        name: "tty::output",
        params: &[],
        effect: true,
        cap: None,
        f: |vm, _| is(vm.host().is_terminal(Stream::Output)),
    },
    NativeDef {
        name: "tty::size",
        params: &[],
        effect: true,
        cap: None,
        f: native_tty_size,
    },
    NativeDef {
        name: "tty::width",
        params: &[req("s")],
        effect: false,
        cap: None,
        f: native_tty_width,
    },
    NativeDef {
        name: "tty::raw",
        params: &[req("f")],
        effect: true,
        cap: Some(Cap::Tty),
        f: gate(Cap::Tty, native_tty_raw),
    },
    NativeDef {
        name: "tty::read_key",
        params: &[],
        effect: true,
        cap: Some(Cap::Tty),
        f: gate(Cap::Tty, native_tty_read_key),
    },
    // ---- X1: special methods (S36) ----
    NativeDef {
        name: "head",
        params: &[req("xs")],
        effect: false,
        cap: None,
        f: native_head,
    },
    NativeDef {
        name: "last",
        params: &[req("xs")],
        effect: false,
        cap: None,
        f: native_last,
    },
    NativeDef {
        name: "sort",
        params: &[req("xs"), opt("key")],
        effect: false,
        cap: None,
        f: native_sort,
    },
    NativeDef {
        name: "min",
        params: &[req("xs"), opt("key")],
        effect: false,
        cap: None,
        f: native_min,
    },
    NativeDef {
        name: "max",
        params: &[req("xs"), opt("key")],
        effect: false,
        cap: None,
        f: native_max,
    },
    // ---- X3: JSON text (S36, `json.rs`) ----
    NativeDef {
        name: "json::minify",
        params: &[req("text")],
        effect: false,
        cap: Some(Cap::Json),
        f: gate(Cap::Json, native_json_minify),
    },
    NativeDef {
        name: "json::indent",
        params: &[req("text"), opt("width")],
        effect: false,
        cap: Some(Cap::Json),
        f: gate(Cap::Json, native_json_indent),
    },
    NativeDef {
        name: "json::escape",
        params: &[req("s")],
        effect: false,
        cap: Some(Cap::Json),
        f: gate(Cap::Json, native_json_escape),
    },
    NativeDef {
        name: "json::unescape",
        params: &[req("s")],
        effect: false,
        cap: Some(Cap::Json),
        f: gate(Cap::Json, native_json_unescape),
    },
    // ---- 9.2: tasks and time (S37, `task.rs`) ----
    NativeDef {
        name: "task::start",
        params: &[req("f")],
        effect: true,
        cap: Some(Cap::Task),
        f: gate(Cap::Task, native_task_start),
    },
    NativeDef {
        name: "task::result",
        params: &[req("id")],
        effect: false,
        cap: Some(Cap::Task),
        f: gate(Cap::Task, native_task_result),
    },
    NativeDef {
        name: "task::finished",
        params: &[req("id")],
        effect: false,
        cap: Some(Cap::Task),
        f: gate(Cap::Task, native_task_finished),
    },
    NativeDef {
        name: "task::ready",
        params: &[req("ids")],
        effect: false,
        cap: Some(Cap::Task),
        f: gate(Cap::Task, native_task_ready),
    },
    NativeDef {
        name: "time::sleep",
        params: &[req("seconds")],
        effect: true,
        cap: Some(Cap::Time),
        f: gate(Cap::Time, native_time_sleep),
    },
    NativeDef {
        name: "time::now",
        params: &[],
        effect: true,
        cap: Some(Cap::Time),
        f: gate(Cap::Time, native_time_now),
    },
    // ---- 9.3, 9.4: commands (S37, `process.rs`) ----
    NativeDef {
        name: "proc::exec",
        params: &[
            req("cmds"),
            req("timeout"),
            req("stdin"),
            req("env"),
            req("cwd"),
        ],
        effect: true,
        cap: Some(Cap::Proc),
        f: gate(Cap::Proc, native_proc_exec),
    },
    NativeDef {
        name: "proc::launch",
        params: &[req("cmds")],
        effect: true,
        cap: Some(Cap::Proc),
        f: gate(Cap::Proc, native_proc_launch),
    },
    NativeDef {
        name: "proc::poll",
        params: &[req("id")],
        effect: true,
        cap: Some(Cap::Proc),
        f: gate(Cap::Proc, native_proc_poll),
    },
    NativeDef {
        name: "proc::finish",
        params: &[req("id")],
        effect: true,
        cap: Some(Cap::Proc),
        f: gate(Cap::Proc, native_proc_finish),
    },
    NativeDef {
        name: "proc::terminate",
        params: &[req("id")],
        effect: true,
        cap: Some(Cap::Proc),
        f: gate(Cap::Proc, native_proc_terminate),
    },
    // ---- 10.1: waiting for events (S38, `event.rs`); new natives go last:
    // their number is their place in this table ----
    NativeDef {
        name: "tty::wait_key",
        params: &[req("ms")],
        effect: true,
        cap: Some(Cap::Tty),
        f: gate(Cap::Tty, native_tty_wait_key),
    },
    // ---- 10.2: states (S38, `state.rs`) ----
    NativeDef {
        name: "state::new",
        params: &[req("value")],
        effect: true,
        cap: None,
        f: crate::state::new,
    },
    NativeDef {
        name: "state::set",
        params: &[req("s"), req("names"), req("values")],
        effect: true,
        cap: None,
        f: crate::state::set,
    },
    NativeDef {
        name: "state::put",
        params: &[req("s"), req("value")],
        effect: true,
        cap: None,
        f: crate::state::put,
    },
    NativeDef {
        name: "state::run",
        params: &[req("states"), req("cond"), req("body"), req("key")],
        effect: true,
        cap: None,
        f: crate::state::run,
    },
    NativeDef {
        name: "state::queue",
        params: &[req("s"), req("names"), req("values"), req("immediate")],
        effect: true,
        cap: None,
        f: crate::state::queue,
    },
    NativeDef {
        name: "state::later",
        params: &[req("s"), req("work"), req("after"), req("key"), req("when")],
        effect: true,
        cap: None,
        f: crate::state::later,
    },
    NativeDef {
        name: "state::changed",
        params: &[req("s"), req("path")],
        effect: false,
        cap: None,
        f: crate::state::changed,
    },
    // ---- 10.7: sources (S38, `state.rs`) ----
    NativeDef {
        name: "tty::keys_of",
        params: &[req("s"), req("ctrl_c")],
        effect: true,
        cap: Some(Cap::Tty),
        f: gate(Cap::Tty, crate::state::keys_of),
    },
    NativeDef {
        name: "time::every_of",
        params: &[req("s"), req("seconds")],
        effect: false,
        cap: Some(Cap::Time),
        f: gate(Cap::Time, crate::state::every_of),
    },
    // ---- 10.8: child loops (S38 §3.9, `state.rs`) ----
    NativeDef {
        name: "state::mount",
        params: &[req("body"), req("key")],
        effect: true,
        cap: None,
        f: crate::state::mount,
    },
    // ---- 11.1: the program and its environment (`env`) ----
    NativeDef {
        name: "env::args",
        params: &[],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_args),
    },
    NativeDef {
        name: "env::script",
        params: &[],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_script),
    },
    NativeDef {
        name: "env::pid",
        params: &[],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_pid),
    },
    NativeDef {
        name: "env::cwd",
        params: &[],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_cwd),
    },
    NativeDef {
        name: "env::vars",
        params: &[],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_vars),
    },
    NativeDef {
        name: "env::set",
        params: &[req("name"), req("value")],
        effect: true,
        cap: Some(Cap::Env),
        f: gate(Cap::Env, native_env_set),
    },
    NativeDef {
        name: "env::platform",
        params: &[],
        effect: true,
        cap: None,
        f: native_env_platform,
    },
    NativeDef {
        name: "env::exit",
        // `env::exit(3)`: positional, like `range(n)` (Q26).
        params: &[pos_opt("code")],
        effect: true,
        cap: None,
        f: native_env_exit,
    },
    // ---- 11.2: files and folders (`fs`, `files.rs`) ----
    NativeDef {
        name: "fs::exists",
        params: &[req("path")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_exists),
    },
    NativeDef {
        name: "fs::stat_of",
        params: &[req("path")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_stat_of),
    },
    NativeDef {
        name: "fs::list",
        params: &[req("dir"), opt("recursive")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_list),
    },
    NativeDef {
        name: "fs::append",
        params: &[req("path"), req("text")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_append),
    },
    NativeDef {
        name: "fs::mkdir",
        params: &[req("path"), opt("parents")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_mkdir),
    },
    NativeDef {
        name: "fs::remove",
        params: &[req("path"), opt("recursive")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_remove),
    },
    NativeDef {
        name: "fs::rename",
        params: &[req("src"), req("dest")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_rename),
    },
    NativeDef {
        name: "fs::copy",
        params: &[req("src"), req("dest")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_copy),
    },
    NativeDef {
        name: "fs::chmod",
        params: &[req("path"), req("mode")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_chmod),
    },
    NativeDef {
        name: "fs::touch",
        params: &[req("path")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_touch),
    },
    NativeDef {
        name: "fs::absolute",
        params: &[req("path")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_absolute),
    },
    NativeDef {
        name: "fs::temp_dir",
        params: &[],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_temp_dir),
    },
    NativeDef {
        name: "fs::open_id",
        params: &[req("path"), req("mode")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_open_id),
    },
    NativeDef {
        name: "fs::read_line_of",
        params: &[req("id")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_read_line_of),
    },
    NativeDef {
        name: "fs::write_to",
        params: &[req("id"), req("text")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_write_to),
    },
    NativeDef {
        name: "fs::close_id",
        params: &[req("id")],
        effect: true,
        cap: Some(Cap::Fs),
        f: gate(Cap::Fs, native_fs_close_id),
    },
    NativeDef {
        name: "fs::join",
        params: &[req("parts")],
        effect: false,
        cap: None,
        f: native_fs_join,
    },
    NativeDef {
        name: "fs::name",
        params: &[req("path")],
        effect: false,
        cap: None,
        f: native_fs_name,
    },
    NativeDef {
        name: "fs::stem",
        params: &[req("path")],
        effect: false,
        cap: None,
        f: native_fs_stem,
    },
    NativeDef {
        name: "fs::ext",
        params: &[req("path")],
        effect: false,
        cap: None,
        f: native_fs_ext,
    },
    NativeDef {
        name: "fs::parent",
        params: &[req("path")],
        effect: false,
        cap: None,
        f: native_fs_parent,
    },
    // ---- collections (11.3, `collect.rs`) ----
    NativeDef {
        name: "zip",
        params: &[req("a"), req("b")],
        effect: false,
        cap: None,
        f: collect::zip,
    },
    NativeDef {
        name: "enumerate",
        params: &[req("xs")],
        effect: false,
        cap: None,
        f: collect::enumerate,
    },
    NativeDef {
        name: "find",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::find,
    },
    NativeDef {
        name: "find_index",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::find_index,
    },
    NativeDef {
        name: "any",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::any,
    },
    NativeDef {
        name: "all",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::all,
    },
    NativeDef {
        name: "count",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::count,
    },
    NativeDef {
        name: "sum",
        params: &[req("xs"), opt("key")],
        effect: false,
        cap: None,
        f: collect::sum,
    },
    NativeDef {
        name: "uniq",
        params: &[req("xs"), opt("key")],
        effect: false,
        cap: None,
        f: collect::uniq,
    },
    NativeDef {
        name: "group_by",
        params: &[req("xs"), req("key")],
        effect: false,
        cap: None,
        f: collect::group_by,
    },
    NativeDef {
        name: "count_by",
        params: &[req("xs"), req("key")],
        effect: false,
        cap: None,
        f: collect::count_by,
    },
    NativeDef {
        name: "index_by",
        params: &[req("xs"), req("key")],
        effect: false,
        cap: None,
        f: collect::index_by,
    },
    NativeDef {
        name: "partition",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::partition,
    },
    NativeDef {
        name: "chunk",
        params: &[req("xs"), req("n")],
        effect: false,
        cap: None,
        f: collect::chunk,
    },
    NativeDef {
        name: "take",
        params: &[req("xs"), req("n")],
        effect: false,
        cap: None,
        f: collect::take,
    },
    NativeDef {
        name: "drop",
        params: &[req("xs"), req("n")],
        effect: false,
        cap: None,
        f: collect::drop,
    },
    NativeDef {
        name: "take_while",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::take_while,
    },
    NativeDef {
        name: "drop_while",
        params: &[req("xs"), req("p")],
        effect: false,
        cap: None,
        f: collect::drop_while,
    },
    NativeDef {
        name: "flatten",
        params: &[req("xs")],
        effect: false,
        cap: None,
        f: collect::flatten,
    },
    NativeDef {
        name: "compact",
        params: &[req("xs")],
        effect: false,
        cap: None,
        f: collect::compact,
    },
    NativeDef {
        name: "get_in",
        params: &[req("x"), req("path"), opt("default")],
        effect: false,
        cap: None,
        f: collect::get_in,
    },
    NativeDef {
        name: "set_in",
        params: &[req("x"), req("path"), req("value")],
        effect: false,
        cap: None,
        f: collect::set_in,
    },
    NativeDef {
        name: "update_in",
        params: &[req("x"), req("path"), req("f")],
        effect: false,
        cap: None,
        f: collect::update_in,
    },
    NativeDef {
        name: "dict->items",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: collect::items,
    },
    NativeDef {
        name: "dict->merge",
        params: &[req("self"), req("other"), opt("deep")],
        effect: false,
        cap: None,
        f: collect::merge,
    },
    NativeDef {
        name: "dict->pick",
        params: &[req("self"), req("keys")],
        effect: false,
        cap: None,
        f: collect::pick,
    },
    NativeDef {
        name: "dict->omit",
        params: &[req("self"), req("keys")],
        effect: false,
        cap: None,
        f: collect::omit,
    },
    NativeDef {
        name: "dict->map_values",
        params: &[req("self"), req("f")],
        effect: false,
        cap: None,
        f: collect::map_values,
    },
    NativeDef {
        name: "dict->filter",
        params: &[req("self"), req("p")],
        effect: false,
        cap: None,
        f: collect::filter,
    },
    NativeDef {
        name: "dict->invert",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: collect::invert,
    },
    NativeDef {
        name: "dict->set",
        params: &[req("self"), req("key"), req("value")],
        effect: false,
        cap: None,
        f: collect::dict_set,
    },
    NativeDef {
        name: "dict->remove",
        params: &[req("self"), req("key")],
        effect: false,
        cap: None,
        f: collect::dict_remove,
    },
    NativeDef {
        name: "list->index_of",
        params: &[req("self"), req("x")],
        effect: false,
        cap: None,
        f: collect::index_of,
    },
    NativeDef {
        name: "list->union",
        params: &[req("self"), req("ys")],
        effect: false,
        cap: None,
        f: collect::union,
    },
    NativeDef {
        name: "list->intersect",
        params: &[req("self"), req("ys")],
        effect: false,
        cap: None,
        f: collect::intersect,
    },
    NativeDef {
        name: "list->difference",
        params: &[req("self"), req("ys")],
        effect: false,
        cap: None,
        f: collect::difference,
    },
    NativeDef {
        name: "list->set",
        params: &[req("self"), req("i"), req("x")],
        effect: false,
        cap: None,
        f: collect::list_set,
    },
    NativeDef {
        name: "list->insert",
        params: &[req("self"), req("i"), req("x")],
        effect: false,
        cap: None,
        f: collect::insert,
    },
    NativeDef {
        name: "list->remove_at",
        params: &[req("self"), req("i")],
        effect: false,
        cap: None,
        f: collect::remove_at,
    },
    // ---- http (11.4, `net.rs`) and stderr ----
    NativeDef {
        name: "io::eprint",
        params: &[req("x"), opt("end")],
        effect: true,
        cap: None,
        f: native_eprint,
    },
    NativeDef {
        name: "http::listen_of",
        params: &[req("host"), req("port")],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_listen_of),
    },
    NativeDef {
        name: "http::next_of",
        params: &[req("server"), req("timeout")],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_next_of),
    },
    NativeDef {
        name: "http::reply_to",
        params: &[
            req("server"),
            req("request"),
            req("status"),
            req("headers"),
            req("body"),
        ],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_reply_to),
    },
    NativeDef {
        name: "http::upgrade_of",
        params: &[req("server"), req("request")],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_upgrade_of),
    },
    NativeDef {
        name: "http::send_to",
        params: &[req("server"), req("socket"), req("text")],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_send_to),
    },
    NativeDef {
        name: "http::close_socket",
        params: &[req("server"), req("socket")],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_close_socket),
    },
    NativeDef {
        name: "http::close_of",
        params: &[req("server")],
        effect: true,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, native_http_close_of),
    },
    NativeDef {
        name: "http::decode_form",
        params: &[req("text")],
        effect: false,
        cap: None,
        f: native_http_decode_form,
    },
    // ---- 11.5: a server as the source of a `with` loop ----
    NativeDef {
        name: "http::listener_of",
        params: &[req("s"), req("server"), req("convert")],
        effect: false,
        cap: Some(Cap::Net),
        f: gate(Cap::Net, crate::state::listener_of),
    },
    // ---- js: JavaScript in a browser (11.6, `Host::js`) ----
    NativeDef {
        name: "js::available",
        params: &[],
        effect: true,
        cap: None,
        f: native_js_available,
    },
    NativeDef {
        name: "js::get",
        params: &[req("path")],
        effect: true,
        cap: Some(Cap::Js),
        f: gate(Cap::Js, native_js_get),
    },
    NativeDef {
        name: "js::set",
        params: &[req("path"), req("value")],
        effect: true,
        cap: Some(Cap::Js),
        f: gate(Cap::Js, native_js_set),
    },
    NativeDef {
        name: "js::call",
        params: &[req("path"), req("args")],
        effect: true,
        cap: Some(Cap::Js),
        f: gate(Cap::Js, native_js_call),
    },
    NativeDef {
        name: "js::eval",
        params: &[req("code")],
        effect: true,
        cap: Some(Cap::Js),
        f: gate(Cap::Js, native_js_eval),
    },
    // ---- 11.7: random numbers, ISO times, text codecs (`codec.rs`) ----
    NativeDef {
        name: "random::seed",
        params: &[req("n")],
        effect: true,
        cap: Some(Cap::Random),
        f: gate(Cap::Random, native_random_seed),
    },
    NativeDef {
        name: "random::int",
        params: &[req("a"), req("b")],
        effect: true,
        cap: Some(Cap::Random),
        f: gate(Cap::Random, native_random_int),
    },
    NativeDef {
        name: "random::float",
        params: &[],
        effect: true,
        cap: Some(Cap::Random),
        f: gate(Cap::Random, native_random_float),
    },
    NativeDef {
        name: "random::choice",
        params: &[req("xs")],
        effect: true,
        cap: Some(Cap::Random),
        f: gate(Cap::Random, native_random_choice),
    },
    NativeDef {
        name: "random::shuffle",
        params: &[req("xs")],
        effect: true,
        cap: Some(Cap::Random),
        f: gate(Cap::Random, native_random_shuffle),
    },
    NativeDef {
        name: "time::iso",
        params: &[req("t")],
        effect: false,
        cap: None,
        f: native_time_iso,
    },
    NativeDef {
        name: "time::parse_iso",
        params: &[req("text")],
        effect: false,
        cap: None,
        f: native_time_parse_iso,
    },
    NativeDef {
        name: "str->to_base64",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_to_base64,
    },
    NativeDef {
        name: "str->from_base64",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_from_base64,
    },
    NativeDef {
        name: "str->to_hex",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_to_hex,
    },
    NativeDef {
        name: "str->from_hex",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_from_hex,
    },
    NativeDef {
        name: "str->url_encode",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_url_encode,
    },
    NativeDef {
        name: "str->url_decode",
        params: &[req("self")],
        effect: false,
        cap: None,
        f: native_url_decode,
    },
];

/// The result of a type test `int::is(x)`.
fn is(yes: bool) -> Result<Value, RuntimeError> {
    Ok(Value::Bool(yes))
}

/// R0206 for a native that got an argument of the wrong type.
pub(crate) fn arg_type_error(native: &str, expected: &str, got: &Value) -> RuntimeError {
    RuntimeError::native_arg(native, expected, got)
}

/// R0206 unless `v` is a string. Not inlined: called by most natives,
/// whose code would each hold the error path (the binary's size, 11.2).
#[inline(never)]
fn str_arg<'v>(native: &str, v: &'v Value) -> Result<&'v str, RuntimeError> {
    match v.unwrapped() {
        Value::Str(s) => Ok(s),
        _ => Err(arg_type_error(native, "a str", v)),
    }
}

/// `print(x, end='\n')`: write `x` (Display form: strings without quotes)
/// followed by `end`; returns `()`.
fn native_print(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let end = match &args[1] {
        Value::Missing => "\n",
        other => str_arg("print", other)?,
    };
    let mut line = vm.display(&args[0])?;
    line.push_str(end);
    vm.write_stdout(&line)?;
    Ok(Value::Unit)
}

/// `str(x)`: the text `print` would show (a string is returned unchanged).
fn native_str(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match &args[0] {
        Value::Str(s) => Ok(Value::Str(Rc::clone(s))),
        other => Ok(Value::Str(vm.display(other)?.into())),
    }
}

/// `s->trim()`: `s` without leading and trailing whitespace.
fn native_trim(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->trim", &args[0])?;
    Ok(Value::Str(s.trim().into()))
}

/// `int(x)`: float → int, rounding toward zero (R0103 for NaN, infinities and
/// values outside the int range); an int is returned unchanged.
fn native_int(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let is_int = |v: &Value| matches!(v, Value::Int(_));
    if let Some(n) = vm.checked_hook(&args[0], "int", Vec::new(), "an int", is_int)? {
        return Ok(n);
    }
    match args[0].unwrapped() {
        Value::Int(n) => Ok(Value::Int(*n)),
        Value::Float(x) => {
            let t = x.trunc();
            // 2^63 is exactly representable; every float in [-2^63, 2^63)
            // fits in i64. NaN fails both comparisons.
            const LIMIT: f64 = 9_223_372_036_854_775_808.0;
            if (-LIMIT..LIMIT).contains(&t) {
                Ok(Value::Int(t as i64))
            } else {
                Err(RuntimeError::float_to_int(*x))
            }
        }
        other => Err(arg_type_error("int", "a float", other)),
    }
}

/// `float(x)`: int → float (may round above 2^53); a float is returned
/// unchanged.
fn native_float(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let is_float = |v: &Value| matches!(v, Value::Float(_));
    if let Some(x) = vm.checked_hook(&args[0], "float", Vec::new(), "a float", is_float)? {
        return Ok(x);
    }
    match args[0].unwrapped() {
        Value::Int(n) => Ok(Value::Float(*n as f64)),
        Value::Float(x) => Ok(Value::Float(*x)),
        other => Err(arg_type_error("float", "an int", other)),
    }
}

// ---- M7b: none, results, input, files -------------------------------------

/// A new `err(payload)` created at the running code's current position.
pub(crate) fn new_err(vm: &Vm<'_>, payload: Value) -> Value {
    Value::Err(Rc::new(ErrVal {
        payload,
        context: Vec::new(),
        origin: vm.current_site(),
        propagated: Vec::new(),
    }))
}

/// `ok(v)`.
fn native_ok(_vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Ok(Rc::new(args.swap_remove(0))))
}

/// `err(e)`: remembers where it was called (the origin in R0601 output).
fn native_err(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(new_err(vm, args.swap_remove(0)))
}

/// `context(r, msg)`: an `err` gets `msg` added to its context chain; an
/// `ok` passes through unchanged.
fn native_context(_vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let msg: Rc<str> = str_arg("context", &args[1])?.into();
    match args.swap_remove(0) {
        Value::Err(mut e) => {
            Rc::make_mut(&mut e).context.push(msg);
            Ok(Value::Err(e))
        }
        ok @ Value::Ok(_) => Ok(ok),
        other => Err(arg_type_error("context", "a result (ok or err)", &other)),
    }
}

/// `is_ok(r)`.
fn native_is_ok(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match &args[0] {
        Value::Ok(_) => Ok(Value::Bool(true)),
        Value::Err(_) => Ok(Value::Bool(false)),
        other => Err(arg_type_error("is_ok", "a result (ok or err)", other)),
    }
}

/// `is_err(r)`.
fn native_is_err(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match &args[0] {
        Value::Ok(_) => Ok(Value::Bool(false)),
        Value::Err(_) => Ok(Value::Bool(true)),
        other => Err(arg_type_error("is_err", "a result (ok or err)", other)),
    }
}

/// `unwrap(x)`: the value inside an `ok`; R0403 for an `err`, R0402 for
/// `none`; any other value is returned as it is (an optional that is set).
fn native_unwrap(_vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    match args.swap_remove(0) {
        Value::Ok(v) => Ok(Rc::try_unwrap(v).unwrap_or_else(|rc| (*rc).clone())),
        Value::Err(e) => Err(RuntimeError::unwrap_err(&e.payload)),
        Value::None => Err(RuntimeError::unwrap_none()),
        other => Ok(other),
    }
}

/// `or_else(x, default)` (provisional name): `default` for `none` and for
/// an `err`, the value inside an `ok`, else `x` itself.
fn native_or_else(_vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let default = args.pop().expect("two arguments");
    Ok(match args.pop().expect("two arguments") {
        Value::None | Value::Err(_) => default,
        Value::Ok(v) => Rc::try_unwrap(v).unwrap_or_else(|rc| (*rc).clone()),
        other => other,
    })
}

/// `int::parse(s)`: the int written in `s` (surrounding whitespace and a
/// sign allowed), or `none`.
fn native_parse_int(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("int::parse", &args[0])?;
    Ok(s.trim().parse::<i64>().map_or(Value::None, Value::Int))
}

/// `float::parse(s)`: the float written in `s` (`1.5`, `2e3`, `inf`), or
/// `none`.
fn native_parse_float(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("float::parse", &args[0])?;
    Ok(s.trim().parse::<f64>().map_or(Value::None, Value::Float))
}

/// `io::read_line()`: the next line of standard input without its line ending,
/// or `none` at the end of input.
fn native_read_line(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    match vm.host().read_line() {
        Ok(Some(line)) => Ok(Value::Str(line.into())),
        Ok(None) => Ok(Value::None),
        Err(e) => Err(RuntimeError::input_failed(&io_message(&e))),
    }
}

/// `fs::read(path)`: `ok(content)` or `err('cannot read …: reason')`.
fn native_read_file(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::read", &args[0])?;
    match vm.host().read_file(path) {
        Ok(text) => Ok(Value::Ok(Rc::new(Value::Str(text.into())))),
        Err(e) => {
            let msg = format!("cannot read {}: {}", quote(path), io_message(&e));
            Ok(new_err(vm, Value::Str(msg.into())))
        }
    }
}

/// `fs::write(path, content)`: `ok(())` or `err('cannot write …: reason')`.
fn native_write_file(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::write", &args[0])?;
    let content = str_arg("fs::write", &args[1])?;
    match vm.host().write_file(path, content) {
        Ok(()) => Ok(Value::Ok(Rc::new(Value::Unit))),
        Err(e) => {
            let msg = format!("cannot write {}: {}", quote(path), io_message(&e));
            Ok(new_err(vm, Value::Str(msg.into())))
        }
    }
}

/// A short, platform-independent reason for an I/O error.
pub(crate) fn io_message(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "file not found".into(),
        K::PermissionDenied => "permission denied".into(),
        K::IsADirectory => "is a directory".into(),
        K::InvalidData => "not valid UTF-8 text".into(),
        K::AlreadyExists => "it exists already".into(),
        K::DirectoryNotEmpty => "the folder is not empty".into(),
        K::NotADirectory => "not a folder".into(),
        K::AddrInUse => "the address is in use".into(),
        K::AddrNotAvailable => "no such address on this machine".into(),
        _ => {
            // Drop the OS-specific suffix " (os error 21)".
            let text = e.to_string();
            match text.find(" (os error") {
                Some(i) => text[..i].to_string(),
                None => text,
            }
        }
    }
}

// ---- M8: lists and higher-order functions ---------------------------------

/// R0206 unless `v` is a list, or has a special method `iter` (S36) that
/// returns one.
pub(crate) fn list_arg(
    vm: &mut Vm<'_>,
    native: &str,
    v: Value,
) -> Result<Rc<Vec<Value>>, RuntimeError> {
    if let Some(xs) = vm.checked_hook(&v, "iter", Vec::new(), "a list", is_list)? {
        let Value::List(xs) = xs else {
            unreachable!("checked by is_list")
        };
        return Ok(xs);
    }
    // (A class is a shared pointer: cloning what it wraps is cheap.)
    let list = match &v {
        Value::Obj(_) => v.unwrapped().clone(),
        _ => v,
    };
    match list {
        Value::List(xs) => Ok(xs),
        other => {
            let err = arg_type_error(native, "a list", &other);
            Err(match other {
                Value::Dict(_) => err.help("use d->keys() or d->values() to go through a dict"),
                _ => err,
            })
        }
    }
}

/// Whether `v` is a list (the result of a method `iter`).
fn is_list(v: &Value) -> bool {
    matches!(v, Value::List(_))
}

/// R0206 unless `v` is a dict.
pub(crate) fn dict_arg<'v>(native: &str, v: &'v Value) -> Result<&'v Dict, RuntimeError> {
    match v.unwrapped() {
        Value::Dict(d) => Ok(d),
        _ => Err(arg_type_error(native, "a dict", v)),
    }
}

/// R0206 unless `v` is an int.
#[inline(never)]
pub(crate) fn int_arg(native: &str, v: &Value) -> Result<i64, RuntimeError> {
    match v {
        Value::Int(n) => Ok(*n),
        other => Err(arg_type_error(native, "an int", other)),
    }
}

/// The elements of a list argument, owned: moved out when nothing else
/// holds the list, cloned otherwise.
fn owned_items(xs: Rc<Vec<Value>>) -> Vec<Value> {
    Rc::try_unwrap(xs).unwrap_or_else(|rc| (*rc).clone())
}

/// Call `f` with each element of a list argument, owned: moved out when
/// nothing else holds the list, else cloned one at a time (no copy of the
/// whole list up front).
fn for_each_item(
    xs: Rc<Vec<Value>>,
    mut f: impl FnMut(Value) -> Result<(), RuntimeError>,
) -> Result<(), RuntimeError> {
    match Rc::try_unwrap(xs) {
        Ok(items) => items.into_iter().try_for_each(f),
        Err(shared) => shared.iter().try_for_each(|x| f(x.clone())),
    }
}

/// The two-argument split of `args` (no allocation).
pub(crate) fn two(mut args: Vec<Value>) -> (Value, Value) {
    let b = args.pop().expect("two arguments");
    let a = args.pop().expect("two arguments");
    (a, b)
}

/// `len(x)`: number of elements of a list, tuple or dict, or of Unicode
/// scalar values of a str. Of another value: what its method `len` says (C3).
fn native_len(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let is_int = |v: &Value| matches!(v, Value::Int(_));
    if let Some(n) = vm.checked_hook(&args[0], "len", Vec::new(), "an int", is_int)? {
        return Ok(n);
    }
    match args[0].unwrapped() {
        Value::List(xs) => Ok(Value::Int(xs.len() as i64)),
        Value::Tuple(xs) => Ok(Value::Int(xs.len() as i64)),
        Value::Dict(d) => Ok(Value::Int(d.len() as i64)),
        Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
        Value::Obj(_) => match vm.checked_hook(&args[0], "iter", Vec::new(), "a list", is_list)? {
            Some(Value::List(xs)) => Ok(Value::Int(xs.len() as i64)),
            _ => Err(arg_type_error(
                "len",
                "a list, tuple, dict or str",
                &args[0],
            )),
        },
        other => Err(arg_type_error("len", "a list, tuple, dict or str", other)),
    }
}

/// `get(xs, i)`: `xs[i]`, or `none` when `i` is out of range or a key that
/// the dict does not have (S14).
fn native_get(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, i) = two(args);
    if let Some(v) = vm.hook_with(&xs, "get", vec![i.clone()])? {
        return Ok(v);
    }
    let items: &[Value] = match xs.unwrapped() {
        Value::List(xs) => xs,
        Value::Tuple(xs) => xs,
        Value::Dict(d) => {
            return Ok(d.get(&dict_key(i)?).cloned().unwrap_or(Value::None));
        }
        other => return Err(arg_type_error("get", "a list, tuple or dict", other)),
    };
    let i = int_arg("get", &i)?;
    Ok(usize::try_from(i)
        .ok()
        .and_then(|i| items.get(i))
        .cloned()
        .unwrap_or(Value::None))
}

/// `range(n)` = `0, 1, …, n-1`; `range(a, b)` = `a, …, b-1` (end-exclusive,
/// S14); empty when the end is not above the start. `step=` (11.3): every
/// `step`-th number from `a`; a negative step counts down to above `b`.
fn native_range(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (lo, hi) = match &args[1] {
        Value::Missing => (0, int_arg("range", &args[0])?),
        b => (int_arg("range", &args[0])?, int_arg("range", b)?),
    };
    let step = match &args[2] {
        Value::Missing => 1,
        Value::Int(0) => return Err(arg_type_error("range", "a step other than 0", &args[2])),
        s => int_arg("range", s)?,
    };
    let by = usize::try_from(step.unsigned_abs()).unwrap_or(usize::MAX);
    let out: Vec<Value> = if step > 0 {
        (lo..hi.max(lo)).step_by(by).map(Value::Int).collect()
    } else if hi < lo {
        (hi + 1..=lo).rev().step_by(by).map(Value::Int).collect()
    } else {
        Vec::new()
    };
    Ok(Value::List(Rc::new(out)))
}

/// `map(xs, f)`: `[f(x) for each x]`.
fn native_map(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, f) = two(args);
    let xs = list_arg(vm, "map", xs)?;
    let mut out = Vec::with_capacity(xs.len());
    for_each_item(xs, |x| {
        out.push(vm.call_value(f.clone(), vec![x])?);
        Ok(())
    })?;
    Ok(Value::List(Rc::new(out)))
}

/// `filter(xs, p)`: the elements for which `p` returns `true` (`p` must
/// return a bool, R0206).
fn native_filter(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, p) = two(args);
    let xs = list_arg(vm, "filter", xs)?;
    let mut out = Vec::new();
    for_each_item(xs, |x| match vm.call_value(p.clone(), vec![x.clone()])? {
        Value::Bool(true) => {
            out.push(x);
            Ok(())
        }
        Value::Bool(false) => Ok(()),
        other => Err(arg_type_error(
            "filter",
            "a predicate that returns a bool",
            &other,
        )),
    })?;
    Ok(Value::List(Rc::new(out)))
}

/// `reduce(xs, init, f)`: `f(…f(f(init, x0), x1)…, xn)`.
fn native_reduce(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = args.pop().expect("three arguments");
    let mut acc = args.pop().expect("three arguments");
    let xs = list_arg(vm, "reduce", args.pop().expect("three arguments"))?;
    for_each_item(xs, |x| {
        let a = std::mem::replace(&mut acc, Value::Unit);
        acc = vm.call_value(f.clone(), vec![a, x])?;
        Ok(())
    })?;
    Ok(acc)
}

/// `flat_map(xs, f)`: the lists `f(x)` joined (`f` must return a list).
fn native_flat_map(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, f) = two(args);
    let xs = list_arg(vm, "flat_map", xs)?;
    let mut out = Vec::new();
    for_each_item(xs, |x| match vm.call_value(f.clone(), vec![x])? {
        Value::List(ys) => {
            out.extend(owned_items(ys));
            Ok(())
        }
        other => Err(arg_type_error(
            "flat_map",
            "a function that returns a list",
            &other,
        )),
    })?;
    Ok(Value::List(Rc::new(out)))
}

/// `each(xs, f)`: call `f(x)` for every element (for its effects); `()`.
fn native_each(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, f) = two(args);
    let xs = list_arg(vm, "each", xs)?;
    for_each_item(xs, |x| vm.call_value(f.clone(), vec![x]).map(drop))?;
    Ok(Value::Unit)
}

/// `xs->contains(x)` and `x in xs`: whether a list or tuple has an element
/// equal to `x` (`==` rules: comparing different types is an error), a dict
/// has the key `x`, or a str contains the str `x`.
fn native_contains(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    fn any_equal(xs: &[Value], x: &Value) -> Result<Value, RuntimeError> {
        for y in xs {
            if values_equal(y, x)? {
                return Ok(Value::Bool(true));
            }
        }
        Ok(Value::Bool(false))
    }
    let is_bool = |v: &Value| matches!(v, Value::Bool(_));
    let x = vec![args[1].clone()];
    if let Some(found) = vm.checked_hook(&args[0], "contains", x, "a bool", is_bool)? {
        return Ok(found);
    }
    match (args[0].unwrapped(), &args[1]) {
        (Value::List(xs), x) => any_equal(xs, x),
        (Value::Obj(_), x) => {
            match vm.checked_hook(&args[0], "iter", Vec::new(), "a list", is_list)? {
                Some(Value::List(xs)) => any_equal(&xs, x),
                _ => Err(arg_type_error(
                    "contains",
                    "a list, tuple, dict or str",
                    &args[0],
                )),
            }
        }
        (Value::Tuple(xs), x) => any_equal(xs, x),
        (Value::Dict(d), x) => Ok(Value::Bool(d.contains_key(&dict_key(x.clone())?))),
        (Value::Str(s), Value::Str(t)) => Ok(Value::Bool(s.contains(&**t))),
        (Value::Str(_), other) => Err(arg_type_error(
            "contains",
            "a str to search for in a str",
            other,
        )),
        (other, _) => Err(arg_type_error(
            "contains",
            "a list, tuple, dict or str",
            other,
        )),
    }
}

// ---- C0: dicts -------------------------------------------------------------

/// `dict(pairs)`: a dict from a list of `(key, value)` tuples; a later equal
/// key replaces the value of an earlier one.
fn native_dict(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let pairs = list_arg(vm, "dict", args.swap_remove(0))?;
    let mut d = Dict::with_capacity(pairs.len());
    for (i, pair) in pairs.iter().enumerate() {
        match pair {
            Value::Tuple(kv) if kv.len() == 2 => {
                d.insert(dict_key(kv[0].clone())?, kv[1].clone());
            }
            other => {
                return Err(RuntimeError::native_elem(
                    "dict",
                    "a list of (key, value) tuples",
                    i,
                    other,
                ));
            }
        }
    }
    Ok(Value::Dict(Rc::new(d)))
}

/// `d->keys()`: the keys, in insertion order.
fn native_keys(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = dict_arg("dict->keys", &args[0])?;
    let keys = d.keys().map(|k| k.value().clone()).collect();
    Ok(Value::List(Rc::new(keys)))
}

/// `d->values()`: the values, in insertion order of the keys.
fn native_values(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let d = dict_arg("dict->values", &args[0])?;
    Ok(Value::List(Rc::new(d.values().cloned().collect())))
}

// ---- C4: JSON ---------------------------------------------------------------

/// `json::parse(text)`: `ok(value)` or `err('invalid JSON at 1:5: …')`.
fn native_json_parse(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match json::parse(str_arg("json::parse", &args[0])?) {
        Ok(v) => Ok(Value::Ok(Rc::new(v))),
        Err(message) => Ok(new_err(vm, Value::Str(message.into()))),
    }
}

/// More indent would be a mistake, and cost memory for every line.
const MAX_INDENT: i64 = 100;

/// An indent argument of `native`: 0 to `MAX_INDENT`, `missing` when absent.
fn indent_arg(native: &str, v: &Value, missing: usize) -> Result<usize, RuntimeError> {
    match v {
        Value::Missing => Ok(missing),
        n => match int_arg(native, n)? {
            i @ 0..=MAX_INDENT => Ok(i as usize),
            _ => {
                let expected = format!("an indent from 0 to {MAX_INDENT}");
                Err(arg_type_error(native, &expected, n))
            }
        },
    }
}

/// A `bool` argument of `native`; `false` when absent.
fn flag_arg(native: &str, v: &Value) -> Result<bool, RuntimeError> {
    match v {
        Value::Missing => Ok(false),
        Value::Bool(b) => Ok(*b),
        other => Err(arg_type_error(native, "a bool", other)),
    }
}

/// `json::encode(x, indent=0, sort_keys=false, ascii=false)`: JSON text. A
/// record or class with a method `json` is written as what it returns (S36);
/// a class without one as what it wraps; other values of a `def`,
/// functions, results, `NaN`, … are R0206.
fn native_json_encode(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let style = json::Style {
        indent: indent_arg("json::encode", &args[1], 0)?,
        sort_keys: flag_arg("json::encode", &args[2])?,
        ascii: flag_arg("json::encode", &args[3])?,
    };
    let ready = json_ready(vm, &args[0], 0)?;
    let x = ready.as_ref().unwrap_or(&args[0]);
    let mut path = Vec::new();
    if let Some(bad) = json::find_unencodable(x, &mut path) {
        return Err(RuntimeError::not_json(bad, &path));
    }
    let text = json::encode(x, style).map_err(RuntimeError::internal)?;
    Ok(Value::Str(text.into()))
}

/// `v` with every record or class that has a method `json` replaced by its
/// result, also inside lists, dicts and those results (S36); `None` when
/// nothing changes. `depth` counts the methods called on the way here: a
/// method that returns `self`, or a value holding it, has no end (R0301).
/// A result with no JSON form is R0206.
fn json_ready(vm: &mut Vm<'_>, v: &Value, depth: usize) -> Result<Option<Value>, RuntimeError> {
    match v {
        Value::Obj(_) => match vm.hook(v, "json")? {
            Some(r) => {
                if depth >= vm.max_reentry() {
                    return Err(RuntimeError::json_hook_overflow(vm.max_reentry()));
                }
                let r = json_ready(vm, &r, depth + 1)?.unwrap_or(r);
                if json::find_unencodable(&r, &mut Vec::new()).is_some() {
                    return Err(RuntimeError::hook_result(v, "json", "a JSON value", &r));
                }
                Ok(Some(r))
            }
            None if !std::ptr::eq(v.unwrapped(), v) => {
                let inner = v.unwrapped().clone();
                json_ready(vm, &inner, depth)
            }
            None => Ok(None),
        },
        Value::List(xs) => {
            let mut out: Option<Vec<Value>> = None;
            for (i, x) in xs.iter().enumerate() {
                if let Some(y) = json_ready(vm, x, depth)? {
                    out.get_or_insert_with(|| xs[..i].to_vec()).push(y);
                } else if let Some(out) = &mut out {
                    out.push(x.clone());
                }
            }
            Ok(out.map(|xs| Value::List(Rc::new(xs))))
        }
        Value::Dict(d) => {
            let mut changed = false;
            let mut out = Dict::new();
            for (k, x) in d.iter() {
                let y = json_ready(vm, x, depth)?;
                changed |= y.is_some();
                out.insert(k.clone(), y.unwrap_or_else(|| x.clone()));
            }
            Ok(changed.then(|| Value::Dict(Rc::new(out))))
        }
        _ => Ok(None),
    }
}

/// `json::minify(text)`: the JSON text on one line, without spaces.
fn native_json_minify(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = str_arg("json::minify", &args[0])?;
    Ok(text_result(vm, json::reformat(text, 0)))
}

/// `json::indent(text, width=2)`: the JSON text with `width` spaces per level.
fn native_json_indent(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = str_arg("json::indent", &args[0])?;
    let width = indent_arg("json::indent", &args[1], 2)?;
    Ok(text_result(vm, json::reformat(text, width)))
}

/// `json::escape(s)`: the body of a JSON string for `s`.
fn native_json_escape(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("json::escape", &args[0])?;
    Ok(Value::Str(json::escape(s).into()))
}

/// `json::unescape(s)`: the text of a JSON string body.
fn native_json_unescape(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("json::unescape", &args[0])?;
    Ok(text_result(vm, json::unescape(s)))
}

/// `ok(text)`, or `err(message)`.
fn text_result(vm: &Vm<'_>, r: Result<String, String>) -> Value {
    match r {
        Ok(text) => Value::Ok(Rc::new(Value::Str(text.into()))),
        Err(message) => new_err(vm, Value::Str(message.into())),
    }
}

/// `xs->append(x)`: a list with `x` added at the end. O(1) when nothing
/// else holds `xs` (it is reused), else a copy.
fn native_append(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, x) = two(args);
    let mut xs = list_arg(vm, "list->append", xs)?;
    Rc::make_mut(&mut xs).push(x);
    Ok(Value::List(xs))
}

/// `xs->reverse()`: the elements in reverse order.
fn native_reverse(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut xs = list_arg(vm, "list->reverse", args.swap_remove(0))?;
    Rc::make_mut(&mut xs).reverse();
    Ok(Value::List(xs))
}

/// `s->lines()`: the lines of `s` without their line endings (`\n` or
/// `\r\n`); a final line ending does not start another line.
fn native_lines(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->lines", &args[0])?;
    Ok(Value::List(Rc::new(
        s.lines().map(|l| Value::Str(l.into())).collect(),
    )))
}

// ---- T2: regex --------------------------------------------------------------

/// `regex::new(source)`: a regex made at run time, or an err.
fn native_regex_new(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    match text::Re::new(str_arg("regex::new", &args[0])?) {
        Ok(r) => Ok(Value::Ok(Rc::new(Value::Regex(Rc::new(r))))),
        Err(why) => {
            let msg = format!("invalid regex: {why}");
            Ok(new_err(vm, Value::Str(msg.into())))
        }
    }
}

// ---- L1: environment and terminal -------------------------------------------

/// `env::get(name)`: the variable, or `none` when it is not set.
fn native_env_get(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = str_arg("env::get", &args[0])?;
    let value = vm.host().env(name);
    Ok(value.map_or(Value::None, |v| Value::Str(v.into())))
}

// ---- 11.1: the program and its environment ---------------------------------

/// A list of strs.
fn str_list(items: Vec<String>) -> Value {
    Value::List(Rc::new(
        items.into_iter().map(|s| Value::Str(s.into())).collect(),
    ))
}

/// `env::args()`: the arguments after the program's file.
fn native_env_args(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(str_list(vm.host().args()))
}

/// `env::script()`: the program's file as it was named, or `''`.
fn native_env_script(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Str(vm.host().main_file().unwrap_or_default().into()))
}

/// `env::pid()`: the process id, 0 where there is none.
fn native_env_pid(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Int(vm.host().pid()))
}

/// `env::cwd()`: `ok(directory)` or an err.
fn native_env_cwd(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    match vm.host().cwd() {
        Ok(dir) => Ok(Value::Ok(Rc::new(Value::Str(dir.into())))),
        Err(e) => {
            let msg = format!("no working directory: {}", io_message(&e));
            Ok(new_err(vm, Value::Str(msg.into())))
        }
    }
}

/// `env::vars()`: every variable, sorted by name.
fn native_env_vars(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mut vars = vm.host().vars();
    vars.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    let d: Dict = vars
        .into_iter()
        .map(|(k, v)| (Key::str(&k), Value::Str(v.into())))
        .collect();
    Ok(Value::Dict(Rc::new(d)))
}

/// `env::set(name, value)`: set a variable, or remove it with `none`, for
/// the program and the commands it runs.
fn native_env_set(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let name = str_arg("env::set", &args[0])?;
    let value = match args[1].unwrapped() {
        Value::None => None,
        v => Some(match v {
            Value::Str(s) => &**s,
            _ => return Err(arg_type_error("env::set", "a str or none", &args[1])),
        }),
    };
    let why = if name.is_empty() || name.contains(['=', '\0']) {
        Some("a name must not be empty or hold `=` or a NUL character".to_string())
    } else if value.is_some_and(|v| v.contains('\0')) {
        Some("a value must not hold a NUL character".to_string())
    } else {
        vm.host().set_env(name, value).err().map(|e| io_message(&e))
    };
    match why {
        None => Ok(Value::Ok(Rc::new(Value::Unit))),
        Some(why) => {
            let msg = format!("cannot set {}: {why}", quote(name));
            Ok(new_err(vm, Value::Str(msg.into())))
        }
    }
}

/// `env::platform()`: the operating system (`linux`, `macos`, …).
fn native_env_platform(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Str(vm.host().platform().into()))
}

/// `env::exit(code=0)`: end the program with `code` (R0802, never shown).
fn native_env_exit(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let code = match &args[0] {
        Value::Missing => 0,
        v => int_arg("env::exit", v)?,
    };
    match u8::try_from(code) {
        Ok(code) => Err(RuntimeError::exit(code)),
        Err(_) => Err(arg_type_error(
            "env::exit",
            "an exit code from 0 to 255",
            &args[0],
        )),
    }
}

// ---- 11.2: files and folders ------------------------------------------------

/// `ok(())`.
fn ok_unit() -> Value {
    Value::Ok(Rc::new(Value::Unit))
}

/// Run `op` on the host: its result, or an err value `'{what}: reason'`.
/// Not inlined: twenty natives share it (the size of the binary, 11.2).
#[inline(never)]
fn fs_do(vm: &mut Vm<'_>, op: FsOp<'_>, what: impl FnOnce() -> String) -> Result<FsOut, Value> {
    vm.host().fs(op).map_err(|e| {
        let msg = format!("{}: {}", what(), io_message(&e));
        new_err(vm, Value::Str(msg.into()))
    })
}

/// `ok(())` when `op` worked, else the err `cannot {verb} 'path': reason`.
#[inline(never)]
fn fs_unit(vm: &mut Vm<'_>, op: FsOp<'_>, verb: &str, path: &str) -> Result<Value, RuntimeError> {
    Ok(
        match fs_do(vm, op, || format!("cannot {verb} {}", quote(path))) {
            Ok(_) => ok_unit(),
            Err(e) => e,
        },
    )
}

/// Like `fs_unit`, for an operation from `src` to `dest`.
fn fs_two(
    vm: &mut Vm<'_>,
    args: &[Value],
    native: &str,
    verb: &str,
) -> Result<Value, RuntimeError> {
    let src = str_arg(native, &args[0])?;
    let dest = str_arg(native, &args[1])?;
    let op = match verb {
        "rename" => FsOp::Rename {
            from: src,
            to: dest,
        },
        _ => FsOp::Copy {
            from: src,
            to: dest,
        },
    };
    let what = || format!("cannot {verb} {} to {}", quote(src), quote(dest));
    Ok(match fs_do(vm, op, what) {
        Ok(_) => ok_unit(),
        Err(e) => e,
    })
}

/// A bool keyword argument with its default.
pub(crate) fn flag_or(native: &str, v: &Value, default: bool) -> Result<bool, RuntimeError> {
    match v {
        Value::Missing => Ok(default),
        other => flag_arg(native, other),
    }
}

/// `fs::exists(path)`.
fn native_fs_exists(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::exists", &args[0])?;
    Ok(Value::Bool(matches!(
        vm.host().fs(FsOp::Exists(path)),
        Ok(FsOut::Bool(true))
    )))
}

/// `fs::stat_of(path)`: `ok((kind, size, modified, mode, readonly))`; the
/// record `fs::info` is made in `fs.vl`.
fn native_fs_stat_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::stat", &args[0])?;
    Ok(
        match fs_do(vm, FsOp::Stat(path), || {
            format!("cannot stat {}", quote(path))
        }) {
            Ok(FsOut::Info(i)) => {
                let fields = [
                    Value::Str(i.kind.into()),
                    Value::Int(i.size),
                    Value::Float(i.modified),
                    Value::Int(i.mode),
                    Value::Bool(i.readonly),
                ];
                Value::Ok(Rc::new(Value::Tuple(Rc::new(fields))))
            }
            Ok(_) => return Err(RuntimeError::internal("fs::stat: not an info")),
            Err(e) => e,
        },
    )
}

/// `fs::list(dir, recursive=false)`: the sorted names in a folder.
fn native_fs_list(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dir = str_arg("fs::list", &args[0])?;
    let recursive = flag_or("fs::list", &args[1], false)?;
    let op = FsOp::List { dir, recursive };
    Ok(
        match fs_do(vm, op, || format!("cannot list {}", quote(dir))) {
            Ok(FsOut::Names(names)) => Value::Ok(Rc::new(str_list(names))),
            Ok(_) => return Err(RuntimeError::internal("fs::list: no names")),
            Err(e) => e,
        },
    )
}

/// `fs::append(path, text)`.
fn native_fs_append(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::append", &args[0])?;
    let text = str_arg("fs::append", &args[1])?;
    fs_unit(vm, FsOp::Append { path, text }, "append to", path)
}

/// `fs::mkdir(path, parents=true)`.
fn native_fs_mkdir(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::mkdir", &args[0])?;
    let parents = flag_or("fs::mkdir", &args[1], true)?;
    fs_unit(vm, FsOp::Mkdir { path, parents }, "create the folder", path)
}

/// `fs::remove(path, recursive=false)`.
fn native_fs_remove(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::remove", &args[0])?;
    let recursive = flag_or("fs::remove", &args[1], false)?;
    fs_unit(vm, FsOp::Remove { path, recursive }, "remove", path)
}

/// `fs::rename(src, dest)`.
fn native_fs_rename(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    fs_two(vm, &args, "fs::rename", "rename")
}

/// `fs::copy(src, dest)`.
fn native_fs_copy(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    fs_two(vm, &args, "fs::copy", "copy")
}

/// `fs::chmod(path, mode)`: `mode` from 0 to `0o7777`.
fn native_fs_chmod(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::chmod", &args[0])?;
    let mode = int_arg("fs::chmod", &args[1])?;
    let Some(mode) = u32::try_from(mode).ok().filter(|m| *m <= 0o7777) else {
        return Err(arg_type_error(
            "fs::chmod",
            "permission bits from 0 to 0o7777",
            &args[1],
        ));
    };
    fs_unit(
        vm,
        FsOp::Chmod { path, mode },
        "change the permissions of",
        path,
    )
}

/// `fs::touch(path)`.
fn native_fs_touch(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::touch", &args[0])?;
    fs_unit(vm, FsOp::Touch(path), "touch", path)
}

/// A path the host returns as `ok(path)`, or the err.
#[inline(never)]
fn fs_path(
    vm: &mut Vm<'_>,
    op: FsOp<'_>,
    what: impl FnOnce() -> String,
) -> Result<Value, RuntimeError> {
    Ok(match fs_do(vm, op, what) {
        Ok(FsOut::Path(p)) => Value::Ok(Rc::new(Value::Str(p.into()))),
        Ok(_) => return Err(RuntimeError::internal("fs: no path")),
        Err(e) => e,
    })
}

/// `fs::absolute(path)`.
fn native_fs_absolute(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::absolute", &args[0])?;
    fs_path(vm, FsOp::Absolute(path), || {
        format!("cannot resolve {}", quote(path))
    })
}

/// `fs::temp_dir()`: the folder, or `''` where there is none.
fn native_fs_temp_dir(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let dir = match vm.host().fs(FsOp::TempDir) {
        Ok(FsOut::Path(p)) => p,
        _ => String::new(),
    };
    Ok(Value::Str(dir.into()))
}

/// `fs::open_id(path, mode)`: `ok(number)` of the open file.
fn native_fs_open_id(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("fs::open", &args[0])?;
    let Some(mode) = Mode::parse(str_arg("fs::open", &args[1])?) else {
        return Err(arg_type_error(
            "fs::open",
            "the mode 'r', 'w' or 'a'",
            &args[1],
        ));
    };
    let op = FsOp::Open { path, mode };
    Ok(
        match fs_do(vm, op, || format!("cannot open {}", quote(path))) {
            Ok(FsOut::Handle(id)) => Value::Ok(Rc::new(Value::Int(id))),
            Ok(_) => return Err(RuntimeError::internal("fs::open: no handle")),
            Err(e) => e,
        },
    )
}

/// `fs::read_line_of(id)`: `ok(line)`, `ok(none)` at the end, or an err.
fn native_fs_read_line_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("fs::read_line_of", &args[0])?;
    Ok(
        match fs_do(vm, FsOp::ReadLine(id), || "cannot read a line".into()) {
            Ok(FsOut::Line(line)) => {
                Value::Ok(Rc::new(line.map_or(Value::None, |l| Value::Str(l.into()))))
            }
            Ok(_) => return Err(RuntimeError::internal("fs::read_line: no line")),
            Err(e) => e,
        },
    )
}

/// `fs::write_to(id, text)`.
fn native_fs_write_to(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("fs::write_to", &args[0])?;
    let text = str_arg("fs::write_to", &args[1])?;
    Ok(
        match fs_do(vm, FsOp::Write { id, text }, || "cannot write".into()) {
            Ok(_) => ok_unit(),
            Err(e) => e,
        },
    )
}

/// `fs::close_id(id)`.
fn native_fs_close_id(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("fs::close_id", &args[0])?;
    Ok(match fs_do(vm, FsOp::Close(id), || "cannot close".into()) {
        Ok(_) => ok_unit(),
        Err(e) => e,
    })
}

/// `fs::join(parts)`: the parts with the separator between them; an
/// absolute part starts over (`join(['a', '/b'])` is `/b`).
fn native_fs_join(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let parts = list_arg(vm, "fs::join", args.remove(0))?;
    let mut path = std::path::PathBuf::new();
    for part in parts.iter() {
        path.push(str_arg("fs::join", part)?);
    }
    Ok(Value::Str(path.to_string_lossy().into()))
}

/// A part of a path (`fs::name`, `stem`, `ext`, `parent`), or `''`.
#[inline(never)]
fn path_part(
    args: &[Value],
    native: &str,
    part: fn(&std::path::Path) -> Option<&std::ffi::OsStr>,
) -> Result<Value, RuntimeError> {
    let path = std::path::Path::new(str_arg(native, &args[0])?);
    let text = part(path).map_or(String::new(), |p| p.to_string_lossy().into_owned());
    Ok(Value::Str(text.into()))
}

/// `fs::name(path)`: the last part, `'b.txt'` of `'a/b.txt'`.
fn native_fs_name(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    path_part(&args, "fs::name", std::path::Path::file_name)
}

/// `fs::stem(path)`: the last part without its extension, `'b'`.
fn native_fs_stem(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    path_part(&args, "fs::stem", std::path::Path::file_stem)
}

/// `fs::ext(path)`: the extension without its dot, `'txt'`.
fn native_fs_ext(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    path_part(&args, "fs::ext", std::path::Path::extension)
}

/// `fs::parent(path)`: the path without its last part, `'a'`.
fn native_fs_parent(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    path_part(&args, "fs::parent", |p| {
        p.parent().map(std::path::Path::as_os_str)
    })
}

/// `tty::size()`: (columns, rows), or `none`.
fn native_tty_size(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(vm.host().size().map_or(Value::None, |(columns, rows)| {
        let pair = [columns, rows].map(|n| Value::Int(n.into()));
        Value::Tuple(Rc::new(pair))
    }))
}

/// `tty::width(s)`: how many columns `s` takes.
fn native_tty_width(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("tty::width", &args[0])?;
    Ok(Value::Int(tty::width(s) as i64))
}

/// `tty::raw(f)`: the result of `f()`, called in raw mode. Raw mode ends with
/// the outermost call, also after a runtime error.
fn native_tty_raw(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = args.swap_remove(0);
    let outermost = !vm.host().is_raw();
    if outermost {
        if let Err(e) = vm.host().enter_raw() {
            let msg = format!("no raw mode: {}", io_message(&e));
            return Ok(new_err(vm, Value::Str(msg.into())));
        }
    }
    let result = vm.call_value(f, Vec::new());
    let left = match outermost {
        true => vm.host().leave_raw(),
        false => Ok(()),
    };
    let result = result?;
    if !matches!(result, Value::Ok(_) | Value::Err(_)) {
        let expected = "a function that returns a result (ok or err)";
        return Err(arg_type_error("tty::raw", expected, &result));
    }
    match left {
        // An err of the callback says more than one about the terminal.
        Err(e) if matches!(result, Value::Ok(_)) => {
            let msg = format!("cannot restore the terminal: {}", io_message(&e));
            Ok(new_err(vm, Value::Str(msg.into())))
        }
        _ => Ok(result),
    }
}

/// `tty::read_key()`: the name of the next key, or an err at the end of input.
fn native_tty_read_key(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    if !vm.host().is_raw() {
        return Err(RuntimeError::not_raw("tty::read_key"));
    }
    let msg = match vm.host().read_key() {
        Ok(Some(key)) => return Ok(Value::Ok(Rc::new(Value::Str(key.into())))),
        Ok(None) => "input ended".to_string(),
        Err(e) => format!("cannot read a key: {}", io_message(&e)),
    };
    Ok(new_err(vm, Value::Str(msg.into())))
}

/// `tty::wait_key(ms)`: the next key within `ms` milliseconds (negative: no
/// limit), `none` if none came, an err at the end of input (10.1). Other
/// events (tasks that end, a new window size) do not end the wait.
fn native_tty_wait_key(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let ms = int_arg("tty::wait_key", &args[0])?;
    if !vm.host().is_raw() {
        return Err(RuntimeError::not_raw("tty::wait_key"));
    }
    let deadline = (ms >= 0).then(|| vm.host().now() + ms as f64 / 1000.0);
    let msg = loop {
        let left = deadline.map(|d| (d - vm.host().now()).max(0.0));
        match vm.host().next_event(left) {
            Ok(Event::Key(key)) => return Ok(Value::Ok(Rc::new(Value::Str(key.into())))),
            Ok(Event::Timeout) => return Ok(Value::Ok(Rc::new(Value::None))),
            Ok(Event::InputEnd | Event::End) => break "input ended".to_string(),
            Ok(Event::TaskDone(_) | Event::Resize(..)) => {}
            Err(e) => break format!("cannot read a key: {}", io_message(&e)),
        }
    };
    Ok(new_err(vm, Value::Str(msg.into())))
}

// ---- X1: special methods (S36) ---------------------------------------------

/// The elements of a list, tuple or str (its characters), or what the
/// method `iter` of a value returns (S36). R0206 for anything else.
pub(crate) fn sequence(
    vm: &mut Vm<'_>,
    native: &str,
    v: Value,
) -> Result<Rc<Vec<Value>>, RuntimeError> {
    if let Some(Value::List(xs)) = vm.checked_hook(&v, "iter", Vec::new(), "a list", is_list)? {
        return Ok(xs);
    }
    match v.unwrapped() {
        Value::Tuple(xs) => Ok(Rc::new(xs.to_vec())),
        Value::Str(s) => Ok(Rc::new(
            s.chars()
                .map(|c| Value::Str(c.to_string().into()))
                .collect(),
        )),
        Value::List(xs) => Ok(Rc::clone(xs)),
        _ => Err(arg_type_error(native, "a list, tuple or str", &v)),
    }
}

/// `head(xs)`: the first element, or `none` if there is none. A value with a
/// method `head` says itself.
fn native_head(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let xs = args.swap_remove(0);
    if let Some(v) = vm.hook(&xs, "head")? {
        return Ok(v);
    }
    if let Value::Str(s) = xs.unwrapped() {
        return Ok(s
            .chars()
            .next()
            .map_or(Value::None, |c| Value::Str(c.to_string().into())));
    }
    let xs = sequence(vm, "head", xs)?;
    Ok(xs.first().cloned().unwrap_or(Value::None))
}

/// `last(xs)`: the last element, or `none` if there is none. A value with a
/// method `last` says itself.
fn native_last(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let xs = args.swap_remove(0);
    if let Some(v) = vm.hook(&xs, "last")? {
        return Ok(v);
    }
    if let Value::Str(s) = xs.unwrapped() {
        return Ok(s
            .chars()
            .last()
            .map_or(Value::None, |c| Value::Str(c.to_string().into())));
    }
    let xs = sequence(vm, "last", xs)?;
    Ok(xs.last().cloned().unwrap_or(Value::None))
}

/// The elements of `args[0]` and what they are compared by: themselves, or
/// `key(x)` when the keyword `key` is given.
fn keyed(
    vm: &mut Vm<'_>,
    native: &str,
    mut args: Vec<Value>,
) -> Result<(Rc<Vec<Value>>, Vec<Value>), RuntimeError> {
    let key = args.pop().expect("two arguments");
    let xs = sequence(vm, native, args.pop().expect("two arguments"))?;
    let keys = match key {
        Value::Missing | Value::None => xs.to_vec(),
        f => {
            let mut keys = Vec::with_capacity(xs.len());
            for x in xs.iter() {
                keys.push(vm.call_value(f.clone(), vec![x.clone()])?);
            }
            keys
        }
    };
    Ok((xs, keys))
}

/// `sort(xs, key=none)`: the elements in ascending order of `<` (also the
/// method `<` of a record), or of `key(x)`. Equal ones keep their order.
fn native_sort(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, keys) = keyed(vm, "sort", args)?;
    // A merge sort: it only asks `<`, which may be a method of the program
    // and fail, and stays correct whatever `<` answers.
    let n = keys.len();
    let mut order: Vec<usize> = (0..n).collect();
    let mut next = order.clone();
    let mut width = 1;
    while width < n {
        let mut start = 0;
        while start < n {
            let mid = (start + width).min(n);
            let end = (start + 2 * width).min(n);
            let (mut i, mut j) = (start, mid);
            for slot in &mut next[start..end] {
                // The right one goes first only if it is less: stable.
                let right =
                    j < end && (i == mid || vm.less_than(&keys[order[j]], &keys[order[i]])?);
                if right {
                    *slot = order[j];
                    j += 1;
                } else {
                    *slot = order[i];
                    i += 1;
                }
            }
            start = end;
        }
        std::mem::swap(&mut order, &mut next);
        width *= 2;
    }
    Ok(Value::List(Rc::new(
        order.into_iter().map(|i| xs[i].clone()).collect(),
    )))
}

/// `min(xs, key=none)`: the first least element, or `none` for no elements.
fn native_min(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, keys) = keyed(vm, "min", args)?;
    let mut best = 0;
    for i in 1..keys.len() {
        if vm.less_than(&keys[i], &keys[best])? {
            best = i;
        }
    }
    Ok(xs.get(best).cloned().unwrap_or(Value::None))
}

/// `max(xs, key=none)`: the first greatest element, or `none` for no elements.
fn native_max(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (xs, keys) = keyed(vm, "max", args)?;
    let mut best = 0;
    for i in 1..keys.len() {
        if vm.less_than(&keys[best], &keys[i])? {
            best = i;
        }
    }
    Ok(xs.get(best).cloned().unwrap_or(Value::None))
}

// ---- 9.2: tasks and time (S37) ----

/// `task::start(f)`: run `f()` in a new task (`task.rs`); its number.
fn native_task_start(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let f = args.swap_remove(0);
    Ok(Value::Int(crate::task::spawn(vm, f)?))
}

/// `task::result(id)`: the result of task `id`, after waiting for it.
fn native_task_result(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("task::result", &args[0])?;
    crate::task::wait(vm, id)
}

/// `task::finished(id)`: whether task `id` has ended.
fn native_task_finished(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("task::finished", &args[0])?;
    Ok(Value::Bool(crate::task::finished(vm, id)?))
}

/// `task::ready(ids)`: the place in `ids` of a task that has ended.
fn native_task_ready(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let xs = list_arg(vm, "task::ready", args.swap_remove(0))?;
    let ids = xs
        .iter()
        .map(|x| int_arg("task::ready", x))
        .collect::<Result<Vec<i64>, RuntimeError>>()?;
    Ok(Value::Int(crate::task::ready(vm, &ids)? as i64))
}

/// `time::sleep(seconds)`.
fn native_time_sleep(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Value::Float(s) = args[0] else {
        return Err(arg_type_error("time::sleep", "a float", &args[0]));
    };
    vm.host().sleep(s);
    Ok(Value::Unit)
}

/// `time::now()`: seconds since 1970, with fractions.
fn native_time_now(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    Ok(Value::Float(vm.host().now()))
}

// ---- 9.3, 9.4: commands (S37) ----

/// The commands of a pipeline: a list of lists of str.
fn commands_arg(vm: &mut Vm<'_>, native: &str, v: Value) -> Result<Vec<Vec<String>>, RuntimeError> {
    let cmds = list_arg(vm, native, v)?;
    let mut out = Vec::with_capacity(cmds.len());
    for c in cmds.iter() {
        let Value::List(argv) = c else {
            return Err(arg_type_error(native, "a list of lists of str", c));
        };
        let argv = argv
            .iter()
            .map(|a| str_arg(native, a).map(str::to_string))
            .collect::<Result<Vec<String>, RuntimeError>>()?;
        out.push(argv);
    }
    Ok(out)
}

/// A tuple of values.
fn tuple(items: Vec<Value>) -> Value {
    Value::Tuple(items.into())
}

/// `(code, stdout, stderr, seconds)`.
fn output_value(o: crate::process::Output) -> Value {
    tuple(vec![
        Value::Int(o.code),
        Value::Str(o.stdout.into()),
        Value::Str(o.stderr.into()),
        Value::Float(o.duration),
    ])
}

/// A host failure of a background command: a fault (R0501).
fn command_failed(e: &std::io::Error) -> RuntimeError {
    RuntimeError::new(
        crate::error::ErrorKind::HostIo,
        format!("cannot run a command: {}", io_message(e)),
    )
}

/// `proc::exec(cmds, timeout, stdin, env, cwd)`: run a pipeline to its end.
fn native_proc_exec(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cmds = commands_arg(
        vm,
        "proc::exec",
        std::mem::replace(&mut args[0], Value::Unit),
    )?;
    let timeout = int_arg("proc::exec", &args[1])?;
    let stdin = match &args[2] {
        Value::None => None,
        v => Some(str_arg("proc::exec", v)?),
    };
    let env = match &args[3] {
        Value::Dict(d) => d
            .iter()
            .map(|(k, v)| {
                let k = str_arg("proc::exec", k.value())?.to_string();
                Ok((k, str_arg("proc::exec", v)?.to_string()))
            })
            .collect::<Result<Vec<_>, RuntimeError>>()?,
        other => return Err(arg_type_error("proc::exec", "a dict", other)),
    };
    let cwd = match &args[4] {
        Value::None => None,
        v => Some(str_arg("proc::exec", v)?),
    };
    let opts = crate::process::Options {
        timeout: (timeout > 0).then(|| std::time::Duration::from_secs(timeout.unsigned_abs())),
        stdin,
        env,
        remove: Vec::new(),
        cwd,
    };
    let result = vm.host().run_command(&cmds, &opts);
    match result {
        Ok(o) => Ok(Value::Ok(Rc::new(output_value(o)))),
        Err(e) => Ok(new_err(vm, Value::Str(io_message(&e).into()))),
    }
}

/// `proc::launch(cmds)`: start a pipeline in the background.
fn native_proc_launch(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let cmds = commands_arg(vm, "proc::launch", args.swap_remove(0))?;
    let host = vm.host();
    let id = host.start_command(&cmds).map_err(|e| command_failed(&e))?;
    let pid = host.poll_command(id).map_err(|e| command_failed(&e))?.pid;
    Ok(tuple(vec![Value::Int(id), Value::Int(pid)]))
}

/// `proc::poll(id)`: (pid, stdout, stderr, running, code).
fn native_proc_poll(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("proc::poll", &args[0])?;
    let s = vm.host().poll_command(id).map_err(|e| command_failed(&e))?;
    Ok(tuple(vec![
        Value::Int(s.pid),
        Value::Str(s.stdout.into()),
        Value::Str(s.stderr.into()),
        Value::Bool(s.running),
        s.code.map_or(Value::None, Value::Int),
    ]))
}

/// `proc::finish(id)`: wait; (code, stdout, stderr, seconds).
fn native_proc_finish(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("proc::finish", &args[0])?;
    let o = vm.host().wait_command(id).map_err(|e| command_failed(&e))?;
    Ok(output_value(o))
}

/// `proc::terminate(id)`: end it; `err` if that fails.
fn native_proc_terminate(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let id = int_arg("proc::terminate", &args[0])?;
    match vm.host().end_command(id) {
        Ok(()) => Ok(Value::Ok(Rc::new(Value::Unit))),
        Err(e) => Ok(new_err(vm, Value::Str(io_message(&e).into()))),
    }
}

// ---- http (11.4) ------------------------------------------------------------

/// `io::eprint(x, end='\n')`: `print` to standard error.
fn native_eprint(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let end = match &args[1] {
        Value::Missing => "\n",
        other => str_arg("io::eprint", other)?,
    };
    let mut line = vm.display(&args[0])?;
    line.push_str(end);
    vm.write_stderr(&line)?;
    Ok(Value::Unit)
}

/// Run `op` on the host: its result, or the err `'{what}: reason'`.
#[inline(never)]
fn net_do(vm: &mut Vm<'_>, op: NetOp<'_>, what: &str) -> Result<NetOut, Value> {
    vm.host().net(op).map_err(|e| {
        let msg = format!("{what}: {}", io_message(&e));
        new_err(vm, Value::Str(msg.into()))
    })
}

/// `ok(())` when `op` worked, else the err `{what}: reason`.
#[inline(never)]
fn net_unit(vm: &mut Vm<'_>, op: NetOp<'_>, what: &str) -> Value {
    match net_do(vm, op, what) {
        Ok(_) => ok_unit(),
        Err(e) => e,
    }
}

/// A str-to-str dict, as pairs in its order.
fn str_dict(native: &str, v: &Value) -> Result<Vec<(String, String)>, RuntimeError> {
    let d = dict_arg(native, v)?;
    let mut out = Vec::with_capacity(d.len());
    for (k, v) in d {
        match (k.value(), v) {
            (Value::Str(k), Value::Str(v)) => out.push((k.to_string(), v.to_string())),
            _ => return Err(arg_type_error(native, "a dict<str, str>", v)),
        }
    }
    Ok(out)
}

/// Pairs as a str-to-str dict (a later equal name wins).
fn pairs_dict(pairs: Vec<(String, String)>) -> Value {
    let mut d = Dict::with_capacity(pairs.len());
    for (k, v) in pairs {
        d.insert(Key::str(&k), Value::Str(v.into()));
    }
    Value::Dict(Rc::new(d))
}

/// `http::listen_of(host, port)`: `(server number, port)`.
fn native_http_listen_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let host = str_arg("http::listen", &args[0])?;
    let port = int_arg("http::listen", &args[1])?;
    let Ok(port) = u16::try_from(port) else {
        return Err(arg_type_error(
            "http::listen",
            "a port in 0..65535",
            &args[1],
        ));
    };
    let what = format!("cannot listen on {host}:{port}");
    Ok(match net_do(vm, NetOp::Listen { host, port }, &what) {
        Ok(NetOut::Server { id, port }) => Value::Ok(Rc::new(Value::Tuple(Rc::new([
            Value::Int(id),
            Value::Int(i64::from(port)),
        ])))),
        Ok(_) => return Err(RuntimeError::internal("http::listen: no server")),
        Err(e) => e,
    })
}

/// `http::next_of(server, timeout)`: the next event as a tuple, `none` after
/// `timeout` seconds (below 0: no limit). `('request', id, method, path,
/// query, headers, body, peer)`, `('message', socket, text)`, `('close',
/// socket)`.
fn native_http_next_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let server = int_arg("http::next", &args[0])?;
    let timeout = match &args[1] {
        Value::Int(n) => *n as f64,
        Value::Float(f) => *f,
        other => return Err(arg_type_error("http::next", "a number of seconds", other)),
    };
    let op = NetOp::Next {
        server,
        timeout: (timeout >= 0.0).then_some(timeout),
    };
    let event = match net_do(vm, op, "cannot wait for a request") {
        Ok(NetOut::Event(None)) => Value::None,
        Ok(NetOut::Event(Some(e))) => event_tuple(e),
        Ok(NetOut::Ended) => {
            let msg = "no more requests: the events script has ended";
            return Ok(new_err(vm, Value::Str(msg.into())));
        }
        Ok(_) => return Err(RuntimeError::internal("http::next: no event")),
        Err(e) => return Ok(e),
    };
    Ok(Value::Ok(Rc::new(event)))
}

/// A server's event as `http::next_of` gives it: `('request', id, method,
/// path, query, headers, body, peer)`, `('message', socket, text)`,
/// `('close', socket)`.
pub(crate) fn event_tuple(e: NetEvent) -> Value {
    let s = |t: String| Value::Str(t.into());
    match e {
        NetEvent::Request(r) => Value::Tuple(Rc::new([
            Value::Str("request".into()),
            Value::Int(r.id),
            s(r.method),
            s(r.path),
            pairs_dict(r.query),
            pairs_dict(r.headers),
            s(r.body),
            s(r.peer),
        ])),
        NetEvent::Message { socket, text } => Value::Tuple(Rc::new([
            Value::Str("message".into()),
            Value::Int(socket),
            s(text),
        ])),
        NetEvent::Closed { socket } => {
            Value::Tuple(Rc::new([Value::Str("close".into()), Value::Int(socket)]))
        }
    }
}

/// `http::reply_to(server, request, status, headers, body)`.
fn native_http_reply_to(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let server = int_arg("http::reply", &args[0])?;
    let request = int_arg("http::reply", &args[1])?;
    let status = int_arg("http::reply", &args[2])?;
    let Some(status) = u16::try_from(status)
        .ok()
        .filter(|s| (100..=999).contains(s))
    else {
        return Err(arg_type_error(
            "http::reply",
            "a status in 100..999",
            &args[2],
        ));
    };
    let headers = str_dict("http::reply", &args[3])?;
    let body = str_arg("http::reply", &args[4])?.to_owned();
    let response = Response {
        status,
        headers,
        body,
    };
    let op = NetOp::Reply {
        server,
        request,
        response,
    };
    Ok(net_unit(vm, op, "cannot reply"))
}

/// `http::upgrade_of(server, request)`: the request becomes WebSocket number
/// `request`.
fn native_http_upgrade_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let server = int_arg("http::upgrade", &args[0])?;
    let request = int_arg("http::upgrade", &args[1])?;
    let op = NetOp::Upgrade { server, request };
    Ok(net_unit(vm, op, "cannot open a WebSocket"))
}

/// `http::send_to(server, socket, text)`.
fn native_http_send_to(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let server = int_arg("socket->send", &args[0])?;
    let socket = int_arg("socket->send", &args[1])?;
    let text = str_arg("socket->send", &args[2])?;
    let op = NetOp::Send {
        server,
        socket,
        text,
    };
    Ok(net_unit(vm, op, "cannot send"))
}

/// `http::close_socket(server, socket)`.
fn native_http_close_socket(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let server = int_arg("socket->close", &args[0])?;
    let socket = int_arg("socket->close", &args[1])?;
    let op = NetOp::CloseSocket { server, socket };
    Ok(net_unit(vm, op, "cannot close the socket"))
}

/// `http::close_of(server)`.
fn native_http_close_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let server = int_arg("server->close", &args[0])?;
    Ok(net_unit(
        vm,
        NetOp::Close(server),
        "cannot close the server",
    ))
}

// ---- 11.7: random numbers, ISO times, text codecs ----

/// The generator of `random`, seeded by the host at first use.
fn rng<'a>(vm: &'a mut Vm<'_>) -> &'a mut u64 {
    if vm.rng.is_none() {
        vm.rng = Some(vm.host().seed());
    }
    vm.rng.get_or_insert(0)
}

/// `random::seed(n)`: the same numbers after the same seed.
fn native_random_seed(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let n = int_arg("random::seed", &args[0])?;
    vm.rng = Some(n as u64);
    Ok(Value::Unit)
}

/// `random::int(a, b)`: `a <= n <= b`.
fn native_random_int(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let a = int_arg("random::int", &args[0])?;
    let b = int_arg("random::int", &args[1])?;
    if a > b {
        return Err(arg_type_error("random::int", "b at least a", &args[1]));
    }
    let span = (i128::from(b) - i128::from(a) + 1) as u128;
    let n = crate::codec::below(rng(vm), span);
    Ok(Value::Int((i128::from(a) + n as i128) as i64))
}

/// `random::float()`: `0 <= x < 1`.
fn native_random_float(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let bits = crate::codec::wyrand(rng(vm)) >> 11;
    Ok(Value::Float(bits as f64 / (1u64 << 53) as f64))
}

/// `random::choice(xs)`: an element, `none` for an empty list.
fn native_random_choice(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Value::List(xs) = &args[0] else {
        return Err(arg_type_error("random::choice", "a list", &args[0]));
    };
    if xs.is_empty() {
        return Ok(Value::None);
    }
    let i = crate::codec::below(rng(vm), xs.len() as u128) as usize;
    Ok(xs[i].clone())
}

/// `random::shuffle(xs)`: the elements in a random order (Fisher–Yates).
fn native_random_shuffle(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Value::List(xs) = &args[0] else {
        return Err(arg_type_error("random::shuffle", "a list", &args[0]));
    };
    let mut out = xs.to_vec();
    let state = rng(vm);
    for i in (1..out.len()).rev() {
        let j = crate::codec::below(state, i as u128 + 1) as usize;
        out.swap(i, j);
    }
    Ok(Value::List(Rc::new(out)))
}

/// `time::iso(t)`: seconds since 1970 as `2026-12-07T10:20:30Z`.
fn native_time_iso(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let t = match args[0] {
        Value::Int(n) => n as f64,
        Value::Float(x) if x.is_finite() && x.abs() < 1e14 => x,
        _ => {
            return Err(arg_type_error(
                "time::iso",
                "seconds since 1970 (int or finite float)",
                &args[0],
            ));
        }
    };
    Ok(Value::Str(crate::codec::iso(t).into()))
}

/// `time::parse_iso(text)`: seconds since 1970, or an err.
fn native_time_parse_iso(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = str_arg("time::parse_iso", &args[0])?;
    Ok(match crate::codec::parse_iso(text) {
        Ok(t) => Value::Ok(Rc::new(Value::Float(t))),
        Err(e) => new_err(vm, Value::Str(e.into())),
    })
}

/// The text of a decoder's bytes as `ok`, or its problem as an err.
fn decoded(vm: &mut Vm<'_>, what: &str, bytes: Result<Vec<u8>, String>) -> Value {
    match bytes.and_then(crate::codec::decoded) {
        Ok(s) => Value::Ok(Rc::new(Value::Str(s.into()))),
        Err(e) => new_err(vm, Value::Str(format!("not {what}: {e}").into())),
    }
}

fn native_to_base64(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->to_base64", &args[0])?;
    Ok(Value::Str(crate::codec::base64(s.as_bytes()).into()))
}

fn native_from_base64(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->from_base64", &args[0])?;
    let bytes = crate::codec::from_base64(s);
    Ok(decoded(vm, "base64", bytes))
}

fn native_to_hex(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->to_hex", &args[0])?;
    Ok(Value::Str(crate::codec::hex(s.as_bytes()).into()))
}

fn native_from_hex(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->from_hex", &args[0])?;
    let bytes = crate::codec::from_hex(s);
    Ok(decoded(vm, "hex", bytes))
}

fn native_url_encode(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->url_encode", &args[0])?;
    Ok(Value::Str(crate::codec::url_encode(s).into()))
}

fn native_url_decode(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let s = str_arg("str->url_decode", &args[0])?;
    Ok(Value::Str(crate::codec::percent_decode(s, false).into()))
}

/// `js::available()`: whether the host runs JavaScript.
fn native_js_available(vm: &mut Vm<'_>, _args: Vec<Value>) -> Result<Value, RuntimeError> {
    let offered = vm.caps().has(Cap::Js);
    Ok(Value::Bool(
        offered && vm.host().js(JsOp::Eval("0")).is_ok(),
    ))
}

/// `ok(value)` of what `op` gave (JSON text), or the err `{what}: reason`.
#[inline(never)]
fn js_do(vm: &mut Vm<'_>, op: JsOp<'_>, what: &str) -> Value {
    let text = match vm.host().js(op) {
        Ok(text) => text,
        Err(e) => {
            let msg = format!("{what}: {}", io_message(&e));
            return new_err(vm, Value::Str(msg.into()));
        }
    };
    match json::parse(&text) {
        Ok(v) => Value::Ok(Rc::new(v)),
        Err(e) => new_err(vm, Value::Str(format!("{what}: {e}").into())),
    }
}

/// `v` as JSON text for JavaScript, or the err that it has no JSON form.
fn js_json(vm: &mut Vm<'_>, v: &Value, what: &str) -> Result<String, Value> {
    let style = json::Style {
        indent: 0,
        sort_keys: false,
        ascii: false,
    };
    json::encode(v, style).map_err(|e| new_err(vm, Value::Str(format!("{what}: {e}").into())))
}

/// `js::get(path)`.
fn native_js_get(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("js::get", &args[0])?;
    let what = format!("cannot read `{path}`");
    Ok(js_do(vm, JsOp::Get(path), &what))
}

/// `js::set(path, value)`.
fn native_js_set(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("js::set", &args[0])?;
    let what = format!("cannot set `{path}`");
    let value = match js_json(vm, &args[1], &what) {
        Ok(text) => text,
        Err(e) => return Ok(e),
    };
    Ok(match js_do(vm, JsOp::Set(path, &value), &what) {
        Value::Ok(_) => ok_unit(),
        e => e,
    })
}

/// `js::call(path, args)`.
fn native_js_call(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let path = str_arg("js::call", &args[0])?;
    if !matches!(args[1], Value::List(_)) {
        return Err(arg_type_error("js::call", "a list of arguments", &args[1]));
    }
    let what = format!("cannot call `{path}`");
    let list = match js_json(vm, &args[1], &what) {
        Ok(text) => text,
        Err(e) => return Ok(e),
    };
    Ok(js_do(vm, JsOp::Call(path, &list), &what))
}

/// `js::eval(code)`.
fn native_js_eval(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let code = str_arg("js::eval", &args[0])?;
    Ok(js_do(vm, JsOp::Eval(code), "the code failed"))
}

/// `http::decode_form(text)`: `a=1&b=x+y` as a dict.
fn native_http_decode_form(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let text = str_arg("http::decode_form", &args[0])?;
    Ok(pairs_dict(crate::net::decode_form(text)))
}
