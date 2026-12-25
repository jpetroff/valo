//! # Tasks (`task.rs`, S37, 9.2)
//! **What this file is:** the runtime of `import task`. A task runs a valo
//! function on a worker thread, in a VM of its own, beside the rest of the
//! program. Values cannot move between threads (`Value` holds `Rc`), so the
//! function, its captures and the program's globals are copied
//! (`portable.rs`); the result is copied back.
//!
//! ```text
//!   main VM ──spawn──► Runtime (Arc, one per run) ──Job──► worker thread
//!      ▲                 tasks: id → running | value | fault      │ own Program (from bytes)
//!      └────wait─────────  globals: write-once slots  ◄──────────┘ own Vm per job
//! ```
//! - **Program:** turned into `postcard` bytes at the first spawn; each
//!   worker thread reads them once and keeps its copy for every job it runs.
//! - **Globals** are set once each (top-level `let`/`fn`), so the runtime
//!   keeps an append-only table of copies; a worker copies a slot the first
//!   time it sees it.
//! - **Pool:** a finished worker waits `IDLE` for another job, then ends. A
//!   spawn reuses a waiting worker or starts a thread. There is no upper
//!   bound, so a task that waits for another never blocks the pool
//!   (`task::map(…, limit=n)` bounds the work in valo).
//! - **End:** the run waits for every task (`Vm::run` → `join`). A fault in
//!   a task is raised again at its `wait`; one nobody waited for, or an
//!   `err` result nobody looked at, becomes the program's error.
//!
//! ## Where to change things
//! | I want to…                               | Look at                    |
//! |------------------------------------------|----------------------------|
//! | change what a spawn copies               | `spawn`, `Local::ship`      |
//! | change how a worker runs a job           | `worker`, `run_job`         |
//! | change how long idle workers stay        | `IDLE`                      |
//! | change what happens to unwaited faults   | `join`                      |

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use crate::chunk::{GlobalKind, Program};
use crate::error::{ErrorKind, RuntimeError, TraceEntry};
use crate::event::Notifier;
use crate::host::Host;
use crate::portable::{
    Portable, PortableError, Protos, Thaw, Unknown, program_bytes, program_from, to_portable,
};
use crate::value::Value;
use crate::vm::{Options, Vm};

/// Stack of a worker thread. Smaller than `VM_STACK_BYTES`: there may be
/// many workers, and 16 MiB still fit the 200 nested callbacks of
/// `MAX_REENTRY`.
pub const WORKER_STACK_BYTES: usize = 16 << 20;

/// How long a worker without a job waits for one before it ends.
const IDLE: Duration = Duration::from_secs(5);

/// The state of one task.
enum State {
    Running,
    Value(Portable),
    Fault(PortableError),
}

/// One task in the table.
struct Slot {
    state: State,
    /// Someone waited for it (then its fault or `err` was seen).
    waited: bool,
}

/// The table of tasks.
#[derive(Default)]
struct Tasks {
    /// The number of the next task.
    next: i64,
    slots: HashMap<i64, Slot>,
    /// Tasks not yet ended.
    running: usize,
}

/// A job for a worker: run `f()` as task `id`.
struct Job {
    id: i64,
    f: Portable,
    host: Box<dyn Host + Send>,
}

/// What all VMs of one run share.
pub struct Runtime {
    /// The program, for workers (`portable::program_bytes`).
    program: Vec<u8>,
    options: Options,
    tasks: Mutex<Tasks>,
    /// Signalled whenever a task ends.
    ended: Condvar,
    /// Copies of the globals set so far, by slot.
    globals: Mutex<Vec<Option<Arc<Portable>>>>,
    /// Workers waiting for a job.
    idle: Mutex<Vec<(u64, mpsc::Sender<Job>)>>,
    /// Told when a task starts and ends, so that a host waiting for events
    /// wakes up (`Host::next_event`, 10.1).
    notifier: Option<Notifier>,
    /// Numbers for workers.
    workers: AtomicU64,
}

/// A lock that a thread which panicked while holding it left usable.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A VM's part of the tasks: the shared runtime and how this thread
/// numbers its functions.
pub struct Local {
    rt: Arc<Runtime>,
    protos: Rc<Protos>,
    /// Global slots already in `Runtime::globals`.
    shipped: Vec<bool>,
}

impl Local {
    /// The first spawn of a run: number the program and turn it into bytes.
    pub fn new(program: &Program, options: Options, notifier: Option<Notifier>) -> Local {
        let rt = Runtime {
            program: program_bytes(program),
            options,
            tasks: Mutex::new(Tasks::default()),
            ended: Condvar::new(),
            globals: Mutex::new(vec![None; program.globals.len()]),
            idle: Mutex::new(Vec::new()),
            workers: AtomicU64::new(0),
            notifier,
        };
        Local {
            rt: Arc::new(rt),
            protos: Rc::new(Protos::new(program)),
            shipped: vec![false; program.globals.len()],
        }
    }

    /// Copy the globals set since the last spawn into the runtime.
    fn ship(&mut self, globals: &[Option<Value>]) -> Result<(), RuntimeError> {
        let mut new = Vec::new();
        for (i, g) in globals.iter().enumerate() {
            if let (Some(v), Some(false)) = (g, self.shipped.get(i)) {
                if !matches!(v, Value::Native(_)) {
                    new.push((i, to_portable(v, &self.protos).map_err(internal)?));
                }
                self.shipped[i] = true;
            }
        }
        if !new.is_empty() {
            let mut table = lock(&self.rt.globals);
            for (i, p) in new {
                table[i] = Some(Arc::new(p));
            }
        }
        Ok(())
    }
}

/// A copy that failed: a function outside the program (a VM bug).
fn internal(_: Unknown) -> RuntimeError {
    RuntimeError::new(
        ErrorKind::Internal,
        "a value could not be copied into a task",
    )
}

/// Why a task could not start (R0501: the host or the system refused).
fn cannot_start(why: &str) -> RuntimeError {
    RuntimeError::new(ErrorKind::HostIo, format!("cannot start a task: {why}"))
}

/// `task::start(f)`: run `f()` in a new task; its number.
pub fn spawn(vm: &mut Vm<'_>, f: Value) -> Result<i64, RuntimeError> {
    if !cfg!(feature = "task") {
        return Err(cannot_start("this build has no tasks"));
    }
    if vm.tasks.is_none() {
        let notifier = vm.host().notifier();
        let Some(program) = vm.program.as_ref() else {
            return Err(cannot_start("this run has no program to copy"));
        };
        vm.tasks = Some(Box::new(Local::new(program, vm.options, notifier)));
    }
    let host = vm
        .host()
        .share()
        .ok_or_else(|| cannot_start("this host cannot share its output with another thread"))?;
    let local = vm.tasks.as_mut().expect("set above");
    local.ship(&vm.globals)?;
    let f = to_portable(&f, &local.protos).map_err(internal)?;
    let rt = Arc::clone(&local.rt);
    let id = {
        let mut tasks = lock(&rt.tasks);
        let id = tasks.next;
        tasks.next += 1;
        tasks.running += 1;
        let slot = Slot {
            state: State::Running,
            waited: false,
        };
        tasks.slots.insert(id, slot);
        id
    };
    if let Some(n) = &rt.notifier {
        n.started();
    }
    if let Err(e) = dispatch(&rt, Job { id, f, host }) {
        let fault = PortableError::new(&e);
        finish(&rt, id, State::Fault(fault));
        return Err(e);
    }
    Ok(id)
}

/// Give `job` to a waiting worker, or start one.
fn dispatch(rt: &Arc<Runtime>, mut job: Job) -> Result<(), RuntimeError> {
    loop {
        let Some((_, tx)) = lock(&rt.idle).pop() else {
            break;
        };
        // A worker leaves the list before it stops listening, so this only
        // fails if it ended some other way.
        match tx.send(job) {
            Ok(()) => return Ok(()),
            Err(mpsc::SendError(back)) => job = back,
        }
    }
    let worker_rt = Arc::clone(rt);
    let n = rt.workers.fetch_add(1, Ordering::Relaxed);
    std::thread::Builder::new()
        .name(format!("valo-task-{n}"))
        .stack_size(WORKER_STACK_BYTES)
        .spawn(move || worker(worker_rt, n, job))
        .map(|_| ())
        .map_err(|e| cannot_start(&e.to_string()))
}

/// Record how task `id` ended.
fn finish(rt: &Runtime, id: i64, state: State) {
    let mut tasks = lock(&rt.tasks);
    if let Some(slot) = tasks.slots.get_mut(&id) {
        slot.state = state;
    }
    tasks.running = tasks.running.saturating_sub(1);
    drop(tasks);
    rt.ended.notify_all();
    if let Some(n) = &rt.notifier {
        n.done(id);
    }
}

/// A worker thread: its own copy of the program, then jobs until idle.
fn worker(rt: Arc<Runtime>, n: u64, first: Job) {
    let Some(program) = program_from(&rt.program) else {
        let e = RuntimeError::new(ErrorKind::Internal, "a task could not read the program");
        finish(&rt, first.id, State::Fault(PortableError::new(&e)));
        return;
    };
    let mut w = Worker {
        protos: Rc::new(Protos::new(&program)),
        globals: program
            .globals
            .iter()
            .map(|g| match g.kind {
                GlobalKind::Native(id) => Some(Value::Native(id)),
                GlobalKind::User | GlobalKind::Host(_) => None,
            })
            .collect(),
        thawed: vec![false; program.globals.len()],
        regexes: HashMap::new(),
        program: Rc::new(program),
    };
    let mut job = first;
    loop {
        let id = job.id;
        let state = w.run(&rt, job);
        finish(&rt, id, state);
        match idle_wait(&rt, n) {
            Some(next) => job = next,
            None => return,
        }
    }
}

/// Wait for another job; `None` after `IDLE`.
fn idle_wait(rt: &Runtime, n: u64) -> Option<Job> {
    let (tx, rx) = mpsc::channel();
    lock(&rt.idle).push((n, tx));
    match rx.recv_timeout(IDLE) {
        Ok(job) => Some(job),
        Err(_) => {
            let mut idle = lock(&rt.idle);
            match idle.iter().position(|(w, _)| *w == n) {
                Some(i) => {
                    idle.remove(i);
                    None
                }
                // Someone took this worker just now: its job is on the way.
                None => {
                    drop(idle);
                    rx.recv().ok()
                }
            }
        }
    }
}

/// What a worker thread keeps between jobs.
struct Worker {
    program: Rc<Program>,
    protos: Rc<Protos>,
    globals: Vec<Option<Value>>,
    thawed: Vec<bool>,
    regexes: HashMap<String, Rc<crate::text::Re>>,
}

impl Worker {
    /// Run one job; how the task ended.
    fn run(&mut self, rt: &Arc<Runtime>, job: Job) -> State {
        match self.run_job(rt, job) {
            Ok(Ok(v)) => State::Value(v),
            Ok(Err(e)) => State::Fault(PortableError::new(&e)),
            Err(u) => State::Fault(PortableError::new(&internal(u))),
        }
    }

    fn run_job(
        &mut self,
        rt: &Arc<Runtime>,
        job: Job,
    ) -> Result<Result<Portable, RuntimeError>, Unknown> {
        // Globals set since the last job.
        let fresh: Vec<(usize, Arc<Portable>)> = {
            let table = lock(&rt.globals);
            let pending = table.iter().enumerate();
            let pending = pending.filter(|(i, g)| g.is_some() && !self.thawed[*i]);
            pending
                .map(|(i, g)| (i, Arc::clone(g.as_ref().expect("filtered"))))
                .collect()
        };
        let mut thaw = Thaw {
            protos: &self.protos,
            types: &self.program.types,
            regexes: &mut self.regexes,
        };
        for (i, p) in fresh {
            self.globals[i] = Some(thaw.value((*p).clone())?);
            self.thawed[i] = true;
        }
        let f = thaw.value(job.f)?;
        let mut host = job.host;
        let local = Local {
            rt: Arc::clone(rt),
            protos: Rc::clone(&self.protos),
            shipped: self.thawed.clone(),
        };
        let mut vm = Vm::new(&mut *host, rt.options);
        vm.prepare(&self.program);
        vm.globals = self.globals.clone();
        vm.tasks = Some(Box::new(local));
        let result = vm.run_task(f);
        drop(vm);
        let _ = host.flush();
        Ok(match result {
            Ok(v) => Ok(to_portable(&v, &self.protos)?),
            Err(e) => Err(e),
        })
    }
}

/// Look up task `id`.
fn no_task(id: i64) -> RuntimeError {
    RuntimeError::new(ErrorKind::IndexOutOfRange, format!("there is no task {id}"))
}

/// The runtime of `vm`, if it ever started a task (or is a task).
fn runtime(vm: &Vm<'_>) -> Option<(Arc<Runtime>, Rc<Protos>)> {
    // Lets the compiler drop what follows in a build without tasks (12.8).
    if !cfg!(feature = "task") {
        return None;
    }
    let local = vm.tasks.as_ref()?;
    Some((Arc::clone(&local.rt), Rc::clone(&local.protos)))
}

/// A thawed copy for `vm`.
fn thaw_in(vm: &mut Vm<'_>, protos: &Protos, p: Portable) -> Result<Value, RuntimeError> {
    let mut regexes = HashMap::new();
    let mut thaw = Thaw {
        protos,
        types: vm.types(),
        regexes: &mut regexes,
    };
    thaw.value(p).map_err(internal)
}

/// A task's fault, raised again where it is waited for: the task's frames,
/// then a `<task>` line, then (added by the VM) the waiting frames.
fn raised(fault: &PortableError) -> RuntimeError {
    let mut e = fault.error();
    e.trace.push(TraceEntry {
        fn_name: "<task>".into(),
        span: Default::default(),
        tail_calls: 0,
        native: true,
    });
    e
}

/// `task::result(id)`: wait for task `id`; its result.
pub fn wait(vm: &mut Vm<'_>, id: i64) -> Result<Value, RuntimeError> {
    let Some((rt, protos)) = runtime(vm) else {
        return Err(no_task(id));
    };
    let mut tasks = lock(&rt.tasks);
    let result = loop {
        let slot = tasks.slots.get_mut(&id).ok_or_else(|| no_task(id))?;
        match &slot.state {
            State::Running => {}
            State::Value(v) => {
                slot.waited = true;
                break Ok(v.clone());
            }
            State::Fault(f) => {
                slot.waited = true;
                break Err(raised(f));
            }
        }
        tasks = rt.ended.wait(tasks).unwrap_or_else(PoisonError::into_inner);
    };
    drop(tasks);
    thaw_in(vm, &protos, result?)
}

/// `task::finished(id)`: whether task `id` has ended.
pub fn finished(vm: &Vm<'_>, id: i64) -> Result<bool, RuntimeError> {
    let Some((rt, _)) = runtime(vm) else {
        return Err(no_task(id));
    };
    let tasks = lock(&rt.tasks);
    let slot = tasks.slots.get(&id).ok_or_else(|| no_task(id))?;
    Ok(!matches!(slot.state, State::Running))
}

/// `task::ready(ids)`: wait until one of the tasks has ended; its place.
pub fn ready(vm: &Vm<'_>, ids: &[i64]) -> Result<usize, RuntimeError> {
    if ids.is_empty() {
        return Err(RuntimeError::new(
            ErrorKind::IndexOutOfRange,
            "no task to wait for: the list is empty",
        ));
    }
    let Some((rt, _)) = runtime(vm) else {
        return Err(no_task(ids[0]));
    };
    let mut tasks = lock(&rt.tasks);
    loop {
        for (i, id) in ids.iter().enumerate() {
            let slot = tasks.slots.get(id).ok_or_else(|| no_task(*id))?;
            if !matches!(slot.state, State::Running) {
                return Ok(i);
            }
        }
        tasks = rt.ended.wait(tasks).unwrap_or_else(PoisonError::into_inner);
    }
}

/// The end of a run: wait for every task. The first fault (by task number)
/// nobody waited for, else the first `err` result nobody waited for, is the
/// run's error.
pub fn join(vm: &mut Vm<'_>) -> Result<(), RuntimeError> {
    let Some((rt, protos)) = runtime(vm) else {
        return Ok(());
    };
    let mut tasks = lock(&rt.tasks);
    while tasks.running > 0 {
        tasks = rt.ended.wait(tasks).unwrap_or_else(PoisonError::into_inner);
    }
    let mut ids: Vec<i64> = tasks.slots.keys().copied().collect();
    ids.sort_unstable();
    // Ended tasks nothing waited for, in the order they were started.
    let unseen: Vec<&Slot> = ids
        .iter()
        .filter_map(|id| tasks.slots.get(id))
        .filter(|s| !s.waited)
        .collect();
    let fault = unseen.iter().find_map(|s| match &s.state {
        State::Fault(f) => Some(f),
        _ => None,
    });
    if let Some(f) = fault {
        let mut e = f.error();
        e.notes
            .push("note: the fault happened in a task that nothing waited for".into());
        return Err(e);
    }
    let err = unseen.iter().find_map(|s| match &s.state {
        State::Value(v @ Portable::Err(_)) => Some(v.clone()),
        _ => None,
    });
    drop(tasks);
    if let Some(p) = err {
        if let Value::Err(e) = thaw_in(vm, &protos, p)? {
            let mut e = RuntimeError::unhandled(&e);
            e.notes
                .push("note: a task returned it and nothing waited for the task".into());
            return Err(e);
        }
    }
    Ok(())
}
