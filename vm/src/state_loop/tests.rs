//! Tests of the loop runtime (S38 §3.4, §3.10 invariants 1–5) with a driver
//! written in Rust: a body is a list of operations per frame, a deferred item
//! a list of operations, a change adds to or replaces an int, and the host is
//! a script of timed events on a virtual clock.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use proptest::prelude::*;

use super::*;
use crate::chunk::{RecordType, TypeId};
use crate::value::Obj;

/// What a body or a deferred item does.
#[derive(Debug, Clone)]
enum Op {
    /// `s->set(…)`.
    Set(usize, Ch),
    /// `s->immediate_set(…)`.
    Immediate(usize, Ch),
    /// `defer(…) ops`.
    Defer(Vec<Op>, Ready, Option<i64>),
    /// Note `s.current` (invariant 1).
    Read(usize),
    /// Fail (a fault, `?` on an err).
    Fail,
}

/// A queued change: evaluated when applied.
#[derive(Debug, Clone, Copy)]
enum Ch {
    /// `n = s.current.n + k`.
    Add(i64),
    /// `n = v`.
    Put(i64),
    /// An argument that fails when evaluated.
    Fail,
}

/// What the `commit` hook does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hook {
    Keep,
    /// At most this value.
    Clamp(i64),
    /// An err for values above this.
    Reject(i64),
}

/// An input event: one more on source `state`.
#[derive(Debug, Clone, Copy)]
struct Tick(usize);

#[derive(Default)]
struct Mock {
    lp: Loop<Vec<Op>, Ch, Tick>,
    /// The body of frame `i`; empty after the last.
    bodies: Vec<Vec<Op>>,
    /// `while frame < n`.
    until: Option<u64>,
    hook: Vec<Hook>,
    clock: f64,
    script: VecDeque<(f64, Wake<Tick>)>,
    /// (frame, state, value) of every `Read`.
    reads: Vec<(u64, usize, Value)>,
    /// Per body start: the frame, every state's value, whether each changed.
    starts: Vec<(u64, Vec<Value>, Vec<bool>)>,
    /// The clock at every body start.
    clocks: Vec<f64>,
    /// (frame, state) of every `commit`.
    commits: Vec<(u64, usize)>,
    /// Frames whose body ran, and the work run, in order.
    log: Vec<String>,
    closed: Vec<usize>,
    inputs: usize,
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Int(n) => *n,
        other => panic!("not an int: {other}"),
    }
}

fn fail() -> RuntimeError {
    RuntimeError::new(ErrorKind::AssertionFailed, "fails")
}

impl Mock {
    fn new(states: &[(i64, usize)]) -> Mock {
        let mut m = Mock::default();
        for &(v, keep) in states {
            m.lp.open(Value::Int(v), keep);
            m.hook.push(Hook::Keep);
        }
        m
    }

    fn ops(&mut self, ops: Vec<Op>) -> Result<(), RuntimeError> {
        let frame = self.lp.frame();
        for op in ops {
            match op {
                Op::Set(s, c) => self.lp.set(s, c)?,
                Op::Immediate(s, c) => self.lp.immediate_set(s, c)?,
                Op::Defer(work, ready, key) => self.lp.defer(work, ready, key.map(Value::Int))?,
                Op::Read(s) => {
                    let v = self.lp.current(s).clone();
                    self.reads.push((frame, s, v));
                }
                Op::Fail => return Err(fail()),
            }
        }
        Ok(())
    }

    fn value(&self, s: usize) -> i64 {
        int(self.lp.current(s))
    }
}

impl Driver for Mock {
    type Work = Vec<Op>;
    type Change = Ch;
    type Input = Tick;

    fn lp(&mut self) -> &mut Loop<Vec<Op>, Ch, Tick> {
        &mut self.lp
    }

    fn cond(&mut self) -> Result<bool, RuntimeError> {
        Ok(self.until.is_none_or(|n| self.lp.frame() < n))
    }

    fn body(&mut self) -> Result<Value, RuntimeError> {
        let frame = self.lp.frame();
        let values = (0..self.lp.len())
            .map(|s| self.lp.current(s).clone())
            .collect();
        let changed = (0..self.lp.len())
            .map(|s| self.lp.changed(s, &[]))
            .collect();
        self.starts.push((frame, values, changed));
        self.clocks.push(self.clock);
        self.log.push(format!("body {frame}"));
        let ops = self.bodies.get(frame as usize).cloned().unwrap_or_default();
        self.ops(ops)?;
        Ok(Value::Int(frame as i64))
    }

    fn work(&mut self, work: Vec<Op>, result: Option<Value>) -> Result<(), RuntimeError> {
        let frame = self.lp.frame();
        match result {
            Some(r) => self.log.push(format!("work {frame} {r}")),
            None => self.log.push(format!("work {frame}")),
        }
        self.ops(work)
    }

    fn change(&mut self, _: usize, change: Ch, current: &Value) -> Result<Value, RuntimeError> {
        match change {
            Ch::Add(k) => Ok(Value::Int(int(current) + k)),
            Ch::Put(v) => Ok(Value::Int(v)),
            Ch::Fail => Err(fail()),
        }
    }

    fn commit(&mut self, state: usize, value: Value, _: &Value) -> Result<Value, RuntimeError> {
        self.commits.push((self.lp.frame(), state));
        match self.hook.get(state).copied().unwrap_or(Hook::Keep) {
            Hook::Keep => Ok(value),
            Hook::Clamp(max) => Ok(Value::Int(int(&value).min(max))),
            Hook::Reject(max) if int(&value) > max => {
                Err(RuntimeError::new(ErrorKind::StateRejected, "too big"))
            }
            Hook::Reject(_) => Ok(value),
        }
    }

    fn input(
        &mut self,
        Tick(s): Tick,
    ) -> Result<Option<(usize, Value, Option<Vec<bool>>)>, RuntimeError> {
        self.inputs += 1;
        let v = self.lp.current(s).clone();
        Ok(Some((s, Value::Int(int(&v) + 1), None)))
    }

    fn now(&mut self) -> f64 {
        self.clock
    }

    fn wait(&mut self, timeout: Option<f64>) -> Result<Wake<Tick>, RuntimeError> {
        let next = self.script.front().map(|(t, _)| *t);
        match (next, timeout) {
            (Some(t), Some(limit)) if t > self.clock + limit => {
                self.clock += limit;
                Ok(Wake::Timeout)
            }
            (Some(t), _) => {
                self.clock = self.clock.max(t);
                Ok(self.script.pop_front().expect("an event").1)
            }
            (None, Some(limit)) => {
                self.clock += limit;
                Ok(Wake::Timeout)
            }
            (None, None) => Ok(Wake::End),
        }
    }

    fn close(&mut self, state: usize) {
        self.closed.push(state);
    }
}

use Ch::{Add, Put};
use Op::{Defer, Immediate, Read, Set};

#[test]
fn a_body_without_changes_runs_once() {
    let mut m = Mock::new(&[(0, 0)]);
    assert_eq!(int(&run(&mut m).unwrap()), 0);
    assert_eq!(m.log, ["body 0"]);
    assert_eq!(m.closed, [0]);
}

#[test]
fn changes_apply_at_the_end_of_the_frame_in_order() {
    let mut m = Mock::new(&[(0, 2)]);
    m.bodies = vec![vec![
        Set(0, Add(1)),
        Read(0),
        Set(0, Add(1)),
        Set(0, Put(10)),
        Set(0, Add(5)),
    ]];
    run(&mut m).unwrap();
    // Two `n + 1` add two: each sees the value built so far (S38 §3.2).
    assert_eq!(m.value(0), 15);
    assert_eq!(m.reads, [(0, 0, Value::Int(0))]);
    // Frame 1 sees the change; nothing changes after it.
    assert_eq!(m.log, ["body 0", "body 1"]);
    assert_eq!(m.lp.stack(0), [Value::Int(15), Value::Int(0)]);
}

#[test]
fn history_keeps_one_entry_per_frame_and_at_most_keep() {
    let mut m = Mock::new(&[(0, 2)]);
    m.bodies = (0..5)
        .map(|_| vec![Set(0, Add(1)), Set(0, Add(1))])
        .collect();
    run(&mut m).unwrap();
    assert_eq!(m.value(0), 10);
    assert_eq!(
        m.lp.stack(0),
        [Value::Int(10), Value::Int(8), Value::Int(6)]
    );
    assert_eq!(m.lp.previous(0), Some(&Value::Int(8)));
}

#[test]
fn a_change_back_is_no_change() {
    // A → B → A in one apply: not changed, no history, the loop ends.
    let mut m = Mock::new(&[(3, 1)]);
    m.bodies = vec![vec![Set(0, Put(4)), Set(0, Put(3))]];
    run(&mut m).unwrap();
    assert_eq!(m.log, ["body 0"]);
    assert_eq!(m.lp.previous(0), None);
}

#[test]
fn every_state_counts_as_changed_in_frame_0() {
    let mut m = Mock::new(&[(0, 0), (0, 0)]);
    m.bodies = vec![vec![Set(1, Add(1))]];
    run(&mut m).unwrap();
    assert_eq!(m.starts[0].2, [true, true]);
    assert_eq!(m.starts[1].2, [false, true]);
}

#[test]
fn fields_of_a_record_change_one_by_one() {
    let ty = Rc::new(RecordType {
        id: TypeId(7),
        name: "pos".into(),
        fields: vec!["x".into(), "y".into()],
        wraps: false,
        methods: Vec::new(),
        state: None,
    });
    let pos = |x, y| {
        Value::Obj(Rc::new(Obj {
            ty: Rc::clone(&ty),
            fields: vec![Value::Int(x), Value::Int(y)].into_boxed_slice(),
        }))
    };
    assert_eq!(diff(&pos(1, 2), &pos(1, 3)), [false, true]);
    assert_eq!(diff(&pos(1, 2), &pos(1, 2)), [false, false]);
    let mut s = Open {
        value: pos(1, 2),
        history: VecDeque::new(),
        keep: 1,
        changed: vec![false, false],
        source: false,
        before: None,
    };
    store(&mut s, pos(5, 2), None);
    assert_eq!(s.changed, [true, false]);
    let mut lp: Loop<(), (), ()> = Loop::new();
    let i = lp.open(pos(0, 0), 0);
    lp.states[i].changed = vec![true, false];
    assert!(lp.changed(i, &[0]) && !lp.changed(i, &[1]) && !lp.changed(i, &[0, 1]));
    assert!(lp.changed(i, &[]));
}

#[test]
fn nested_paths_compare_with_the_value_before() {
    let inner = Rc::new(RecordType {
        id: TypeId(8),
        name: "pt".into(),
        fields: vec!["x".into(), "y".into()],
        wraps: false,
        methods: Vec::new(),
        state: None,
    });
    let outer = Rc::new(RecordType {
        id: TypeId(9),
        name: "p".into(),
        fields: vec!["pos".into(), "hp".into()],
        wraps: false,
        methods: Vec::new(),
        state: None,
    });
    let v = |x, y, hp| {
        let pos = Value::Obj(Rc::new(Obj {
            ty: Rc::clone(&inner),
            fields: vec![Value::Int(x), Value::Int(y)].into_boxed_slice(),
        }));
        Value::Obj(Rc::new(Obj {
            ty: Rc::clone(&outer),
            fields: vec![pos, Value::Int(hp)].into_boxed_slice(),
        }))
    };
    let mut lp: Loop<(), (), ()> = Loop::new();
    let s = lp.open(v(0, 0, 3), 0);
    // Frame 0: everything.
    assert!(lp.changed_path(s, &[0, 0]) && lp.changed_path(s, &[1]));
    for st in &mut lp.states {
        st.changed.iter_mut().for_each(|c| *c = false);
    }
    store(&mut lp.states[s], v(0, 1, 3), None);
    assert!(lp.changed_path(s, &[0]) && lp.changed_path(s, &[0, 1]));
    assert!(!lp.changed_path(s, &[0, 0]) && !lp.changed_path(s, &[1]));
    assert!(lp.changed_path(s, &[]));
}

#[test]
fn deferred_work_runs_after_the_body_and_sees_the_frame_start() {
    let mut m = Mock::new(&[(0, 1)]);
    let later = vec![
        Read(0),
        Set(0, Add(1)),
        Defer(vec![Read(0)], Ready::Now, None),
    ];
    m.bodies = vec![vec![
        Defer(later, Ready::Now, None),
        Set(0, Add(10)),
        Read(0),
    ]];
    run(&mut m).unwrap();
    // The item deferred while the stack ran waits for the next frame.
    assert_eq!(m.log, ["body 0", "work 0", "body 1", "work 1"]);
    assert_eq!(
        m.reads,
        [
            (0, 0, Value::Int(0)),
            (0, 0, Value::Int(0)),
            (1, 0, Value::Int(11))
        ]
    );
    assert_eq!(m.value(0), 11);
}

#[test]
fn a_key_replaces_the_pending_item() {
    let mut m = Mock::new(&[(0, 0)]);
    m.bodies = vec![vec![
        Defer(vec![Set(0, Put(1))], Ready::At(0.5), Some(1)),
        Defer(vec![Set(0, Put(2))], Ready::At(0.5), Some(1)),
        Defer(vec![Set(0, Put(3))], Ready::Now, Some(2)),
    ]];
    run(&mut m).unwrap();
    // Key 2 ran in frame 0; key 1 once, the second one, at 0.5 s.
    assert_eq!(m.value(0), 2);
    assert_eq!(
        m.log,
        ["body 0", "work 0", "body 1", "body 2", "work 2", "body 3"]
    );
    assert_eq!(m.clock, 0.5);
}

#[test]
fn a_loop_sleeps_until_its_timer() {
    let mut m = Mock::new(&[(0, 0)]);
    m.bodies = vec![vec![Defer(vec![Set(0, Add(1))], Ready::At(2.0), None)]];
    run(&mut m).unwrap();
    assert_eq!(m.clock, 2.0);
    assert_eq!(m.value(0), 1);
    // Frame 1 runs the timer; frame 2 sees the change.
    assert_eq!(m.log, ["body 0", "body 1", "work 1", "body 2"]);
}

#[test]
fn a_task_result_wakes_the_loop() {
    let mut m = Mock::new(&[(0, 0)]);
    m.bodies = vec![vec![Defer(vec![Set(0, Put(7))], Ready::Task(4), None)]];
    m.script = VecDeque::from([
        (1.0, Wake::Task(3, Value::Int(0))),
        (2.0, Wake::Task(4, Value::Int(42))),
    ]);
    run(&mut m).unwrap();
    assert_eq!(m.value(0), 7);
    assert_eq!(m.log, ["body 0", "body 1", "work 1 42", "body 2"]);
}

#[test]
fn immediate_set_drops_sets_and_the_ready_stack() {
    let mut m = Mock::new(&[(0, 0), (0, 0)]);
    m.bodies = vec![vec![
        Set(0, Put(1)),
        Defer(vec![Set(1, Put(9))], Ready::Now, None),
        Defer(vec![Set(1, Put(8))], Ready::At(1.0), None),
        Immediate(1, Put(5)),
        Set(1, Put(6)),
        Immediate(1, Add(1)),
    ]];
    run(&mut m).unwrap();
    // Every `set` of the frame is dropped, the immediates apply in order,
    // the ready item is dropped, the timer survives.
    assert_eq!(m.value(0), 0);
    assert_eq!(m.value(1), 8);
    assert_eq!(m.log, ["body 0", "body 1", "body 2", "work 2", "body 3"]);
}

#[test]
fn immediate_set_in_deferred_work_cuts_the_rest_of_the_stack() {
    let mut m = Mock::new(&[(0, 0)]);
    m.bodies = vec![vec![
        Defer(vec![Set(0, Add(1))], Ready::Now, None),
        Defer(
            vec![Immediate(0, Put(100)), Set(0, Add(1))],
            Ready::Now,
            None,
        ),
        Defer(vec![Set(0, Add(1000))], Ready::Now, None),
    ]];
    run(&mut m).unwrap();
    assert_eq!(m.value(0), 100);
    assert_eq!(m.log, ["body 0", "work 0", "work 0", "body 1"]);
}

#[test]
fn commit_runs_once_per_changed_state_on_the_built_value() {
    let mut m = Mock::new(&[(0, 0), (0, 0)]);
    m.hook = vec![Hook::Clamp(5), Hook::Keep];
    m.bodies = vec![vec![Set(0, Add(4)), Set(0, Add(4))]];
    run(&mut m).unwrap();
    assert_eq!(m.value(0), 5);
    assert_eq!(m.commits, [(0, 0)]);
}

#[test]
fn an_error_applies_nothing_and_closes_in_reverse() {
    let mut m = Mock::new(&[(0, 0), (0, 0), (0, 0)]);
    m.hook = vec![Hook::Keep, Hook::Reject(3), Hook::Keep];
    m.bodies = vec![vec![Set(0, Put(1)), Set(1, Put(4))]];
    let e = run(&mut m).unwrap_err();
    assert_eq!(e.kind, ErrorKind::StateRejected);
    assert_eq!((m.value(0), m.value(1)), (0, 0));
    assert_eq!(m.closed, [2, 1, 0]);
    let mut m = Mock::new(&[(0, 0)]);
    m.bodies = vec![vec![Set(0, Put(1)), Set(0, Ch::Fail)]];
    assert!(run(&mut m).is_err());
    assert_eq!(m.value(0), 0);
}

#[test]
fn set_in_a_commit_hook_is_an_error() {
    let mut lp: Loop<(), (), ()> = Loop::new();
    lp.open(Value::Int(0), 0);
    lp.applying = true;
    assert_eq!(lp.set(0, ()).unwrap_err().kind, ErrorKind::StateMisuse);
    assert_eq!(
        lp.defer((), Ready::Now, None).unwrap_err().kind,
        ErrorKind::StateMisuse
    );
}

#[test]
fn while_ends_the_loop_with_the_last_body_value() {
    let mut m = Mock::new(&[(0, 0)]);
    m.until = Some(3);
    m.bodies = (0..10).map(|_| vec![Set(0, Add(1))]).collect();
    assert_eq!(int(&run(&mut m).unwrap()), 2);
    assert_eq!(m.value(0), 3);
}

#[test]
fn changes_without_cause_stop_after_the_settle_limit() {
    let mut m = Mock::new(&[(0, 0)]);
    m.bodies = (0..1000).map(|_| vec![Set(0, Add(1))]).collect();
    let e = run(&mut m).unwrap_err();
    assert_eq!(e.kind, ErrorKind::StateSettle);
    assert_eq!(m.starts.len(), SETTLE as usize + 1);
    assert_eq!(m.closed, [0]);
}

#[test]
fn inputs_apply_one_per_frame_and_none_is_lost() {
    let mut m = Mock::new(&[(0, 0)]);
    m.lp.open_source(Value::Int(0));
    // Three inputs at once, while the loop is busy for a few frames.
    m.bodies = (0..4).map(|_| vec![Set(0, Add(1))]).collect();
    m.script = VecDeque::from([
        (0.0, Wake::Input(Tick(1))),
        (0.0, Wake::Input(Tick(1))),
        (0.0, Wake::Input(Tick(1))),
    ]);
    run(&mut m).unwrap();
    assert_eq!(m.inputs, 3);
    assert_eq!(m.value(1), 3);
    // Each input is seen as a change by one frame of its own.
    let seen = m.starts.iter().skip(1).filter(|s| s.2[1]).count();
    assert_eq!(seen, 3);
}

#[test]
fn a_source_keeps_the_loop_open_until_input_ends() {
    let mut m = Mock::new(&[]);
    m.lp.open_source(Value::Int(0));
    m.script = VecDeque::from([(1.0, Wake::Input(Tick(0))), (5.0, Wake::Input(Tick(0)))]);
    run(&mut m).unwrap();
    assert_eq!(m.value(0), 2);
    assert_eq!(m.clock, 5.0);
    assert_eq!(m.log, ["body 0", "body 1", "body 2"]);
}

#[test]
fn same_is_total() {
    use crate::value::same;
    assert!(same(&Value::Float(f64::NAN), &Value::Float(f64::NAN)));
    assert!(!same(&Value::Float(0.0), &Value::Float(-0.0)));
    assert!(!same(&Value::Int(1), &Value::Float(1.0)));
    let l = Value::List(Rc::new(vec![Value::Int(1), Value::Str("a".into())]));
    assert!(same(&l, &l.clone()));
    assert!(same(
        &l,
        &Value::List(Rc::new(vec![Value::Int(1), Value::Str("a".into())]))
    ));
}

// Random schedules: invariants of S38 §3.10.

fn change() -> impl Strategy<Value = Ch> {
    prop_oneof![
        6 => (-3i64..4).prop_map(Add),
        6 => (0i64..4).prop_map(Put),
        1 => Just(Ch::Fail),
    ]
}

fn ready() -> impl Strategy<Value = Ready> {
    prop_oneof![
        3 => Just(Ready::Now),
        1 => (0u8..4).prop_map(|t| Ready::At(f64::from(t) * 0.25)),
    ]
}

fn leaf(states: usize) -> impl Strategy<Value = Op> {
    let s = 0..states;
    prop_oneof![
        8 => (s.clone(), change()).prop_map(|(s, c)| Set(s, c)),
        2 => (s.clone(), change()).prop_map(|(s, c)| Immediate(s, c)),
        4 => s.prop_map(Read),
        1 => Just(Op::Fail),
    ]
}

fn op(states: usize) -> impl Strategy<Value = Op> {
    let deferred = (
        prop::collection::vec(leaf(states), 0..3),
        ready(),
        prop::option::of(0i64..2),
    )
        .prop_map(|(ops, r, k)| Defer(ops, r, k));
    prop_oneof![3 => leaf(states), 1 => deferred]
}

#[derive(Debug, Clone)]
struct Schedule {
    keeps: Vec<usize>,
    bodies: Vec<Vec<Op>>,
    inputs: Vec<u8>,
    hook: Hook,
}

fn schedule() -> impl Strategy<Value = Schedule> {
    (1usize..4).prop_flat_map(|n| {
        (
            prop::collection::vec(0usize..3, n),
            prop::collection::vec(prop::collection::vec(op(n), 0..4), 0..6),
            prop::collection::vec(0u8..8, 0..4),
            prop_oneof![
                Just(Hook::Keep),
                (0i64..6).prop_map(Hook::Clamp),
                (2i64..8).prop_map(Hook::Reject)
            ],
        )
            .prop_map(|(keeps, bodies, inputs, hook)| Schedule {
                keeps,
                bodies,
                inputs,
                hook,
            })
    })
}

fn mock(s: &Schedule) -> Mock {
    let states: Vec<(i64, usize)> = s.keeps.iter().map(|&k| (0, k)).collect();
    let mut m = Mock::new(&states);
    m.hook = vec![s.hook; s.keeps.len()];
    m.bodies = s.bodies.clone();
    if !s.inputs.is_empty() {
        let src = m.lp.open_source(Value::Int(0));
        m.hook.push(Hook::Keep);
        m.script = s
            .inputs
            .iter()
            .map(|&t| (f64::from(t) * 0.25, Wake::Input(Tick(src))))
            .collect::<Vec<_>>()
            .into();
        m.script
            .make_contiguous()
            .sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    m
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// 1: within a frame every read of `s.current` gives the same value.
    #[test]
    fn reads_are_constant_within_a_frame(s in schedule()) {
        let mut m = mock(&s);
        let _ = run(&mut m);
        let mut seen: HashMap<(u64, usize), Value> = HashMap::new();
        for (f, st, v) in &m.reads {
            let first = seen.entry((*f, *st)).or_insert_with(|| v.clone());
            prop_assert!(same(first, v));
        }
        for (f, values, _) in &m.starts {
            for (st, v) in values.iter().enumerate() {
                if let Some(r) = seen.get(&(*f, st)) {
                    prop_assert!(same(r, v));
                }
            }
        }
    }

    /// 2: a state counts as changed in a frame iff it differs from its value
    /// in the frame before (sources: iff an input came).
    #[test]
    fn changed_iff_different_from_the_frame_before(s in schedule()) {
        let mut m = mock(&s);
        let _ = run(&mut m);
        let n = s.keeps.len();
        for w in m.starts.windows(2) {
            let ((_, before, _), (_, now, changed)) = (&w[0], &w[1]);
            for st in 0..n {
                prop_assert_eq!(changed[st], !same(&before[st], &now[st]));
            }
        }
        if let Some((_, _, changed)) = m.starts.first() {
            prop_assert!(changed.iter().all(|&c| c));
        }
    }

    /// 3: a frame applies all its changes or none; `commit` runs at most
    /// once per state per frame; history holds at most `keep` values.
    #[test]
    fn apply_is_all_or_nothing(s in schedule()) {
        let mut m = mock(&s);
        let result = run(&mut m);
        if result.is_err() {
            let (_, start, _) = m.starts.last().expect("a frame ran").clone();
            // The failing frame changed nothing (an input may have come
            // after it started only in a frame that applied).
            for (st, v) in start.iter().enumerate().take(s.keeps.len()) {
                prop_assert!(same(v, m.lp.current(st)));
            }
        }
        let mut commits = m.commits.clone();
        commits.sort_unstable();
        let before = commits.len();
        commits.dedup();
        prop_assert_eq!(before, commits.len());
        for (st, keep) in s.keeps.iter().enumerate() {
            prop_assert!(m.lp.stack(st).len() <= keep + 1);
        }
        prop_assert_eq!(m.closed.len(), m.lp.len());
    }

    /// 4: no input event is dropped or merged.
    #[test]
    fn no_input_is_lost(s in schedule()) {
        let mut m = mock(&s);
        if run(&mut m).is_ok() && !s.inputs.is_empty() {
            prop_assert_eq!(m.inputs, s.inputs.len());
            prop_assert_eq!(m.value(s.keeps.len()), s.inputs.len() as i64);
        }
    }

    /// 5: every frame has a cause; with nothing left that could cause one
    /// the loop ends: nothing is ready, no timer, no input left.
    #[test]
    fn a_loop_ends_when_nothing_can_happen(s in schedule()) {
        let mut m = mock(&s);
        if run(&mut m).is_ok() {
            prop_assert!(m.lp.stack.is_empty());
            prop_assert!(m.script.is_empty());
            prop_assert!(m.lp.changes.is_empty() && m.lp.immediate.is_empty());
            let frames = m.starts.len() as u64;
            prop_assert_eq!(frames, m.lp.frame());
            // A frame after the first saw a change, ran work, or came after
            // the clock moved (a timer, possibly dropped by `immediate_set`).
            let ran: Vec<u64> = m.log.iter().filter_map(|l| {
                l.strip_prefix("work ").map(|r| r.split(' ').next().unwrap().parse().unwrap())
            }).collect();
            for (i, (f, _, changed)) in m.starts.iter().enumerate().skip(1) {
                let moved = m.clocks[i] > m.clocks[i - 1];
                let cause = changed.iter().any(|&c| c) || ran.contains(f) || moved;
                prop_assert!(cause, "frame {} had no cause: {:?}", f, m.log);
            }
        }
    }
}

// ---- 10.8: child loops ----

/// Ready items run by rank (a parent's before its children's), and in
/// `defer` order within a rank.
#[test]
fn ranks_order_ready_items() {
    let mut lp: Loop<&str, Ch, Tick> = Loop::new();
    lp.open(Value::Int(0), 0);
    lp.defer_ranked("child 1", Ready::Now, None, 1).unwrap();
    lp.defer_ranked("root 1", Ready::Now, None, 0).unwrap();
    lp.defer_ranked("child 2", Ready::Now, None, 1).unwrap();
    lp.defer("root 2", Ready::Now, None).unwrap();
    let order: Vec<&str> = lp.take_ready(0.0).into_iter().map(|i| i.work).collect();
    assert_eq!(order, ["root 1", "root 2", "child 1", "child 2"]);
}

/// A closed state loses its queued changes and its place, which the next
/// state opened takes again, fresh; the driver drops its items.
#[test]
fn close_state_frees_its_place() {
    let mut lp: Loop<usize, Ch, Tick> = Loop::new();
    let root = lp.open(Value::Int(1), 1);
    let child = lp.open(Value::Int(2), 1);
    lp.set(root, Ch::Add(1)).unwrap();
    lp.set(child, Ch::Add(1)).unwrap();
    lp.immediate_set(child, Ch::Put(9)).unwrap();
    lp.defer(child, Ready::Now, None).unwrap();
    lp.defer(root, Ready::Now, None).unwrap();
    lp.close_state(child);
    lp.drop_items(|&owner| owner == child);
    assert!(lp.changes.iter().all(|c| c.state == root));
    assert!(lp.immediate.is_empty());
    assert!(!lp.changed(child, &[]));
    let items: Vec<usize> = lp.stack.iter().map(|i| i.work).collect();
    assert_eq!(items, [root]);
    let again = lp.open(Value::Int(7), 0);
    assert_eq!(again, child);
    assert_eq!(int(lp.current(again)), 7);
    assert!(lp.previous(again).is_none());
    assert!(lp.changed(again, &[]));
    assert_eq!(lp.open(Value::Int(8), 0), 2);
}
