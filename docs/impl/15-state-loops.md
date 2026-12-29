# 15. State loops

`@state` and `with` (S38). For users: [lang 11](../lang/11-states-and-loops.md). No opcode and no kind of value: a loop is a call of the native `state::run` with closures.

| Part | Code |
|---|---|
| syntax | `parser.rs`: `with_expr`, `defer_expr`, `on_expr` |
| bodies, `defer`, values of `set` → lambdas; `on` → `if` | `desugar.rs`: `loop_body`, `change` |
| open states, E0901–E0911 | `resolve.rs`: `state_set`, `changed` |
| calls of `state::mount`, `run`, `queue`, `later`, `changed` | `codegen.rs`: `with_loop` |
| scheduling, plain Rust behind `trait Driver` | `vm/src/state_loop.rs`: `Loop`, `run` |
| the VM's driver, sources, child loops | `vm/src/state.rs`: `VmLoop`, `Running` |
| sources | `compiler/src/std/tty.vl`, `time.vl`, `http.vl` |
| events, virtual clock | `vm/src/event.rs`, `ScriptHost` |

## 15.1 States

For each `@state` type the compiler makes a second record type `state<T>` with `current`, `previous`, `stack` (`chunk::StateType`). The constructor of `T` calls `state::new`; inside the methods of `T` a hidden constructor makes a plain `T`, so `commit` does not recurse. `set` outside a loop: `state::set`, `state::put`.

## 15.2 Frames

| Step | |
|---|---|
| STATE | test `while`; states stay fixed for the frame |
| BODY | `set` queues a `Change`, `defer` an `Item` (`Ready::Now`, `At(t)`, `Task(id)`); an equal `key` replaces |
| STACK | the items ready at its start; what they defer waits a frame. `immediate_set` drops the rest, but no task results |
| APPLY | the immediate changes if any, else all others, in order; `commit` once per changed state; all or nothing. Then **one** input event. Old values go into the history; a flag per field (`value::same`) says what changed |
| WAKE | a change or ready work: next frame; else `Driver::wait` for a timer, task or source; nothing can come: end |
| SETTLE | over 100 frames in a row without an outside cause: R1002 |

- Frame 0 counts all fields as changed; an input event all fields of its source (servers: only the field of its kind, `Loop::not_changed`).
- Errors leave the states as at the start of the frame; states close in reverse order on every end (`Driver::close`).
- The lambdas get `state<T>` records made for the call, with a hidden fourth value, the handle `(group, index)`; a stale one is R1003.
- `on s.a.b` is `state::changed(s, [i, j])` → `Loop::changed_path`.

**Sources**: a state of a standard `@state` type with a hidden mark (`("keys", ctrl_c)`, `("every", s)`, `("net", server, convert)`) set by a native such as `tty::keys_of`; `Loop::make_source` opens it. `VmLoop::wait` looks at keys, tasks, servers, ticks, then asks `Host::next_event`. Keys alternate with everything else (`keys_first`), the others take turns in rounds (`next_in_round`): nothing starves, nothing is merged. Servers are polled in 20 ms slices if there is something else to wait for. Raw mode is on while a key source is open; Ctrl+C there is `RuntimeError::exit(130)`.

**Child loops**: heads are evaluated only if `state::mount(body, key)` says so. `Running` holds one `Loop` for the root and all children, with a `Slot` per state and a `Group` per loop (identity: the body's function, the occurrence in the parent's body, `key`). A child runs one `child_frame` inline; `VmLoop::sweep` closes groups that were not reached (`close_group`). Deferred work of parents runs first. An `err` in a child goes to the root (`Running::failed`, `Vm::back_to`).

## 15.3 Tooling

Hover: `Resolved::state_keep`, `Resolved::open_states`. Debugger: *Loop* scope from `VmView::running_loop`, `state::summary`. The formatter needs nothing.

## 15.4 Tests

Invariants over random schedules: `vm/src/state_loop/tests.rs`. Programs: `golden/state/`, timed ones with `.events` on the virtual clock. Real terminal: `compiler/tests/tty.rs`.

## 15.5 Change points

| Change | Place |
|---|---|
| what a frame does, when a loop ends | `state_loop::run`, `frames`, `wake`, `apply` |
| source | a standard `@state` type + marking native; `Source`, `source_of`, `VmLoop::wait`, `Driver::input` |
| identity of child loops | `state::mount`, `Group` |
| option of `defer` | `defer_expr`, `ast::Defer`, `state::later`, `std/state.vl` |
