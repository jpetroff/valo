//! # Runtime errors (`error.rs`)
//!
//! **What this file is:** the error type the VM returns when a program fails
//! while running (overflow, division by zero, …). A `RuntimeError` has a kind
//! (with a stable `R####` code), a message and a call-stack trace: function
//! name and source span for each active frame, innermost first.
//!
//! **Pipeline position:** created in `vm/src/vm.rs`; the trace is attached in
//! `Vm::unwind`; printed by `compiler/src/diagnostic.rs` (`render_runtime`)
//! against the source text. `valo-vm` (post-MVP) will print it from the
//! program's line table alone.
//!
//! **Textbook chapter:** `docs/impl/08-errors-and-diagnostics.md`.
//!
//! ## Where to change things
//!
//! | I want to…                           | Look at                                                  |
//! |--------------------------------------|----------------------------------------------------------|
//! | add a new runtime error              | add a variant to `ErrorKind` + its code in `ErrorKind::code`, its snippet label in `ErrorKind::label` and `ErrorKind::ALL`; write a constructor below (`RuntimeError::division_by_zero`, …); add it to the catalogue in `.memory/plan-mvp.md` §5 |
//! | change the wording of an error       | its constructor in the `impl RuntimeError` block "Constructors" (all messages live there, M9) |
//! | change how runtime errors are printed| `compiler/src/diagnostic.rs` → `render_runtime`         |
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - `#[derive(Error)]` from the `thiserror` crate plus `#[error("...")]` —
//!   generates the standard `Display` and `std::error::Error` impls (*Traits, impl and derive*).
//! - `impl Into<String>` parameter — accepts `&str` or `String` (*Strings and characters*).
//! - `Option<SrcSpan>` (*Option and Result*).

use std::rc::Rc;

use thiserror::Error;

use crate::builtins::{native_id, native_method, native_methods};
use crate::capability::Missing;
use crate::chunk::{SrcSpan, Type, TypeDesc};
use crate::signature::mentions_function;
use crate::suggest::suggest;
use crate::value::{Dict, ErrVal, Obj, Value, preview, quote};
use crate::vm::Step;

/// Category of a runtime error; each maps to a stable code (plan §5).
/// Codes never change once a golden test uses them. This enum is the
/// catalogue of `R####` codes; every one except R0801 (debugger only) and
/// R0901 (internal) has a golden test (`compiler/tests/codes.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// R0101 integer overflow.
    IntOverflow,
    /// R0102 division or modulo by zero.
    DivisionByZero,
    /// R0103 float → int conversion of NaN, an infinity or an out-of-range value.
    FloatToInt,
    /// R0104 negative integer exponent.
    NegativeExponent,
    /// R0105 repetition that would be too large.
    TooLarge,
    /// R0201 operand type mismatch.
    TypeMismatch,
    /// R0202 calling a value that is not a function.
    NotCallable,
    /// R0203 a condition (`if`, `and`/`or` operand, `assert`) is not a bool.
    ConditionNotBool,
    /// R0204 a value does not match its type annotation (M10).
    AnnotationMismatch,
    /// R0205 values of this type have no order (`<` on bools), or cannot be
    /// compared at all (functions).
    NotComparable,
    /// R0206 a built-in function got an argument of the wrong type.
    NativeArgType,
    /// R0207 wrong number of arguments in a call the compiler could not check.
    WrongArgCount,
    /// R0208 `?` on a value that is not a result (`ok`/`err`), incl. `none`.
    NotResult,
    /// R0209 no member of an overload family accepts the arguments (O1).
    NoOverload,
    /// R0210 no arm of a `match` (O2) or clause of a fn (O3) fits.
    NoArm,
    /// R0211 a method call on a value whose type has no such method (C2).
    NoMethod,
    /// R0401 index out of range (M8), a missing dict key (C0) or field (C1).
    IndexOutOfRange,
    /// R0402 `unwrap` of `none`.
    UnwrapNone,
    /// R0403 `unwrap` of an `err`.
    UnwrapErr,
    /// R0601 an `err` reached the top level unhandled (`?` in `<main>`, or
    /// a top-level expression whose value is an `err`, Q23).
    UnhandledErr,
    /// R0301 too many nested calls.
    StackOverflow,
    /// R0302 global read before its `SETGLOBAL` ran.
    GlobalUninit,
    /// R0701 `assert` failed.
    AssertionFailed,
    /// R0801 the run was stopped from outside (the debugger's Stop button).
    Interrupted,
    /// R0802 the program ended itself with `env::exit(code)` (11.1): not a
    /// fault, never printed; the CLI ends with the code.
    Exit(u8),
    /// R0501 writing to stdout/stderr or reading stdin failed, or a key was read
    /// outside of raw mode.
    HostIo,
    /// R0502 a capability (12.8) that this build or the host does not offer.
    Unavailable,
    /// R0901 malformed bytecode or an opcode this build does not implement.
    Internal,
    /// R1001 the `commit` method of a `@state` type rejected a value (S38).
    StateRejected,
    /// R1002 a loop (`with`) kept changing its states with no outside cause
    /// for more than `state_loop::SETTLE` frames (S38 §3.4).
    StateSettle,
    /// R1003 a loop used wrongly: `set` or `defer` in a `commit` hook, an
    /// open state used after its loop closed (S38 §3.7).
    StateMisuse,
}

impl ErrorKind {
    /// Every kind, in code order (for the catalogue test).
    pub const ALL: &'static [ErrorKind] = &[
        ErrorKind::IntOverflow,
        ErrorKind::DivisionByZero,
        ErrorKind::FloatToInt,
        ErrorKind::NegativeExponent,
        ErrorKind::TooLarge,
        ErrorKind::TypeMismatch,
        ErrorKind::NotCallable,
        ErrorKind::ConditionNotBool,
        ErrorKind::AnnotationMismatch,
        ErrorKind::NotComparable,
        ErrorKind::NativeArgType,
        ErrorKind::WrongArgCount,
        ErrorKind::NotResult,
        ErrorKind::NoOverload,
        ErrorKind::NoArm,
        ErrorKind::NoMethod,
        ErrorKind::StackOverflow,
        ErrorKind::GlobalUninit,
        ErrorKind::IndexOutOfRange,
        ErrorKind::UnwrapNone,
        ErrorKind::UnwrapErr,
        ErrorKind::HostIo,
        ErrorKind::Unavailable,
        ErrorKind::UnhandledErr,
        ErrorKind::AssertionFailed,
        ErrorKind::Interrupted,
        ErrorKind::Exit(0),
        ErrorKind::Internal,
        ErrorKind::StateRejected,
        ErrorKind::StateSettle,
        ErrorKind::StateMisuse,
    ];

    /// Short text under the source snippet of the failing instruction.
    pub fn label(self) -> &'static str {
        match self {
            ErrorKind::IntOverflow => "result does not fit in an int",
            ErrorKind::DivisionByZero => "divisor is zero",
            ErrorKind::FloatToInt => "no int has this value",
            ErrorKind::NegativeExponent => "negative exponent",
            ErrorKind::TooLarge => "too large",
            ErrorKind::TypeMismatch => "wrong operand type",
            ErrorKind::NotCallable => "not a function",
            ErrorKind::ConditionNotBool => "not a bool",
            ErrorKind::AnnotationMismatch => "does not match the annotation",
            ErrorKind::NotComparable => "cannot be compared",
            ErrorKind::NativeArgType => "wrong argument type",
            ErrorKind::WrongArgCount => "wrong number of arguments",
            ErrorKind::NotResult => "not a result",
            ErrorKind::NoOverload => "no overload matches",
            ErrorKind::NoArm => "no pattern matches",
            ErrorKind::NoMethod => "no such method",
            ErrorKind::StackOverflow => "calls nested too deeply",
            ErrorKind::GlobalUninit => "read before its `let` ran",
            ErrorKind::IndexOutOfRange => "out of range",
            ErrorKind::UnwrapNone => "value is none",
            ErrorKind::UnwrapErr => "value is an err",
            ErrorKind::HostIo => "input/output failed",
            ErrorKind::Unavailable => "not available here",
            ErrorKind::UnhandledErr => "err not handled",
            ErrorKind::AssertionFailed => "this is false",
            ErrorKind::StateRejected => "rejected by `commit`",
            ErrorKind::StateSettle => "changes without end",
            ErrorKind::StateMisuse => "not allowed here",
            ErrorKind::Interrupted => "stopped here",
            ErrorKind::Exit(_) => "the program ends here",
            ErrorKind::Internal => "internal error",
        }
    }

    /// Stable error code.
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::IntOverflow => "R0101",
            ErrorKind::DivisionByZero => "R0102",
            ErrorKind::FloatToInt => "R0103",
            ErrorKind::NegativeExponent => "R0104",
            ErrorKind::TooLarge => "R0105",
            ErrorKind::TypeMismatch => "R0201",
            ErrorKind::NotCallable => "R0202",
            ErrorKind::ConditionNotBool => "R0203",
            ErrorKind::AnnotationMismatch => "R0204",
            ErrorKind::NotComparable => "R0205",
            ErrorKind::NativeArgType => "R0206",
            ErrorKind::WrongArgCount => "R0207",
            ErrorKind::NotResult => "R0208",
            ErrorKind::NoOverload => "R0209",
            ErrorKind::NoArm => "R0210",
            ErrorKind::NoMethod => "R0211",
            ErrorKind::IndexOutOfRange => "R0401",
            ErrorKind::UnwrapNone => "R0402",
            ErrorKind::UnwrapErr => "R0403",
            ErrorKind::UnhandledErr => "R0601",
            ErrorKind::StackOverflow => "R0301",
            ErrorKind::GlobalUninit => "R0302",
            ErrorKind::AssertionFailed => "R0701",
            ErrorKind::StateRejected => "R1001",
            ErrorKind::StateSettle => "R1002",
            ErrorKind::StateMisuse => "R1003",
            ErrorKind::Interrupted => "R0801",
            ErrorKind::Exit(_) => "R0802",
            ErrorKind::HostIo => "R0501",
            ErrorKind::Unavailable => "R0502",
            ErrorKind::Internal => "R0901",
        }
    }
}

/// One frame of a stack trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEntry {
    /// Function display name.
    pub fn_name: Rc<str>,
    /// Span of the instruction executing in this frame (for a caller: the
    /// call it is waiting on).
    pub span: SrcSpan,
    /// Frames this one replaced through tail calls (M5); printed as
    /// "(... N tail calls elided ...)".
    pub tail_calls: u32,
    /// A built-in that was running a callback (`<native map>`, M8): it has
    /// no source position (`span` is empty).
    pub native: bool,
}

/// What an access error (R0401) tried to read, so a renderer that has the
/// source can name the access path: `rows[1][3]: index out of range (len 2)`,
/// `cfg.server.prot: missing key 'prot'`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// The index or key, as written in messages (`repr`); `None` for a
    /// `.field`, whose name is in the source.
    pub index: Option<String>,
    /// What is wrong: `index out of range (len 2)`.
    pub problem: String,
}

/// A place in the program: function name and the span of an instruction
/// (where an `err` was made, or a `?` passed it on).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// Function display name.
    pub fn_name: Rc<str>,
    /// Source span.
    pub span: SrcSpan,
}

/// The history of an unhandled `err` (R0601, plan D26/Q21): its context
/// messages and where it was created and propagated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrTrail {
    /// `context(r, msg)` messages, innermost (first added) first.
    pub context: Vec<Rc<str>>,
    /// Where `err(…)` (or a failing built-in) created it.
    pub origin: Site,
    /// Every `?` that passed it on, in order (innermost first).
    pub propagated: Vec<Site>,
}

/// A runtime fault.
// RUST: `thiserror` turns the `#[error(...)]` line into a `Display` impl, so
// `err.to_string()` gives e.g. "error[R0102]: division by zero: 7 // 0".
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("error[{}]: {message}", kind.code())]
pub struct RuntimeError {
    /// Category.
    pub kind: ErrorKind,
    /// Human-readable message, without the code.
    pub message: String,
    /// Extra lines printed under the location: the two sides of a failed
    /// `assert a == b` (`left: …`, `right: …`), or a `help: …` hint.
    pub notes: Vec<String>,
    /// Stack trace, innermost frame first.
    pub trace: Vec<TraceEntry>,
    /// For R0601: the `err`'s context chain and sites (boxed: rare, and it
    /// would make every `Result<_, RuntimeError>` larger).
    pub trail: Option<Box<ErrTrail>>,
    /// For R0401: what was accessed (boxed for the same reason).
    pub access: Option<Box<Access>>,
    /// Text under the source line, if it should say more than
    /// `ErrorKind::label`.
    pub label: Option<&'static str>,
}

/// `['a'][0]`: the steps that lead to a part of a value.
fn path_text(path: &[Step<'_>]) -> String {
    let step = |s: &Step<'_>| match s {
        Step::Index(i) => format!("[{i}]"),
        Step::Entry(k) => format!("[{}]", preview(&k.value().repr())),
        Step::Key => String::new(),
    };
    path.iter().map(step).collect()
}

/// `what: expected ty, but element [1]['a'] is …`: the message of R0204, and
/// of the compile-time check of a literal (E0401). `got`, `path`: as
/// `vm::find_mismatch` gives them.
pub fn mismatch_text(what: &str, ty: &Type, got: &Value, path: &[Step<'_>]) -> String {
    let at = path_text(path);
    let got_text = got.describe();
    match path.last() {
        None => format!("{what}: expected {ty}, got {got_text}"),
        Some(Step::Key) if at.is_empty() => {
            format!("{what}: expected {ty}, but a key is {got_text}")
        }
        Some(Step::Key) => {
            format!("{what}: expected {ty}, but a key of element {at} is {got_text}")
        }
        Some(_) => format!("{what}: expected {ty}, but element {at} is {got_text}"),
    }
}

impl RuntimeError {
    /// New error without a trace (the VM fills it in while unwinding).
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> RuntimeError {
        RuntimeError {
            kind,
            message: message.into(),
            notes: Vec::new(),
            trace: Vec::new(),
            trail: None,
            access: None,
            label: None,
        }
    }

    /// Text under the source line.
    pub fn label(&self) -> &'static str {
        self.label.unwrap_or(self.kind.label())
    }

    /// Add a note line.
    pub fn note(mut self, line: impl Into<String>) -> RuntimeError {
        self.notes.push(line.into());
        self
    }

    /// Add a `help: …` note.
    pub fn help(self, text: &str) -> RuntimeError {
        self.note(format!("help: {text}"))
    }

    /// Span of the innermost frame, if any.
    pub fn primary_span(&self) -> Option<SrcSpan> {
        // RUST: `first()` returns `Option<&TraceEntry>`; `map` transforms the
        // inside if present (`Some`) and leaves `None` alone.
        self.trace.first().map(|t| t.span)
    }
}

/// Constructors: every runtime error message is worded here (M9), so the
/// VM and the built-ins only say *what* failed. Values in messages use
/// `Value::describe` (`int (3)`, cut to 40 characters).
impl RuntimeError {
    /// R0101 `x op y` does not fit in an int.
    pub fn int_overflow(expr: &str) -> RuntimeError {
        RuntimeError::new(ErrorKind::IntOverflow, format!("integer overflow: {expr}"))
    }

    /// R0102 `x op 0` for `/`, `//` (division) or `%` (modulo).
    pub fn division_by_zero(sym: &str, x: &Value, y: &Value) -> RuntimeError {
        let what = if sym == "%" { "modulo" } else { "division" };
        RuntimeError::new(
            ErrorKind::DivisionByZero,
            format!("{what} by zero: {x} {sym} {y}"),
        )
    }

    /// R0103 `int(x)` of NaN, an infinity or a float outside the int range.
    pub fn float_to_int(x: f64) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::FloatToInt,
            format!("cannot convert {x:?} to int"),
        )
    }

    /// R0104 `x ** y` with an int `y < 0`.
    pub fn negative_exponent(x: i64, y: i64) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NegativeExponent,
            format!("negative exponent: {x} ** {y}"),
        )
        .help("int powers need an exponent >= 0; for a float result use float(x) ** float(y)")
    }

    /// R0105 `x * n` for a str or list `x`.
    pub fn too_large(what: &str, n: usize) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::TooLarge,
            format!("the {what} repeated {n} times would be too large"),
        )
    }

    /// R0201 text operator (S34) on operands it does not accept.
    pub fn text_operands(sym: &str, b: &Value, c: &Value) -> RuntimeError {
        let help = match sym {
            "\\" => "`\\` splits a str by a str or regex, or into pieces of n characters",
            "\\*" => "`\\*` joins a list of strs with a str or a list of strs",
            "\\-" => "`\\-` removes a str or regex from a str",
            "\\/" => "`\\/` replaces in a str: (what, to), or a dict {what: to, …}",
            _ => "the left side is a str or a list of strs, the right side a str or regex",
        };
        RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!(
                "unsupported operand types for `{sym}`: {} and {}",
                b.describe(),
                c.describe()
            ),
        )
        .help(help)
    }

    /// R0201 an element of the list on the left of `sym` is not a str.
    pub fn text_element(sym: &str, i: usize, got: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!(
                "`{sym}` expects a list of str, but element {i} is {}",
                got.describe()
            ),
        )
    }

    /// R0206 the text to look for is empty.
    pub fn empty_pattern(sym: &str) -> RuntimeError {
        let err = RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("`{sym}` needs a text that is not empty"),
        );
        match sym {
            "\\" => err.help("for the characters of `s`, write `s \\ 1`"),
            _ => err,
        }
    }

    /// R0206 pieces of `n` characters.
    pub fn chunk_size(n: i64) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("`\\` needs a piece size of at least 1, got int ({n})"),
        )
    }

    /// R0206 `xs \* []`.
    pub fn no_separators() -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            "`\\*` needs at least one separator",
        )
    }

    /// R0206 what replaces a match is no text. `result`: a function returned it.
    pub fn replacement(got: &Value, result: bool) -> RuntimeError {
        let what = match result {
            true => "the function that replaces a match must return a str",
            false => "a match is replaced by a str or a function",
        };
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("{what}, got {}", got.describe()),
        )
    }

    /// R0206 `$name` in a replacement names no group of the regex.
    pub fn unknown_group(name: &str, source: &str) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("re'{source}' has no group `{name}`"),
        )
        .help("write `$$` for a `$`, and r'${1}a' (raw) for group 1 before an `a`")
    }

    /// R0206 a format spec made at run time is malformed.
    pub fn bad_format(spec: &str) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("{} is not a format", quote(spec)),
        )
        .help("a format is [[fill]<>^][+][0][width][,][.digits][x X b o e %]")
    }

    /// R0206 a format does not fit the value.
    pub fn format_value(spec: &str, v: &Value, why: &str) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("the format `{spec}` does not fit {}", v.describe()),
        )
        .help(why)
    }

    /// R0206 a key of `s \/ {…}` is not a str.
    pub fn rewrite_key(got: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("the keys of `\\/` must be strs, got {}", got.describe()),
        )
    }

    /// R0201 binary operator on operands it does not accept, with a hint
    /// for the common causes (int/float mixing, D10; text building).
    pub fn operand_types(sym: &str, b: &Value, c: &Value) -> RuntimeError {
        mismatch_hint(
            sym,
            RuntimeError::new(
                ErrorKind::TypeMismatch,
                format!(
                    "unsupported operand types for `{sym}`: {} and {}",
                    b.describe(),
                    c.describe()
                ),
            ),
            b,
            c,
        )
    }

    /// R0201 `==`/`<` between values of different types.
    pub fn compare_types(b: &Value, c: &Value) -> RuntimeError {
        mismatch_hint(
            "",
            RuntimeError::new(
                ErrorKind::TypeMismatch,
                format!("cannot compare {} and {}", b.describe(), c.describe()),
            ),
            b,
            c,
        )
    }

    /// R0201 unary minus on a non-number.
    pub fn cannot_negate(v: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!("cannot negate {}", v.describe()),
        )
    }

    /// R0201 `not` on a non-bool.
    pub fn not_needs_bool(v: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!("`not` needs a bool, found {}", v.describe()),
        )
    }

    /// R0201 `xs[i]` with a non-int index; `xs` is a list or a tuple.
    pub fn index_type(xs: &Value, i: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!(
                "{} index must be an int, not {}",
                xs.type_name(),
                i.describe()
            ),
        )
    }

    /// R0201 `v.name` on a value that has no fields. (A dict counts: its keys
    /// are read like fields.)
    pub fn no_fields(v: &Value, name: &str) -> RuntimeError {
        let mut err = RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!("`.{name}` needs a record or a dict, found {}", v.describe()),
        );
        err.label = Some("not a record or a dict");
        if native_method(v.type_name(), name).is_some() {
            return err.help(&format!("`{name}` is a method: write `->{name}(…)`"));
        }
        match native_id(name) {
            Some(_) => err.help(&format!("to call the function, write `{name}(…)`")),
            None => err,
        }
    }

    /// R0206 a value that cannot be a dict key.
    pub fn bad_key(v: &Value) -> RuntimeError {
        let mut err = RuntimeError::new(
            ErrorKind::NativeArgType,
            format!(
                "a dict key must be a str, int, bool or tuple of these, not {}",
                v.describe()
            ),
        );
        err.label = Some("cannot be a key");
        err
    }

    /// R0201 `v[i]` on a value that cannot be indexed.
    pub fn not_indexable(v: &Value) -> RuntimeError {
        let err = RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!("cannot index {}", v.describe()),
        );
        match v {
            Value::Obj(_) => err.help("read a field with `.name`"),
            _ => err,
        }
    }

    /// R0201 `v[a:b]` on a value that cannot be cut.
    pub fn not_sliceable(v: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::TypeMismatch,
            format!("cannot slice {}", v.describe()),
        )
        .help("only a str or a list has slices")
    }

    /// R0202 calling a value that is not a function.
    pub fn not_callable(v: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NotCallable,
            format!("cannot call {}: it is not a function", v.describe()),
        )
    }

    /// R0203 `if`/`and`/`or` condition (`what` = None) or `assert`
    /// (`what` = Some("assert")) that is not a bool.
    pub fn condition_not_bool(what: Option<&str>, v: &Value) -> RuntimeError {
        let message = match what {
            Some(w) => format!("`{w}` needs a bool, found {}", v.describe()),
            None => format!("expected a bool, found {}", v.describe()),
        };
        RuntimeError::new(ErrorKind::ConditionNotBool, message)
    }

    /// R0204 `what` (`binding x`, `parameter n of f`, `return value of f`)
    /// should be `ty` but is `got`; `path` = steps from the checked
    /// value down to `got` (empty when the whole value is wrong). `types`: the
    /// program's types.
    pub fn annotation_mismatch(
        what: &str,
        ty: &Type,
        got: &Value,
        path: &[Step<'_>],
        types: &[TypeDesc],
    ) -> RuntimeError {
        let message = mismatch_text(what, ty, got, path);
        let err = RuntimeError::new(ErrorKind::AnnotationMismatch, message);
        let is_result = |t: &Type| match t {
            Type::Result(..) => true,
            Type::Union(ts) => ts.iter().any(|t| matches!(t, Type::Result(..))),
            _ => false,
        };
        match got {
            // Q29: no auto-wrap in ok.
            _ if path.is_empty()
                && is_result(ty)
                && !matches!(got, Value::Ok(_) | Value::Err(_)) =>
            {
                err.help("wrap the value in ok(...)")
            }
            Value::Ok(_) | Value::Err(_) if path.is_empty() && !is_result(ty) => {
                err.help(&format!(
                    "this is a result; declare the type as `{ty} ! err`, or handle it with `?`"
                ))
            }
            Value::Int(_) if path.is_empty() && *ty == Type::Float => {
                err.help("annotations never convert; use float(x)")
            }
            // S32: say what the function is declared as.
            Value::Closure(c) => {
                let p = &c.proto;
                let Some(sig) = p.sigs.first().filter(|_| mentions_function(ty, types, 4)) else {
                    return err;
                };
                let hidden = usize::from(p.is_method);
                let own = sig.as_type(p.required as usize - hidden);
                let err = match p.sigs.len() {
                    1 => err.note(format!("its signature is {own}")),
                    _ => p
                        .overloads
                        .iter()
                        .fold(err.note("no member of the family fits:"), |err, member| {
                            err.note(format!("  {member}"))
                        }),
                };
                if sig.declared {
                    return err;
                }
                let name = match p.name.starts_with('<') {
                    true => "f",
                    false => &p.name,
                };
                match path.is_empty() {
                    true => err.help(&format!(
                        "its result is not declared; give it a type: `let {name}: {ty} = …`"
                    )),
                    false => err.help("its result is not declared; give it a type"),
                }
            }
            Value::Host(h) if mentions_function(ty, types, 4) => {
                let own = h.import.sig.as_type(h.import.sig.params.len());
                err.note(format!("its signature is {own}"))
            }
            _ => err,
        }
    }

    /// R0205 `==` between two functions.
    pub fn functions_not_comparable() -> RuntimeError {
        RuntimeError::new(ErrorKind::NotComparable, "functions cannot be compared")
    }

    /// R0205 `<` on a type without an order (bool, `()`, list, …).
    pub fn not_ordered(v: &Value) -> RuntimeError {
        let err = RuntimeError::new(
            ErrorKind::NotComparable,
            format!("values of type {} cannot be ordered", v.type_name()),
        );
        match v {
            Value::Obj(o) => err.help(&format!(
                "define the methods `<` and `<=` in `def {0}`, e.g. `fn <(other: {0}) -> bool`",
                o.ty.name
            )),
            _ => err.help("only int, float and str have an order"),
        }
    }

    /// R0206 a built-in got an argument of the wrong type.
    pub fn native_arg(native: &str, expected: &str, got: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("{native}() expects {expected}, got {}", got.describe()),
        )
    }

    /// R0206 the method `name` of `v` (a hook or operator, C3) did not return
    /// what the language needs.
    pub fn hook_result(v: &Value, name: &str, expected: &str, got: &Value) -> RuntimeError {
        let mut err = RuntimeError::new(
            ErrorKind::NativeArgType,
            format!(
                "method `{name}` of {} must return {expected}, got {}",
                v.type_name(),
                got.describe()
            ),
        );
        err.label = Some("calls this method");
        err
    }

    /// Adds to an operator error that the right operand, of type `ty`, has
    /// the operator.
    pub fn operator_on_right(self, sym: &str, ty: &str, left: &Value) -> RuntimeError {
        let help = match (sym, left) {
            // `a > b` runs as `b < a`.
            ("<" | "<=", _) => {
                let turned = sym.replace('<', ">");
                format!(
                    "`x {sym} y` and `y {turned} x` call a method of `x`: that must be the {ty}"
                )
            }
            ("+" | "*", Value::Int(_) | Value::Float(_) | Value::Str(_)) => {
                let left = preview(&left.repr());
                format!(
                    "an operator is a method of its left operand: write `… {sym} {left}`, with the {ty} first"
                )
            }
            _ => format!("an operator is a method of its left operand: here that must be the {ty}"),
        };
        self.help(&help)
    }

    /// R0206 `got`, at `path` in the argument of `json::encode`, has no JSON form.
    pub fn not_json(got: &Value, path: &[Step<'_>]) -> RuntimeError {
        let at = path_text(path);
        let what = match path.last() {
            None => "got".to_string(),
            Some(Step::Key) if at.is_empty() => "but a key is".to_string(),
            Some(Step::Key) => format!("but a key of element {at} is"),
            Some(_) => format!("but element {at} is"),
        };
        let err = RuntimeError::new(
            ErrorKind::NativeArgType,
            format!(
                "json::encode() expects a JSON value, {what} {}",
                got.describe()
            ),
        );
        match (got, path.last()) {
            (_, Some(Step::Key)) => err.help("the keys of a JSON object are strs"),
            (Value::Float(_), _) => err.help("JSON has no NaN and no infinity"),
            (Value::Tuple(_), _) => err.help("JSON has no tuples; use a list"),
            (Value::Obj(_), _) => err.help("make a dict of its fields first"),
            _ => err,
        }
    }

    /// R0206 element `i` of a list argument has the wrong type.
    pub fn native_elem(native: &str, expected: &str, i: usize, got: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::NativeArgType,
            format!(
                "{native}() expects {expected}, but element {i} is {}",
                got.describe()
            ),
        )
    }

    /// R0207 unless `required <= nargs <= arity` (checked by the caller).
    pub fn wrong_arg_count(
        name: &str,
        required: usize,
        arity: usize,
        nargs: usize,
    ) -> RuntimeError {
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let takes = if required == arity {
            format!("{arity} argument{}", plural(arity))
        } else {
            format!("{required} to {arity} arguments")
        };
        let given = if nargs == 1 { "was" } else { "were" };
        RuntimeError::new(
            ErrorKind::WrongArgCount,
            format!("`{name}` takes {takes} but {nargs} {given} given"),
        )
    }

    /// R0209 no member of the family `name` accepts `args`.
    pub fn no_overload(name: &str, args: &[Value], candidates: &[Rc<str>]) -> RuntimeError {
        let given: Vec<String> = args.iter().map(Value::describe).collect();
        let mut err = RuntimeError::new(
            ErrorKind::NoOverload,
            format!("no overload of {name} accepts ({})", given.join(", ")),
        )
        .note("candidates:");
        for c in candidates {
            err = err.note(format!("  {c}"));
        }
        err
    }

    /// R0210 no arm of a `match` fits `values`.
    pub fn no_arm(values: &[Value]) -> RuntimeError {
        let given: Vec<String> = values.iter().map(Value::describe).collect();
        let given = match &given[..] {
            [one] => one.clone(),
            many => format!("({})", many.join(", ")),
        };
        RuntimeError::new(ErrorKind::NoArm, format!("no arm matches {given}"))
            .help("add an arm for it, or `_ ~> …` for every other value")
    }

    /// R0210 no clause of fn `name` fits `args`.
    pub fn no_clause(name: &str, args: &[Value]) -> RuntimeError {
        let given: Vec<String> = args.iter().map(Value::describe).collect();
        RuntimeError::new(
            ErrorKind::NoArm,
            format!("no clause of {name} accepts ({})", given.join(", ")),
        )
        .help("add a clause for it, or one with `_` for every other value")
    }

    /// R0211 `v->name()`, and neither the type of `v` nor one it wraps has the
    /// method.
    pub fn no_method(v: &Value, name: &str) -> RuntimeError {
        let mut names: Vec<&str> = Vec::new();
        let mut at = v;
        while let Value::Obj(o) = at {
            names.extend(o.ty.method_names());
            match o.base() {
                Some(base) => at = base,
                None => break,
            }
        }
        names.extend(native_methods(at.type_name()));
        let err = RuntimeError::new(
            ErrorKind::NoMethod,
            format!("{} has no method `{name}`", v.type_name()),
        );
        match suggest(name, &names) {
            Some(s) => err.help(&format!("did you mean `{s}`?")),
            None if native_id(name).is_some() => {
                err.help(&format!("to call the function, write `{name}(…)`"))
            }
            None if names.is_empty() => err,
            None => err.help(&format!("the methods are: {}", names.join(", "))),
        }
    }

    /// R0208 `?` on a value that is not `ok`/`err`.
    pub fn not_result(v: &Value) -> RuntimeError {
        let err = RuntimeError::new(
            ErrorKind::NotResult,
            format!("`?` needs a result (ok or err), got {}", v.describe()),
        );
        if matches!(v, Value::None) {
            err.help("`?` passes on errors of results; for an optional value use or_else(x, default) or compare with none")
        } else {
            err
        }
    }

    /// R0301 more than `max` frames.
    pub fn stack_overflow(max: usize) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::StackOverflow,
            format!("stack overflow: more than {max} nested calls"),
        )
        .help("make the recursive call the last thing the function does (a tail call), e.g. by carrying the rest in an accumulator (`@acc`)")
    }

    /// R0301 more than `max` nested callbacks through built-ins (D7).
    pub fn reentry_overflow(max: usize) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::StackOverflow,
            format!("stack overflow: more than {max} nested calls through built-ins such as map"),
        )
        .help("a method `str`, `len` or an operator that shows, measures or combines `self` in the same way has no end")
        .help("a callback that calls map/filter/reduce on deeper and deeper data recurses through the built-in; use a recursive fn instead")
    }

    /// R0301 `json::encode` met more than `max` methods `json` inside each
    /// other's results (S36).
    pub fn json_hook_overflow(max: usize) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::StackOverflow,
            format!("stack overflow: more than {max} methods `json` inside each other's results"),
        )
        .help("a method `json` that returns `self`, or a value holding it, has no end: return its fields")
    }

    /// R0302 a global read before its `SETGLOBAL` ran (D4).
    pub fn global_uninit(name: &str) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::GlobalUninit,
            format!("global `{name}` used before initialisation"),
        )
    }

    /// R0401 `xs[i]` outside `0..len` (the CLI names the access path from
    /// `access`).
    pub fn index_out_of_range(i: i64, len: usize) -> RuntimeError {
        let mut err = RuntimeError::new(
            ErrorKind::IndexOutOfRange,
            format!("index {i} out of range (len {len})"),
        );
        if i < 0 {
            err = err.help("negative indices are not supported; count from the start (len(xs) - 1 is the last element)");
        }
        err.access = Some(Box::new(Access {
            index: Some(i.to_string()),
            problem: format!("index out of range (len {len})"),
        }));
        err
    }

    /// R0401 `d[key]` or (`field`) `d.key`, and `d` has no such key.
    pub fn missing_key(d: &Dict, key: &Value, field: bool) -> RuntimeError {
        let shown = preview(&key.repr());
        let problem = format!("missing key {shown}");
        let mut err = RuntimeError::new(ErrorKind::IndexOutOfRange, &problem);
        err.label = Some("no such key");
        err.access = Some(Box::new(Access {
            index: (!field).then(|| shown.clone()),
            problem,
        }));
        let names: Vec<&str> = d
            .keys()
            .filter_map(|k| match k.value() {
                Value::Str(s) => Some(&**s),
                _ => None,
            })
            .collect();
        let similar = match key {
            Value::Str(s) => suggest(s, &names),
            _ => None,
        };
        match similar {
            Some(s) if field => err.help(&format!("did you mean `{s}`?")),
            Some(s) => err.help(&format!("did you mean {}?", quote(s))),
            None => err.help(&format!(
                "get(d, {shown}) returns none if the key is missing"
            )),
        }
    }

    /// R0401 `o.name`, and the type of `o` has no such field.
    pub fn missing_field(o: &Obj, name: &str) -> RuntimeError {
        let problem = format!("{} has no field `{name}`", o.ty.name);
        let mut err = RuntimeError::new(ErrorKind::IndexOutOfRange, &problem);
        err.label = Some("no such field");
        err.access = Some(Box::new(Access {
            index: None,
            problem,
        }));
        let names: Vec<&str> = o.ty.fields.iter().map(|f| &**f).collect();
        match suggest(name, &names) {
            Some(s) => err.help(&format!("did you mean `{s}`?")),
            None => err.help(&format!("the fields are: {}", names.join(", "))),
        }
    }

    /// R0402 `unwrap(none)`.
    pub fn unwrap_none() -> RuntimeError {
        RuntimeError::new(ErrorKind::UnwrapNone, "unwrap of none")
            .help("test for none first (`x == none`) or use or_else(x, default)")
    }

    /// R0403 `unwrap(err(e))`.
    pub fn unwrap_err(payload: &Value) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::UnwrapErr,
            format!("unwrap of err({})", preview(&payload.repr())),
        )
        .help("handle the error with `?`, is_err(r) or or_else(r, default)")
    }

    /// R0501 writing program output failed.
    pub fn output_failed(e: &std::io::Error) -> RuntimeError {
        RuntimeError::new(ErrorKind::HostIo, format!("cannot write output: {e}"))
    }

    /// R0501 reading standard input failed.
    pub fn input_failed(reason: &str) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::HostIo,
            format!("cannot read standard input: {reason}"),
        )
    }

    /// R0502 the built-in `native` needs what is `missing` (12.8).
    pub fn unavailable(native: &str, missing: Missing) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::Unavailable,
            format!("`{native}` is not available: {missing}"),
        )
    }

    /// R0502 the program cannot start, for these reasons (12.8).
    pub fn cannot_start(why: &[String]) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::Unavailable,
            format!("the program cannot start: {}", why.join("; ")),
        )
    }

    /// R0501 a key read (`native`) outside of `tty::raw`.
    pub fn not_raw(native: &str) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::HostIo,
            format!("`{native}` reads keys only inside of `tty::raw`"),
        )
        .help("call it in a function `f`, and write `tty::raw(f)`")
    }

    /// R0601 an `err` reached the top level: the payload in the message,
    /// its history in `trail` (rendered by the CLI).
    pub fn unhandled(e: &ErrVal) -> RuntimeError {
        let mut err = RuntimeError::new(
            ErrorKind::UnhandledErr,
            format!("unhandled err: {}", e.payload.repr()),
        );
        err.trail = Some(Box::new(ErrTrail {
            context: e.context.clone(),
            origin: e.origin.clone(),
            propagated: e.propagated.clone(),
        }));
        err
    }

    /// R0701 `assert` was false; `sides` = both sides of a top-level
    /// comparison. The CLI appends the asserted source text.
    pub fn assertion_failed(sides: Option<(&Value, &Value)>) -> RuntimeError {
        let err = RuntimeError::new(ErrorKind::AssertionFailed, "assertion failed");
        match sides {
            Some((l, r)) => err
                .note(format!("left: {}", l.repr()))
                .note(format!("right: {}", r.repr())),
            None => err,
        }
    }

    /// R0801 the debugger stopped the run.
    pub fn interrupted() -> RuntimeError {
        RuntimeError::new(ErrorKind::Interrupted, "program stopped by the debugger")
    }

    /// R0802 `env::exit(code)` (11.1), or Ctrl+C in a loop with keys: the
    /// program ends with `code`.
    pub fn exit(code: u8) -> RuntimeError {
        RuntimeError::new(
            ErrorKind::Exit(code),
            format!("the program ended with exit code {code}"),
        )
    }

    /// The exit code a program chose with `env::exit`, if this is that.
    pub fn exit_code(&self) -> Option<u8> {
        match self.kind {
            ErrorKind::Exit(code) => Some(code),
            _ => None,
        }
    }

    /// R0901 malformed bytecode.
    pub fn internal(msg: impl Into<String>) -> RuntimeError {
        RuntimeError::new(ErrorKind::Internal, msg)
    }
}

/// R0201 hints (D10): int/float never mix; text is built by interpolation.
fn mismatch_hint(sym: &str, err: RuntimeError, b: &Value, c: &Value) -> RuntimeError {
    match (b, c) {
        (Value::Int(_), Value::Str(_) | Value::List(_)) if sym == "*" => {
            err.help("to repeat a str or list, write the number on the right")
        }
        (Value::Int(_), Value::Float(_)) | (Value::Float(_), Value::Int(_)) => err.help(
            "int and float never mix implicitly (only `/` converts); make both operands the same type",
        ),
        (Value::Str(_), _) | (_, Value::Str(_)) => err.help(
            "to build text from other values, use interpolation: '{a}{b}' (or convert with str())",
        ),
        _ => err,
    }
}
