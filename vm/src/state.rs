//! # States (`state.rs`, S38, phase 10)
//!
//! **What this file is:** the runtime of `@state` types. For every type `T`
//! with `@state(keep=n)` the compiler makes a record type `state<T>` with
//! the fields `current` (a `T`), `previous` (`T | none`) and `stack`
//! (`list<T>`, newest first, at most `n + 1` long); `chunk::StateType` links
//! the two. A **state** is a value of `state<T>`. Outside of a loop, states
//! are plain values: changing one makes a new one.
//!
//! | native (`std/state.vl`)       | made by                         |
//! |-------------------------------|---------------------------------|
//! | `state::new(value)`           | the constructor of `T`          |
//! | `state::set(s, names, values)`| `s->set(port=8081, …)`          |
//! | `state::put(s, value)`        | `s->set(**v)`                   |
//!
//! Every new value goes through the method `commit(prev)` of `T`, if it has
//! one (`commit`): it may change the value, or reject it (R1001). A field
//! set by name is checked against the type of that field (R0204), as the
//! constructor checks it.
//!
//! Loops (`with`, 10.3+) will live here too.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md`.

use std::rc::Rc;

use crate::chunk::{RecordType, STATE_FIELDS, StateType, TypeId};
use crate::error::{ErrorKind, RuntimeError};
use crate::value::{Obj, Value};
use crate::vm::{Vm, find_mismatch};

/// What `@state` says about the type of a value of a `@state` type.
struct Kind {
    keep: usize,
    ctor: u32,
    states: TypeId,
}

/// The record `v` of a `@state` type, and its `@state`.
fn value_kind<'v>(native: &str, v: &'v Value) -> Result<(&'v Rc<Obj>, Kind), RuntimeError> {
    if let Value::Obj(o) = v {
        if let Some(StateType::Value { keep, ctor, states }) = o.ty.state {
            let keep = usize::from(keep);
            return Ok((o, Kind { keep, ctor, states }));
        }
    }
    Err(RuntimeError::new(
        ErrorKind::NativeArgType,
        format!(
            "{native} expects a value of a `@state` type, got {}",
            v.describe()
        ),
    ))
}

/// The fields of state `s`: `current`, `previous`, `stack`.
fn state_fields<'v>(native: &str, s: &'v Value) -> Result<&'v [Value], RuntimeError> {
    match s {
        Value::Obj(o) if matches!(o.ty.state, Some(StateType::States { .. })) => Ok(&o.fields),
        _ => Err(RuntimeError::new(
            ErrorKind::NativeArgType,
            format!("{native} expects a state, got {}", s.describe()),
        )),
    }
}

/// The record type `state<T>`.
fn states_type(vm: &Vm<'_>, id: TypeId) -> Result<Rc<RecordType>, RuntimeError> {
    let desc = vm.types.get(id.0 as usize);
    desc.and_then(|d| d.body.own().cloned())
        .ok_or_else(|| RuntimeError::internal("the type of a state is missing"))
}

/// What the method `commit` of the type of `value` makes of it, `prev`
/// being the value before (`none` at first); `value` itself without that
/// method.
fn commit(vm: &mut Vm<'_>, value: Value, prev: Value) -> Result<Value, RuntimeError> {
    let (obj, _) = value_kind("a state", &value)?;
    if let Value::Obj(p) = &prev {
        if p.ty.id != obj.ty.id {
            return Err(RuntimeError::new(
                ErrorKind::AnnotationMismatch,
                format!("a state of {} cannot hold {}", p.ty.name, value.describe()),
            ));
        }
    }
    let name = Rc::clone(&obj.ty.name);
    let id = obj.ty.id;
    let Some(result) = vm.hook_with(&value, "commit", vec![prev])? else {
        return Ok(value);
    };
    let expected = format!("ok({name}) or an err");
    match &result {
        Value::Ok(v) if matches!(&**v, Value::Obj(o) if o.ty.id == id) => Ok((**v).clone()),
        Value::Err(e) => {
            let why = vm.display(&e.payload)?;
            Err(RuntimeError::new(
                ErrorKind::StateRejected,
                format!("`commit` of {name} rejected {value}: {why}"),
            ))
        }
        _ => Err(RuntimeError::hook_result(
            &value, "commit", &expected, &result,
        )),
    }
}

/// A state of `value`, after `fields` (`current`, `previous`, `stack`) of
/// the state before, if any.
fn push(vm: &mut Vm<'_>, value: Value, before: Option<&[Value]>) -> Result<Value, RuntimeError> {
    let prev = before.map_or(Value::None, |f| f[0].clone());
    let v = commit(vm, value, prev.clone())?;
    let (_, kind) = value_kind("a state", &v)?;
    let mut stack = vec![v.clone()];
    if let Some(Value::List(older)) = before.map(|f| &f[2]) {
        stack.extend(older.iter().take(kind.keep).cloned());
    }
    let previous = if kind.keep > 0 { prev } else { Value::None };
    let ty = states_type(vm, kind.states)?;
    debug_assert_eq!(ty.fields.len(), STATE_FIELDS.len());
    let fields = vec![v, previous, Value::List(Rc::new(stack))];
    Ok(Value::Obj(Rc::new(Obj {
        ty,
        fields: fields.into_boxed_slice(),
    })))
}

/// `state::new(value)`: the state that the constructor of a `@state` type
/// makes of `value`.
pub fn new(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    push(vm, args.swap_remove(0), None)
}

/// `state::put(s, value)`: `s->set(**value)`.
pub fn put(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let fields = state_fields("state::put", &args[0])?;
    push(vm, args[1].clone(), Some(fields))
}

/// `state::set(s, names, values)`: `s->set(a = x, b = y)`, a new state whose
/// value has the fields `names` set to `values`, each checked against the
/// type of its field.
pub fn set(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let fields = state_fields("state::set", &args[0])?;
    let (Value::List(names), Value::List(values)) = (&args[1], &args[2]) else {
        return Err(RuntimeError::internal("state::set without lists"));
    };
    let (obj, kind) = value_kind("state::set", &fields[0])?;
    let types = match vm.globals.get(kind.ctor as usize) {
        Some(Some(Value::Closure(c))) => c.proto.sigs.first().map(|s| s.params.clone()),
        _ => None,
    }
    .unwrap_or_default();
    let mut new = obj.fields.to_vec();
    for (name, v) in names.iter().zip(values.iter()) {
        let Value::Str(name) = name else {
            return Err(RuntimeError::internal("state::set: a field name is no str"));
        };
        let Some(i) = obj.ty.fields.iter().position(|f| **f == **name) else {
            return Err(RuntimeError::new(
                ErrorKind::IndexOutOfRange,
                format!("{} has no field `{name}`", obj.ty.name),
            ));
        };
        if let Some(ty) = types.get(i) {
            let mut path = Vec::new();
            if let Some(bad) = find_mismatch(v, ty, vm.env(), &mut path) {
                let what = format!("field `{name}` of {}", obj.ty.name);
                return Err(RuntimeError::annotation_mismatch(
                    &what, ty, bad, &path, &vm.types,
                ));
            }
        }
        new[i] = v.clone();
    }
    let value = Value::Obj(Rc::new(Obj {
        ty: Rc::clone(&obj.ty),
        fields: new.into_boxed_slice(),
    }));
    push(vm, value, Some(fields))
}
