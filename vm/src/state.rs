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
//! **Loops** (`with`, 10.4). `state::run` runs the loop of `state_loop.rs`
//! with a driver (`VmLoop`) that calls closures: the body, the `while`
//! condition and deferred work get the open states as arguments, each a
//! `state<T>` record made for the frame with one more, hidden value: its
//! handle `(loop, index)`, by which `state::queue` and `state::later` find
//! the loop.
//!
//! | native                               | made by                         |
//! |--------------------------------------|---------------------------------|
//! | `state::run(states, cond, body)`     | `with a as x while c: body`     |
//! | `state::queue(s, names, values, imm)`| `s->set(f = v)` in a loop       |
//! | `state::later(s, work, after, key)`  | `defer(after=t, key=k) work`    |
//! | `state::changed(s, path)`            | `on s.a.b` (10.5)               |
//!
//! An `err` from the body, deferred work, the value of a change or `commit`
//! ends the loop: the `with` evaluates to it (S38 §3.7).
//!
//! **Sources** (10.7) are states the host changes: `tty::keys()` and
//! `time::every(s)` (std `tty.vl`, `time.vl`) make a plain state and mark it
//! with a hidden fourth value, `("keys",)` or `("every", seconds)`
//! (`tty::keys_of`, `time::every_of`). `state::run` opens such a state as a
//! source; the driver then waits for keys, ticks and tasks
//! (`VmLoop::wait`). Each key or tick is a **pulse**: all fields of its
//! state change, even to equal values, one per frame. `defer(when=t)` puts
//! an item on the stack that is ready when task `t` ended; its work is then
//! called with the task's result.
//!
//! **Textbook chapter:** `docs/impl/07-virtual-machine.md`.

use std::rc::Rc;

use crate::builtins::{io_message, new_err};
use crate::chunk::{RecordType, STATE_FIELDS, StateType, TypeId};
use crate::error::{ErrorKind, RuntimeError};
use crate::event::Event;
use crate::host::Stream;
use crate::state_loop::{self, Driver, Loop, Ready, Wake};
use crate::task;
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

/// The fields of a plain state `s`: `current`, `previous`, `stack`. A state
/// of a running loop changes only in its loop (R1003). A source not yet
/// opened is a plain state.
fn state_fields<'v>(native: &str, s: &'v Value) -> Result<&'v [Value], RuntimeError> {
    match s {
        Value::Obj(o) if matches!(o.ty.state, Some(StateType::States { .. })) => {
            if source_of(s).is_some() {
                return Ok(&o.fields[..STATE_FIELDS.len()]);
            }
            if o.fields.len() > STATE_FIELDS.len() {
                return Err(RuntimeError::new(
                    ErrorKind::StateMisuse,
                    "a state of a running loop changes only inside its `with`: pass `s.current`",
                ));
            }
            Ok(&o.fields)
        }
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
    let shown = value.clone();
    match run_commit(vm, value, prev)? {
        Ok(v) => Ok(v),
        Err(e) => {
            let Value::Err(e) = &e else {
                unreachable!("run_commit gives an err")
            };
            let why = vm.display(&e.payload)?;
            let name = match &shown {
                Value::Obj(o) => o.ty.name.to_string(),
                _ => String::new(),
            };
            Err(RuntimeError::new(
                ErrorKind::StateRejected,
                format!("`commit` of {name} rejected {shown}: {why}"),
            ))
        }
    }
}

/// What the method `commit` makes of `value`: `Ok(value)`, or `Err` with the
/// `err` it returned.
fn run_commit(
    vm: &mut Vm<'_>,
    value: Value,
    prev: Value,
) -> Result<Result<Value, Value>, RuntimeError> {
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
        return Ok(Ok(value));
    };
    let expected = format!("ok({name}) or an err");
    match &result {
        Value::Ok(v) if matches!(&**v, Value::Obj(o) if o.ty.id == id) => Ok(Ok((**v).clone())),
        Value::Err(_) => Ok(Err(result)),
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
    let value = with_fields(vm, &fields[0], names, values)?;
    push(vm, value, Some(fields))
}

/// `value` (of a `@state` type) with the fields `names` set to `values`, each
/// checked against the type of its field.
fn with_fields(
    vm: &mut Vm<'_>,
    value: &Value,
    names: &[Value],
    values: &[Value],
) -> Result<Value, RuntimeError> {
    let (obj, kind) = value_kind("state::set", value)?;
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
    Ok(Value::Obj(Rc::new(Obj {
        ty: Rc::clone(&obj.ty),
        fields: new.into_boxed_slice(),
    })))
}

/// What makes a source change (10.7).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    /// `tty::keys()`; `ended` once no key will come.
    Keys { ended: bool },
    /// `time::every(period)`; the next tick is due at `next`.
    Every { period: f64, next: f64 },
}

/// The source that the hidden fourth value of a state not yet opened marks
/// it as: `("keys",)` or `("every", seconds)`. The first tick of `every`
/// is set when the loop opens.
fn source_of(s: &Value) -> Option<Source> {
    let Value::Obj(o) = s else { return None };
    let Some(Value::Tuple(mark)) = o.fields.get(STATE_FIELDS.len()) else {
        return None;
    };
    match &mark[..] {
        [Value::Str(k)] if &**k == "keys" => Some(Source::Keys { ended: false }),
        [Value::Str(k), Value::Float(period)] if &**k == "every" => Some(Source::Every {
            period: *period,
            next: *period,
        }),
        _ => None,
    }
}

/// The state `s` with `mark` as its hidden fourth value.
fn marked(native: &str, s: &Value, mark: Vec<Value>) -> Result<Value, RuntimeError> {
    let fields = state_fields(native, s)?;
    let Value::Obj(o) = s else {
        unreachable!("state_fields checked it")
    };
    let mut fields = fields.to_vec();
    fields.push(Value::Tuple(Rc::from(mark)));
    Ok(Value::Obj(Rc::new(Obj {
        ty: Rc::clone(&o.ty),
        fields: fields.into_boxed_slice(),
    })))
}

/// `tty::keys_of(s)`: `s` as the source of keys of a loop, or an err if
/// standard input is not a terminal.
pub fn keys_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if !vm.host().is_terminal(Stream::Input) {
        let msg = "no keys: standard input is not a terminal";
        return Ok(new_err(vm, Value::Str(msg.into())));
    }
    let s = marked("tty::keys", &args[0], vec![Value::Str("keys".into())])?;
    Ok(Value::Ok(Rc::new(s)))
}

/// `time::every_of(s, seconds)`: `s` as a source that ticks every `seconds`.
pub fn every_of(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let period = match args[1] {
        Value::Float(x) if x.is_finite() && x > 0.0 => x,
        _ => {
            return Err(RuntimeError::native_arg(
                "time::every",
                "seconds above 0",
                &args[1],
            ));
        }
    };
    let mark = vec![Value::Str("every".into()), Value::Float(period)];
    marked("time::every", &args[0], mark)
}

/// A loop that runs: its number, its states and the record type of each.
#[derive(Debug)]
pub struct Running {
    serial: i64,
    lp: Loop<Value, Queued, Pulse>,
    /// Per state: `state<T>` and `keep`.
    types: Vec<(Rc<RecordType>, usize)>,
    /// Per state: what changes it, if it is a source.
    sources: Vec<Option<Source>>,
    /// The loop switched raw mode on (for keys) and switches it off.
    raw: bool,
}

/// An input event: a key or a tick for the source `state`.
#[derive(Debug)]
pub struct Pulse {
    state: usize,
    /// The name of the key; `None` for a tick.
    key: Option<String>,
}

/// A change queued by `set` in a loop: functions of the state built so far.
#[derive(Debug)]
pub struct Queued {
    /// The fields; `None` for `**v`.
    names: Option<Rc<Vec<Value>>>,
    /// One function per name, in a list, or one for the whole value.
    values: Value,
}

fn misuse(message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(ErrorKind::StateMisuse, message)
}

/// The handle `(loop, index)` of an open state.
fn handle(native: &str, s: &Value) -> Result<(i64, usize), RuntimeError> {
    if let Value::Obj(o) = s {
        if let Some(Value::Tuple(h)) = o.fields.get(STATE_FIELDS.len()) {
            if let [Value::Int(serial), Value::Int(i)] = &h[..] {
                return Ok((*serial, *i as usize));
            }
        }
    }
    Err(misuse(format!(
        "{native} needs a state of a running loop, got {}",
        s.describe()
    )))
}

/// The loop with number `serial`, if it still runs.
fn running<'v>(vm: &'v mut Vm<'_>, serial: i64) -> Result<&'v mut Running, RuntimeError> {
    vm.loops
        .iter_mut()
        .find(|r| r.serial == serial)
        .ok_or_else(|| misuse("the loop of this state has ended: its `set` and `defer` go nowhere"))
}

/// `state::run(states, cond, body)`: `with a as x while c: body`.
pub fn run(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if !vm.loops.is_empty() {
        return Err(misuse(
            "a `with` inside a running loop: nested loops are not supported yet (phase 10.8)",
        ));
    }
    let Value::List(states) = &args[0] else {
        return Err(RuntimeError::internal("state::run without a list"));
    };
    let mut lp = Loop::new();
    let mut types = Vec::new();
    let mut sources = Vec::new();
    let now = vm.host().now();
    for s in states.iter() {
        let fields = state_fields("`with`", s)?;
        let (_, kind) = value_kind("`with`", &fields[0])?;
        let stack = match &fields[2] {
            Value::List(l) => l.to_vec(),
            _ => vec![fields[0].clone()],
        };
        let i = lp.open_stack(stack, kind.keep);
        let source = source_of(s).map(|source| match source {
            Source::Every { period, .. } => Source::Every {
                period,
                next: now + period,
            },
            keys => keys,
        });
        if source.is_some() {
            lp.make_source(i);
        }
        sources.push(source);
        types.push((states_type(vm, kind.states)?, kind.keep));
    }
    // Keys come in raw mode, while the loop runs.
    let keys = sources
        .iter()
        .any(|s| matches!(s, Some(Source::Keys { .. })));
    let raw = keys && !vm.host().is_raw();
    if raw {
        if let Err(e) = vm.host().enter_raw() {
            let msg = format!("no raw mode: {}", io_message(&e));
            return Ok(new_err(vm, Value::Str(msg.into())));
        }
    }
    vm.loop_serial += 1;
    let serial = vm.loop_serial;
    vm.loops.push(Running {
        serial,
        lp,
        types,
        sources,
        raw,
    });
    let mut d = VmLoop {
        at: vm.loops.len() - 1,
        vm,
        cond: args[1].clone(),
        body: args[2].clone(),
        failed: None,
    };
    let result = state_loop::run(&mut d);
    let failed = d.failed.take();
    vm.loops.pop();
    match failed {
        Some(e) => Ok(e),
        None => result,
    }
}

/// `state::changed(s, path)`: `on s.a.b` (10.5), `path` being field
/// indexes.
pub fn changed(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (serial, i) = handle("`on`", &args[0])?;
    let Value::List(path) = &args[1] else {
        return Err(RuntimeError::internal("state::changed without a list"));
    };
    let path: Vec<usize> = path
        .iter()
        .filter_map(|v| match v {
            Value::Int(n) => usize::try_from(*n).ok(),
            _ => None,
        })
        .collect();
    let lp = &running(vm, serial)?.lp;
    Ok(Value::Bool(lp.changed_path(i, &path)))
}

/// `state::queue(s, names, values, immediate)`: `s->set(…)` in a loop.
pub fn queue(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (serial, i) = handle("`set`", &args[0])?;
    let names = match &args[1] {
        Value::List(l) => Some(Rc::clone(l)),
        _ => None,
    };
    let change = Queued {
        names,
        values: args[2].clone(),
    };
    let r = running(vm, serial)?;
    if r.sources.get(i).is_some_and(Option::is_some) {
        return Err(misuse(
            "a source changes only by its host: `set` cannot change it",
        ));
    }
    let lp = &mut r.lp;
    if matches!(args[3], Value::Bool(true)) {
        lp.immediate_set(i, change)?;
    } else {
        lp.set(i, change)?;
    }
    Ok(Value::Unit)
}

/// `state::later(s, work, after, key, when)`: `defer(after=t, key=k) work`,
/// or `defer(when=t) work` for a task `t`.
pub fn later(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (serial, _) = handle("`defer`", &args[0])?;
    let when = args.pop().unwrap_or(Value::None);
    let ready = match &args[2] {
        _ if !matches!(when, Value::None) => Ready::Task(task_id(&when)?),
        Value::None => Ready::Now,
        Value::Int(n) => Ready::At(*n as f64),
        Value::Float(x) if x.is_finite() => Ready::At(*x),
        other => {
            return Err(RuntimeError::new(
                ErrorKind::NativeArgType,
                format!("`after` of `defer` needs seconds, got {}", other.describe()),
            ));
        }
    };
    let key = match args.pop() {
        Some(Value::None) | None => None,
        Some(k) => Some(k),
    };
    let work = args.swap_remove(1);
    running(vm, serial)?.lp.defer(work, ready, key)?;
    Ok(Value::Unit)
}

/// The number of the task `t` (a `task<T>` of `std/task.vl`).
fn task_id(t: &Value) -> Result<i64, RuntimeError> {
    if let Value::Obj(o) = t {
        let id = o.ty.fields.iter().position(|f| &**f == "id");
        if let (true, Some(Value::Int(id))) = (&*o.ty.name == "task", id.map(|i| &o.fields[i])) {
            return Ok(*id);
        }
    }
    Err(RuntimeError::native_arg(
        "`defer`",
        "a task (`task::spawn`) for `when`",
        t,
    ))
}

/// The driver of a loop in the VM: calls closures.
struct VmLoop<'a, 'h> {
    vm: &'a mut Vm<'h>,
    /// The index of the loop in `vm.loops`.
    at: usize,
    cond: Value,
    body: Value,
    /// The `err` that ended the loop.
    failed: Option<Value>,
}

impl VmLoop<'_, '_> {
    fn running(&mut self) -> &mut Running {
        &mut self.vm.loops[self.at]
    }

    /// The open state `i` as the code of the loop sees it, its value being
    /// `current`.
    fn record(&mut self, i: usize, current: Value) -> Value {
        let r = &self.vm.loops[self.at];
        let (ty, keep) = &r.types[i];
        let previous = match keep {
            0 => Value::None,
            _ => r.lp.previous(i).cloned().unwrap_or(Value::None),
        };
        let mut stack = r.lp.stack(i);
        stack[0] = current.clone();
        let handle = Value::Tuple(Rc::from([Value::Int(r.serial), Value::Int(i as i64)]));
        let fields = vec![current, previous, Value::List(Rc::new(stack)), handle];
        Value::Obj(Rc::new(Obj {
            ty: Rc::clone(ty),
            fields: fields.into_boxed_slice(),
        }))
    }

    /// Every open state, as it is in this frame.
    fn records(&mut self) -> Vec<Value> {
        (0..self.running().lp.len())
            .map(|i| {
                let v = self.running().lp.current(i).clone();
                self.record(i, v)
            })
            .collect()
    }

    /// Call `f`; an `err` it returns ends the loop.
    fn call(&mut self, f: Value, args: Vec<Value>) -> Result<Value, RuntimeError> {
        let v = self.vm.call_value(f, args)?;
        self.check(v)
    }

    /// `v`, or the end of the loop if it is an `err`.
    fn check(&mut self, v: Value) -> Result<Value, RuntimeError> {
        if matches!(v, Value::Err(_)) {
            self.failed = Some(v);
            return Err(RuntimeError::internal("the loop ended with an err"));
        }
        Ok(v)
    }

    /// No key comes any more: raw mode goes off at once, so that waiting
    /// for ticks and tasks does not see the end of input again.
    fn keys_ended(&mut self) {
        let r = self.running();
        let mut any = false;
        for s in &mut r.sources {
            if let Some(Source::Keys { ended }) = s {
                *ended = true;
                any = true;
            }
        }
        if any && std::mem::take(&mut r.raw) {
            let _ = self.vm.host().leave_raw();
        }
    }

    /// The first task an item waits for that has ended, with its result.
    fn ended_task(&mut self) -> Result<Option<(i64, Value)>, RuntimeError> {
        for id in self.running().lp.pending_tasks() {
            if task::finished(self.vm, id)? {
                return Ok(Some((id, task::wait(self.vm, id)?)));
            }
        }
        Ok(None)
    }

    /// A tick due at `now`, taken; else the time of the next tick.
    fn tick(&mut self, now: f64) -> Result<Pulse, Option<f64>> {
        let mut first: Option<f64> = None;
        for (i, s) in self.running().sources.iter_mut().enumerate() {
            if let Some(Source::Every { period, next }) = s {
                if *next <= now {
                    *next += *period;
                    return Ok(Pulse {
                        state: i,
                        key: None,
                    });
                }
                first = Some(first.map_or(*next, |t| t.min(*next)));
            }
        }
        Err(first)
    }
}

impl Driver for VmLoop<'_, '_> {
    type Work = Value;
    type Change = Queued;
    type Input = Pulse;

    fn lp(&mut self) -> &mut Loop<Value, Queued, Pulse> {
        &mut self.running().lp
    }

    fn cond(&mut self) -> Result<bool, RuntimeError> {
        if matches!(self.cond, Value::None) {
            return Ok(true);
        }
        let states = self.records();
        match self.call(self.cond.clone(), states)? {
            Value::Bool(b) => Ok(b),
            other => Err(RuntimeError::condition_not_bool(Some("while"), &other)),
        }
    }

    fn body(&mut self) -> Result<Value, RuntimeError> {
        let states = self.records();
        self.call(self.body.clone(), states)
    }

    fn work(&mut self, work: Value, result: Option<Value>) -> Result<(), RuntimeError> {
        let states = self.records();
        let f = self.call(work, states)?;
        // `defer(when=t) r => …`: the work is a function of the result.
        if let Some(r) = result {
            self.call(f, vec![r])?;
        }
        Ok(())
    }

    fn change(
        &mut self,
        state: usize,
        change: Queued,
        current: &Value,
    ) -> Result<Value, RuntimeError> {
        let s = self.record(state, current.clone());
        match &change.names {
            None => {
                let v = self.call(change.values, vec![s])?;
                let same =
                    matches!((&v, current), (Value::Obj(a), Value::Obj(b)) if a.ty.id == b.ty.id);
                if !same {
                    let name = match current {
                        Value::Obj(o) => o.ty.name.to_string(),
                        _ => String::new(),
                    };
                    return Err(RuntimeError::new(
                        ErrorKind::AnnotationMismatch,
                        format!("a state of {name} cannot hold {}", v.describe()),
                    ));
                }
                Ok(v)
            }
            Some(names) => {
                let Value::List(fs) = &change.values else {
                    return Err(RuntimeError::internal("state::queue without a list"));
                };
                let mut values = Vec::with_capacity(fs.len());
                for f in fs.iter() {
                    values.push(self.call(f.clone(), vec![s.clone()])?);
                }
                with_fields(self.vm, current, names, &values)
            }
        }
    }

    fn commit(&mut self, _: usize, value: Value, prev: &Value) -> Result<Value, RuntimeError> {
        match run_commit(self.vm, value, prev.clone())? {
            Ok(v) => Ok(v),
            Err(e) => self.check(e),
        }
    }

    fn input(&mut self, p: Pulse) -> Result<Option<(usize, Value)>, RuntimeError> {
        let Value::Obj(o) = self.running().lp.current(p.state).clone() else {
            return Err(RuntimeError::internal("a source that is no record"));
        };
        let mut fields = o.fields.to_vec();
        for (name, v) in o.ty.fields.iter().zip(fields.iter_mut()) {
            match (&**name, &p.key, &*v) {
                ("count", _, Value::Int(n)) => *v = Value::Int(n + 1),
                ("key", Some(k), _) => *v = Value::Str(k.as_str().into()),
                _ => {}
            }
        }
        let value = Value::Obj(Rc::new(Obj {
            ty: Rc::clone(&o.ty),
            fields: fields.into_boxed_slice(),
        }));
        Ok(Some((p.state, value)))
    }

    fn now(&mut self) -> f64 {
        self.vm.host().now()
    }

    /// Tasks first, then ticks that are due, then keys and the host's
    /// events until the time limit; a tick takes no key's place.
    fn wait(&mut self, timeout: Option<f64>) -> Result<Wake<Pulse>, RuntimeError> {
        let deadline = timeout.map(|t| self.vm.host().now() + t);
        let mut waited = false;
        loop {
            if let Some((id, result)) = self.ended_task()? {
                return Ok(Wake::Task(id, result));
            }
            let now = self.vm.host().now();
            let next_tick = match self.tick(now) {
                Ok(pulse) => return Ok(Wake::Input(pulse)),
                Err(next) => next,
            };
            if waited && deadline.is_some_and(|d| now >= d) {
                return Ok(Wake::Timeout);
            }
            waited = true;
            let until = match (deadline, next_tick) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let limit = until.map(|u| (u - now).max(0.0));
            let r = self.running();
            let keys = r
                .sources
                .iter()
                .position(|s| matches!(s, Some(Source::Keys { ended: false })));
            if keys.is_none() && r.lp.pending_tasks().is_empty() {
                match limit {
                    Some(l) if l > 0.0 => self.vm.host().sleep(l),
                    Some(_) => {}
                    None => return Ok(Wake::End),
                }
                continue;
            }
            match self.vm.host().next_event(limit) {
                Ok(Event::Key(key)) => {
                    if let Some(state) = keys {
                        let key = Some(key);
                        return Ok(Wake::Input(Pulse { state, key }));
                    }
                }
                Ok(Event::InputEnd | Event::End) => self.keys_ended(),
                Ok(Event::Timeout | Event::Resize(..) | Event::TaskDone(_)) => {}
                Err(e) => {
                    let msg = format!("cannot read a key: {}", io_message(&e));
                    let e = new_err(self.vm, Value::Str(msg.into()));
                    return self.check(e).map(|_| Wake::End);
                }
            }
        }
    }

    fn close(&mut self, state: usize) {
        let r = self.running();
        if matches!(r.sources[state], Some(Source::Keys { .. })) && std::mem::take(&mut r.raw) {
            let _ = self.vm.host().leave_raw();
        }
    }
}
