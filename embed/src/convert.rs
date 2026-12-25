//! # Rust values and valo values (`convert.rs`, 12.6)
//!
//! | Rust | valo |
//! |---|---|
//! | `()`, `bool`, `i64`, `f64` | `()`, `bool`, `int`, `float` |
//! | `String` (also `&str` for arguments) | `str` |
//! | `Vec<T>` | `list<T>` |
//! | `Option<T>` | `T \| none` |
//! | `Result<T, E>` a function of the application returns | `T ! err` |
//! | [`ValoResult<T>`] of a call | `T ! err` |
//!
//! Nothing is converted silently: an `int` is no `float`. Lists are copied.
//!
//! The traits are sealed: the table says all there is. One implementation
//! gives both the valo type, compared when a program is loaded, and the
//! conversion, so the two cannot disagree.

use std::fmt;
use std::rc::Rc;

use valo_vm::chunk::{Program, Type};
use valo_vm::link::Reply;
use valo_vm::value::{ErrVal, Value};

use crate::error::{Location, location};

pub(crate) mod sealed {
    /// Only this crate implements the traits that need it.
    pub trait Sealed {}
}
use sealed::Sealed;

/// A Rust type with a valo type.
pub trait Boundary: Sealed + Sized {
    /// The type in valo.
    #[doc(hidden)]
    fn valo_type() -> Type;
}

/// A Rust type that a valo value can become.
pub trait FromValo: Boundary {
    /// `None` if `v` is of another type.
    #[doc(hidden)]
    fn from_value(v: &Value) -> Option<Self>;
}

/// A Rust type that can become a valo value.
pub trait IntoValo: Boundary {
    /// The value.
    #[doc(hidden)]
    fn into_value(self) -> Value;
}

/// What can be inside an `Option`: not another one (`none` or `none`?).
pub trait Plain: Boundary {}

macro_rules! simple {
    ($rust:ty, $ty:ident, $variant:ident($x:ident) => $from:expr, $y:ident => $into:expr) => {
        impl Sealed for $rust {}
        impl Boundary for $rust {
            fn valo_type() -> Type {
                Type::$ty
            }
        }
        impl Plain for $rust {}
        impl FromValo for $rust {
            fn from_value(v: &Value) -> Option<Self> {
                match v {
                    Value::$variant($x) => Some($from),
                    _ => None,
                }
            }
        }
        impl IntoValo for $rust {
            fn into_value(self) -> Value {
                let $y = self;
                Value::$variant($into)
            }
        }
    };
}

simple!(bool, Bool, Bool(x) => *x, y => y);
simple!(i64, Int, Int(x) => *x, y => y);
simple!(f64, Float, Float(x) => *x, y => y);
simple!(String, Str, Str(x) => x.to_string(), y => y.into());

impl Sealed for () {}
impl Boundary for () {
    fn valo_type() -> Type {
        Type::Unit
    }
}
impl FromValo for () {
    fn from_value(v: &Value) -> Option<()> {
        matches!(v, Value::Unit).then_some(())
    }
}
impl IntoValo for () {
    fn into_value(self) -> Value {
        Value::Unit
    }
}

impl Sealed for &str {}
impl Boundary for &str {
    fn valo_type() -> Type {
        Type::Str
    }
}
impl Plain for &str {}
impl IntoValo for &str {
    fn into_value(self) -> Value {
        Value::Str(self.into())
    }
}

impl<T: Boundary> Sealed for Vec<T> {}
impl<T: Boundary> Boundary for Vec<T> {
    fn valo_type() -> Type {
        Type::List(Box::new(T::valo_type()))
    }
}
impl<T: Boundary> Plain for Vec<T> {}
impl<T: FromValo> FromValo for Vec<T> {
    fn from_value(v: &Value) -> Option<Self> {
        let Value::List(items) = v else { return None };
        items.iter().map(T::from_value).collect()
    }
}
impl<T: IntoValo> IntoValo for Vec<T> {
    fn into_value(self) -> Value {
        Value::List(Rc::new(self.into_iter().map(T::into_value).collect()))
    }
}

impl<T: Plain> Sealed for Option<T> {}
impl<T: Plain> Boundary for Option<T> {
    fn valo_type() -> Type {
        Type::Union(vec![T::valo_type(), Type::None])
    }
}
impl<T: Plain + FromValo> FromValo for Option<T> {
    fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::None => Some(None),
            v => T::from_value(v).map(Some),
        }
    }
}
impl<T: Plain + IntoValo> IntoValo for Option<T> {
    fn into_value(self) -> Value {
        self.map_or(Value::None, T::into_value)
    }
}

/// `T ! err`.
fn result_of(ty: Type) -> Type {
    Type::Result(Box::new(ty), Box::new(Type::Var("err".into())))
}

/// What a function of the application can return: a value, or a `Result`
/// whose error becomes an `err` with its text.
pub trait Answer: Sealed {
    /// The type in valo.
    #[doc(hidden)]
    fn valo_type() -> Type;
    /// What the VM gets.
    #[doc(hidden)]
    fn into_reply(self) -> Reply;
}

impl<T: IntoValo> Answer for T {
    fn valo_type() -> Type {
        <T as Boundary>::valo_type()
    }
    fn into_reply(self) -> Reply {
        Reply::Value(self.into_value())
    }
}

impl<T, E> Sealed for Result<T, E> {}
impl<T: IntoValo, E: fmt::Display> Answer for Result<T, E> {
    fn valo_type() -> Type {
        result_of(T::valo_type())
    }
    fn into_reply(self) -> Reply {
        match self {
            Ok(v) => Reply::Value(Value::Ok(Rc::new(v.into_value()))),
            Err(e) => Reply::Err(e.to_string()),
        }
    }
}

/// What a call of a valo function can return: a value, or [`ValoResult`].
pub trait Returned: Sealed + Sized {
    /// The type in valo.
    #[doc(hidden)]
    fn valo_type() -> Type;
    /// `None` if `v` is of another type.
    #[doc(hidden)]
    fn from_result(v: &Value, program: &Program) -> Option<Self>;
}

impl<T: FromValo> Returned for T {
    fn valo_type() -> Type {
        <T as Boundary>::valo_type()
    }
    fn from_result(v: &Value, _: &Program) -> Option<T> {
        T::from_value(v)
    }
}

/// The result of a valo function that returns `T ! err`. The outer `Result`
/// of a call says whether the function ran, this one what it answered.
pub type ValoResult<T> = Result<T, ValoError>;

/// An `err` that a valo function returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValoError {
    /// Its text: a `str` as it is, any other value as valo writes it.
    pub message: String,
    /// What `context` added, the first one first.
    pub context: Vec<String>,
    /// Where it was made.
    pub origin: Option<Location>,
    /// Every `?` that passed it on, in order.
    pub propagated: Vec<Location>,
}

impl fmt::Display for ValoError {
    /// `loading the prices: no file`: the last context first.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.context.iter().rev() {
            write!(f, "{c}: ")?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for ValoError {}

impl ValoError {
    fn new(e: &ErrVal, program: &Program) -> ValoError {
        ValoError {
            message: match &e.payload {
                Value::Str(s) => s.to_string(),
                other => other.repr(),
            },
            context: e.context.iter().map(|c| c.to_string()).collect(),
            origin: location(program, e.origin.span),
            propagated: (e.propagated.iter())
                .filter_map(|s| location(program, s.span))
                .collect(),
        }
    }
}

impl<T: FromValo> Returned for ValoResult<T> {
    fn valo_type() -> Type {
        result_of(T::valo_type())
    }
    fn from_result(v: &Value, program: &Program) -> Option<Self> {
        match v {
            Value::Ok(v) => T::from_value(v).map(Ok),
            Value::Err(e) => Some(Err(ValoError::new(e, program))),
            _ => None,
        }
    }
}

/// The arguments of a call: a tuple. `()` for none, `(x,)` for one.
pub trait IntoArgs: Sealed {
    /// The values.
    #[doc(hidden)]
    fn into_args(self) -> Vec<Value>;
}

impl IntoArgs for () {
    fn into_args(self) -> Vec<Value> {
        Vec::new()
    }
}

macro_rules! arguments {
    ($($t:ident)+) => {
        impl<$($t),+> Sealed for ($($t,)+) {}
        impl<$($t: IntoValo),+> IntoArgs for ($($t,)+) {
            fn into_args(self) -> Vec<Value> {
                // RUST: a tuple is taken apart by a pattern; its variables
                // may have the names of the types.
                #[allow(non_snake_case)]
                let ($($t,)+) = self;
                vec![$($t.into_value()),+]
            }
        }
    };
}
arguments!(A);
arguments!(A B);
arguments!(A B C);
arguments!(A B C D);
arguments!(A B C D E);
arguments!(A B C D E F);
arguments!(A B C D E F G);
arguments!(A B C D E F G H);
