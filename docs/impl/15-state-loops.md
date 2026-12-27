# 15. State loops

Phase 10 (decision S38) added states and loops: `@state` types whose values
remember older values, and `with` loops that run code over states in **frames**,
with `on` lines, `defer`, `immediate_set`, sources (keys, clocks), tasks and child
loops. The language side is [chapter 11 of the manual](../lang/11-states-and-loops.md);
this chapter covers how it is built. Like tasks (§14), none of it adds an opcode or a
`Value` variant: a loop is a call of the native `state::run` with closures, and a
program without `with` runs no new code (S38 §3.10, invariant 8).

| Part | Code |
|------|------|
| syntax: `with … key=… while`, `defer(…)`, `on`, `@state` | `compiler/src/parser.rs` (`with_expr`, `defer_expr`, `on_expr`), `ast.rs` |
| loop lambdas, `on` → `if`, queued `set` | `compiler/src/desugar.rs` (`with`, `defer`, `on`, `loop_body`, `change`) |
| open states, E0901–E0911 | `compiler/src/resolve.rs` (`with`, `defer`, `state_set`, `changed`) |
| `state::mount`/`run`/`queue`/`later`/`changed` calls | `compiler/src/codegen.rs` (`with_loop`, `NArg`) |
| scheduling: frames, stack, apply, wake, settle | `vm/src/state_loop.rs` (`Loop`, `Driver`, `run`) |
| the VM's driver, sources, child loops | `vm/src/state.rs` (`Running`, `VmLoop`) |
| sources in valo | `compiler/src/std/tty.vl` (`keyboard`, `keys`), `time.vl` (`ticks`, `every`) |
| host events, virtual clock | `vm/src/event.rs`, `vm/src/host.rs` (`next_event`, `ScriptHost`) |
| tooling | `tooling/lsp/src/analysis.rs` (hover), `vm/src/debug.rs` (`running_loop`), `tooling/dap/` (Loop scope), TextMate `with-header` |

## 15.1 States

`@state(keep=N)` above a `def` makes the compiler build a second record type
`state<T>` (`current`, `previous`, `stack`) and link the two
(`chunk::StateType::{Value, States}`): record type arguments are erased, so there is
one record type per `@state` type rather than a generic one. The constructor of `T`
calls `state::new`; `s->set(…)` outside a loop calls `state::set`/`put`, which build a
new state through the `commit` hook (R1001 on an `err`). Inside the methods of `T`
its constructor makes a plain `T` (a hidden second constructor), so `commit` can
build values without recursing.

## 15.2 Frames

A `with` block (S38) runs as a **loop** of frames (`state_loop.rs`, 10.3).
The scheduling is plain Rust behind the `Driver` trait: the loop calls the
driver to run the body, a deferred item, a queued change and the `commit`
hook, and to wait for the host. The VM's driver runs closures (10.4); the
unit and property tests drive it with Rust values.

| step | what happens |
|------|--------------|
| STATE | the `while` condition; false → end. Open states stay fixed for the frame |
| BODY | `set`/`immediate_set` queue a `Change`, `defer` pushes an `Item` (`Ready::Now`, `At(t)`, `Task(id)`; a `key` replaces a pending item with an equal key) |
| STACK | the items ready at its start run in `defer` order; what they defer waits for the next frame. `immediate_set` stops it and drops what is ready (not task results) |
| APPLY | the immediate changes if any, else all the others, in order, each on the value built so far; then `commit` once per changed state; all or nothing. Then one input event. A changed state pushes its old value into its history (≤ `keep`); per field, a flag says whether it changed (`diff`, by `value::same`: total equality, pointers first, floats by bits) |
| WAKE | a change or ready work → next frame (looking at the host with a zero time limit when sources or tasks are open); otherwise `Driver::wait` until the next timer; nothing that could come → end |
| SETTLE | more than `SETTLE` (100) frames in a row with no input, due timer or finished task → R1002 |

Frame 0 counts every field as changed. An input event is a pulse: all its
state's fields count as changed, even when equal. Errors leave the states as
they were at the start of the frame; the states close in reverse order on
every end (`Driver::close`). `set`, `immediate_set` and `defer` while
changes are applied (from `commit`) are R1003.

**In the VM** (10.4, `state.rs`). `desugar.rs` turns the body and `while`
condition of a `with`, every `defer`, and the values of a `set` on a state
of the loop into lambdas (`LambdaOrigin::Loop`, `Change`); code generation
calls `state::run([a, b], cond, body)`, `state::later(x, work, after, key)`
and `state::queue(x, names, values, immediate)`. `state::run` pushes a
`Running` loop on `vm.loops` and drives it with `VmLoop`, which calls the
lambdas through `call_value` with one `state<T>` record per open state,
made for the call: `current`, `previous`, `stack`, and a hidden fourth value,
the handle `(loop number, index)` that `queue` and `later` look up (R1003
when the loop has ended). An `err` returned by any of them (or a `commit`
that rejects) is kept and ends the loop; `state::run` returns it.

`on s.a.b` (10.5) becomes, in `desugar.rs`, an `if` of `Changed` tests
joined by `and` (comma, guard) and `or` (stacked lines); the resolver turns
the path into field indexes, code generation into `state::changed(s, [i,
j])`, which asks `Loop::changed_path`: the flag of the outermost field, and
for a deeper path a comparison with the value before the last change
(`Open::before`).

**Sources and tasks** (10.7). `tty::keys()` and `time::every(s)` are valo
code in `std/tty.vl` and `std/time.vl` (now modules with code): each makes a
plain state of a std `@state` type (`keyboard`, `ticks`) and lets a native
(`tty::keys_of`, `time::every_of`) add a hidden fourth value that marks it:
`("keys", ctrl_c)` or `("every", s)`. `state::run` opens a marked state as a source
(`Loop::make_source`), records a `Source` per state in `Running`, and
switches raw mode on for keys (off in `Driver::close`, or as soon as the
input ends). `VmLoop::wait` looks, in this order, at a key that is there
(`Host::next_event` with no time left; not if the last call brought a key:
`keys_first`), at tasks that items wait for (`Loop::pending_tasks`,
`task::finished`, `task::wait`), at servers' events (below), at ticks that
are due (one per call: none is merged), then asks `Host::next_event` with
the time limit cut at the next tick. So keys and everything else take turns:
a loop with a tick, a request or a finished task always waiting still gets a
key after at most one of them, and a held key does not stop the clock.
Everything else is served in rounds (`VmLoop::next_in_round`): tasks, each
server and each clock (`Slot::served`) have one turn, in the order above,
before any has a second; a new round starts when nothing is left in this one.
A loop that keeps up starts one at every wait, so the rounds change the order
only when something would be held back. A key or tick becomes a `Pulse`, which
`Driver::input` turns into the source's next value (`count + 1`, `key`).
Raw mode makes no signal of Ctrl+C, so `VmLoop::wait` ends the program at the
key `ctrl-c` with `RuntimeError::exit(130)`, the way of `env::exit`: the states
close and the terminal is restored. `tty::keys(ctrl_c=true)` lets it pass as a
`Pulse`.
`defer(when=t)` passes `t` as the fifth argument of `state::later`
(`Ready::Task(t.id)`); when the task has ended, `Driver::work` calls the
work with the states and then the function it returns with the result.

*Servers* (11.5). `http::incoming(port)` marks a `listener` with
`("net", server, convert)`; `Source::Net` is polled through `Host::net`
(`NetOp::Next`): `VmLoop::wait` takes an event that is there before ticks (in a round),
blocks in `Next` when one server is all there is to wait for, and waits in
20 ms slices otherwise. `Driver::input` returns a field mask with the new
value, so a server's event changes `count` and its own field only
(`request`, `message` or `closed`, made by the valo `convert`), and
`Loop::not_changed` keeps those three unchanged in frame 0. Closing the
state closes the server. Under `--events` the network is `net::Fake`,
playing the script's client lines (see `docs/impl/07-virtual-machine.md`).

**Child loops** (10.8). Code generation evaluates the heads of a `with`
only if `state::mount(body, key)` says so (`with_loop`: a `TEST` and two
jumps), then calls `state::run(heads | none, cond, body, key)`. With no loop
running, that is a root loop as before. Called while a body runs (`Running::
bodies`), it is one frame of a child loop: `Running` holds one `Loop` for the
root and all its children, with a `Slot` per state (type, keep, source, and
the `Group` it belongs to) and a `Group` per loop (identity: the body's
function as the site, the occurrence in the parent's body, `key`). `mount`
finds the group or leaves a `Pending::New`; `run` opens its states
(`open_states`) and runs `child_frame` inline. After the root's body,
`VmLoop::sweep` closes the groups not reached (`close_group`: children
first, then states in reverse via `Loop::close_state`, whose places are
reused; `Loop::drop_items` takes their deferred items). Handles are `(group,
index)`, so a stale handle to a reused place is R1003. Deferred items carry
their group (`Deferred`) and its depth as rank: `take_ready` runs lower
ranks first. An `err` deep in a child unwinds as an internal error to the
root, which keeps the `err` in `Running::failed` and resets the VM's frames
(`Vm::depth`, `Vm::back_to`).


## 15.3 Tooling

| tool | what it does for loops |
|------|------------------------|
| `valo fmt` | nothing special: it re-indents by layout tokens, so stacked `on` lines and `defer` blocks keep their shape (`format.rs` test `loops_keep_their_shape`; every golden round-trips in `tests/fmt.rs`) |
| TextMate | `with`, `on`, `defer` are keywords; the `with-header` region colours `while` and `key=` only in a `with` header, since neither is a keyword |
| LSP hover | a `@state` type shows its decorator and what its states hold (`Resolved::state_keep`); a name of a `with` header shows `state<T>` and says that its `set` queues (`Resolved::open_states`) |
| DAP | open states are locals (records: `current`, `previous`, `stack`; the hidden handle has no field name, so it is not shown); a **Loop** scope (`VmView::running_loop`, `state::summary`) shows the frame, every open state of the loop and its children, and the counts of queued changes, deferred items and child loops |

## 15.4 Tests

| what | where |
|------|-------|
| scheduling invariants 1–5 over random schedules (proptest), ranks, closing | `vm/src/state_loop/tests.rs` |
| programs, by step | `compiler/tests/golden/state/{values,with,defer,on,immediate,sources,nested,errors,host}` |
| keys in a real terminal beside a fast clock, in a busy loop | `compiler/tests/tty.rs` |
| timed input | `<name>.events` next to a golden: `ScriptHost` plays keys and resizes on a virtual clock, so a golden that waits takes no time |
| hovers, Loop scope | `tooling/lsp/tests/smoke.rs` (`states`), `tooling/dap/tests/smoke.rs` (`loops_show_their_states`) |

## 15.5 Change points

| Change | Location |
|--------|----------|
| what a frame does, when a loop wakes or ends | `state_loop::run`, `frames`, `wake`, `apply` |
| a new source | a std `@state` type + a marking native; `Source`, `source_of`, `VmLoop::wait`, `Driver::input` |
| how a child loop is found | `state::mount` (identity), `Group` |
| what the debugger shows | `state::summary` |
| a new option of `defer` | `parser.rs` `defer_expr`, `ast::Defer`, `state::later` (and its header in `std/state.vl`) |
