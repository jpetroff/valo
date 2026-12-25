//! # Runtime values (`value.rs`)
//!
//! **What this file is:** the `Value` type — everything a valo program can
//! compute at runtime. Every VM register holds one `Value`.
//!
//! **Pipeline position:** used by `vm/src/vm.rs` (registers, arithmetic) and
//! printed by `ECHO` / `print`. The compiler never creates `Value`s; it creates
//! constants (`chunk::Const`) that the VM turns into values.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md` (section *Values*).
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                                        |
//! |------------------------------------|------------------------------------------------|
//! | add a new runtime type             | add a variant to `enum Value`, then `type_name` and `Display` below (the compiler will point at every other `match` that must handle it) |
//! | change how a value is printed      | `impl fmt::Display for Value`; `Value::show` for values that hold values |
//! | change type names in error messages| `Value::type_name`                             |
//! | change what a function value holds | `struct Closure`                               |
//! | allow another type as a dict key   | `Key::new` and `impl Hash for Key`             |
//!
//! ## Design (plan §2.4, D3)
//!
//! valo is functional and values are immutable, so heap-allocated values
//! (strings, lists — later) will be shared with `Rc` rather than mutated in
//! place. There is no nil: optional values use `none` (M7), and registers
//! start out as `Unit`. Variants arrive milestone by milestone:
//! `Closure`, `Native` (M4), `Str` (M7a), `None`, `Ok`, `Err` (M7b), `List` (M8),
//! `Tuple`, `Dict` (C0 = M8b), `Missing` (M4b, internal).
//!
//! ## No reference cycles (invariant)
//!
//! Values are reference counted (`Rc`) and there is no garbage collector, so
//! a cycle of `Rc`s would leak. None can form: values are immutable (a list
//! is built from values that already exist, M8), and a
//! closure's captures are copied when it is created (plan D5), before the
//! closure itself exists. A function refers to itself only through a global
//! slot (top-level `fn`, M4) or `GETSELF` (local `fn`, M6), never through its
//! own captures. A lambda inside a local fn may capture *that* fn
//! (`UpvalSrc::Current`): the lambda points to the fn, never the reverse.
//!
//! The derived `PartialEq` is for tests only. The language's `==` has its own
//! rules (no int/float mixing, NaN ≠ NaN) and lives in `vm.rs`
//! (`values_equal`).
//!
//! ## Rust features used here (see `docs/impl/01-rust-primer.md`)
//!
//! - an `enum` whose variants carry data (`Int(i64)`) (*Enums*).
//! - `match` must cover every variant — adding a variant makes the compiler
//!   list every place to update (*Pattern matching*).
//! - `impl fmt::Display` — makes `format!("{value}")` work (*Traits, impl and derive*).

use std::convert::Infallible;
use std::fmt::{self, Write as _};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use indexmap::IndexMap;

use crate::builtins::NATIVES;
use crate::chunk::{NativeId, Proto, RecordType, StateType};
use crate::error::Site;
use crate::link::HostFn;
use crate::text::Re;

/// A runtime value.
///
/// The variants without an `Rc` come first: the tests in `Clone` and `store`
/// are then one comparison.
#[derive(Debug, PartialEq)]
pub enum Value {
    /// The unit value `()`.
    Unit,
    /// `true` / `false`.
    Bool(bool),
    /// 64-bit signed integer; arithmetic is checked (D8).
    Int(i64),
    /// 64-bit IEEE float; arithmetic follows IEEE (overflow gives `inf`),
    /// except that division by zero is an error (Q20).
    Float(f64),
    /// The empty value `none` (S9): an optional `T | none` is a plain `T`
    /// or `none`, with no wrapper (M7).
    None,
    /// A built-in function: index into `builtins::NATIVES` (M4).
    Native(NativeId),
    /// Internal sentinel, never a language value: an argument the caller
    /// omitted (a defaulted parameter, M4b). `CALL` puts it into the
    /// parameter's register and the callee's prologue (`JMPIFSET`) replaces
    /// it with the default before any other code runs; natives replace it
    /// themselves. It never escapes into user code.
    Missing,
    /// Immutable UTF-8 text (M7); shared, never copied by `MOVE` (D11).
    Str(Rc<str>),
    /// A compiled regex (S24).
    Regex(Rc<Re>),
    /// An immutable list (M8, D12). Shared; built-ins that take a list by
    /// value change it in place (`Rc::make_mut`) only when nothing else
    /// holds it.
    List(Rc<Vec<Value>>),
    /// An immutable tuple (S14, C0): one or more values of any types.
    Tuple(Rc<[Value]>),
    /// An immutable dict (S14, C0) in insertion order (Q24).
    Dict(Rc<Dict>),
    /// A record (S8, C1).
    Obj(Rc<Obj>),
    /// A successful result `ok(v)` (S10, M7).
    Ok(Rc<Value>),
    /// A failed result `err(e)` with its history (S10, D26, M7).
    Err(Rc<ErrVal>),
    /// A function defined in valo (M4).
    Closure(Rc<Closure>),
    /// A function of the Rust application that runs the program (12.4).
    Host(Rc<HostFn>),
}

impl Clone for Value {
    /// Most values that the VM copies are plain. Copying them is inlined, and
    /// the code for the others is in one place: a derived `clone` is inlined or
    /// not depending on how many variants there are.
    // RUST: `#[inline(always)]` copies the body into every caller.
    #[inline(always)]
    fn clone(&self) -> Value {
        match self {
            Value::Int(n) => Value::Int(*n),
            Value::Unit => Value::Unit,
            Value::Bool(b) => Value::Bool(*b),
            Value::Float(x) => Value::Float(*x),
            Value::None => Value::None,
            Value::Native(id) => Value::Native(*id),
            Value::Missing => Value::Missing,
            _ => self.clone_shared(),
        }
    }
}

impl Value {
    /// `clone` of a value that counts references.
    #[inline(never)]
    fn clone_shared(&self) -> Value {
        match self {
            Value::Str(x) => Value::Str(Rc::clone(x)),
            Value::Regex(x) => Value::Regex(Rc::clone(x)),
            Value::List(x) => Value::List(Rc::clone(x)),
            Value::Tuple(x) => Value::Tuple(Rc::clone(x)),
            Value::Dict(x) => Value::Dict(Rc::clone(x)),
            Value::Obj(x) => Value::Obj(Rc::clone(x)),
            Value::Ok(x) => Value::Ok(Rc::clone(x)),
            Value::Err(x) => Value::Err(Rc::clone(x)),
            Value::Closure(x) => Value::Closure(Rc::clone(x)),
            Value::Host(x) => Value::Host(Rc::clone(x)),
            Value::Unit => Value::Unit,
            Value::Bool(b) => Value::Bool(*b),
            Value::Int(n) => Value::Int(*n),
            Value::Float(x) => Value::Float(*x),
            Value::None => Value::None,
            Value::Native(id) => Value::Native(*id),
            Value::Missing => Value::Missing,
        }
    }

    /// Whether this value holds no `Rc`: dropping it does nothing.
    #[inline(always)]
    fn is_plain(&self) -> bool {
        matches!(
            self,
            Value::Unit
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::None
                | Value::Native(_)
                | Value::Missing
        )
    }

    /// `*self = v`, without a call to drop the old value if it is plain: what
    /// the VM does for nearly every instruction.
    // RUST: `mem::forget` takes a value without dropping it. It is safe; a
    // plain value has nothing to release.
    #[inline(always)]
    pub fn store(&mut self, v: Value) {
        let old = std::mem::replace(self, v);
        if old.is_plain() {
            std::mem::forget(old);
        }
    }
}

/// The entries of a dict, in insertion order. `==` on it ignores the order.
pub type Dict = IndexMap<Key, Value>;

/// A dict key: a str, int, bool, or tuple of keys. No other value can be
/// compared with every other key without an error (floats have `NaN`).
// RUST: the field is private, so `Key::new` is the only way to make one and
// the two `impl`s below can rely on what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Key(Value);

impl Key {
    /// `v` as a key, or `v` back if it is not one of the key types.
    pub fn new(v: Value) -> Result<Key, Value> {
        fn fits(v: &Value) -> bool {
            match v {
                Value::Str(_) | Value::Int(_) | Value::Bool(_) => true,
                Value::Tuple(items) => items.iter().all(fits),
                _ => false,
            }
        }
        if fits(&v) { Ok(Key(v)) } else { Err(v) }
    }

    /// A str as a key.
    pub fn str(s: &str) -> Key {
        Key(Value::Str(s.into()))
    }

    /// The key as a value.
    pub fn value(&self) -> &Value {
        &self.0
    }
}

// Keys hold no floats, so equality is reflexive.
impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        fn go<H: Hasher>(v: &Value, state: &mut H) {
            match v {
                Value::Str(s) => (0u8, s).hash(state),
                Value::Int(n) => (1u8, n).hash(state),
                Value::Bool(b) => (2u8, b).hash(state),
                Value::Tuple(items) => {
                    (3u8, items.len()).hash(state);
                    items.iter().for_each(|x| go(x, state));
                }
                _ => {}
            }
        }
        go(&self.0, state);
    }
}

/// The inside of an `err`: the payload plus where it came from (plan D26,
/// Q21). `context`, `propagated` grow as the value travels (`context(r,
/// msg)`, `?`); `Rc::make_mut` copies only if the value is shared.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrVal {
    /// The error value (MVP: usually a str message).
    pub payload: Value,
    /// `context` messages, innermost (first added) first.
    pub context: Vec<Rc<str>>,
    /// Where it was created.
    pub origin: Site,
    /// Every `?` that propagated it, innermost first.
    pub propagated: Vec<Site>,
}

/// A record: its type and its fields, in the order of the type. Or a class:
/// its type and the value it wraps.
#[derive(Debug, Clone, PartialEq)]
pub struct Obj {
    /// Its type.
    pub ty: Rc<RecordType>,
    /// One value per field of the type.
    pub fields: Box<[Value]>,
}

impl Obj {
    /// The field `name`.
    pub fn field(&self, name: &str) -> Option<&Value> {
        let i = self.ty.fields.iter().position(|f| &**f == name)?;
        self.fields.get(i)
    }

    /// The value that a class wraps (C2).
    pub fn base(&self) -> Option<&Value> {
        if self.ty.wraps {
            self.fields.first()
        } else {
            None
        }
    }
}

/// A function value: compiled code plus the values it captured (plan D5).
#[derive(Debug, Clone, PartialEq)]
pub struct Closure {
    /// The compiled function.
    pub proto: Rc<Proto>,
    /// Captured values, one per `proto.upvals` entry (M6), copied by
    /// `CLOSURE`.
    pub captures: Box<[Value]>,
}

impl Closure {
    /// A closure with no captures.
    pub fn new(proto: Rc<Proto>) -> Closure {
        Closure {
            proto,
            captures: Box::new([]),
        }
    }
}

impl Value {
    /// User-visible type name, as used in error messages (lowercase, S4).
    // RUST: `&self` borrows the value read-only; the returned text lives as
    // long as the value (the name of a record type is stored in it).
    pub fn type_name(&self) -> &str {
        match self {
            Value::Unit => "()",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "str",
            Value::Regex(_) => "regex",
            Value::List(_) => "list",
            Value::Tuple(_) => "tuple",
            Value::Dict(_) => "dict",
            Value::Obj(o) => &o.ty.name,
            Value::None => "none",
            Value::Ok(_) | Value::Err(_) => "result",
            Value::Closure(_) | Value::Native(_) | Value::Host(_) => "function",
            Value::Missing => "<missing>",
        }
    }
}

impl Value {
    /// What a class wraps, if this is a class (C2): what index, `.key` and
    /// the built-ins for lists, dicts and strs work on.
    pub fn unwrapped(&self) -> &Value {
        match self {
            Value::Obj(o) => match o.base() {
                Some(base) => base.unwrapped(),
                None => self,
            },
            _ => self,
        }
    }

    /// How a value is written *inside* another value and in messages
    /// (`left: 'a'`, `err('bad port')`, the debugger): strings quoted and
    /// escaped like valo source, everything else as `Display`.
    pub fn repr(&self) -> String {
        match self {
            Value::Str(s) => quote(s),
            other => other.to_string(),
        }
    }

    /// Append the text of a value to `out`. `hook` may supply the text of a
    /// record or class (`Vm::display`: its method `str`); on `None`, it is
    /// shown as its constructor call.
    pub fn show<E>(&self, out: &mut String, hook: &mut ShowHook<'_, E>) -> Result<(), E> {
        match self {
            // `[1, 'a']`: elements in their `repr` form (strings quoted).
            Value::List(xs) => {
                out.push('[');
                show_items(xs, out, hook)?;
                out.push(']');
            }
            // `(1, 'a')`; one element is `(1,)`, as it is written.
            Value::Tuple(xs) => {
                out.push('(');
                show_items(xs, out, hook)?;
                out.push_str(if xs.len() == 1 { ",)" } else { ")" });
            }
            // `{'k': 1}`
            Value::Dict(d) => {
                out.push('{');
                for (i, (k, v)) in d.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    k.value().show_inside(out, hook)?;
                    out.push_str(": ");
                    v.show_inside(out, hook)?;
                }
                out.push('}');
            }
            Value::Obj(o) => {
                if let Some(text) = hook(self)? {
                    out.push_str(&text);
                    return Ok(());
                }
                // A state shows its current value (S38).
                if let Some(StateType::States { .. }) = o.ty.state {
                    out.push_str("state(");
                    if let Some(current) = o.fields.first() {
                        current.show_inside(out, hook)?;
                    }
                    out.push(')');
                    return Ok(());
                }
                out.push_str(&o.ty.name);
                out.push('(');
                if o.ty.wraps {
                    show_items(&o.fields, out, hook)?;
                } else {
                    // `disk(host='nas')`
                    for (i, (name, x)) in o.ty.fields.iter().zip(o.fields.iter()).enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        out.push_str(name);
                        out.push('=');
                        x.show_inside(out, hook)?;
                    }
                }
                out.push(')');
            }
            Value::Ok(v) => {
                out.push_str("ok(");
                v.show_inside(out, hook)?;
                out.push(')');
            }
            Value::Err(e) => {
                out.push_str("err(");
                e.payload.show_inside(out, hook)?;
                out.push(')');
            }
            // RUST: writing to a String cannot fail.
            leaf => {
                let _ = write!(out, "{leaf}");
            }
        }
        Ok(())
    }

    /// `show` inside another value: strings are quoted.
    fn show_inside<E>(&self, out: &mut String, hook: &mut ShowHook<'_, E>) -> Result<(), E> {
        match self {
            Value::Str(s) => {
                out.push_str(&quote(s));
                Ok(())
            }
            other => other.show(out, hook),
        }
    }

    /// Type and value for error messages: `int (3)`, `str ('a')`, `none`.
    /// The value part is cut to `PREVIEW_CHARS` characters (`…` marks the
    /// cut), so a long list or string cannot flood the message (M9).
    pub fn describe(&self) -> String {
        match self {
            Value::None => "none".to_string(),
            Value::Unit => "()".to_string(),
            // `disk(host='nas')` says its type already.
            Value::Obj(_) => preview(&self.repr()),
            other => format!("{} ({})", other.type_name(), preview(&other.repr())),
        }
    }
}

/// Supplies the text of a record or class, or `None` (see `Value::show`).
pub type ShowHook<'h, E> = dyn FnMut(&Value) -> Result<Option<Rc<str>>, E> + 'h;

/// `xs` as they are shown inside another value, separated by commas.
fn show_items<E>(xs: &[Value], out: &mut String, hook: &mut ShowHook<'_, E>) -> Result<(), E> {
    for (i, x) in xs.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        x.show_inside(out, hook)?;
    }
    Ok(())
}

/// Longest value text shown inside an error message.
pub const PREVIEW_CHARS: usize = 40;

/// Total equality, for telling whether a state changed (S38 §3.4): the
/// same object first; floats by their bits (`NaN` equals itself, `0.0` is
/// not `-0.0`); dicts in order; functions by identity; never an error. Not
/// `==` (`values_equal`), which rejects different types and functions.
pub fn same(a: &Value, b: &Value) -> bool {
    fn all(x: &[Value], y: &[Value]) -> bool {
        x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
    }
    match (a, b) {
        (Value::Unit, Value::Unit) | (Value::None, Value::None) => true,
        (Value::Missing, Value::Missing) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x.to_bits() == y.to_bits(),
        (Value::Native(x), Value::Native(y)) => x == y,
        (Value::Host(x), Value::Host(y)) => x.index == y.index,
        (Value::Str(x), Value::Str(y)) => Rc::ptr_eq(x, y) || x == y,
        (Value::Regex(x), Value::Regex(y)) => Rc::ptr_eq(x, y) || x == y,
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y) || all(x, y),
        (Value::Tuple(x), Value::Tuple(y)) => Rc::ptr_eq(x, y) || all(x, y),
        (Value::Dict(x), Value::Dict(y)) => {
            Rc::ptr_eq(x, y)
                || (x.len() == y.len()
                    && x.iter()
                        .zip(y.iter())
                        .all(|((k, v), (l, w))| k == l && same(v, w)))
        }
        (Value::Obj(x), Value::Obj(y)) => {
            Rc::ptr_eq(x, y) || (x.ty.id == y.ty.id && all(&x.fields, &y.fields))
        }
        (Value::Ok(x), Value::Ok(y)) => Rc::ptr_eq(x, y) || same(x, y),
        (Value::Err(x), Value::Err(y)) => {
            Rc::ptr_eq(x, y) || (same(&x.payload, &y.payload) && x.context == y.context)
        }
        (Value::Closure(x), Value::Closure(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// `text` cut to `PREVIEW_CHARS` characters, ending in `…` when cut.
pub fn preview(text: &str) -> String {
    if text.chars().count() <= PREVIEW_CHARS {
        return text.to_string();
    }
    let mut out: String = text.chars().take(PREVIEW_CHARS - 1).collect();
    out.push('…');
    out
}

/// `s` as a valo string literal: `'a\'b\n'`. Braces are escaped too, so
/// the result reads back as the same text.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

// How a value looks when printed by `--echo` and `print`.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Unit => f.write_str("()"),
            Value::Bool(b) => write!(f, "{b}"),
            // RUST: `{n}` inside the format string prints the variable `n`.
            Value::Int(n) => write!(f, "{n}"),
            // `{:?}` always shows a decimal point or exponent (`1.0`, `1e100`)
            // and spells the specials `inf`, `-inf`, `NaN` (plan §2.4).
            Value::Float(x) => write!(f, "{x:?}"),
            // `print('hi')` prints the text itself; inside other values and in
            // messages strings are quoted (`Value::repr`).
            Value::Str(s) => f.write_str(s),
            Value::Regex(r) => write!(f, "re'{}'", r.source()),
            // Values that hold other values.
            Value::List(_)
            | Value::Tuple(_)
            | Value::Dict(_)
            | Value::Obj(_)
            | Value::Ok(_)
            | Value::Err(_) => {
                let mut out = String::new();
                // RUST: `Infallible` has no values: this cannot fail.
                let plain: Result<(), Infallible> = self.show(&mut out, &mut |_| Ok(None));
                match plain {
                    Ok(()) => f.write_str(&out),
                    Err(never) => match never {},
                }
            }
            Value::None => f.write_str("none"),
            // `<fn fact/1>`: name and number of parameters.
            Value::Closure(c) => write!(f, "<fn {}/{}>", c.proto.name, c.proto.arity),
            Value::Native(id) => match NATIVES.get(id.0 as usize) {
                Some(n) => write!(f, "<native {}/{}>", n.name, n.arity()),
                None => f.write_str("<native ?>"),
            },
            Value::Host(h) => {
                write!(
                    f,
                    "<native {}/{}>",
                    h.import.name,
                    h.import.sig.params.len()
                )
            }
            // Only visible in `--trace-exec` output.
            Value::Missing => f.write_str("<missing>"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_releases_what_it_replaces() {
        let text: Rc<str> = "a".into();
        let list = Rc::new(vec![Value::Str(Rc::clone(&text))]);
        for new in [Value::Int(1), Value::List(Rc::new(Vec::new()))] {
            let mut slot = Value::List(Rc::clone(&list));
            assert_eq!(Rc::strong_count(&list), 2);
            slot.store(new.clone());
            assert_eq!((slot, Rc::strong_count(&list)), (new, 1));
        }
        let mut slot = Value::Int(1);
        slot.store(Value::Str(Rc::clone(&text)));
        drop(slot);
        drop(list);
        assert_eq!(Rc::strong_count(&text), 1);
    }

    /// One value of every kind.
    fn all_kinds() -> Vec<Value> {
        let none = || Rc::new(Value::None);
        vec![
            Value::Unit,
            Value::Bool(true),
            Value::Int(-1),
            Value::Float(0.5),
            Value::None,
            Value::Native(NativeId(3)),
            Value::Missing,
            Value::Str("a".into()),
            Value::Regex(Rc::new(Re::new("a").unwrap())),
            Value::List(Rc::new(vec![Value::Int(1)])),
            Value::Tuple(vec![Value::Int(1)].into()),
            Value::Dict(Rc::new(Dict::new())),
            Value::Ok(none()),
        ]
    }

    #[test]
    fn clones_are_equal_and_plain_values_have_no_heap() {
        for (i, v) in all_kinds().iter().enumerate() {
            assert_eq!(&v.clone(), v);
            assert_eq!(v.is_plain(), i < 7, "{v:?}");
        }
    }

    #[test]
    fn describe_cuts_long_values() {
        let short = Value::Str("é".repeat(38).into());
        assert_eq!(short.describe(), format!("str ('{}')", "é".repeat(38)));
        let long = Value::List(Rc::new((0..100).map(Value::Int).collect()));
        let d = long.describe();
        assert_eq!(d, "list ([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, …)");
        assert_eq!(preview(&"x".repeat(40)), "x".repeat(40));
        assert_eq!(preview(&"x".repeat(41)).chars().count(), 40);
    }

    #[test]
    fn display() {
        let shown: Vec<String> = [
            Value::Unit,
            Value::Bool(true),
            Value::Int(-3),
            Value::Float(1.0),
            Value::Float(0.1 + 0.2),
            Value::Float(1e100),
            Value::Float(f64::INFINITY),
            Value::Float(f64::NAN),
            Value::Float(-0.0),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect();
        assert_eq!(
            shown,
            [
                "()",
                "true",
                "-3",
                "1.0",
                "0.30000000000000004",
                "1e100",
                "inf",
                "NaN",
                "-0.0"
            ]
        );
    }
}
