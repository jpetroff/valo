# Rust concurrency research

Background from 2026-12-04 at `19298bb`. Sections 0–7 survey Rust. Section 8 relates the findings to Valo’s implementation. For current work, use the [active backlog](../notes/phase-8-backlog.md). The design decisions are in [phase 9](../notes/phase-9-concurrency.md) and [phase 10](../notes/phase-10-state.md).

## 0. A short glossary for readers who don't know Rust

| Rust word | What it means | Closest Valo idea |
|---|---|---|
| **ownership / move** | every value has exactly one owner. Assigning or passing it *moves* it: the old name can no longer be used | none needed: Valo values are immutable, so sharing is always safe |
| **borrow `&T` / `&mut T`** | a temporary pointer that must not outlive the owner. Many `&T` *or* one `&mut T`, never both | none |
| **`'static`** | "lives as long as it needs to": either owns all its data or only points at data that lives forever | every Valo value already behaves this way, because it is reference counted |
| **closure `move \|\| …`** | a lambda that *takes ownership* of the variables it captures | Valo lambdas: captures are **copied** when the lambda is created (`value.rs:284-290`, plan D5) |
| **`Rc<T>`** | a reference-counted pointer for **one thread**. The counter is a plain integer | all of Valo's heap values: `Str`, `List`, `Dict`, `Obj`, `Closure` (`value.rs:62-110`) |
| **`Arc<T>`** | the same with an **atomic** counter, so it is safe on several threads but costs a little more per clone and drop | shared Host state in phase 9 |
| **`Send`** | "a value of this type may be **moved** to another thread" | – |
| **`Sync`** | "a `&T` may be **shared** between threads" | – |
| **trait** | an interface; `impl Trait for Type` implements it | `def` methods, hooks |
| **`Future`** | a computation that can return a result when polled | Valo task handles identify worker jobs |
| **runtime / executor** | drives futures by polling them when ready | Valo uses a worker pool and a separate state loop |

Rust checks thread safety with `Send` and `Sync`. `Rc` implements neither [B16, N1]. Each Valo VM keeps its own `Rc` values.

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

Valo uses `Portable` to transfer snapshots of captures and results across threads. The receiving VM reconstructs its own values. See [phase 9.1](../notes/phase-9-concurrency.md) for the transfer rules.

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

Rust provides `Mutex<T>`, `RwLock<T>`, atomics and `OnceLock`. Valo uses `Arc<Mutex<…>>` for the shared Host. A state loop applies queued changes at the end of a frame.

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
- **`spawn_local` / `LocalSet`** (or `flavor = "local"`) runs `!Send` futures, such as ones holding `Rc`, on the current thread.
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

Lua requires a continuation to yield across a C function that has called back into Lua [L1]. Valo’s native callbacks can similarly nest the dispatch loop. See [callback behavior](../notes/considerations/live-output.md).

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

## 8. Valo implementation

### 8.1 VM observations at `19298bb`

| Fact | Where | Consequence |
|---|---|---|
| All heap values are `Rc` | `value.rs:62-110` | Valo values cannot go to another thread (`!Send`) |
| Values are immutable and acyclic, and closures **copy** their captures | `value.rs:23-37, 284-290` | "cloning the context" costs one counter increment per captured value. A child **cannot** see the parent's later changes, because it has a snapshot |
| The interpreter stores frames and values in vectors | `vm.rs:408` | A historical prototype measured 246 ns per resume–run–wait cycle and 400 B per waiting task. These figures do not measure phase 9 worker VMs. |
| Native callbacks nest `execute` | `vm.rs:1165-1186`, `MAX_REENTRY` = 200 | [I05](../notes/phase-8-backlog.md) covers bytecode loops for collections and comprehensions. |
| I/O goes through `&mut dyn Host` | `host.rs` | Tests can supply scripted input. |
| The native CLI starts a dedicated VM thread | `main.rs:204` | Its stack accommodates nested re-entry. |

### 8.2 What shipped

- **Worker VMs (S37)** run Valo bytecode on pool threads. A worker decodes the program and imports copied captures. `task::wait` blocks the caller, including inside native callbacks. The program waits for all tasks before exiting. Unobserved faults surface at shutdown.
- **State loops (S38)** process an event against a stable frame snapshot, then apply queued updates. `defer(when=t)` schedules work on task completion. A child loop belongs to its parent and closes first. A failed child propagates to the root.
- **Testing** uses a scripted Host and virtual time. The [phase 10 log](../notes/phase-10-state.md) lists the event, timing, nesting and error goldens. See [phase 9](../notes/phase-9-concurrency.md) for worker benchmarks.

## 9. Rust comparisons

### 9.1 Functional style

| Part | Fit | Why |
|---|---|---|
| `Iterator`, rayon `par_iter`, `rayon::join` | **very good** | `map` / `filter` / `reduce` over immutable data; parallel by changing one word |
| threads + `move` closures + channels | **good** | ownership transfer ≈ immutable message passing; no shared state needed |
| scoped threads, `rayon::scope` | **good** | lifetimes nest like expressions |
| `Future` as a value, combinators (`join`, `select`, `map`) | fair | futures compose like values, but `.await` reads imperatively |
| `async`/`await` with higher-order functions | **poor** | colouring: `map(xs, async_f)` needs a different `map`. Async closures only arrived in 1.85 |
| cancellation by drop, `select!` losers dropped | poor | invisible control flow, and the compiler does not check it |
| `Arc<Mutex<T>>` | **anti-functional** | shared mutable state |


### 9.2 Terminal event loop in Rust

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

### 9.3 Spawning with a cloned context in Rust

The two scenarios:

**A. Fire-and-forget.** The child gets a copy of the context, runs on its own and returns nothing to the parent. Example: log every line to a server, keep a connection alive, play an animation.

**B. Result needed.** The parent needs the child's value. Example: fetch 3 files, then show them; compute a hash in the background, then display it.


| | A. Fire-and-forget | B. Result needed |
|---|---|---|
| Code | `let c = ctx.clone(); spawn(async move { work(c).await });` | `let h = spawn(…); let v = h.await?;`, `JoinSet`, `thread::scope`, `rayon::join` |
| Context | must be cloned (`'static`), usually `Arc` | may borrow (scoped/rayon) or clone (tokio) |
| Lifetime | **unbounded**: may outlive its parent; killed only when the runtime or process ends | bounded by the `await` / `join` |
| Errors | **lost** unless sent somewhere by hand | returned to the parent as `Result` |
| Cancellation | requires a separate handle or token | dropping a Tokio `JoinHandle` detaches the task, dropping a `JoinSet` aborts its tasks |
| Back-pressure | none: easy to spawn too many | natural, since the parent waits |
| Testability | hard: the effect happens "sometime" | easy: a value comes back |

Rust makes A the easiest thing to write and the hardest thing to get right. That is matklad's "join your threads" argument [S3] and the reason the async ecosystem keeps adding `JoinSet`, `TaskTracker` and `CancellationToken`.

## Sources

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

**Repository** · `vm/src/value.rs`, `vm/src/vm.rs`, `vm/src/host.rs`, `compiler/src/main.rs`, [terminal study](../notes/considerations/live-output.md), [S37 and S38](../notes/decisions.md). Earlier state research is indexed under [phase 10 sources](../notes/phase-10-state.md#sources).
