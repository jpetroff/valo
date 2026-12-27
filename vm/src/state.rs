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
//! | `state::mount(body, key)`            | before the heads of a `with`    |
//! | `state::run(states, cond, body, key)`| `with a as x key=k while c: body`|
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
//! **Child loops** (10.8): a `with` reached while a body runs is one frame
//! of a child loop. `state::mount(body, key)` (called before the heads are
//! evaluated) finds it by its identity or asks for its heads; `state::run`
//! then opens it (if new) and runs its `while` and body inline. A `Running`
//! holds one `Loop` for a root and all its children (`Group`s), so they share
//! frames, the stack and the apply step; children not reached in a frame
//! close after the root's body (`VmLoop::sweep`).
//!
//! **Textbook chapter:** `docs/impl/15-state-loops.md`.

use std::rc::Rc;

use crate::builtins::{io_message, new_err};
use crate::capability::Cap;
use crate::chunk::{RecordType, STATE_FIELDS, StateType, TypeId};
use crate::error::{ErrorKind, RuntimeError};
use crate::event::Event;
use crate::host::Stream;
use crate::net::{NetEvent, NetOp, NetOut};
use crate::state_loop::{self, Driver, Loop, Ready, Wake};
use crate::task;
use crate::value::{Obj, Value, same};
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
    let desc = vm.types().get(id.0 as usize);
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
                    &what,
                    ty,
                    bad,
                    &path,
                    vm.types(),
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

/// The exit code after Ctrl+C in a loop with keys: that of a shell for a
/// program ended by SIGINT, `128 + 2`.
const INTERRUPTED: u8 = 130;

/// What makes a source change (10.7).
#[derive(Debug, Clone, PartialEq)]
enum Source {
    /// `tty::keys()`; `ended` once no key will come. Ctrl+C ends the
    /// program unless `ctrl_c`: then it is a key like any other.
    Keys { ctrl_c: bool, ended: bool },
    /// `time::every(period)`; the next tick is due at `next`.
    Every { period: f64, next: f64 },
    /// `http::listener()` (11.5): the events of server number `server`;
    /// `convert` makes the value of a field from an event's tuple; `ended`
    /// once no event will come.
    Net {
        server: i64,
        convert: Value,
        ended: bool,
    },
}

/// The source that the hidden fourth value of a state not yet opened marks
/// it as: `("keys", ctrl_c)`, `("every", seconds)` or `("net", server, convert)`.
/// The first tick of `every` is set when the loop opens.
fn source_of(s: &Value) -> Option<Source> {
    let Value::Obj(o) = s else { return None };
    let Some(Value::Tuple(mark)) = o.fields.get(STATE_FIELDS.len()) else {
        return None;
    };
    match &mark[..] {
        [Value::Str(k), Value::Bool(ctrl_c)] if &**k == "keys" => Some(Source::Keys {
            ctrl_c: *ctrl_c,
            ended: false,
        }),
        [Value::Str(k), Value::Float(period)] if &**k == "every" => Some(Source::Every {
            period: *period,
            next: *period,
        }),
        [Value::Str(k), Value::Int(server), convert] if &**k == "net" => Some(Source::Net {
            server: *server,
            convert: convert.clone(),
            ended: false,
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

/// `tty::keys_of(s, ctrl_c)`: `s` as the source of keys of a loop, or an err
/// if standard input is not a terminal. `ctrl_c`: Ctrl+C is a key, too, and
/// does not end the program.
pub fn keys_of(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if !vm.host().is_terminal(Stream::Input) {
        let msg = "no keys: standard input is not a terminal";
        return Ok(new_err(vm, Value::Str(msg.into())));
    }
    let Value::Bool(_) = args[1] else {
        return Err(RuntimeError::native_arg("tty::keys", "a bool", &args[1]));
    };
    let mark = vec![Value::Str("keys".into()), args[1].clone()];
    let s = marked("tty::keys", &args[0], mark)?;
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

/// `http::listener_of(s, server, convert)`: `s` as the source of the events
/// of server number `server` (11.5); `convert(tuple)` is the value of the
/// field an event changes.
pub fn listener_of(_vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let mark = vec![Value::Str("net".into()), args[1].clone(), args[2].clone()];
    marked("http::listener", &args[0], mark)
}

/// A loop that runs: a root loop and the child loops mounted in it
/// (10.8), with one `Loop` for all their states and one stack.
#[derive(Debug)]
pub struct Running {
    lp: Loop<Deferred, Queued, Pulse>,
    /// Per state of `lp`: what it is; `None` once closed.
    slots: Vec<Option<Slot>>,
    /// The root loop first, then child loops, each after its parent.
    groups: Vec<Group>,
    /// The loops whose body runs now, innermost last; `0` while a `while`
    /// condition of a child runs.
    bodies: Vec<i64>,
    /// What `state::mount` decided, for the `state::run` that follows.
    pending: Vec<Pending>,
    /// The loop switched raw mode on (for keys) and switches it off.
    raw: bool,
    /// The `err` that ended the loop.
    failed: Option<Value>,
}

/// An open state of a loop.
#[derive(Debug)]
struct Slot {
    /// `state<T>`.
    ty: Rc<RecordType>,
    keep: usize,
    /// What changes it, if it is a source.
    source: Option<Source>,
    /// A source that had its event in this round (`VmLoop::next_in_round`).
    served: bool,
    /// The loop (root or child) it belongs to: the first value of its
    /// handle.
    group: i64,
}

/// The root loop or a child loop (S38 §3.9).
#[derive(Debug)]
struct Group {
    /// Its number, unique in the program run.
    serial: i64,
    /// The loop whose body mounted it; `0` for the root.
    parent: i64,
    /// Identity: the `with` (its body's function), how many times the
    /// parent's body reached that `with` before in the frame, and `key=`.
    site: usize,
    occurrence: u32,
    key: Value,
    /// Its states, in the order of the header.
    states: Vec<usize>,
    /// 0 for the root: its deferred items run before those of children.
    depth: u32,
    /// Reached by its parent's body in this frame.
    reached: bool,
    /// Its `while` said no: closed, but kept while its parent reaches it.
    ended: bool,
    /// The value of its body in its last frame.
    last: Value,
    /// The `with`s its body reached in this frame, and how often.
    seen: Vec<(usize, u32)>,
}

/// What `state::mount` decided.
#[derive(Debug)]
enum Pending {
    /// The child loop runs already.
    Existing(i64),
    /// A child loop to mount with the heads that follow.
    New {
        parent: i64,
        site: usize,
        occurrence: u32,
        key: Value,
    },
}

/// A deferred item: the work and the loop whose states it gets.
#[derive(Debug)]
pub struct Deferred {
    f: Value,
    group: i64,
}

/// An input event: a key, a tick or a server's event for the source
/// `state`.
#[derive(Debug)]
pub struct Pulse {
    state: usize,
    /// The loop of the source: the event is dropped if it has closed.
    group: i64,
    what: What,
}

/// What came for a source.
#[derive(Debug)]
enum What {
    Tick,
    Key(String),
    Net(NetEvent),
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

/// The error that unwinds to the root loop after an `err` ended it; the
/// `err` is in `Running::failed`.
fn ended_with_err() -> RuntimeError {
    RuntimeError::internal("the loop ended with an err")
}

impl Running {
    fn new() -> Running {
        Running {
            lp: Loop::new(),
            slots: Vec::new(),
            groups: Vec::new(),
            bodies: Vec::new(),
            pending: Vec::new(),
            raw: false,
            failed: None,
        }
    }

    fn group(&self, serial: i64) -> Option<&Group> {
        self.groups.iter().find(|g| g.serial == serial)
    }

    fn group_mut(&mut self, serial: i64) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.serial == serial)
    }

    fn root(&self) -> i64 {
        self.groups[0].serial
    }

    /// Whether state `i` is open and belongs to loop `group`.
    fn holds(&self, i: usize, group: i64) -> bool {
        matches!(self.slots.get(i), Some(Some(s)) if s.group == group)
    }

    /// The open state `i` as the code of the loop sees it, its value being
    /// `current`.
    fn record(&self, i: usize, current: Value) -> Value {
        let Some(Some(slot)) = self.slots.get(i) else {
            return current;
        };
        let previous = match slot.keep {
            0 => Value::None,
            _ => self.lp.previous(i).cloned().unwrap_or(Value::None),
        };
        let mut stack = self.lp.stack(i);
        stack[0] = current.clone();
        let handle = Value::Tuple(Rc::from([Value::Int(slot.group), Value::Int(i as i64)]));
        let fields = vec![current, previous, Value::List(Rc::new(stack)), handle];
        Value::Obj(Rc::new(Obj {
            ty: Rc::clone(&slot.ty),
            fields: fields.into_boxed_slice(),
        }))
    }

    /// The states of loop `group`, as they are in this frame.
    fn records(&self, group: i64) -> Vec<Value> {
        let states = self
            .group(group)
            .map(|g| g.states.clone())
            .unwrap_or_default();
        states
            .into_iter()
            .map(|i| self.record(i, self.lp.current(i).clone()))
            .collect()
    }

    /// The open sources of servers that may still have events: state,
    /// loop, server number.
    fn servers(&self) -> Vec<(usize, i64, i64)> {
        let open = |(i, s): (usize, &Option<Slot>)| match s {
            Some(Slot {
                source:
                    Some(Source::Net {
                        server,
                        ended: false,
                        ..
                    }),
                group,
                ..
            }) => Some((i, *group, *server)),
            _ => None,
        };
        self.slots.iter().enumerate().filter_map(open).collect()
    }

    /// Whether keys may still come for an open state.
    fn awaits_keys(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| matches!(s.source, Some(Source::Keys { ended: false, .. })))
    }

    /// Whether an open state is a source of keys.
    fn has_keys(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| matches!(s.source, Some(Source::Keys { .. })))
    }
}

/// A running loop as a debugger shows it (`VmView::running_loop`): its
/// frame, each open state (named after its type; `child n ·` for those of
/// child loops), and counts of queued changes, deferred items and child
/// loops.
pub(crate) fn summary(r: &Running) -> Vec<(Rc<str>, Value)> {
    let mut out: Vec<(Rc<str>, Value)> = vec![("frame".into(), Value::Int(r.lp.frame() as i64))];
    for (n, g) in r.groups.iter().enumerate() {
        for &i in &g.states {
            let Some(Some(slot)) = r.slots.get(i) else {
                continue;
            };
            let ty = slot
                .ty
                .name
                .strip_prefix("state<")
                .and_then(|t| t.strip_suffix('>'));
            let ty = ty.unwrap_or(&slot.ty.name);
            let name = match n {
                0 => ty.to_string(),
                _ => format!("child {n} · {ty}"),
            };
            out.push((name.into(), r.record(i, r.lp.current(i).clone())));
        }
    }
    let count = |n: usize| Value::Int(n as i64);
    out.push(("queued changes".into(), count(r.lp.queued())));
    out.push(("deferred".into(), count(r.lp.deferred())));
    out.push((
        "child loops".into(),
        count(r.groups.len().saturating_sub(1)),
    ));
    out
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

/// The running loop that holds state `i` of loop `serial`.
fn running<'v>(vm: &'v mut Vm<'_>, serial: i64, i: usize) -> Result<&'v mut Running, RuntimeError> {
    vm.loops
        .iter_mut()
        .find(|r| r.holds(i, serial))
        .ok_or_else(|| misuse("the loop of this state has ended: its `set` and `defer` go nowhere"))
}

/// The innermost running loop (one that runs a body or deferred work).
fn current<'v>(vm: &'v mut Vm<'_>) -> Result<&'v mut Running, RuntimeError> {
    vm.loops
        .last_mut()
        .ok_or_else(|| RuntimeError::internal("no loop runs"))
}

/// End the running loop with the `err` `e`.
fn fail(vm: &mut Vm<'_>, e: Value) -> RuntimeError {
    if let Some(r) = vm.loops.last_mut() {
        r.failed = Some(e);
    }
    ended_with_err()
}

/// `v`, or the end of the running loop if it is an `err`.
fn check(vm: &mut Vm<'_>, v: Value) -> Result<Value, RuntimeError> {
    match v {
        Value::Err(_) => Err(fail(vm, v)),
        v => Ok(v),
    }
}

/// Open `heads` (plain states) as the states of loop `serial` in the
/// innermost running loop; their indexes, or the `err` of raw mode failing.
fn open_states(
    vm: &mut Vm<'_>,
    heads: &[Value],
    serial: i64,
) -> Result<Result<Vec<usize>, Value>, RuntimeError> {
    let now = vm.host().now();
    let mut opened = Vec::new();
    for s in heads {
        let fields = state_fields("`with`", s)?;
        let (_, kind) = value_kind("`with`", &fields[0])?;
        let stack = match &fields[2] {
            Value::List(l) => l.to_vec(),
            _ => vec![fields[0].clone()],
        };
        let source = source_of(s).map(|source| match source {
            Source::Every { period, .. } => Source::Every {
                period,
                next: now + period,
            },
            keys => keys,
        });
        opened.push((stack, kind.keep, source, states_type(vm, kind.states)?));
    }
    // Keys come in raw mode, while a loop with keys runs.
    let keys = opened
        .iter()
        .any(|(_, _, s, _)| matches!(s, Some(Source::Keys { .. })));
    let raw = keys && !vm.host().is_raw();
    if raw {
        if let Err(e) = vm.host().enter_raw() {
            let msg = format!("no raw mode: {}", io_message(&e));
            return Ok(Err(new_err(vm, Value::Str(msg.into()))));
        }
    }
    let r = current(vm)?;
    r.raw |= raw;
    let mut states = Vec::new();
    for (stack, keep, source, ty) in opened {
        let i = r.lp.open_stack(stack, keep);
        if source.is_some() {
            r.lp.make_source(i);
        }
        if matches!(source, Some(Source::Net { .. })) {
            // No event came yet: `on srv.request` waits for the first.
            let events: Vec<usize> = match r.lp.current(i) {
                Value::Obj(o) => (o.ty.fields.iter().enumerate())
                    .filter(|(_, name)| matches!(&***name, "request" | "message" | "closed"))
                    .map(|(f, _)| f)
                    .collect(),
                _ => Vec::new(),
            };
            r.lp.not_changed(i, &events);
        }
        let slot = Some(Slot {
            ty,
            keep,
            source,
            served: false,
            group: serial,
        });
        if i == r.slots.len() {
            r.slots.push(slot);
        } else {
            r.slots[i] = slot;
        }
        states.push(i);
    }
    Ok(Ok(states))
}

/// Close loop `serial` of the innermost running loop: its children first,
/// then its states in reverse; its deferred items go. With `keep`, it stays
/// (ended) while its parent reaches it.
fn close_group(vm: &mut Vm<'_>, serial: i64, keep: bool) {
    let Some(r) = vm.loops.last_mut() else {
        return;
    };
    let children: Vec<i64> = r
        .groups
        .iter()
        .filter(|g| g.parent == serial)
        .map(|g| g.serial)
        .collect();
    for c in children {
        close_group(vm, c, false);
    }
    let Some(r) = vm.loops.last_mut() else {
        return;
    };
    let states = match r.group_mut(serial) {
        Some(g) => std::mem::take(&mut g.states),
        None => return,
    };
    let mut keys = false;
    let mut servers = Vec::new();
    for &i in states.iter().rev() {
        if let Some(Some(slot)) = r.slots.get(i) {
            keys |= matches!(slot.source, Some(Source::Keys { .. }));
            if let Some(Source::Net { server, .. }) = slot.source {
                servers.push(server);
            }
        }
        r.lp.close_state(i);
        r.slots[i] = None;
    }
    r.lp.drop_items(|d| d.group == serial);
    match keep {
        true => {
            if let Some(g) = r.group_mut(serial) {
                g.ended = true;
            }
        }
        false => r.groups.retain(|g| g.serial != serial),
    }
    if keys && r.raw && !r.has_keys() {
        r.raw = false;
        let _ = vm.host().leave_raw();
    }
    for server in servers {
        let _ = vm.host().net(NetOp::Close(server));
    }
}

/// `state::mount(body, key)`: whether the heads of this `with` must be
/// evaluated. Outside of loops it is a root loop: yes. Reached while the
/// body of a loop runs, it is a child loop (S38 §3.9): no if it was reached
/// in the frame before: the same `with` with an equal `key`, or without a
/// key at the same place (the n-th time the parent's body reaches that
/// `with`). A new key at a place closes the child there first.
pub fn mount(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Some(r) = vm.loops.last_mut() else {
        return Ok(Value::Bool(true));
    };
    let parent = match r.bodies.last() {
        Some(&p) if p != 0 => p,
        _ => {
            return Err(misuse(
                "a `with` in deferred work, a change, `commit` or a `while` condition of a running loop: a child loop mounts only where a body runs",
            ));
        }
    };
    let site = match &args[0] {
        Value::Closure(c) => Rc::as_ptr(&c.proto) as usize,
        _ => 0,
    };
    let key = args[1].clone();
    let Some(p) = r.group_mut(parent) else {
        return Err(RuntimeError::internal("the loop of a body is gone"));
    };
    let occurrence = match p.seen.iter_mut().find(|(s, _)| *s == site) {
        Some((_, n)) => {
            *n += 1;
            *n - 1
        }
        None => {
            p.seen.push((site, 1));
            0
        }
    };
    // With a key, the child with that key, wherever it was reached before
    // (a list whose items move); without, the one reached at that place.
    let keyed = !matches!(key, Value::None);
    let found = r.groups.iter_mut().find(|g| {
        g.parent == parent
            && g.site == site
            && !g.reached
            && match keyed {
                true => same(&g.key, &key),
                false => g.occurrence == occurrence,
            }
    });
    if let Some(g) = found {
        g.reached = true;
        g.occurrence = occurrence;
        r.pending.push(Pending::Existing(g.serial));
        return Ok(Value::Bool(false));
    }
    // A new key at a place: the child there closes before the new one
    // mounts (`with net::listen(p) as l key=p`).
    let replaced = r
        .groups
        .iter()
        .find(|g| g.parent == parent && g.site == site && !g.reached && g.occurrence == occurrence)
        .map(|g| g.serial);
    if let Some(serial) = replaced {
        close_group(vm, serial, false);
    }
    current(vm)?.pending.push(Pending::New {
        parent,
        site,
        occurrence,
        key,
    });
    Ok(Value::Bool(true))
}

/// `state::run(states, cond, body, key)`: `with a as x key=k while c: body`.
/// Outside of loops a root loop, which runs until it ends; inside the body
/// of a loop one frame of a child loop (10.8).
pub fn run(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    if vm.loops.is_empty() {
        return run_root(vm, args);
    }
    let pending = current(vm)?
        .pending
        .pop()
        .ok_or_else(|| RuntimeError::internal("state::run without state::mount"))?;
    let serial = match pending {
        Pending::Existing(serial) => serial,
        Pending::New {
            parent,
            site,
            occurrence,
            key,
        } => {
            let Value::List(heads) = &args[0] else {
                return Err(RuntimeError::internal("state::run without heads"));
            };
            vm.loop_serial += 1;
            let serial = vm.loop_serial;
            let r = current(vm)?;
            let depth = r.group(parent).map_or(0, |g| g.depth + 1);
            r.groups.push(Group {
                serial,
                parent,
                site,
                occurrence,
                key,
                states: Vec::new(),
                depth,
                reached: true,
                ended: false,
                last: Value::Unit,
                seen: Vec::new(),
            });
            match open_states(vm, heads, serial)? {
                Ok(states) => {
                    if let Some(g) = current(vm)?.group_mut(serial) {
                        g.states = states;
                    }
                }
                Err(e) => return Err(fail(vm, e)),
            }
            serial
        }
    };
    child_frame(vm, serial, &args[1], &args[2])
}

/// One frame of child loop `serial`: its `while`, then its body; the value
/// of the body (of its last frame once it ended).
fn child_frame(
    vm: &mut Vm<'_>,
    serial: i64,
    cond: &Value,
    body: &Value,
) -> Result<Value, RuntimeError> {
    let r = current(vm)?;
    match r.group(serial) {
        Some(g) if g.ended => return Ok(g.last.clone()),
        Some(_) => {}
        None => return Err(RuntimeError::internal("a child loop is gone")),
    }
    let states = r.records(serial);
    if !matches!(cond, Value::None) {
        r.bodies.push(0);
        let c = vm.call_value(cond.clone(), states.clone());
        current(vm)?.bodies.pop();
        match check(vm, c?)? {
            Value::Bool(true) => {}
            Value::Bool(false) => {
                close_group(vm, serial, true);
                let r = current(vm)?;
                return Ok(r.group(serial).map_or(Value::Unit, |g| g.last.clone()));
            }
            other => return Err(RuntimeError::condition_not_bool(Some("while"), &other)),
        }
    }
    let r = current(vm)?;
    if let Some(g) = r.group_mut(serial) {
        g.seen.clear();
    }
    r.bodies.push(serial);
    let pending = r.pending.len();
    let v = vm.call_value(body.clone(), states);
    let r = current(vm)?;
    r.bodies.pop();
    r.pending.truncate(pending);
    let v = check(vm, v?)?;
    if let Some(g) = current(vm)?.group_mut(serial) {
        g.last = v.clone();
    }
    Ok(v)
}

/// A root loop: it runs until it ends.
fn run_root(vm: &mut Vm<'_>, args: Vec<Value>) -> Result<Value, RuntimeError> {
    let Value::List(heads) = &args[0] else {
        return Err(RuntimeError::internal("state::run without a list"));
    };
    vm.loop_serial += 1;
    let serial = vm.loop_serial;
    let mut r = Running::new();
    r.groups.push(Group {
        serial,
        parent: 0,
        site: 0,
        occurrence: 0,
        key: Value::None,
        states: Vec::new(),
        depth: 0,
        reached: true,
        ended: false,
        last: Value::Unit,
        seen: Vec::new(),
    });
    vm.loops.push(r);
    let states = match open_states(vm, heads, serial) {
        Ok(Ok(states)) => states,
        Ok(Err(e)) => {
            vm.loops.pop();
            return Ok(e);
        }
        Err(e) => {
            vm.loops.pop();
            return Err(e);
        }
    };
    let at = vm.loops.len() - 1;
    vm.loops[at].groups[0].states = states;
    let depth = vm.depth();
    let mut d = VmLoop {
        at: vm.loops.len() - 1,
        vm,
        cond: args[1].clone(),
        body: args[2].clone(),
        closed: false,
        keys_first: true,
        task_served: false,
    };
    let result = state_loop::run(&mut d);
    let failed = d.running().failed.take();
    vm.loops.pop();
    match failed {
        Some(e) => {
            // The err may have ended calls deep in the body (child loops).
            vm.back_to(depth);
            Ok(e)
        }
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
    let lp = &running(vm, serial, i)?.lp;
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
    let r = running(vm, serial, i)?;
    if matches!(&r.slots[i], Some(slot) if slot.source.is_some()) {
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
/// or `defer(when=t) work` for a task `t`. The work belongs to the loop of
/// `s`; a key is matched within that loop.
pub fn later(vm: &mut Vm<'_>, mut args: Vec<Value>) -> Result<Value, RuntimeError> {
    let (serial, i) = handle("`defer`", &args[0])?;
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
        Some(k) => Some(Value::Tuple(Rc::from([Value::Int(serial), k]))),
    };
    let f = args.swap_remove(1);
    let r = running(vm, serial, i)?;
    let rank = r.group(serial).map_or(0, |g| g.depth);
    let work = Deferred { f, group: serial };
    r.lp.defer_ranked(work, ready, key, rank)?;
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

/// The longest wait for keys, ticks or tasks before servers are looked at
/// again, when there is more to wait for than one server (seconds).
const NET_SLICE: f64 = 0.02;

/// The driver of a root loop in the VM: calls closures.
struct VmLoop<'a, 'h> {
    vm: &'a mut Vm<'h>,
    /// The index of the loop in `vm.loops`.
    at: usize,
    cond: Value,
    body: Value,
    /// The child loops were closed at the end.
    closed: bool,
    /// The next `wait` looks at the keyboard before anything else: the last
    /// one did not bring a key.
    keys_first: bool,
    /// A task had its turn in this round (`next_in_round`).
    task_served: bool,
}

impl VmLoop<'_, '_> {
    fn running(&mut self) -> &mut Running {
        &mut self.vm.loops[self.at]
    }

    /// Call `f`; an `err` it returns ends the loop.
    fn call(&mut self, f: Value, args: Vec<Value>) -> Result<Value, RuntimeError> {
        let v = self.vm.call_value(f, args)?;
        self.check(v)
    }

    /// `v`, or the end of the loop if it is an `err`.
    fn check(&mut self, v: Value) -> Result<Value, RuntimeError> {
        check(self.vm, v)
    }

    /// Close the child loops that the body did not reach in this frame.
    fn sweep(&mut self) {
        let gone: Vec<i64> = self
            .running()
            .groups
            .iter()
            .skip(1)
            .filter(|g| !g.reached)
            .map(|g| g.serial)
            .collect();
        for serial in gone {
            close_group(self.vm, serial, false);
        }
    }

    /// No key comes any more: raw mode goes off at once, so that waiting
    /// for ticks and tasks does not see the end of input again.
    fn keys_ended(&mut self) {
        let r = self.running();
        let mut any = false;
        for slot in r.slots.iter_mut().flatten() {
            if let Some(Source::Keys { ended, .. }) = &mut slot.source {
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

    /// The next event of server `server` (the source `state` of loop
    /// `group`) within `timeout` seconds. A server with no more events ends
    /// as a source; an error ends the loop with an `err`.
    fn net_event(
        &mut self,
        (state, group, server): (usize, i64, i64),
        timeout: Option<f64>,
    ) -> Result<Option<Pulse>, RuntimeError> {
        match self.vm.host().net(NetOp::Next { server, timeout }) {
            Ok(NetOut::Event(Some(e))) => Ok(Some(Pulse {
                state,
                group,
                what: What::Net(e),
            })),
            Ok(NetOut::Event(None)) => Ok(None),
            Ok(_) => {
                if let Some(Some(Slot {
                    source: Some(Source::Net { ended, .. }),
                    ..
                })) = self.running().slots.get_mut(state)
                {
                    *ended = true;
                }
                Ok(None)
            }
            Err(e) => {
                let msg = format!("cannot wait for a request: {}", io_message(&e));
                let e = new_err(self.vm, Value::Str(msg.into()));
                self.check(e).map(|_| None)
            }
        }
    }

    /// An event that is there already on one of the open servers that had
    /// none in this round.
    fn net_ready(&mut self) -> Result<Option<Pulse>, RuntimeError> {
        for server in self.running().servers() {
            if matches!(&self.running().slots[server.0], Some(s) if s.served) {
                continue;
            }
            if let Some(p) = self.net_event(server, Some(0.0))? {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    /// A tick due at `now`, taken, of a clock that had none in this round;
    /// else the time of the next tick of these clocks.
    fn tick(&mut self, now: f64) -> Result<Pulse, Option<f64>> {
        let mut first: Option<f64> = None;
        for (i, slot) in self.running().slots.iter_mut().enumerate() {
            let Some(slot) = slot else { continue };
            if slot.served {
                continue;
            }
            if let Some(Source::Every { period, next }) = &mut slot.source {
                if *next <= now {
                    *next += *period;
                    return Ok(Pulse {
                        state: i,
                        group: slot.group,
                        what: What::Tick,
                    });
                }
                first = Some(first.map_or(*next, |t| t.min(*next)));
            }
        }
        Err(first)
    }

    /// What is there at `now` besides keys: a task that ended, an event of a
    /// server, a tick; else the time of the next tick. In this order, but in
    /// rounds: when tasks, a server or a clock had their turn, they wait
    /// until all others with something there had theirs. When nothing is
    /// there, a new round starts.
    fn next_in_round(
        &mut self,
        now: f64,
    ) -> Result<Result<Wake<Pulse>, Option<f64>>, RuntimeError> {
        loop {
            if !self.task_served {
                if let Some((id, result)) = self.ended_task()? {
                    self.task_served = true;
                    return Ok(Ok(Wake::Task(id, result)));
                }
            }
            let next = match self.net_ready()? {
                Some(pulse) => Ok(pulse),
                None => self.tick(now),
            };
            let next = match next {
                Ok(pulse) => {
                    if let Some(slot) = &mut self.running().slots[pulse.state] {
                        slot.served = true;
                    }
                    return Ok(Ok(Wake::Input(pulse)));
                }
                Err(next) => next,
            };
            // The round is over; those that had their turn may have more.
            let mut again = std::mem::take(&mut self.task_served);
            for slot in self.running().slots.iter_mut().flatten() {
                again |= std::mem::take(&mut slot.served);
            }
            if !again {
                return Ok(Err(next));
            }
        }
    }
}

impl Driver for VmLoop<'_, '_> {
    type Work = Deferred;
    type Change = Queued;
    type Input = Pulse;

    fn lp(&mut self) -> &mut Loop<Deferred, Queued, Pulse> {
        &mut self.running().lp
    }

    fn cond(&mut self) -> Result<bool, RuntimeError> {
        if matches!(self.cond, Value::None) {
            return Ok(true);
        }
        let r = self.running();
        let states = r.records(r.root());
        match self.call(self.cond.clone(), states)? {
            Value::Bool(b) => Ok(b),
            other => Err(RuntimeError::condition_not_bool(Some("while"), &other)),
        }
    }

    /// The root's body, with the child loops it reaches; those it does not
    /// reach close (S38 §3.9).
    fn body(&mut self) -> Result<Value, RuntimeError> {
        let r = self.running();
        for g in r.groups.iter_mut().skip(1) {
            g.reached = false;
        }
        r.groups[0].seen.clear();
        let root = r.root();
        r.bodies.push(root);
        let states = r.records(root);
        let v = self.vm.call_value(self.body.clone(), states);
        let r = self.running();
        r.bodies.pop();
        r.pending.clear();
        let v = self.check(v?)?;
        self.sweep();
        Ok(v)
    }

    fn work(&mut self, work: Deferred, result: Option<Value>) -> Result<(), RuntimeError> {
        if self.running().group(work.group).is_none() {
            return Ok(());
        }
        let states = self.running().records(work.group);
        let f = self.call(work.f, states)?;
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
        let s = self.running().record(state, current.clone());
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

    /// A key or tick changes every field (`count`, `key`); a server's
    /// event changes `count` and the field of its kind (`request`,
    /// `message`, `closed`), which `convert` makes from the event (11.5).
    fn input(
        &mut self,
        p: Pulse,
    ) -> Result<Option<(usize, Value, Option<Vec<bool>>)>, RuntimeError> {
        let r = self.running();
        if !r.holds(p.state, p.group) {
            // Its source closed with its child loop.
            return Ok(None);
        }
        let Value::Obj(o) = r.lp.current(p.state).clone() else {
            return Err(RuntimeError::internal("a source that is no record"));
        };
        // A key or a tick is a change of every field.
        let all = !matches!(p.what, What::Net(_));
        let (field, value) = match p.what {
            What::Tick => (None, None),
            What::Key(k) => (Some("key"), Some(Value::Str(k.into()))),
            What::Net(e) => {
                let convert = match &r.slots[p.state] {
                    Some(Slot {
                        source: Some(Source::Net { convert, .. }),
                        ..
                    }) => convert.clone(),
                    _ => return Err(RuntimeError::internal("a net event for no server")),
                };
                let field = match e {
                    NetEvent::Request(_) => "request",
                    NetEvent::Message { .. } => "message",
                    NetEvent::Closed { .. } => "closed",
                };
                let v = self.call(convert, vec![crate::builtins::event_tuple(e)])?;
                (Some(field), Some(v))
            }
        };
        let mut fields = o.fields.to_vec();
        let mut pulsed = vec![all; fields.len()];
        for ((name, v), hit) in
            o.ty.fields
                .iter()
                .zip(fields.iter_mut())
                .zip(pulsed.iter_mut())
        {
            if &**name == "count" {
                if let Value::Int(n) = v {
                    *v = Value::Int(*n + 1);
                }
                *hit = true;
            } else if Some(&**name) == field {
                *v = value.clone().unwrap_or(Value::None);
                *hit = true;
            }
        }
        let value = Value::Obj(Rc::new(Obj {
            ty: Rc::clone(&o.ty),
            fields: fields.into_boxed_slice(),
        }));
        Ok(Some((p.state, value, Some(pulsed))))
    }

    fn now(&mut self) -> f64 {
        self.vm.host().now()
    }

    /// A key that is there, unless the last call brought one; then tasks,
    /// then servers' events that are there, then ticks that are due, each
    /// once per round (`next_in_round`); then keys and the host's events
    /// until the time limit. So nothing is held back, however fast ticks,
    /// requests, tasks or keys come: a key waits for one other event at
    /// most, the others for two rounds, with a key before each turn. A single
    /// server with nothing else to wait for is waited on; with more, the
    /// wait goes in slices of `NET_SLICE`.
    fn wait(&mut self, timeout: Option<f64>) -> Result<Wake<Pulse>, RuntimeError> {
        let deadline = timeout.map(|t| self.vm.host().now() + t);
        let mut waited = false;
        // While it is set, the loop only looks at the host, with no time
        // limit left, until that has neither a key nor another event.
        let mut keys_first =
            std::mem::replace(&mut self.keys_first, true) && self.running().awaits_keys();
        loop {
            let now = self.vm.host().now();
            let next_tick = if keys_first {
                Some(now)
            } else {
                match self.next_in_round(now)? {
                    Ok(wake) => return Ok(wake),
                    Err(next) => next,
                }
            };
            if waited && !keys_first && deadline.is_some_and(|d| now >= d) {
                return Ok(Wake::Timeout);
            }
            waited = true;
            let until = match (deadline, next_tick) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let mut limit = until.map(|u| (u - now).max(0.0));
            let r = self.running();
            let keys = r.slots.iter().enumerate().find_map(|(i, s)| {
                let slot = s.as_ref()?;
                match slot.source {
                    Some(Source::Keys {
                        ctrl_c,
                        ended: false,
                    }) => Some((i, slot.group, ctrl_c)),
                    _ => None,
                }
            });
            let tasks = !r.lp.pending_tasks().is_empty();
            let servers = r.servers();
            if let [server] = servers[..] {
                if keys.is_none() && !tasks {
                    match self.net_event(server, limit)? {
                        Some(pulse) => return Ok(Wake::Input(pulse)),
                        None => continue,
                    }
                }
            }
            if !servers.is_empty() {
                limit = Some(limit.map_or(NET_SLICE, |l| l.min(NET_SLICE)));
            }
            if limit.is_some_and(|l| l > 0.0) {
                self.vm.need(Cap::Time, "waiting in a `with` loop")?;
            }
            if keys.is_none() && !tasks {
                match limit {
                    Some(l) if l > 0.0 => self.vm.host().sleep(l),
                    Some(_) => {}
                    None => return Ok(Wake::End),
                }
                continue;
            }
            let event = self.vm.host().next_event(limit);
            keys_first &= matches!(event, Ok(Event::TaskDone(_) | Event::Resize(..)));
            match event {
                Ok(Event::Key(key)) => {
                    if let Some((state, group, ctrl_c)) = keys {
                        // Raw mode makes no signal of Ctrl+C: end the program
                        // here, as SIGINT would, but with the loop closed and
                        // the terminal restored.
                        if key == "ctrl-c" && !ctrl_c {
                            return Err(RuntimeError::exit(INTERRUPTED));
                        }
                        let what = What::Key(key);
                        self.keys_first = false;
                        return Ok(Wake::Input(Pulse { state, group, what }));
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

    /// The loop ends: its child loops close first (S38 §3.10, 6), then the
    /// root's states, in reverse.
    fn close(&mut self, state: usize) {
        if !std::mem::replace(&mut self.closed, true) {
            let r = self.running();
            let root = r.root();
            let children: Vec<i64> = r
                .groups
                .iter()
                .filter(|g| g.parent == root)
                .map(|g| g.serial)
                .collect();
            for c in children {
                close_group(self.vm, c, false);
            }
        }
        let r = self.running();
        let source = match r.slots.get(state) {
            Some(Some(slot)) => slot.source.clone(),
            _ => None,
        };
        match source {
            Some(Source::Keys { .. }) if std::mem::take(&mut r.raw) => {
                let _ = self.vm.host().leave_raw();
            }
            Some(Source::Net { server, .. }) => {
                let _ = self.vm.host().net(NetOp::Close(server));
            }
            _ => {}
        }
    }
}
