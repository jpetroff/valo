//! # Loops (`state_loop.rs`, S38 §3.4, phase 10.3)
//!
//! **What this file is:** the runtime of one `with` block: its open states,
//! its stack of deferred work, the changes queued in a frame, and the driver
//! that runs frame after frame until nothing can change any more.
//!
//! ```text
//! mount   open the states; every field counts as changed in frame 0
//! frame   1 STATE  `while` false → end; the states stay fixed for the frame
//!         2 BODY   run the body: `set` queues a change, `defer` an item
//!         3 STACK  run the items ready at its start, in order; what they
//!                  defer waits for the next frame
//!         4 APPLY  all queued changes (only the immediate ones if there are
//!                  any), `commit` per changed state, one input event; a state
//!                  that changed pushes its old value into its history
//!         5 WAKE   a change or ready work → next frame; else wait for the
//!                  next timer, task or input; nothing can come → end
//!         6 SETTLE more than `SETTLE` frames in a row without an outside
//!                  cause → R1002
//! ```
//!
//! The scheduling here knows nothing of the VM: it calls a [`Driver`] to run
//! the body, a deferred item, a queued change, the `commit` hook, and to wait
//! for the host. The VM's driver (10.4) runs closures; the tests below drive
//! it with plain Rust and check the invariants of S38 §3.10 over random
//! schedules.
//!
//! **Textbook chapter:** `docs/impl/15-state-loops.md` (§15.2 *Frames*).
//!
//! ## Where to change things
//!
//! | I want to…                         | Look at                  |
//! |------------------------------------|--------------------------|
//! | change what a frame does           | `run`, `frame`           |
//! | change what makes a state changed  | `diff`, `value::same`    |
//! | change when work is ready          | `Ready`, `Loop::ready`   |
//! | change what `immediate_set` drops  | `Loop::drop_ready`       |

use std::collections::VecDeque;
use std::mem;

use crate::error::{ErrorKind, RuntimeError};
use crate::value::{Value, same};

/// Frames in a row that may change states with no outside cause (input, a
/// timer, a task) before the loop stops with R1002.
pub const SETTLE: u32 = 100;

/// When an item of the stack can run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ready {
    /// At the end of the frame that deferred it (`defer e`); deferred while
    /// the stack runs: at the end of the next frame.
    Now,
    /// At the end of the first frame that starts at this time or later
    /// (`defer(after=t)`), in seconds of the host's clock.
    At(f64),
    /// When the task with this number finishes (`defer(when=t)`).
    Task(i64),
}

/// An item of the stack.
#[derive(Debug)]
struct Item<W> {
    ready: Ready,
    key: Option<Value>,
    work: W,
    /// The result of its task, once the task finished.
    result: Option<Value>,
    /// Ready items run by rank, then in `defer` order: a child loop's
    /// items (10.8) after its parent's.
    rank: u32,
}

impl<W> Item<W> {
    /// Whether it can run in a frame that starts at `now`.
    fn is_ready(&self, now: f64) -> bool {
        match self.ready {
            Ready::Now => true,
            Ready::At(due) => due <= now,
            Ready::Task(_) => self.result.is_some(),
        }
    }
}

/// An open state: a state bound by `with … as s`.
#[derive(Debug)]
pub struct Open {
    /// Its value now (`s.current`).
    value: Value,
    /// Older values, newest first, at most `keep` (`s.previous` is the first).
    history: VecDeque<Value>,
    keep: usize,
    /// Per field (one for a value that is no record): changed in the last
    /// apply, or all in frame 0.
    changed: Vec<bool>,
    /// Whether the host changes it (a source, 10.7): it keeps the loop
    /// awake while open.
    source: bool,
    /// Its value before its last change (`None` before the first): nested
    /// `on` paths compare with it.
    before: Option<Value>,
}

/// A change queued by `set` or `immediate_set`.
#[derive(Debug)]
struct Change<C> {
    state: usize,
    change: C,
}

/// The runtime of one loop. `W` is a deferred item, `C` a queued change, `I`
/// an input event, all run by the [`Driver`].
#[derive(Debug)]
pub struct Loop<W, C, I> {
    states: Vec<Open>,
    /// Deferred items not yet run, in `defer` order.
    stack: Vec<Item<W>>,
    changes: Vec<Change<C>>,
    immediate: Vec<Change<C>>,
    /// Input events not yet applied: one per frame.
    inputs: VecDeque<I>,
    /// `immediate_set` was called in this frame.
    cut: bool,
    /// The apply step is running: `set` and `defer` are errors there.
    applying: bool,
    /// The number of the current frame, from 0.
    frame: u64,
    /// When the current frame started.
    now: f64,
    /// Frames in a row without an outside cause.
    settle: u32,
    /// The host said no more input will come.
    ended: bool,
    /// States that were closed: their places are taken again (10.8).
    free: Vec<usize>,
}

/// What wakes a loop that waits.
#[derive(Debug)]
pub enum Wake<I> {
    /// An input event for a source.
    Input(I),
    /// Task `id` finished with this result.
    Task(i64, Value),
    /// The time limit passed.
    Timeout,
    /// No more input will come.
    End,
}

/// What a loop needs from the VM (or a test).
pub trait Driver {
    /// A deferred item.
    type Work;
    /// A queued change: evaluated when applied.
    type Change;
    /// An input event.
    type Input;

    /// The loop it drives.
    fn lp(&mut self) -> &mut Loop<Self::Work, Self::Change, Self::Input>;
    /// The `while` condition; `true` without one.
    fn cond(&mut self) -> Result<bool, RuntimeError>;
    /// Run the body once; its value.
    fn body(&mut self) -> Result<Value, RuntimeError>;
    /// Run a deferred item; `result` is that of its task (`when=`).
    fn work(&mut self, work: Self::Work, result: Option<Value>) -> Result<(), RuntimeError>;
    /// The value that `change` makes of `current`, the value of state `state`
    /// built so far in this apply.
    fn change(
        &mut self,
        state: usize,
        change: Self::Change,
        current: &Value,
    ) -> Result<Value, RuntimeError>;
    /// What the `commit` hook of state `state` makes of `value`, `prev` being
    /// the value now.
    fn commit(&mut self, state: usize, value: Value, prev: &Value) -> Result<Value, RuntimeError>;
    /// The state an input event changes, its new value, and per field
    /// whether the event changes it (a pulse, even to an equal value;
    /// `None`: every field).
    #[allow(clippy::type_complexity)]
    fn input(
        &mut self,
        input: Self::Input,
    ) -> Result<Option<(usize, Value, Option<Vec<bool>>)>, RuntimeError>;
    /// Seconds on the host's clock.
    fn now(&mut self) -> f64;
    /// Wait for something to happen, at most `timeout` seconds (`None`: no
    /// limit; `Some(0.0)`: only what is there already).
    fn wait(&mut self, timeout: Option<f64>) -> Result<Wake<Self::Input>, RuntimeError>;
    /// State `state` closes (in reverse order of opening, also on errors).
    fn close(&mut self, state: usize);
}

impl<W, C, I> Default for Loop<W, C, I> {
    fn default() -> Self {
        Loop {
            states: Vec::new(),
            stack: Vec::new(),
            changes: Vec::new(),
            immediate: Vec::new(),
            inputs: VecDeque::new(),
            cut: false,
            applying: false,
            frame: 0,
            now: 0.0,
            settle: 0,
            ended: false,
            free: Vec::new(),
        }
    }
}

/// Per field of `new`: whether it differs from that field of `old`. A
/// record of the same type compares field by field; anything else is one
/// field.
fn diff(old: &Value, new: &Value) -> Vec<bool> {
    match (old, new) {
        (Value::Obj(a), Value::Obj(b))
            if a.ty.id == b.ty.id && !a.fields.is_empty() && a.fields.len() == b.fields.len() =>
        {
            a.fields
                .iter()
                .zip(b.fields.iter())
                .map(|(x, y)| !same(x, y))
                .collect()
        }
        _ => vec![!same(old, new); fields(new)],
    }
}

/// The value at `path` (field indexes) inside `v`.
fn at<'v>(v: &'v Value, path: &[usize]) -> Option<&'v Value> {
    path.iter().try_fold(v, |v, &i| match v {
        Value::Obj(o) => o.fields.get(i),
        _ => None,
    })
}

/// The number of change flags of a value: its fields, or one.
fn fields(v: &Value) -> usize {
    match v {
        Value::Obj(o) if !o.fields.is_empty() => o.fields.len(),
        _ => 1,
    }
}

fn misuse(what: &str) -> RuntimeError {
    RuntimeError::new(
        ErrorKind::StateMisuse,
        format!("{what} while a loop applies its changes"),
    )
}

impl<W, C, I> Loop<W, C, I> {
    /// A loop with no states.
    pub fn new() -> Self {
        Loop::default()
    }

    /// Open a state with `value` that keeps `keep` older values; its number.
    /// Every field counts as changed in frame 0.
    pub fn open(&mut self, value: Value, keep: usize) -> usize {
        self.open_state(value, keep, false)
    }

    /// Open a state whose `stack` is `stack` (the value first, then older
    /// ones), keeping `keep` older values.
    pub fn open_stack(&mut self, stack: Vec<Value>, keep: usize) -> usize {
        let mut values = stack.into_iter();
        let value = values.next().unwrap_or(Value::None);
        let i = self.open_state(value, keep, false);
        self.states[i].history = values.take(keep).collect();
        i
    }

    /// Open a source: a state the host changes (10.7).
    pub fn open_source(&mut self, value: Value) -> usize {
        self.open_state(value, 0, true)
    }

    /// Make state `state` a source: the host changes it (10.7).
    pub fn make_source(&mut self, state: usize) {
        self.states[state].source = true;
    }

    /// Fields of state `state` that count as not changed in its first
    /// frame: the event fields of a source that no event changed yet (11.5).
    pub fn not_changed(&mut self, state: usize, fields: &[usize]) {
        for &f in fields {
            if let Some(c) = self.states[state].changed.get_mut(f) {
                *c = false;
            }
        }
    }

    fn open_state(&mut self, value: Value, keep: usize, source: bool) -> usize {
        let changed = vec![true; fields(&value)];
        let open = Open {
            value,
            history: VecDeque::new(),
            keep,
            changed,
            source,
            before: None,
        };
        if let Some(i) = self.free.pop() {
            self.states[i] = open;
            return i;
        }
        self.states.push(open);
        self.states.len() - 1
    }

    /// Close state `state` while the loop goes on (a child loop, 10.8): its
    /// queued changes go and its place is free for a state opened later.
    /// The driver drops the items and inputs that belong to it.
    pub fn close_state(&mut self, state: usize) {
        self.changes.retain(|c| c.state != state);
        self.immediate.retain(|c| c.state != state);
        self.states[state] = Open {
            value: Value::Unit,
            history: VecDeque::new(),
            keep: 0,
            changed: Vec::new(),
            source: false,
            before: None,
        };
        self.free.push(state);
    }

    /// Drop the items of the stack for which `gone` holds.
    pub fn drop_items(&mut self, gone: impl Fn(&W) -> bool) {
        self.stack.retain(|i| !gone(&i.work));
    }

    /// The changes queued for the end of the frame (`set` and
    /// `immediate_set`).
    pub fn queued(&self) -> usize {
        self.changes.len() + self.immediate.len()
    }

    /// The deferred items not yet run (timers and tasks included).
    pub fn deferred(&self) -> usize {
        self.stack.len()
    }

    /// The number of open states.
    pub fn len(&self) -> usize {
        self.states.len()
    }

    /// Whether it has no states.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    /// `s.current`: fixed for the whole frame.
    pub fn current(&self, state: usize) -> &Value {
        &self.states[state].value
    }

    /// `s.previous`: the value before the last change, if kept.
    pub fn previous(&self, state: usize) -> Option<&Value> {
        self.states[state].history.front()
    }

    /// `s.stack`: the value now, then older ones; at most `keep + 1`.
    pub fn stack(&self, state: usize) -> Vec<Value> {
        let s = &self.states[state];
        std::iter::once(&s.value)
            .chain(&s.history)
            .cloned()
            .collect()
    }

    /// Whether all of `fields` of `state` changed in the last apply (any field
    /// when `fields` is empty): the test of an `on` line (S38 §3.6).
    pub fn changed(&self, state: usize, fields: &[usize]) -> bool {
        let changed = &self.states[state].changed;
        if fields.is_empty() {
            changed.iter().any(|&c| c)
        } else {
            fields
                .iter()
                .all(|&f| changed.get(f).copied().unwrap_or(false))
        }
    }

    /// Whether the field at `path` (indexes of fields, outermost first) of
    /// `state` changed in the last apply: its outermost field changed, and
    /// the value at `path` differs from the one before (S38 §3.6). Any field
    /// for an empty path.
    pub fn changed_path(&self, state: usize, path: &[usize]) -> bool {
        let Some((&top, rest)) = path.split_first() else {
            return self.changed(state, &[]);
        };
        if !self.changed(state, &[top]) {
            return false;
        }
        let s = &self.states[state];
        match (&s.before, rest.is_empty()) {
            (Some(before), false) => match (at(&s.value, path), at(before, path)) {
                (Some(a), Some(b)) => !same(a, b),
                (a, b) => a.is_some() != b.is_some(),
            },
            // Frame 0, or the outermost field itself.
            _ => true,
        }
    }

    /// The number of the current frame (0 at mount).
    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// When the current frame started.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// Whether `immediate_set` was called in this frame.
    pub fn is_cut(&self) -> bool {
        self.cut
    }

    /// `s->set(…)` inside the loop: queue a change, applied at the end of the
    /// frame.
    pub fn set(&mut self, state: usize, change: C) -> Result<(), RuntimeError> {
        if self.applying {
            return Err(misuse("`set`"));
        }
        self.changes.push(Change { state, change });
        Ok(())
    }

    /// `s->immediate_set(…)`: queue a change that drops every `set` of this
    /// frame and the ready part of the stack (S38 §3.5).
    pub fn immediate_set(&mut self, state: usize, change: C) -> Result<(), RuntimeError> {
        if self.applying {
            return Err(misuse("`immediate_set`"));
        }
        self.immediate.push(Change { state, change });
        self.cut = true;
        Ok(())
    }

    /// `defer(after=…, key=…, when=…) work`. `after` counts from the start
    /// of the frame. An item with an equal key that has not run is replaced.
    pub fn defer(&mut self, work: W, ready: Ready, key: Option<Value>) -> Result<(), RuntimeError> {
        self.defer_ranked(work, ready, key, 0)
    }

    /// `defer` with a rank: ready items of lower rank run first.
    pub fn defer_ranked(
        &mut self,
        work: W,
        ready: Ready,
        key: Option<Value>,
        rank: u32,
    ) -> Result<(), RuntimeError> {
        if self.applying {
            return Err(misuse("`defer`"));
        }
        if let Some(k) = &key {
            self.stack
                .retain(|i| !i.key.as_ref().is_some_and(|other| same(k, other)));
        }
        let ready = match ready {
            Ready::At(after) => Ready::At(self.now + after.max(0.0)),
            r => r,
        };
        self.stack.push(Item {
            ready,
            key,
            work,
            result: None,
            rank,
        });
        Ok(())
    }

    /// Queue an input event: applied one per frame, never dropped.
    pub fn push_input(&mut self, input: I) {
        self.inputs.push_back(input);
    }

    /// Task `id` finished: the items waiting for it become ready. Whether
    /// any was waiting.
    pub fn task_done(&mut self, id: i64, result: &Value) -> bool {
        let mut any = false;
        for item in &mut self.stack {
            if item.ready == Ready::Task(id) && item.result.is_none() {
                item.result = Some(result.clone());
                any = true;
            }
        }
        any
    }

    /// The tasks that items wait for and that have not finished, each once,
    /// in `defer` order.
    pub fn pending_tasks(&self) -> Vec<i64> {
        let mut ids = Vec::new();
        for item in &self.stack {
            if let (Ready::Task(id), None) = (item.ready, &item.result) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        ids
    }

    /// Take the items ready at `now`, in `defer` order.
    fn take_ready(&mut self, now: f64) -> Vec<Item<W>> {
        let (mut ready, rest): (Vec<_>, Vec<_>) = mem::take(&mut self.stack)
            .into_iter()
            .partition(|i| i.is_ready(now));
        self.stack = rest;
        ready.sort_by_key(|i| i.rank);
        ready
    }

    /// After `immediate_set`: drop what is ready now, except results of
    /// tasks (outside work, like input, is never dropped).
    fn drop_ready(&mut self, now: f64) {
        self.stack
            .retain(|i| matches!(i.ready, Ready::Task(_)) || !i.is_ready(now));
    }

    /// Whether an item is ready at `now`.
    fn has_ready(&self, now: f64) -> bool {
        self.stack.iter().any(|i| i.is_ready(now))
    }

    /// Whether a timer is due or a task finished at `now`.
    fn has_outside_ready(&self, now: f64) -> bool {
        self.stack
            .iter()
            .any(|i| i.ready != Ready::Now && i.is_ready(now))
    }

    /// The time of the next timer.
    fn next_timer(&self) -> Option<f64> {
        self.stack
            .iter()
            .filter_map(|i| match i.ready {
                Ready::At(due) => Some(due),
                _ => None,
            })
            .reduce(f64::min)
    }

    /// Whether something outside may still wake the loop: a task it waits
    /// for, or an open source.
    fn waits_outside(&self) -> bool {
        let tasks = self
            .stack
            .iter()
            .any(|i| matches!(i.ready, Ready::Task(_)) && i.result.is_none());
        tasks || (!self.ended && self.states.iter().any(|s| s.source))
    }

    /// The names (numbers) of the states that changed in the last apply.
    fn changed_states(&self) -> Vec<usize> {
        (0..self.states.len())
            .filter(|&s| self.changed(s, &[]))
            .collect()
    }
}

/// Run a loop until it ends; its value is the body's value in the last
/// frame (`()` if the body never ran). The states close in reverse order,
/// also when an error ends the loop (S38 §3.7).
pub fn run<D: Driver>(d: &mut D) -> Result<Value, RuntimeError> {
    let result = frames(d);
    for s in (0..d.lp().states.len()).rev() {
        d.close(s);
    }
    result
}

/// The frames of `run`.
fn frames<D: Driver>(d: &mut D) -> Result<Value, RuntimeError> {
    let mut last = Value::Unit;
    // Mounting is the cause of frame 0.
    let mut caused = true;
    loop {
        let now = d.now();
        let lp = d.lp();
        lp.now = now;
        lp.cut = false;
        if caused {
            lp.settle = 0;
        } else {
            lp.settle += 1;
            if lp.settle > SETTLE {
                return Err(settle_error(lp));
            }
        }
        // 1 STATE
        if !d.cond()? {
            return Ok(last);
        }
        // 2 BODY
        last = d.body()?;
        // 3 STACK
        if !d.lp().cut {
            let ready = d.lp().take_ready(now);
            for item in ready {
                if d.lp().cut {
                    break;
                }
                d.work(item.work, item.result)?;
            }
        }
        if d.lp().cut {
            d.lp().drop_ready(now);
        }
        // 4 APPLY
        apply(d)?;
        let lp = d.lp();
        lp.frame += 1;
        // 5 WAKE
        caused = wake(d)?;
        let lp = d.lp();
        if !caused && lp.changed_states().is_empty() && !lp.has_ready(lp.now) {
            return Ok(last);
        }
    }
}

/// Whether the next frame has an outside cause; `false` also when nothing
/// can wake the loop any more (the caller then ends it, unless it changed).
fn wake<D: Driver>(d: &mut D) -> Result<bool, RuntimeError> {
    let lp = d.lp();
    let busy = !lp.changed_states().is_empty() || lp.has_ready(lp.now);
    if busy {
        // A due timer or a finished task is an outside cause.
        let outside = lp.has_outside_ready(lp.now);
        // Look at what came, without waiting: a busy loop still gets input.
        if lp.waits_outside() {
            return Ok(take(d, Some(0.0))? || outside);
        }
        return Ok(outside);
    }
    loop {
        let now = d.now();
        let lp = d.lp();
        lp.now = now;
        if lp.has_ready(now) {
            return Ok(true);
        }
        let timer = lp.next_timer();
        if timer.is_none() && !lp.waits_outside() {
            return Ok(false);
        }
        if take(d, timer.map(|t| (t - now).max(0.0)))? {
            return Ok(true);
        }
    }
}

/// Wait at most `timeout`; whether what came is a cause for a frame. Input
/// is applied at once: the frame that follows sees it.
fn take<D: Driver>(d: &mut D, timeout: Option<f64>) -> Result<bool, RuntimeError> {
    match d.wait(timeout)? {
        Wake::Input(i) => {
            d.lp().push_input(i);
            if d.lp().changed_states().is_empty() {
                apply_input(d)?;
            }
            Ok(true)
        }
        Wake::Task(id, result) => Ok(d.lp().task_done(id, &result)),
        Wake::Timeout => {
            let now = d.now();
            Ok(d.lp().has_ready(now))
        }
        Wake::End => {
            d.lp().ended = true;
            Ok(false)
        }
    }
}

/// Step 4: apply the queued changes of the frame (only the immediate ones
/// if any), run `commit` once per changed state, then one input event. All
/// or nothing: an error leaves every state as it was.
fn apply<D: Driver>(d: &mut D) -> Result<(), RuntimeError> {
    let lp = d.lp();
    let changes = if lp.immediate.is_empty() {
        mem::take(&mut lp.changes)
    } else {
        lp.changes.clear();
        mem::take(&mut lp.immediate)
    };
    lp.applying = true;
    let built = build(d, changes);
    d.lp().applying = false;
    let built = built?;
    let lp = d.lp();
    for s in &mut lp.states {
        s.changed.iter_mut().for_each(|c| *c = false);
    }
    for (i, new) in built.into_iter().enumerate() {
        if let Some(new) = new {
            store(&mut lp.states[i], new, None);
        }
    }
    apply_input(d)
}

/// The new value of each state that has changes, after `commit`.
fn build<D: Driver>(
    d: &mut D,
    changes: Vec<Change<D::Change>>,
) -> Result<Vec<Option<Value>>, RuntimeError> {
    let mut built: Vec<Option<Value>> = vec![None; d.lp().states.len()];
    for Change { state, change } in changes {
        let current = match &built[state] {
            Some(v) => v.clone(),
            None => d.lp().states[state].value.clone(),
        };
        built[state] = Some(d.change(state, change, &current)?);
    }
    for (state, new) in built.iter_mut().enumerate() {
        if let Some(v) = new.take() {
            let prev = d.lp().states[state].value.clone();
            *new = Some(d.commit(state, v, &prev)?);
        }
    }
    Ok(built)
}

/// Apply one queued input event, if any.
fn apply_input<D: Driver>(d: &mut D) -> Result<(), RuntimeError> {
    let Some(input) = d.lp().inputs.pop_front() else {
        return Ok(());
    };
    if let Some((state, value, pulsed)) = d.input(input)? {
        let lp = d.lp();
        let pulsed = pulsed.unwrap_or_else(|| vec![true; fields(&value)]);
        store(&mut lp.states[state], value, Some(pulsed));
    }
    Ok(())
}

/// Make `new` the value of `s`. A pulse (input) counts as a change of the
/// fields it names even if equal; otherwise only differing fields count,
/// and an equal value is no change and adds nothing to the history.
fn store(s: &mut Open, new: Value, pulse: Option<Vec<bool>>) {
    let changed = match pulse {
        Some(p) => p,
        None => diff(&s.value, &new),
    };
    if changed.iter().any(|&c| c) {
        let old = mem::replace(&mut s.value, new);
        s.before = Some(old.clone());
        if s.keep > 0 {
            s.history.push_front(old);
            s.history.truncate(s.keep);
        }
        if s.changed.len() != changed.len() {
            s.changed = vec![false; changed.len()];
        }
        for (flag, c) in s.changed.iter_mut().zip(changed) {
            *flag |= c;
        }
    }
}

fn settle_error<W, C, I>(lp: &Loop<W, C, I>) -> RuntimeError {
    let states = lp.changed_states();
    let what = if states.is_empty() {
        "deferred work kept the loop running".to_string()
    } else {
        let names: Vec<String> = states
            .iter()
            .map(|s| format!("{}", lp.states[*s].value))
            .collect();
        format!("states kept changing: {}", names.join(", "))
    };
    RuntimeError::new(
        ErrorKind::StateSettle,
        format!("a loop ran {SETTLE} frames in a row with no input, timer or task: {what}"),
    )
}

#[cfg(test)]
mod tests;
