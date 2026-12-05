# Research: concurrency in Rust (async, futures, events, coroutines, parallelism) and Valo

Status: research only, 2026-12-04, against `main` (19298bb). No code changed. Everything here is a PROPOSAL; Valo syntax marked PROVISIONAL does not parse.
Part I: what Rust offers and how it maps onto the Valo VM, with answers to four questions (coverage, functional fit, TUI legibility, fire-and-forget vs result).
Part II: a separate pass comparing Part I with [research-reactive-state/](research-reactive-state/README.md), [considerations-reactive-state.md](considerations-reactive-state.md) and [considerations-live-output.md](considerations-live-output.md).
Source evidence marks: d = documentation via Context7, s = search-result summary only (page not opened in full), code = read in this repository.

---

# Part I: Concurrency in Rust and what Valo can take from it

*Written 2026-12-04 against `main` (19298bb). Research only: no code was changed. Valo syntax marked **PROVISIONAL** does not parse today. Where this part says "the notes", it means `.memory/`.*

---

## 0. A short glossary for readers who don't know Rust

| Rust word | What it means | Closest Valo idea |
|---|---|---|
| **ownership / move** | every value has exactly one owner. Assigning or passing it *moves* it: the old name can no longer be used | none needed: Valo values are immutable, so sharing is always safe |
| **borrow `&T` / `&mut T`** | a temporary pointer that must not outlive the owner. Many `&T` *or* one `&mut T`, never both | none |
| **`'static`** | "lives as long as it needs to": either owns all its data or only points at data that lives forever | every Valo value already behaves this way, because it is reference counted |
| **closure `move \|\| …`** | a lambda that *takes ownership* of the variables it captures | Valo lambdas: captures are **copied** when the lambda is created (`value.rs:284-290`, plan D5) |
| **`Rc<T>`** | a reference-counted pointer for **one thread**. The counter is a plain integer | all of Valo's heap values: `Str`, `List`, `Dict`, `Obj`, `Closure` (`value.rs:62-110`) |
| **`Arc<T>`** | the same with an **atomic** counter, so it is safe on several threads but costs a little more per clone and drop | none today |
| **`Send`** | "a value of this type may be **moved** to another thread" | – |
| **`Sync`** | "a `&T` may be **shared** between threads" | – |
| **trait** | an interface; `impl Trait for Type` implements it | `def` methods, hooks |
| **`Future`** | a value that represents a computation that may not be finished yet | not in Valo; decision 14 of `considerations-live-output.md` says not to add it |
| **runtime / executor** | a library that drives futures: decides which one runs and when | the planned **scheduler** (`considerations-reactive-state.md` §13.1) |

The key fact for everything below is that **Rust checks thread safety at compile time** with `Send` and `Sync`. `Rc` is neither, so a Rust program that tries to move an `Rc` to another thread is rejected [B16, N1]. Valo's `Value` contains `Rc` in every heap variant, so **a Valo value cannot cross a thread boundary today.** This one fact shapes most of the design space.

---

## 1. The map: five different things called "async"

People use "async" for five different abilities. Rust gives each one a separate tool:

| Ability | The question it answers | Rust tool | Where it comes from |
|---|---|---|---|
| **Parallelism** | "use 8 cores for one computation" | `std::thread`, `thread::scope`, **rayon** | std, plus the `rayon` crate |
| **Concurrency of waiting** | "keep 10 000 sockets open while waiting on all of them" | `async`/`await`, `Future`, **tokio** or **smol** | language plus a runtime crate |
| **Communication** | "hand results from one worker to another" | `mpsc` channels, `crossbeam-channel`, `Mutex`, atomics | std, plus crates |
| **Events** | "wake me when a key, file or socket is ready" | `mio` (epoll/kqueue), `crossterm`, `notify`, `signal-hook` | crates |
| **Coroutines / generators** | "pause this function and resume it later" | `Iterator` (stable), `gen` blocks (nightly), `async` (stackless coroutines), `corosensei` (stackful) | language and crates |

They combine freely. One Rust program can run a tokio runtime for networking, rayon for number crunching and a channel between them.

---

## 2. Threads: real parallelism

### 2.1 Spawning a thread

```rust
use std::thread;

let name = String::from("valo");          // owned by this function
let handle = thread::spawn(move || {      // `move`: the closure takes `name`
    println!("hello from {name}");
    name.len()                            // the thread's result
});
let n: usize = handle.join().unwrap();    // wait for it; Err if it panicked
```

The signature explains the rules [S1]:

```rust
pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where F: FnOnce() -> T + Send + 'static,   // the closure may move to a thread and owns its data
      T: Send + 'static                    // so may its result
```

- **`'static` + `move`.** The new thread may outlive the function that started it, so it may not borrow anything from it. It must **own copies** of what it needs. In practice: *clone the context and move it in.* This is exactly the "spawn with a cloned context" pattern you asked about.
- **Dropping the `JoinHandle` detaches the thread.** It keeps running, and nobody can wait for it or see its result [S1, S2]. That is Rust's "fire and forget". Detaching is memory safe, but matklad argues it is a correctness hazard: work and errors silently disappear [S3]. A proposal to mark `JoinHandle` `#[must_use]` exists for the same reason [S4].
- **Panics stay inside.** A panic in a thread does not crash the parent. `join()` returns `Err`.
- **Cost.** A spawned thread gets 2 MiB of stack by default. Valo already relies on this: the VM runs on a 64 MiB thread because 200 re-entry levels do not fit into 2 MiB (`vm.rs:86-93`, `compiler/src/main.rs:204`). Thousands of threads are fine. Hundreds of thousands are not, which is why async exists (§5).

### 2.2 Scoped threads: structured parallelism (stable since 1.63)

```rust
let data = vec![1, 2, 3, 4];
let (a, b) = data.split_at(2);
let (sa, sb) = std::thread::scope(|s| {
    let h1 = s.spawn(|| a.iter().sum::<i32>());   // borrows `a`: no clone, no move
    let h2 = s.spawn(|| b.iter().sum::<i32>());
    (h1.join().unwrap(), h2.join().unwrap())
});                                                // every thread is joined here, guaranteed
```

`scope` guarantees that **every thread started inside it has finished before `scope` returns**, so those threads may borrow the parent's data [S5, S6]. This is *structured concurrency*: the lifetime of a child is nested inside the lifetime of its parent. An older version (`thread::scoped`) was removed before 1.0 because of a soundness hole. The lesson is that "join on drop" is not enough, because Rust allows a value to be leaked without its destructor running [S6, A9].

### 2.3 `Send` and `Sync`: why `Rc` cannot cross threads

Two threads that clone the same `Rc` at the same moment both do `count = count + 1` on a plain integer. One update can be lost, and the value is later freed while still in use. Rust makes this impossible by marking `Rc` as `!Send + !Sync`. `Arc` uses an atomic counter and is `Send + Sync` if its contents are [B16, N1]. The compiler infers these traits automatically: a type made only of `Send` parts is `Send`.

**For Valo:** making `Value` thread safe would mean changing every `Rc` to `Arc`. That is mechanical, but each clone and drop becomes an atomic operation. That costs a few nanoseconds uncontended and more when two cores fight over one counter. It has not been measured for Valo. The alternative, used by Erlang, is to **copy plain data across**, which the notes already chose for Host threads (`vm.rs:2766`: "`Rc` values cannot cross threads, so only plain data comes").

---

## 3. Communication: channels and shared state

### 3.1 Channels

```rust
use std::sync::mpsc;
use std::time::Duration;

let (tx, rx) = mpsc::channel::<Event>();     // many senders, one receiver
for src in sources {
    let tx = tx.clone();                       // every producer gets its own Sender
    std::thread::spawn(move || src.run(tx));   // e.g. key reader, file watcher
}
drop(tx);                                      // when every Sender is gone, recv() returns Err
loop {
    match rx.recv_timeout(Duration::from_millis(100)) {
        Ok(ev) => handle(ev),
        Err(mpsc::RecvTimeoutError::Timeout) => tick(),
        Err(mpsc::RecvTimeoutError::Disconnected) => break,
    }
}
```

- A message is **moved** into the channel, so the sender can no longer touch it. There are no data races by construction, the same guarantee as Erlang's copy-on-send, without copying [S7].
- `recv` blocks, `try_recv` does not, and `recv_timeout` blocks with a deadline. That is enough for an event loop with timers.
- **`crossbeam-channel`** adds `select!`: wait on several channels at once and take whichever is ready, plus `tick(d)` and `after(d)` channels for timers [S8].

```rust
crossbeam_channel::select! {
    recv(keys) -> k => on_key(k?),
    recv(file_changes) -> c => on_change(c?),
    recv(ticker) -> _ => redraw(),
}
```

This is the same shape as a Valo block with several `on` arms.

### 3.2 Shared mutable state

`Mutex<T>`, `RwLock<T>`, atomics and `OnceLock` exist. The usual idiom is `Arc<Mutex<State>>`. It is the opposite of functional style, and Valo has no reason to expose it: state changes in Valo are *transitions* of an open object (S33). The notes already make the scheduler the only writer.

---

## 4. Data parallelism: rayon

```rust
use rayon::prelude::*;
let total: u64 = files.par_iter()              // was: files.iter()
    .map(|f| count_words(f))                   // runs on all cores
    .sum();

let (left, right) = rayon::join(|| sort(a), || sort(b));   // potentially in parallel
```

- `par_iter` is a drop-in for `iter`. The pool has one thread per core and uses **work stealing**: an idle thread takes queued work from a busy one, so the overhead is very low [R1].
- `rayon::join(a, b)` runs `a` on the current thread and offers `b` to others. If nobody takes `b`, the current thread runs it too [R1].
- `rayon::scope(|s| s.spawn(…))` is structured: every task spawned in a scope ends before the scope returns, including tasks spawned by tasks [R2].
- **Limit:** rayon is for **CPU-bound** work. Blocking io inside it starves the pool, and waiting on a channel inside it can deadlock [R1].
- **Requirement:** closures must be `Send` (and `Sync` when shared), which means no `Rc` inside.

**Functional fit:** rayon is functional programming. `map` / `filter` / `reduce` over immutable data with pure functions is trivially safe to parallelise, and the type system proves it.

---

## 5. Async/await and futures: concurrency of waiting

### 5.1 The problem async solves

A thread per connection costs a stack (2 MiB of reserved address space, a few KiB actually used) and a kernel scheduling entry. With 10 000 idle connections, most of that is waste. Async lets **one thread juggle many waiting computations**. Each one keeps only the variables it needs between waits.

### 5.2 The `Future` trait

```rust
pub trait Future {
    type Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
}
enum Poll<T> { Ready(T), Pending }
```

Read it as follows [A1, A2, S9]:

1. A future is **lazy**. Creating it does nothing. Something must call `poll`.
2. `poll` tries to make progress. It returns `Ready(value)` or `Pending`.
3. Before returning `Pending`, the future stores the **`Waker`** from `cx`. When the event it waits for happens (the socket is readable, the timer has fired), the reactor calls `waker.wake()`, and the executor knows to poll that future again. Without wakers, the executor would have to poll everything in a busy loop.
4. **`Pin`** promises that the future won't be moved in memory once polled. This is needed because a suspended `async fn` may hold a pointer into its own local variables (it is "self-referential") [A1, A3].

### 5.3 What `async fn` compiles to

```rust
async fn fetch_both(a: Url, b: Url) -> (Page, Page) {
    let pa = get(a).await;      // suspension point 1
    let pb = get(b).await;      // suspension point 2
    (pa, pb)
}
```

The compiler turns this function into an `enum` with one variant per suspension point. Each variant holds the live local variables. `poll` is a `match` on the current variant [A4, A5]:

```
enum FetchBoth { Start{a,b}, WaitingA{fut_a, b}, WaitingB{pa, fut_b}, Done }
```

- **Zero cost.** No heap allocation is needed for the state machine itself. The future's size is known at compile time. This was the explicit design goal in 2016: compile down to what you would write by hand [A4].
- **Stackless.** Only the `async fn`'s *own* frame is saved. An ordinary function called from it **cannot** suspend. That is why every function on the path to an `.await` must itself be `async`. This is **function colouring** [C1]: red (async) functions can call blue (sync) ones, but not the other way around, and higher-order functions such as `map` need separate async versions (`futures::stream`, `join_all`).

### 5.4 The runtime is not in the standard library

`std` defines `Future` but **no executor**. You choose one [A6]:

| Runtime | Character |
|---|---|
| **tokio** | the de facto standard: multi-threaded work-stealing scheduler, io reactor on `mio`, timers, processes, `select!`, `JoinSet`, plus `tokio-util` |
| **smol / async-executor** | small. `LocalExecutor` runs `!Send` futures on one thread [E1] |
| `futures::executor` | `block_on`, `LocalPool`: minimal |

```
          ┌──────────── tokio runtime ─────────────┐
 epoll ──►│ reactor ──wake()──► run queue ──poll──► task (state machine)
 timers ─►│                        ▲                     │ Pending: stores its Waker
          │                        └─────────────────────┘
          └────────────────────────────────────────┘
```

### 5.5 Spawning tasks in tokio

```rust
// (a) fire and forget: clone the context, move it in, never look back
let ctx = ctx.clone();                       // Arc<Config>, cheap
tokio::spawn(async move { log_to_server(ctx, line).await; });   // handle dropped = detached

// (b) need the result
let h = tokio::spawn(async move { compute(ctx).await });
let v = h.await?;                            // JoinError if it panicked or was aborted

// (c) many children, cancelled together
let mut set = tokio::task::JoinSet::new();
for host in hosts { set.spawn(ping(host)); }
while let Some(r) = set.join_next().await { report(r?); }  // dropping `set` aborts all

// (d) !Send data (Rc!) on one thread
let local = tokio::task::LocalSet::new();
local.run_until(async { tokio::task::spawn_local(async move { use_rc(rc) }).await }).await;

// (e) blocking or CPU-heavy code: move it off the async threads
let parsed = tokio::task::spawn_blocking(move || parse_huge(text)).await?;
```

Facts from the tokio docs [T1, T2, T3]:
- `spawn` requires `Future + Send + 'static`, the same rule as threads.
- The task starts **immediately**, even if nobody awaits the handle. **Dropping the `JoinHandle` detaches it.** The task keeps running and its result is lost. A detached child may outlive its parent.
- `abort()` cancels a task **at its next `.await`**. Its local variables are dropped. A task that never yields cannot be aborted. `spawn_blocking` tasks cannot be aborted at all.
- Returning from `#[tokio::main]` shuts down the runtime and cancels every task.
- **`JoinSet` aborts every task when it is dropped.** This gives you structured lifetimes on request.
- **`spawn_local` / `LocalSet`** (or `flavor = "local"`) runs `!Send` futures, such as ones holding `Rc`, on the current thread. This matters for Valo, see §8.
- **`CancellationToken`** (tokio-util) forms a tree: cancelling a parent cancels all children, and cancelling a child leaves the parent alone [T4].

### 5.6 `select!`: waiting on the first of several

```rust
tokio::select! {
    Some(ev) = events.next() => app.on_event(ev),
    _ = tick.tick()          => app.on_tick(),
    _ = token.cancelled()    => break,
}
```

The branches that lose the race are **dropped**, which means cancelled. If a losing branch was halfway through something, such as reading a message, that work is lost unless the operation is documented as *cancel safe* [T1, X1, X2].

### 5.7 Cancellation is "drop the future"

In Rust, you cancel a future by dropping it. It then simply never gets polled again. This is elegant, but it has two known costs [X1, X2, X3]:
- **No async cleanup.** Destructors are synchronous. "Async drop" is still only a proposal.
- **Cancel correctness is a whole-program property.** The compiler does not check it. Oxide's RFD 400 notes that most surprises are in ordinary `async` blocks.

### 5.8 Structured concurrency is not native to async Rust

Threads have `thread::scope`, rayon has `scope`, but async Rust has no sound, zero-cost *scoped spawn*. without.boats calls this the **scoped task trilemma**: you can't have concurrency, parallelism and borrowing together, because futures can be leaked or forgotten [A7]. The async book describes the *tree of tasks* ideal (children start after their parents and end before them) [A8]. Crates such as `moro` approximate Trio's nurseries [A9]. `JoinSet` with abort-on-drop is the practical substitute.

### 5.9 Recent additions

- **Async closures** (`async || {}`) and the `AsyncFn*` traits are stable since **Rust 1.85** (Feb 2025). Valo's MSRV is exactly 1.85. Before that, a closure that returned a future could not borrow its own captures [A10].
- **Streams.** `futures::Stream` is the async counterpart of `Iterator`. `AsyncIterator` in std is still unstable. The Rust Book chapter 17 teaches both [B17].

---

## 6. Coroutines and generators

| Kind | Status | What it is |
|---|---|---|
| `Iterator` | stable | a **pull-based lazy sequence**: `next()` returns `Some(x)` or `None`. Adapters (`map`, `filter`) do nothing until consumed and compile to a plain loop [B13] |
| `async fn` | stable | a **stackless coroutine** that yields to the executor at `.await` (§5.3) |
| `gen { … yield x … }` | nightly (`gen_blocks`) | a generator block that produces an `Iterator`. Accepted as RFC 3513, the keyword `gen` is reserved in edition 2024. Not stable as of the searched sources [G1, G2] |
| `Coroutine` trait, `#[coroutine]` | nightly only | the general compiler mechanism under both `async` and `gen` [G3] |
| `corosensei` | crate | **stackful** coroutines: each coroutine gets its own machine stack and can suspend from any depth of ordinary calls. It uses assembly per CPU architecture [G4] |

The trade-off is between **stackless** and **stackful**. Stackless coroutines (Rust's own) are small and allocation-free, but only the outermost function may suspend, so they need colouring. Stackful ones can suspend anywhere, but each needs a stack and the switch is platform specific.

**Lua's model is the third option, and the one that fits Valo.** A bytecode VM does not need either Rust mechanism, because the frames of interpreted code are already **data** (a `Vec<Frame>` and a `Vec<Value>`). Suspending a Valo function means leaving the dispatch loop with those vectors intact. Resuming means entering it again. Lua does exactly this, and its one limitation is the same as Valo's: you cannot yield across a C function that called back into Lua unless that C function provides a continuation (`lua_yieldk`, `lua_callk`) [L1]. In Valo the equivalent is `call_value` (`vm.rs:1165`): `map`, `filter`, `each`, comprehensions and hooks nest the Rust dispatch loop, and a wait inside them cannot be suspended (`considerations-live-output.md` §4).

---

## 7. Events: where they come from

| Source | Rust crate | Model |
|---|---|---|
| sockets, pipes | `mio` (under tokio) | readiness: epoll / kqueue / IOCP, one `Poll` for all, `Waker` for cross-thread wake-ups |
| keys, mouse, resize | `crossterm` | blocking `read()`, `poll(timeout)`, or `EventStream` (an async `Stream`, feature `event-stream`) |
| file changes | `notify` | a callback on its **own thread** |
| signals | `signal-hook` | flag, channel or iterator |
| timers | `std::time` + `recv_timeout`, or `tokio::time` | – |

The standard pattern for a terminal UI is the same with or without async. **All sources feed one queue, and one loop handles events and draws**, which is The Elm Architecture. The ratatui tutorial does it with a tokio task that reads `EventStream` in a `select!` alongside a tick timer and forwards events over a channel [U1, U2].

---

## 8. How this maps onto the Valo VM

### 8.1 Facts about the VM that decide everything (`main`, 19298bb)

| Fact | Where | Consequence |
|---|---|---|
| All heap values are `Rc` | `value.rs:62-110` | Valo values cannot go to another thread (`!Send`) |
| Values are immutable and acyclic, and closures **copy** their captures | `value.rs:23-37, 284-290` | "cloning the context" costs one counter increment per captured value. A child **cannot** see the parent's later changes, because it has a snapshot |
| `execute` keeps no state in Rust local variables between instructions | `vm.rs:408` | a Valo call stack can be parked and resumed: Lua-style coroutines are cheap. The prototype in the notes measured 246 ns per resume→run→wait and 400 B per waiting task (RS §13.1) |
| Natives that call back into Valo nest `execute` | `vm.rs:1165-1186`, `MAX_REENTRY` = 200 | no suspension inside `map`, `each`, hooks and comprehensions without extra work |
| All effects go through `&mut dyn Host` | `host.rs` | io can be moved onto threads or an async runtime **without the VM noticing** |
| The VM already runs on a dedicated thread | `main.rs:204` | the main thread is free to act as the event pump if needed |
| Effects are inferred per function (S22) | `decisions-syntax.md` | the compiler can tell which functions are pure, which is what safe parallel execution needs |

### 8.2 What "inheriting Rust's async" can and cannot mean

**Rust's `async`/`await` is a compile-time transformation of Rust source code.** Valo functions are not Rust functions. They are bytecode run by one Rust loop. So a Valo function cannot become a Rust future, and Valo cannot reuse `Pin`, `Waker` or the generated state machines for its own code. What Valo *can* inherit falls into three layers:

| Layer | What is reused from Rust | Who sees it |
|---|---|---|
| **1. Event sources in the Host** | threads, `mpsc`/crossbeam channels, `mio`, `crossterm`, `notify`, `signal-hook`, process pipes, and optionally a tokio or smol runtime for HTTP and sockets | Valo code sees only *events* on open objects (`on screen->key(k)`) |
| **2. Parallel natives** | rayon or scoped threads **inside** a native that works on plain data (`proc::all(cmds)`, `fs::read_all(paths)`, a parallel sort of `list<int>`) | Valo code calls an ordinary blocking function that happens to use all cores |
| **3. The VM as a future (optional)** | `Vm::poll` instead of `Vm::run`, executed by a `LocalExecutor` or tokio `LocalSet` (both accept `!Send`, so `Rc` stays) | nobody. It is needed only to embed Valo into an async Rust program or into WASM, where the VM must return control to the browser |

**What Valo builds itself:** green threads ("tasks") as saved `stack` + `frames` and a scheduler that resumes one task per event. This is the Lua/Erlang model. It is *more* expressive than Rust's async for Valo users: there is no colouring, any Valo function may wait (except under a native callback), and tasks cost hundreds of bytes.

### 8.3 Integration levels, smallest first

```
L0  Host threads ──mpsc──► one VM thread, one task          (blocking wait with timeout)
L1  Host threads ──mpsc──► scheduler ──► many VM tasks      (S33 blocks, arms, children)
L2  async runtime (LocalSet/smol) drives Vm::poll + Host io (embedding, WASM, HTTP crates)
L3  N VM instances on N threads, Arc<Program>, values copied or Arc'd  (CPU parallelism of Valo code)
```

| Level | New Rust dependencies | VM change | Unlocks |
|---|---|---|---|
| **L0** | none (std `mpsc`) | a `Host::next_event(timeout)` | spinners, progress, log tail, TUI with a single loop |
| **L1** | none, optionally crossbeam | tasks, scheduler, `WAIT`/`SPAWN` opcodes (RS §13.1) | `with` blocks, servers, one child per connection, dialogs |
| **L2** | tokio (`rt`, `net`, `time`) or smol | `Vm::poll` returns `Pending` when idle | the async crate ecosystem (`reqwest`, `hyper`), WASM in a page |
| **L3** | rayon or scoped threads | `Program` behind `Arc`, a deep copy (or `Arc`) for values that cross, workers without Host effects | `par_map(xs, f)` for **pure** `f` |

L3 deserves a note, because the notes reject `par_map` ("`f` cannot run on a thread", live-output §4, Q-S24). That is true for a *closure value* today, but it does not have to stay true:
- Bytecode (`Proto`) is immutable, so it can be shared behind `Arc` instead of `Rc`.
- A closure is a `Proto` plus copied captures. Copying an immutable, acyclic Valo value into a fresh tree for another thread is always possible and safe. It is the Erlang approach: messages are copied, except big binaries, which are reference counted [E2].
- S22 already infers whether `f` is pure. A worker VM gets a Host that refuses effects, or the compiler rejects an impure `f`.
- The cost is copying inputs and outputs, so L3 pays off only for heavy `f`. That is the same rule as rayon's "CPU-bound only".

### 8.4 How each Rust concept would look in Valo

| Rust | Valo equivalent (S33 where it exists) | VM mechanism |
|---|---|---|
| `thread::spawn(move ‖ …)` + dropped handle | a waiting `with` in tail position of an arm runs **beside** its parent (S33 point 5) | `SPAWN` a task with copied captures |
| `JoinHandle::join`, `.await` | a `with` anywhere else **waits** and yields its last value | `WAIT`, the result is the block's value |
| `thread::scope`, `JoinSet` drop-aborts | L3: "a parent closes its children first" | closing a block drops the children's tasks at their waits |
| `mpsc` channel | an open object that receives events (`on conn->line(t)`) | live table plus event queue |
| `select!` | several `on` arms in one block | the scheduler matches an event to the arm |
| `CancellationToken` tree | the block tree itself | `LEAVE` closes children, then objects in reverse |
| `spawn_blocking` | a Host job (`proc::start`, a worker thread for a slow native) | Host thread → event |
| `rayon::par_iter` | `proc::all(cmds)` (Host) now, `par_map` for pure functions (L3) later | Host threads / worker VMs |
| `Iterator`, `gen` | lists, comprehensions; lazy sequences are an open topic (Q-S23) | – |
| `Future<T>` value | **none** (live-output decision 14): a state field `waiting \| T \| err` or a source that closes after one event | – |

---

## 9. Answers to the four questions

### 9.1 Does porting Rust's capabilities natively cover most common cases?

**Porting the runtime pieces covers most cases. Porting the surface model (`async fn`, `Future`, `.await`, `Pin`, `Send`) would be a mistake.** Rust's async surface exists because Rust has no garbage collector, wants zero-cost abstractions and must prove borrows safe. Valo has reference counting, immutable values and a VM whose frames are already data. Copying Rust's surface would import function colouring, cancel-safety puzzles and `Send` bounds while solving none of Valo's problems.

Estimated coverage of typical Valo programs (scripts, automation, terminal tools, small servers). This is a judgement, not a measurement:

| Common case | Share of programs that need it (estimate) | Covered by |
|---|---|---|
| run commands or requests side by side, wait for all | high | L0 + Host jobs (`proc::all`) |
| spinner, progress, timer, log tail | high | L0 |
| interactive TUI with keys, resize, file watch | medium | L1 (L0 for simple cases) |
| socket server, one handler per connection | low–medium | L1 + `mio`, or tokio in the Host (L2) |
| HTTP client calls in parallel | medium | Host threads or L2 |
| CPU-heavy parallel computation in Valo code | low | **only L3** |
| shared mutable memory between workers | very low, and unwanted | not offered |

**L0 + L1 cover roughly 85–90 % of these programs**, with zero or one new crate. L2 is about ecosystem access, not about new abilities for Valo users. L3 is the only gap that matters for a functional language, and it is a gap the language is unusually well placed to close, because pure functions and immutable data make it safe.

### 9.2 Does Rust's implementation fit a functional style?

| Part | Fit | Why |
|---|---|---|
| `Iterator`, rayon `par_iter`, `rayon::join` | **very good** | `map` / `filter` / `reduce` over immutable data; parallel by changing one word |
| threads + `move` closures + channels | **good** | ownership transfer ≈ immutable message passing; no shared state needed |
| scoped threads, `rayon::scope` | **good** | lifetimes nest like expressions |
| `Future` as a value, combinators (`join`, `select`, `map`) | fair | futures compose like values, but `.await` reads imperatively |
| `async`/`await` with higher-order functions | **poor** | colouring: `map(xs, async_f)` needs a different `map`. Async closures only arrived in 1.85 |
| cancellation by drop, `select!` losers dropped | poor | invisible control flow, and the compiler does not check it |
| `Arc<Mutex<T>>` | **anti-functional** | shared mutable state |

**Verdict:** Rust's *parallelism* layer fits functional programming well. Its *async* layer fits poorly. Valo should take Rust's parallel and event machinery *underneath*, and offer users the semantics of Erlang and Elm on top: isolated tasks, messages as values, pure transitions. That is the direction S33 already took.

### 9.3 Writing reactive terminal applications: legible, compact, efficient?

A counter with `+`, `-`, `q`, written in the style of the ratatui async tutorial (tokio + crossterm `EventStream`). It is illustrative and was not compiled:

```rust
// Cargo: ratatui, crossterm (event-stream), tokio (full), futures, color-eyre
#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    let mut terminal = ratatui::init();                       // raw mode + alternate screen
    let mut events = crossterm::event::EventStream::new();
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    let mut count: i64 = 0;
    loop {
        terminal.draw(|f| f.render_widget(Paragraph::new(format!("{count}  (+ - q)")), f.area()))?;
        tokio::select! {
            Some(Ok(Event::Key(k))) = events.next() => match k.code {
                KeyCode::Char('+') => count += 1,
                KeyCode::Char('-') => count -= 1,
                KeyCode::Char('q') => break,
                _ => {}
            },
            _ = tick.tick() => {}                              // e.g. animations
        }
    }
    ratatui::restore();
    Ok(())
}
```

The same in Valo with S33 (**PROVISIONAL**, from `considerations-reactive-state.md` §8.1):

```
import tui

def counter as
    n: int = 0
    on add(k: int) = counter(n=self.n + k)

with counter() as count, tui::screen()? as screen:
    on screen->key('+'): count->add(1)
    on screen->key('-'): count->add(-1)
    on screen->key('q'): screen->close()
    on screen->draw(): screen->put('{count.n}  (+ - q)')
```

| | Rust (ratatui + tokio) | Valo S33 |
|---|---|---|
| Lines for the counter | ~20 plus 5 crates | 10, no imports beyond `tui` |
| Event loop | written by hand (`loop` + `select!`) | implicit: one cycle per event |
| State change | `count += 1` (mutation) | `count->add(1)`: a pure transition, undoable, marked as changed |
| Redraw | every loop iteration, buffer diff | once per cycle in which something changed, frame diff in the Host |
| Restoring the terminal | `restore()`, plus a panic hook in real apps | closing the block, `Drop for StdHost` (faults included) |
| Adding a file watch | another `select!` branch, a `notify` thread and a channel | one more object in the header and one `on` arm |
| What the reader must learn | `async`, `select!`, cancel safety, `Result` plumbing | the cycle: event → transitions → arms → frame, and `later` |

**Efficiency.** Both redraw whole frames and diff them, ratatui in a buffer [U3] and Valo in the Host. Interpretation overhead is irrelevant at human event rates. Building 100 rows takes 16 µs, 0.1 % of a 60 Hz frame (RS §13.2). The real costs found in the notes are elsewhere: copy-updates of large lists (24 µs at 10 000 elements) and `==` on large lists (18 µs). These call for persistent data structures (`imbl`: RRB vectors and HAMT maps with structural sharing, copies are a pointer bump [D1]) and pointer-first equality. Neither is a concurrency feature. During an event flood (over ~1600 events/s with 24 styled lines) Valo would only draw, unless frames are capped (live-output decision 4).

**Legibility.** The Valo form is clearly more compact and declarative. It inherits Elm's strength: one pure transition per event, and effects at the edges. The cost is a scheduling model (cycle, frame, `later`) that users have to learn, where Rust's version is a plain `loop` that anyone can trace. The notes' "why did this arm run" debugger view (RS §13.1) is what makes that trade acceptable.

### 9.4 Spawning with a cloned context: fire-and-forget versus returning a result

The two scenarios:

**A. Fire-and-forget.** The child gets a copy of the context, runs on its own and returns nothing to the parent. Example: log every line to a server, keep a connection alive, play an animation.

**B. Result needed.** The parent needs the child's value. Example: fetch 3 files, then show them; compute a hash in the background, then display it.

#### In Rust

| | A. Fire-and-forget | B. Result needed |
|---|---|---|
| Code | `let c = ctx.clone(); spawn(async move { work(c).await });` | `let h = spawn(…); let v = h.await?;`, `JoinSet`, `thread::scope`, `rayon::join` |
| Context | must be cloned (`'static`), usually `Arc` | may borrow (scoped/rayon) or clone (tokio) |
| Lifetime | **unbounded**: may outlive its parent; killed only when the runtime or process ends | bounded by the `await` / `join` |
| Errors | **lost** unless sent somewhere by hand | returned to the parent as `Result` |
| Cancellation | needs a token or an `AbortHandle` kept somewhere | drop the handle or the `JoinSet` |
| Back-pressure | none: easy to spawn too many | natural, since the parent waits |
| Testability | hard: the effect happens "sometime" | easy: a value comes back |

Rust makes A the easiest thing to write and the hardest thing to get right. That is matklad's "join your threads" argument [S3] and the reason the async ecosystem keeps adding `JoinSet`, `TaskTracker` and `CancellationToken`.

#### In Valo, using its functional nature

Valo's immutability changes the economics of A completely:

1. **Cloning the context is free and safe.** Captures are already copied when a closure is created, and copying is an `Rc` increment. A child cannot race with its parent, because there is nothing mutable to share. What Rust requires you to *do* (`clone` + `move` + `Arc`) Valo does by default.
2. **"Returns nothing" in Valo means "produces effects".** A fire-and-forget child is useful only through its effects: io through the Host, or *events sent to open objects* (`state->say(t)`, `conn->send(l)`). Those are already the S33 channels of communication, so the child never needs a return path.
3. **But it must not be unbounded.** L3 of S33 ("a parent closes its children first") is the structured-concurrency rule, and it is the right one. It gives the safety of Rust's `thread::scope` and `JoinSet` without the trilemma, because Valo has no borrowing to protect and owns its scheduler.

**PROVISIONAL** Valo sketches of both scenarios (S33 syntax; `job`, `all` and `done` are names made up for this report):

```
# A. fire-and-forget: the last `with` of an arm runs beside (S33 point 5), as `serve` in RS §8.2.
#    The child got a snapshot of `motd` (a copy). It lives until its connection or `server` closes.
#    Its errors go to `on ! e`. Nothing is returned to the parent.
with net::listen(port)? as server, board() as state:
    on server->connect(c):
        let motd = state.status                        # snapshot, free to copy
        with c as conn:                                # tail position: runs beside, arm ends
            on conn->line(t): conn->send('{motd}: {t}')
    on ! e: state->say(str(e))

# A'. a one-off effect needs no child at all: `log->send(t)` is io that the Host queues.
# Gap: S33 has no form for "run this *computation* in the background, results by event".
#      A child exists only as a waiting `with`. A Host job (`proc::start`) or L3 would fill it.

# B1. result needed, blocking and parallel in the Host (no language change):
let pages = proc::all([`curl -s {u}` for u in urls], limit=4)?        # list<out ! err>

# B2. result needed without freezing the UI: the result arrives as an event,
#     and the state holds it as `waiting | T | err` (RS §6).
on state.query:
    with http::get(url(state.query))? as req:          # replaced when the query changes
        on req->response(r): state->got(r)

# B3. (L3) pure parallel computation, the result as a value:
let hashes = par_map(files, f => sha256(fs::read(f)?))   # rejected today: `fs::read` is io
let sizes  = par_map(texts, t => len(t->words()))        # pure: may run on worker VMs
```

#### Comparison of the two scenarios in Valo

| | A. fire-and-forget (child beside) | B. result needed |
|---|---|---|
| Syntax cost | **none**: position decides (S33 point 5) | B1 a function call, B2 an arm and a state field, B3 `par_map` |
| Context | snapshot by copy, free; live objects reached through `@needs` | the same |
| Communication | sends events to open objects, does io | the value returns (B1, B3) or arrives as an event (B2) |
| Lifetime | **bounded by the enclosing block**: no orphans | B1 and B3 bounded by the call; B2 by the arm |
| Errors | the block's `on ! e`; the run is undone, io stays | `T ! err` in the value, so `?` works |
| Parallel on cores? | no: tasks interleave on the VM thread. Io runs in parallel in the Host | B1 yes (Host), B3 yes (L3), B2 io yes |
| Determinism and tests | events are ordered per source; `TestHost` scripts them | B1 and B3 are plain function calls |
| Memory | ~400 B per waiting task (prototype) | B1 none; B3 copies inputs per worker |

**Recommendation for question 4.**
- Make **A the cheap default, but scoped**: a child always belongs to the nearest enclosing `with` block, and its failures go to that block's `on ! e`. This is the Trio-nursery form, Valo already has it by position (L3), and it avoids Rust's detached-task pitfalls.
- If a truly process-wide background job is ever needed, make it an explicit, named object opened at the top of `main` (for example `with jobs::pool() as bg:`). Then "detached" still has an owner who closes it.
- For B, offer **values, not futures**: B1 now (Host jobs), B2 for UIs, B3 when pure CPU parallelism is wanted. A `future<T>` type adds `await`, colouring and cancellation-by-drop, which are exactly the parts of Rust that do not fit.

---

## Sources for Part I

Evidence: *d* = documentation via Context7 · *s* = search result summary only · *code* = read in this repository. The pages were not opened in full unless marked *d*.

**Rust book and std**
- [B13] Rust Book ch. 13, iterators and performance: https://doc.rust-lang.org/book/ch13-02-iterators.html · https://doc.rust-lang.org/book/ch13-04-performance.html (s)
- [B16] Rust Book ch. 16.4, `Send` and `Sync`: https://doc.rust-lang.org/book/ch16-04-extensible-concurrency-sync-and-send.html (s)
- [B17] Rust Book ch. 17, async, await, futures and streams: https://doc.rust-lang.org/book/ch17-00-async-await.html (s)
- [N1] Rustonomicon, Send and Sync: https://doc.rust-lang.org/nomicon/send-and-sync.html (s)
- [S1] `std::thread::spawn`: https://doc.rust-lang.org/std/thread/fn.spawn.html (s) · [S2] `JoinHandle`: https://doc.rust-lang.org/std/thread/struct.JoinHandle.html (s)
- [S3] matklad, "Join your threads": https://matklad.github.io/2019/08/23/join-your-threads.html (s) · [S4] rust-lang/rust#48820: https://github.com/rust-lang/rust/issues/48820 (s)
- [S5] `std::thread::scope`: https://doc.rust-lang.org/std/thread/fn.scope.html (s) · [S6] RFC 3151, scoped threads: https://rust-lang.github.io/rfcs/3151-scoped-threads.html (s)
- [S7] `std::sync::mpsc`: https://doc.rust-lang.org/std/sync/mpsc/ (s)
- [S9] `Future`: https://doc.rust-lang.org/std/future/trait.Future.html (s)

**Async**
- [A1] Async book, the Future trait: https://rust-lang.github.io/async-book/02_execution/02_future.html (s) · [A6] executor: https://rust-lang.github.io/async-book/02_execution/04_executor.html (s)
- [A2] RFC 2592, futures: https://rust-lang.github.io/rfcs/2592-futures.html (s) · [A3] Microsoft RustTraining, the Future trait: https://microsoft.github.io/RustTraining/async-book/ch02-the-future-trait.html (s)
- [A4] Aaron Turon, "Zero-cost futures in Rust" (mirror): https://dotat.at/:/FZPH9 and "Designing futures for Rust": https://aturon.github.io/tech/2016/09/07/futures-design (s)
- [A5] Comprehensive Rust, async state machines: https://google.github.io/comprehensive-rust/concurrency/async/state-machine.html (s)
- [A7] without.boats, "The scoped task trilemma": https://without.boats/blog/the-scoped-task-trilemma/ (s)
- [A8] Async book, structured concurrency: https://rust-lang.github.io/async-book/part-reference/structured.html (s) · Yoshua Wuyts, tree-structured concurrency: https://blog.yoshuawuyts.com/tree-structured-concurrency (s)
- [A9] `moro`: https://docs.rs/crate/moro/latest (s)
- [A10] Rust 1.85.0 release (async closures): https://blog.rust-lang.org/2025/02/20/Rust-1.85.0/ (s)
- [C1] Bob Nystrom, "What color is your function?": https://journal.stuffwithstuff.com/2015/02/01/what-color-is-your-function (s) · Armin Ronacher, "Threads beat async/await": https://lucumr.pocoo.org/2024/11/18/threads-beat-async-await/ (s)
- [X1] Async book, cancellation: https://rust-lang.github.io/async-book/part-reference/cancellation.html (s) · [X2] Oxide RFD 400: https://rfd.shared.oxide.computer/rfd/400 (s) · Yoshua Wuyts, "Async cancellation I": https://blog.yoshuawuyts.com/async-cancellation-1/ (s)
- [X3] LWN on async cancellation proposals: https://lwn.net/SubscriberLink/1036924/83af62ecb5f74c06 (s)

**tokio, smol, rayon, crossbeam**
- [T1] tokio `task` module (spawning, cancellation): https://docs.rs/tokio/latest/tokio/task/index.html (d) · [T2] `JoinHandle`: https://docs.rs/tokio/latest/tokio/task/struct.JoinHandle.html (d) · `spawn`: https://docs.rs/tokio/latest/tokio/task/fn.spawn.html (d)
- [T3] `JoinSet`: https://docs.rs/tokio/latest/tokio/task/join_set/struct.JoinSet.html (d) · `spawn_local`/`LocalSet`: https://docs.rs/tokio/latest/tokio/task/struct.LocalSet.html (d)
- [T4] tokio graceful shutdown: https://tokio.rs/tokio/topics/shutdown (s) · `CancellationToken` child semantics, via docs.rs mirrors (s)
- [E1] async-executor `LocalExecutor`: https://docs.rs/async-executor/latest/async_executor/struct.LocalExecutor.html (s) · smol: https://docs.rs/smol/latest/smol/struct.LocalExecutor.html (s)
- [R1] `rayon::join`: https://docs.rs/rayon/latest/rayon/fn.join.html (d) · [R2] `rayon::scope`: https://docs.rs/rayon/latest/rayon/fn.scope.html (d)
- [S8] crossbeam-channel and `select!`: https://docs.rs/crossbeam-channel (s)

**Coroutines and other languages**
- [G1] RFC 3513, gen blocks: https://rust-lang.github.io/rfcs/3513-gen-blocks.html (s) · [G2] edition guide, `gen` keyword: https://doc.rust-lang.org/nightly/edition-guide/rust-2024/gen-keyword.html (s) · unstable book: https://doc.rust-lang.org/unstable-book/language-features/gen-blocks.html (s)
- [G3] lang team, generalized coroutines: https://lang-team.rust-lang.org/design_notes/general_coroutines.html (s)
- [G4] `corosensei`: https://docs.rs/crate/corosensei/latest (s)
- [L1] Lua 5.4 manual §4.5, yields across C calls: https://www.lua.org/manual/5.4/manual.html (the official page was not found by the search; read via the notes' [3] and a mirror https://cyevgeniy.github.io/luadocs/04_API/ch05.html, s)
- [E2] Erlang efficiency guide, processes and message copying: https://www.erlang.org/doc/system/eff_guide_processes.md (s)
- [D1] `imbl`: https://docs.rs/imbl/ (s)

**Terminal UI**
- [U1] ratatui async event stream tutorial: https://ratatui.rs/tutorials/counter-async-app/async-event-stream (s) · [U2] full async events: https://ratatui.rs/tutorials/counter-async-app/full-async-events (s) · templates: https://github.com/ratatui-org/templates (s)
- [U3] ratatui rendering: https://ratatui.rs/concepts/rendering/ (read by the earlier research, `research-reactive-state/README.md` §8)

**This repository**: `vm/src/value.rs`, `vm/src/vm.rs`, `vm/src/host.rs`, `compiler/src/main.rs` (code) · `.memory/considerations-reactive-state.md` (RS) · `.memory/considerations-live-output.md` · `.memory/decisions-syntax.md` S22, S33.

---

# Part II: Rust's model compared with the reactive-state research

*A separate pass over Part I and `.memory/research-reactive-state/` with the notes it serves: `considerations-reactive-state.md` (**RS**, rev. 5), `considerations-live-output.md` (**LO**), S33 in `decisions-syntax.md`, and the adversarial review `reports/06-review.md` (**R6**). No repository file was changed. **PROPOSAL** = a suggestion of this pass. **PROVISIONAL** = Valo syntax that does not parse today.*

---

## 1. What the research already decided about concurrency

Valo code runs on **one VM thread**. Each independent block is a **task**: its own saved `stack` and `frames`, parked when it waits and resumed by a **scheduler** (RS §13.1; prototype: 246 ns per resume→run→wait, 400 B per waiting task). **Host threads** (key reader, file watcher, sockets, child pipes) turn the outside world into plain data and send it through **one `std::sync::mpsc` channel**. Each source has its own bounded queue, and sources take turns (03 §6, LO §3). *"No async runtime is needed."*

A waiting `with` in **tail position** of an arm runs **beside** its parent, anywhere else it **waits** (S33 point 5, R6 D4: "also through tail calls"). A **parent closes its children first** (L3). **Only `with` waits**: natives block the whole program (RS decision 11, R6 D5). A wait inside a callback of `map`/`each`/a hook is an **error**, the same limit as Lua's C boundary (LO §4, decision 11). **Futures as values and `async fn` are rejected** (LO decision 14): one answer is a state field `waiting | T | err`, a stream is an open source. **Cancelling is closing a block**, and a task is only ever dropped at a wait (LO §5). Each **run** succeeds whole or not at all. Each **cycle** handles one outside event and everything it causes, then draws one frame (RS §2).

---

## 2. Each decision against what Rust does

| # | RS / LO decision | What Rust does (Part I) | Verdict | Why |
|---|---|---|---|---|
| 1 | No async runtime; Host threads + `mpsc` (RS §13.1) | the ratatui tutorials use tokio, but the event pattern is the same with plain threads + channel (Part I §7) [U1] | **confirmed** | async pays off for thousands of sockets. A TUI or script has a handful of sources. tokio stays an option inside the Host (Part I L2) |
| 2 | `Value` is `Rc`, single thread; only plain data crosses | Rust forbids moving `Rc` across threads at compile time (`!Send`) [B16, N1]. tokio `spawn_local`/`LocalSet` and smol `LocalExecutor` exist exactly for `Rc` data [T3, E1] | **confirmed** | the mainstream Rust answer for `Rc` worlds is a single-thread executor, which is what the scheduler is |
| 3 | Tasks = saved stack + frames (Lua style) | Rust's `async fn` is a *stackless* coroutine: only the outermost function may suspend, hence colouring [A4, C1]. Stackful coroutines need a crate and per-CPU assembly [G4] | **confirmed, and better for Valo** | a bytecode VM's frames are already data, so Valo gets "suspend anywhere" without Rust's colouring or Pin |
| 4 | L3: a parent closes its children first | `thread::scope` and `rayon::scope` join every child before returning [S5, R2]. `JoinSet` aborts on drop [T3]. Async Rust has *no* sound scoped spawn: the scoped-task trilemma [A7] | **confirmed** | Valo owns its scheduler and has no borrows, so it gets Trio-style nurseries (w8: "a block does not end before its children") without the trilemma |
| 5 | Cancel only at waits; no `finally`; cleanup belongs to objects (LO §5) | tokio `abort()` takes effect "the next time it yields at an `.await`", and locals are dropped [T1] | **confirmed** | the same rule. Rust's known pain, the lack of *async* cleanup (async drop) [X3], is avoided because closing is done by the Host in Rust (`Drop for StdHost`) |
| 6 | A run succeeds whole or not at all; its transitions are undone, io stays | Rust has **cancel safety** as a documented, unchecked property per API; `select!` losers are dropped mid-work [X1, X2] | **confirmed with caveat** | Valo makes *state* transactional, which Rust cannot. The caveat is the same as Rust's: io already done is not undone (RS §5.2), so "send then fail" duplicates. R6 D6 and `send` queuing (D2) cover part of it |
| 7 | Several `on` arms in one block | `tokio::select!` / crossbeam `select!` [S8] | **confirmed** | the same idea as a declaration. Better: arms are not cancelled mid-run, because one event goes to one run |
| 8 | Natives block the whole program (decision 11) | tokio's first rule is "never block the executor": use `spawn_blocking` [T1]. rayon warns against blocking io inside its pool [R1] | **contradicted in spirit, defensible** | Valo chose visible commit points over responsiveness. The consequence (a slow native freezes every spinner) is accepted in LO decision 5. Rust's answer, *move blocking work to a thread pool*, maps onto Host jobs (`proc::start`, `proc::all`), which LO already proposes |
| 9 | Waits inside native callbacks are rejected (LO §4 a) | Lua: same error except with `lua_yieldk`/`lua_callk` continuations [L1]. Rust: a sync closure inside `Iterator::map` cannot `.await` either | **confirmed** | everybody has this wall. LO's later fix (b: `map` etc. as bytecode loops) equals Lua's continuation route |
| 10 | No futures as values, no `async fn` (LO decision 14) | Rust's futures are lazy values that need an executor, `Pin`, `Waker`, `Send` bounds; colouring forced second versions of `map` [A1, C1]; async closures only arrived in 1.85 [A10] | **confirmed** | Part I §9.2 rates this the least functional part of Rust |
| 11 | `par_map(xs, f)` rejected: "`f` cannot run on a thread" (LO §4, Q-S24) | rayon `par_iter` is Rust's most functional feature [R1]; Erlang copies messages between isolated heaps [E2] | **contradicted (as a permanent answer)** | true for today's `Rc` closures, but Part I §8.3 L3 shows a path: `Arc<Program>`, copy the immutable acyclic arguments, run pure `f` (S22 inference) on worker VMs |
| 12 | WASM needs `Vm::run` in a poll form (RS §13.1) | a `LocalExecutor` or `LocalSet` drives `!Send` futures on one thread [E1, T3] | **confirmed** | making the VM a future is the standard way. The scheduler already has the "idle = return" point |
| 13 | `later` / bundled changes after a frame (RS §5.1) | nothing in Rust's ecosystem. Rust apps mutate `&mut self` in `update` and draw after, so the problem never arises (Elm architecture, ratatui [U1]) | **not applicable** | it is a reactive-framework question (React, Solid, Flutter in 03), not a concurrency one. Rust's "draw after update" is decision 4's "forbid" option |
| 14 | Bounded queue per source, a full queue stops the Host reading (03 §6) | bounded channels (`sync_channel`, crossbeam `bounded`) give back-pressure; tokio `mpsc` is bounded by default | **confirmed** | measured in 03 (`fair.py`): taking turns gives a 0 ms key delay under a flood |

**Count:** 10 confirmed (2 with a caveat), 1 contradicted in spirit but defensible (8), 1 contradicted as a permanent answer (11), 2 outside Rust's scope.

---

## 3. What the Rust research adds that the notes do not cover

| Gap | What is missing | **PROPOSAL** |
|---|---|---|
| **CPU parallelism of Valo code** | RS/LO offer only io parallelism (Host jobs). A heavy pure computation can only run on one core | L3 from Part I §8.3: `par_map` for functions S22 infers as pure, run on worker VMs over a shared `Arc<Program>`, arguments copied. Measure copy cost against `f` cost first |
| **`Rc` → `Arc` cost** | never measured. Part I estimates "a few ns per clone/drop" | a micro-benchmark on `main` before choosing between L3-by-copy and L3-by-`Arc`. Copy needs no change to `Value` |
| **Owner of long-lived background work** | S33 has only "beside" children of an arm. LO decision 13 (kill a job when its block ends) and decision 2 (N jobs from a list) are open | every job belongs to a block. Something process-wide is an object opened in `main`'s header (`with jobs::pool() as bg:` **PROVISIONAL**), never truly detached as with Rust's dropped `JoinHandle` [S1, T2] |
| **Errors of beside-children** | R6 D4 adds a warning for `serve(c)?` ("an err of a child goes to `on ! e`"), but which block's `on ! e` gets it is not stated | the child's own `on ! e`, then the parent's (rule 21 "then the opener's, outwards"), stated explicitly for children. Rust loses them by default; Valo should not |
| **Cancelling Host threads** | LO §3 found that a reader blocked in `read` steals a byte from the next reader, fixed with `VTIME=1` + a stop flag. Sockets and pipes have no such fix yet | one Host rule: every source thread polls with a timeout or uses `mio` with a `Waker`, so closing a block always ends its threads (Rust's `CancellationToken` tree [T4] is the same shape) |
| **Timers** | `time::every` / `time::after` exist only as table rows (RS §13.3) | in the Host: `recv_timeout` on the one channel, with the nearest deadline as the timeout. No thread is needed |
| **Signals** | LO decision 8 proposes `signal-hook` | confirmed by Part I §7. It feeds the same channel as `os::signals()` events |
| **Async crate ecosystem** (HTTP, TLS) | RS lists `http::get` as a source but not how the Host implements it | a blocking client on a Host thread first. tokio inside the Host (Part I L2) only if many connections are needed. Invisible to Valo code |
| **Lazy streams** (Q-S23) | LO postpones pull iterators | Rust separates `Iterator` (pull, sync) from `Stream` (push, async) [B13, B17]. Valo already has the push form (open sources), so a pull form would be a separate, purely functional feature, not a concurrency one |

---

## 4. Where the Valo design is stronger than Rust

1. **No function colouring.** Any Valo function may contain a waiting `with`, and callers are unaffected (R6 D5: only `with` waits). Rust needs `async` on every caller [C1].
2. **Structured lifetimes for free.** L3 plus "tail position through calls" gives every child an owner. Rust gets this only for threads (`scope`), and async Rust cannot have it soundly [A7].
3. **Transactional runs.** A failed run undoes its transitions and goes to `on ! e` (rule 20–21). Rust's equivalent is careful cancel-safe code reviewed by hand [X2].
4. **Undo and history** (`@history`, RS §13.4) fall out of immutable versions. They do not exist in Rust's concurrency model at all.
5. **Deterministic order.** One outside event per cycle, internal before external, outer before inner, FIFO per source (rule 22–25). tokio's scheduler is deliberately unordered.
6. **Testing by scripting the Host.** `tui::script([...])` and `TestHost` replay events deterministically (R6 D7, RS decision 18). Rust async tests need a mocked clock and a runtime.
7. **Cheap context capture.** Captures are copied when a lambda is made (`value.rs:284-290`), so "clone the context" is the default, not a `clone()` + `move` + `Arc` ritual.

What Rust has and Valo does not (yet): real parallelism, a huge io ecosystem and zero-overhead execution. The first is §3's L3, the second goes into the Host, and the third does not matter at human event rates.

---

## 5. The four questions again, in the light of the notes

### Q1. Coverage: does the estimate change?

Slightly **upward for the language, downward for the first release**. The notes already contain the runtime that Part I calls L0 + L1, and LO shows that **all four live-output programs run with callbacks plus four runtime pieces** (LO §1). That is better than Part I assumed for L0. What is still missing: CPU parallelism (L3) and N jobs from a list (LO decision 2). **Estimate stays at ~85–90 %** of scripts, terminal tools and small servers, with LO's minimal path V1–V4 reaching the scripting half before any S33 syntax.

### Q2. Functional fit

The notes push further toward functional style than Rust does. Transitions are pure `on` lines, effects are inferred (S22, rule 41), state is values with versions. Part I's split holds: borrow Rust's *parallel and event machinery* (Host threads, channels, rayon inside natives), reject its *async surface*. LO decision 14 and RS decision 11 are the two places where that split was already made.

### Q3. Terminal UI: legible, compact, efficient

The full program in RS §8.2 (file sync, port listener with one child per peer, clipboard, prompt, undo, header/body/footer) is **~75 lines of Valo**. A Rust ratatui + tokio equivalent needs an `App` struct, an `Action` enum, a `select!` loop over `EventStream`, a `notify` channel, a `TcpListener` accept loop, a task per peer with a broadcast channel for new lines, and hand-written undo. By the pattern of the ratatui templates, that is several hundred lines. That count is an estimate, not a written program.

Measured efficiency (RS §13.2, LO): 100 rows of text in 16 µs; 24 styled lines in 0.6 ms; copy-update of a record beside a 10 000-element list in 24 µs; `==` of a 10 000 list in 18 µs. The concurrency layer is not the bottleneck: the task switch is 0.25 µs. Data structures are, which is why both Part I and RS §13.2 recommend persistent lists (`imbl` [D1]) and pointer-first equality.

The legibility cost is real and specific to the notes: a reader must know the cycle, `later`, "innermost block takes keys" (decision 6) and tail-position spawning (decision 5). Rust's explicit loop needs none of that. RS's answer is a debugger that explains "why did this arm run".

### Q4. Fire-and-forget versus a result

| | Rust | Valo per S33 + R6 | Remaining gap |
|---|---|---|---|
| **Fire-and-forget** | `spawn` + drop the handle: detached, may outlive its parent, errors lost [S1, T2] | a `with` in tail position (also through a call, R6 D4) runs beside, bounded by its parent (L3), errors to `on ! e` | a *computation* cannot be fired off, only a block with a source (Part I §9.4 A'). N children from a list need `proc::pool` or `on each` (LO decision 2) |
| **Result needed** | `JoinHandle.await`, `join`, `scope`, `JoinSet` | a `with` elsewhere waits and yields its last value (rule 8); one-shot sources (`http::get`, `time::after`); `waiting \| T \| err` fields (RS §6); `proc::all` (LO) | in an arm, waiting ends the run and commits (RS §5.3), so "later" values may differ: correct, but must be taught |
| **Err of the child** | `JoinError` / lost when detached | waiting: `?` works. Beside: `serve(c)?` gets a warning (D4) | which `on ! e` gets a beside-child's err: §3 above |
| **Cancel** | drop or abort, at `.await` | close the block, at a wait | jobs at block end: LO decision 13 recommends kill (SIGTERM, 1 s, SIGKILL) |

The notes' choice of **"by position, no keyword"** works because Valo has no detached tasks at all. The cost, named by R6 §8.4, is that `serve(c)` and `let x = serve(c)` behave very differently and only hover shows it.

### Decisions worth revisiting

| Decision | **PROPOSAL** | One-line reason |
|---|---|---|
| LO Q-S24 / §4: `par_map` "cannot run on a thread" | reopen as L3 for S22-pure functions, after an `Arc`-vs-copy benchmark | pure functions over immutable data are the one case where parallelism is safe by construction |
| LO 13: jobs at block end | keep **kill**, and add the rule "every background job has an owning block" | it is the lesson of Rust's detached `JoinHandle` |
| R6 D4 / RS 5: tail position through calls | keep, but warn on *every* call in tail position that may spawn, not only `?` | invisible concurrency is the remaining legibility risk |
| RS 11: natives block | keep, and add a Host-side `spawn_blocking` equivalent for slow natives (hashing, big reads) that turns them into one-shot sources | gives tokio's escape hatch without colouring |
| LO 11: waits in native callbacks | keep the error. Prioritise bytecode `map`/`each` (option b) once L3 exists, because `par_map` will need the same machinery | one implementation serves both |
| LO 2: N jobs from a list | `proc::pool` first, then `on each` | matches `JoinSet`: many children, one owner, results as events |
| RS §13.1 WASM poll form | design `Vm::poll` now, even if unused | it is the only seam an async runtime (L2) or the browser needs |

---

## 6. Sources for Part II

**Repository** (paths under `.memory/`): RS `considerations-reactive-state.md` §1–2, §5, §8.1–8.2, §11, §13.1–13.4 · LO `considerations-live-output.md` §1, §3, §4, §5, §11 (decisions 2, 4, 5, 8, 11, 13, 14) · `decisions-syntax.md` S22, S33 · `research-reactive-state/README.md` §1–9 · `reports/03-recalculation.md` §6 (queues, back-pressure, `fair.py`) · `reports/06-review.md` §2 (D2–D7), §3, §4 (rules 1–41), §6 (decisions 1–20), §8 · `web/w8-ceu-trio-with.md` (Céu `spawn` aborted with its block; Trio nursery waits for children; switching only at checkpoints) · `web/w6-loops-streams.md` (GenServer stop as a value, StateFlow, LiveView) · `vm/src/value.rs:284-290`.

**Web** (tags from Part I): [A4] [A7] [A10] [B13] [B16] [B17] [C1] [D1] [E1] [E2] [G4] [L1] [N1] [R1] [R2] [S1] [S5] [S8] [T1] [T2] [T3] [T4] [U1] [X1] [X2] [X3]. No new web searches were made for this part.
