# 7 Virtual machine

**Abstract.** The VM is a fetch–decode–execute loop over a single growable
value stack partitioned into per-frame register windows. Calls between
valo functions push frames without Rust recursion; tail calls and own
loops reuse frames. Values are immutable and reference-counted. All
arithmetic is checked; every failure is a `RuntimeError` with a trace,
never a panic. Built-ins may call back into valo through a bounded nested
dispatch loop. All effects go through the `Host` trait.

Files (`vm/src/`): [`vm.rs`](../../vm/src/vm.rs),
[`value.rs`](../../vm/src/value.rs),
[`builtins.rs`](../../vm/src/builtins.rs),
[`signature.rs`](../../vm/src/signature.rs),
[`text.rs`](../../vm/src/text.rs), [`format.rs`](../../vm/src/format.rs),
[`json.rs`](../../vm/src/json.rs), [`host.rs`](../../vm/src/host.rs),
[`tty.rs`](../../vm/src/tty.rs), [`state.rs`](../../vm/src/state.rs),
[`state_loop.rs`](../../vm/src/state_loop.rs).

## 7.1 State and frame layout

```rust
pub struct Vm<'h> {
    stack: Vec<Value>,                     // all registers of all frames
    frames: Vec<Frame>,                    // call stack; last = running
    globals: Vec<Option<Value>>,           // None = not yet set (internal state, not `none`)
    global_names: Vec<Rc<str>>, global_builtin: Vec<bool>,
    host: &'h mut dyn Host,
    options: Options,                      // { trace_exec }
    hook: Option<&'h mut dyn DebugHook>,   // debugger (§13)
    types: Vec<TypeDesc>, natives: Vec<FnSig>,
    lines: Option<LineTable>,              // built only when a hook is set
    native_marks: Vec<(NativeId, usize)>,  // running built-ins and their frame depth (traces)
    reentry_depth: usize,                  // nested dispatch loops (≤ MAX_REENTRY)
}

struct Frame {
    closure: Rc<Closure>,  base: usize,  pc: usize,
    tail_calls: u32,                       // frames replaced by tail calls / LOOP (traces)
    reentry: bool,                         // entered via call_value: RETURN ends the nested loop
    ret_checks: Vec<Rc<Proto>>,            // return types still owed after tail calls (§7.5)
}
```

```text
value stack
 ┌────────┬─────┬─────┬───┬──────┬───────────┬──────┬──────┬───┐
 │ <main> │ R0  │ R1  │ … │ R[A] │ R[A+1]    │ …    │      │   │
 │ closure│     │     │   │ = g  │ = arg 0   │      │      │   │
 └────────┴─────┴─────┴───┴──────┴───────────┴──────┴──────┴───┘
   base−1   base=1          │      ▲ base' = base + A + 1
                            │      └─ callee window: R0' = arg 0, R1' = arg 1, …
                            └─ callee's function slot (base' − 1); RETURN writes the result here
```

Slot `base − 1` holds the running function (Lua convention), so
arguments are passed in place without copying. `Vm::run(&Program)`:

1. fill global slots of natives with `Value::Native(id)` (`GlobalKind`);
   user slots stay `None`;
2. if a hook is attached, build the `LineTable`;
3. for each of `inits`, then `main` (`run_top_level`): clear the stack,
   size it to `1 + num_regs`, push the only frame (`base = 1`), `execute`.
   On error: `debug_error` (hook), then `unwind` (trace) — §8.4.

Modules are not called from `<main>`; each runs as the sole frame, which
is how `TRY` detects top level (R0601). Globals persist across them.

## 7.2 Values

| `Value` variant | Payload | Printed | Notes |
|-----------------|---------|---------|-------|
| `Unit` | — | `()` | initial register content |
| `Bool`, `Int(i64)`, `Float(f64)` | inline | `true`, `42`, `1.0` | floats via `{:?}`: always show a fraction/exponent, `inf`, `NaN` |
| `None` | — | `none` | optionals are plain values or `none` (S9) |
| `Missing` | — | — | internal: omitted argument; never reaches user code |
| `Native(NativeId)` | index into `NATIVES` | `<native print/1>` | type `function` |
| `Closure(Rc<Closure>)` | `{ proto, captures: Box<[Value]> }` | `<fn fact/1>` | type `function` |
| `Str(Rc<str>)` | UTF-8 | text; `repr` quotes/escapes | |
| `Regex(Rc<Re>)` | compiled regex | `re'…'` | S24 |
| `List(Rc<Vec<Value>>)` | | `[1, 'a']` | in-place growth when unshared (`Rc::make_mut`) |
| `Tuple(Rc<[Value]>)` | | `(1, 'a')`, `(1,)` | |
| `Dict(Rc<Dict>)` | `IndexMap<Key, Value>` | `{'k': 1}` | insertion-ordered; `Key` only from str, int, bool or tuples of these (R0206) |
| `Obj(Rc<Obj>)` | record type + fields; a class has one field | `disk(host='nas')`, `json({…})` | `Value::unwrapped` exposes a class's wrapped value |
| `Ok(Rc<Value>)`, `Err(Rc<ErrVal>)` | result | `ok(1)`, `err('x')` | `ErrVal { payload, context, origin: Site, propagated: Vec<Site> }` |

Memory management is `Rc` only: immutable values in a strict language
cannot form cycles (D3); a closure never captures itself (`GETSELF`), and
a `Current` capture points outward only. `Value::clone` and `Value::store`
(register write) are hand-written so scalar cases avoid a call.
`type_name` gives message names; derived `PartialEq` is for tests — the
language's `==` is `values_equal`.

## 7.3 Dispatch loop

```text
loop:
    if hook: debug_line()?                     # may block (paused) or abort (R0801)
    frame = frames.last_mut()
    instr = proto.code[frame.pc]; frame.pc += 1    # pc advanced before execution
    op = instr.op()?                           # invalid byte → R0901
    ra = base + A
    match op { … }                             # one arm per opcode
    if trace_exec: trace_instr()               # "[<main>] 0002 ADD 0 0 1 | R[0]=3" to stderr
```

- `pc` is incremented before execution: jumps are relative to the next
  instruction; the failing instruction is `pc − 1`.
- The running `Rc<Proto>` is cloned per instruction (a counter increment)
  so the prototype can be read while `self` is borrowed mutably.
- Every fallible operation returns `Result`; `?` leaves the loop.
  `expect` guards only internal invariants. Jump targets outside the code
  and register indices out of range are R0901.
- `match` over a dense `#[repr(u8)]` enum compiles to a jump table
  (cf. `switch` in Lua's `lvm.c`).

## 7.4 Arithmetic and comparison semantics

Defined once in `arith` (type dispatch), `int_arith`, `float_arith`,
`values_equal`, `less` (D8–D10):

| Operation | Rule |
|-----------|------|
| `+ - *` on ints | `checked_*`; overflow → R0101 |
| `//`, `%` on ints | floor division / floor modulo (result has the divisor's sign): `-7 // 2 = -4`, `-7 % 3 = 2`, `7 % -3 = -2`; divisor 0 → R0102; `i64::MIN // -1` → R0101; `i64::MIN % -1 = 0` |
| `**` on ints | checked; negative exponent → R0104; `(±1) ** huge` handled beyond `u32` |
| `-x` | checked (`-i64::MIN` → R0101) |
| floats | IEEE (`inf`, `NaN`), but `//`/`%` floor like ints and a zero divisor is R0102 |
| `/` | the only mixed operator: ints converted, result always float (`7 / 2 = 3.5`) |
| other int/float mix | R0201 with a hint (no implicit conversion) |
| `+` on str, list | concatenation; `*` str/list by int: repetition, size-checked (R0105) |
| `==`/`!=` | same type required (R0201), except any value vs `none`; lists/tuples elementwise; dicts ignore order; records of one type by fields; results by content; functions → R0205 |
| `<`/`<=` | int, float, str (code point order); same type without order → R0205; different types → R0201 |
| `TEST`, `ASSERT`, `NOT`, `and`/`or` | bool required (R0203 / R0201); no truthiness |
| operands of a record/class | `Vm::operator` calls the method named like the operator (`fn +`, `fn <`) |

Floor adjustment from Rust's truncating division:

```rust
OpCode::IDIV => { let q = x.checked_div(y)?; if x % y != 0 && ((x < 0) != (y < 0)) { q - 1 } else { q } }
```

Property tests: `add_sub_mul_match_checked`; `floor_div_mod_identity`
(`(x // y) * y + x % y == x` in 128-bit, remainder sign and magnitude).

**Text.** Text operators are natives in `text.rs` (`Pat` = str or regex);
a wrong operand type is R0201 with the operator's spelling.
`TextPattern::values` fills pattern holes by cutting the fixed prefix and
suffix and then matching the remaining fixed texts left to right — linear,
and complete (no other hole assignment succeeds where it fails). Format
specs: `vm/src/format.rs`.

## 7.5 Type checks

`find_mismatch(v, ty, env, path) -> Option<&Value>` (used by `CHECKTYPE`,
`ISTYPE`, `RETURN`, and by the compiler for literals):

- scalars by tag, strictly (`int` is not `float`); `Any` and `Var` accept
  all;
- `list<T>`, tuples, `dict<K, V>` element by element, recording the path
  (`element [2][2]`); `T | none`; `T ! E` (any `err`; `ok(v)` needs `v: T`);
- `Named` aliases are checked as their target; records/classes by
  `TypeId`; on a union mismatch where one member fits from the outside, the
  message names the inner part;
- function types (S32, `signature.rs`): `fn_fits` compares the declared
  signatures (`Proto::sigs`, `Program::natives`) — parameters
  contravariantly, result covariantly, type variables by matching
  (`Fit::vars`). Types, not values, are compared, and only at the check;
  `CALL`/`GETUPVAL` do not re-check. A dispatcher has one signature per
  member.

**Return types and tail calls.** `do_return` checks the running
function's `ret_type` and every prototype in `Frame::ret_checks` — the
annotated functions this frame replaced by `TAILCALL` to a *different*
function. Entries are deduplicated by prototype, so self and mutual tail
recursion keep the list bounded (golden `types/annotations/ret_tail`: 100 000 tail
calls). Plain calls leave it empty (no allocation). The R0204 trace still
shows the returning function.

## 7.6 Calls, tail calls and loops

```mermaid
sequenceDiagram
    participant C as caller frame
    participant VM as Vm::execute
    participant G as callee frame
    C->>VM: CALL A B (R[A] = g, args R[A+1..=A+B])
    alt g is Closure
        VM->>VM: check required ≤ B ≤ arity (else R0207), pad with Missing to arity+accs
        VM->>G: push Frame { base: base+A+1, pc: 0 }, grow stack to base'+num_regs
        G->>VM: RETURN X
        VM->>C: stack[base'−1] = R'[X], check ret types, pop, truncate stack
    else g is Native
        VM->>VM: move args into Vec (D12), pad Missing, call fn(&mut Vm, Vec#lt;Value#gt;)
        VM->>C: R[A] = result (no frame, errors reported at the call)
    else
        VM->>C: R0202 not callable
    end
```

| Mechanism | Behaviour |
|-----------|-----------|
| limits | `MAX_FRAMES = 200 000` frames, `MAX_STACK = 2²⁰` slots → R0301 |
| `TAILCALL A B` | move callee + args down to `base−1…`, reuse the frame (`pc = 0`, new closure, `tail_calls += 1`), truncate the stack to the new window: constant memory. A native in tail position is called normally, then the frame returns its result (`do_return`) |
| `CALLOWN`/`TAILOWN` | pass parameters and accumulators; skip the argument-count check (A2). Every other call pads accumulators with `Missing`, so the prologue initialises them |
| `LOOP A B` | `R[0..B] = R[A..A+B]`, all other registers set to `()` (no stale second reference to a list); `tail_calls += 1`; a following `JMP` returns to the body |
| `TAKE A B` | `MOVE` that leaves `()` behind |
| `RETURN` | truncates the stack to the caller's window, freeing temporaries immediately |

## 7.7 Closures, results, collections, objects, hooks

| Opcode | Runtime behaviour |
|--------|-------------------|
| `CLOSURE A Bx` | build `Closure { proto: protos[Bx], captures }` copying one value per `upvals` entry from `Reg(r)` / own `Upval(i)` / `Current` |
| `GETUPVAL A B`, `GETSELF A` | read `captures[B]` / the running closure |
| `TRY A B C` | `ok(v)` → `R[A] = v` (unwrapped without copy if unshared); `err` → push `Site` (fn, span) to `propagated` via `Rc::make_mut`, then `do_return(err)`; at top level → R0601 with the history (`RuntimeError::trail`); other → R0208 unless `C = 1` |
| `NEWLIST`/`NEWTUPLE`/`NEWDICT` | move registers into the collection; bad key → R0206 |
| `INDEX A B C` | list/tuple/str by int in `0..len` (no negative indices), dict by key; failure → R0401 with `RuntimeError::access` (index, len) |
| `GETFIELD A Bx` | `vm::field`: dict keys or record fields (R0401 with did-you-mean) |
| `NEWOBJ A Bx` | record of type `Bx` from `R[0..]`, or class around `R[0]` |
| `METHOD A Bx` | look up `K[Bx]` in the type of `R[A+1]`; built-in types use natives named `TYPE->name` (`builtins::native_method`); a class may delegate to its wrapped value, which then replaces `R[A+1]`; none → R0211 |
| `ISTYPE`/`UNPACK`/`MATCHTEXT` | test and skip the following `JMP` on success; `MATCHTEXT` writes the holes to `R[A], R[A+1], …` |

**Special methods (C3, S36).** `Display` cannot run valo code, so `print`,
`str`, `CONCAT` and `ECHO` use `Vm::display`, which calls `Value::show`
and asks `Vm::hook` for the `str` method of every record/class it meets.
Messages and the debugger use plain `Display`. `Vm::hook_with` returns
`None` immediately for non-objects, so built-in values pay nothing.

| Hook | Caller |
|------|--------|
| operator methods (`+`, `<`, …) | `arith`/`less` via `Vm::operator`; `sort`, `min`, `max` via `Vm::less_than` |
| `fn []` (`INDEX_METHOD`) | `INDEX` |
| `fn -()` (`NEG_METHOD`) | `NEG` |
| `len contains get int float slice head last` | the corresponding natives |
| `iter` | `list_arg`, hence every list built-in and comprehension |
| `json` | `json::encode` via `json_ready` |

All hooks run through `call_value` and therefore nest at most
`MAX_REENTRY` deep.

## 7.8 Built-ins, callbacks and standard modules

`builtins::NATIVES: &[NativeDef { name, params, effect, f }]` (87 entries;
global slots `0..87`). Names may be namespaced: `int::parse` (namespace of
a built-in type), `fs::read` (standard module), `str->trim` (method of a
built-in type). A native receives its arguments by value (moved off the
stack), so an unshared list can be mutated in place (`append`).

**Callbacks** (D7). `Vm::call_value(f, args)` places `f` and its
arguments above the current stack top as a call window, pushes a frame
with `reentry = true` and runs `execute` recursively; that frame's
`RETURN` (or a tail call that kept the flag) ends the nested loop.
`native_marks` records each running native with its frame depth so that
`unwind` inserts `<native map>` between a callback's frames and its
caller. Nesting is capped at `MAX_REENTRY = 200` (R0301); the CLI and the
debugger run the VM on a thread with `VM_STACK_BYTES = 64 MiB` of stack.
`Vm::current_site` gives `err(…)` its origin (natives have no frame, so
the innermost frame is the caller).

**Headers.** Types and documentation of natives live in the compiler as
valo headers, `compiler/src/std/*.vl` (bodiless `pub fn read(path: str)
-> str ! err`, permitted only in headers), embedded and parsed by
`headers.rs`; a test keeps them in step with `NATIVES`. They drive E0401
for literal arguments, LSP hover and signature help. Natives still check
their arguments at run time (R0206).

**Standard modules with valo code** (C4, X4). `std/json.vl` defines
`json::value`, the class `json` and its methods, and declares the natives
`json::parse`, `encode`, `minify`, `indent`, `escape`, `unescape`
(`vm/src/json.rs`: a `serde_json` `Visitor` builds values directly to
preserve key order; `json_ready` replaces records/classes having a `json`
method before encoding; `minify`/`indent` only rewrite whitespace between
tokens). `std/tree.vl` is pure valo: walks are `@tail`/`@acc` loops over
linked records, not recursion through `map` (which would hit
`MAX_REENTRY` on deep trees); results grow as accumulators moved by
`TAKE`. Std modules load like imported files (`<std>/NAME.vl`); the
debugger shows their frames but never stops in them.

## 7.9 Host

```rust
pub trait Host {
    fn write_stdout(&mut self, s: &str) -> io::Result<()>;
    fn write_stderr(&mut self, s: &str) -> io::Result<()>;
    fn read_line(&mut self) -> io::Result<Option<String>>;           // None = EOF
    fn read_file(&mut self, path: &str) -> io::Result<String>;
    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()>;
    // defaults: no variables, no terminal
    fn env(&self, name: &str) -> Option<String>;
    fn is_terminal(&self, stream: Stream) -> bool;
    fn size(&self) -> Option<(u16, u16)>;                            // columns, rows
    fn is_raw(&self) -> bool;
    fn enter_raw(&mut self) -> io::Result<()>;
    fn leave_raw(&mut self) -> io::Result<()>;
    fn read_key(&mut self) -> io::Result<Option<String>>;
    fn flush(&mut self) -> io::Result<()>;
    // 10.1: wait for a key (raw mode), a resize, a task's end, or time
    fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event>;
    fn notifier(&mut self) -> Option<Notifier>;                     // tasks report here
    // … time, commands, share (S37)
}
```

| Implementation | Behaviour |
|----------------|-----------|
| `StdHost` | process streams; stdout buffered, flushed before any stderr write, before reading a line or key, on leaving raw mode, and by the CLI at exit; `Drop` restores the terminal |
| `TestHost` | in-memory stdout/stderr, scripted stdin lines and keys, variables, window size, in-memory file system |
| `DapHost` (`tooling/dap/src/host.rs`) | output → DAP `output` events; stdin at EOF; no terminal; adapter's environment; `next_event` sees tasks and time, no keys |
| `ScriptHost` (`valo run --events FILE`) | `StdHost` output with `TestHost` keys, size and virtual clock: golden tests of programs that wait |

**Events** (10.1, `event.rs`). `next_event(timeout)` returns `Key`,
`Resize`, `TaskDone(id)`, `Timeout`, `InputEnd` (raw mode, input ended) or
`End` (no limit and nothing can happen). `StdHost` polls stdin (in raw mode)
and a wake pipe that the task runtime writes when a task ends
(`Notifier`), in slices of 0.1 s so that it notices a new window size
(no SIGWINCH handler). `TestHost` plays a `Script` of timed events on a
**virtual clock**: waits, `time::sleep` and `time::now` move or read the
clock, so goldens with `<name>.events` are fast and exact; a running task
stops the clock until it ends (tasks take no virtual time).

**Terminal** (S35, `tty.rs`). Raw mode via `tcsetattr` (`rustix`):
`enter_raw` saves the settings, `leave_raw` restores them; the native
`tty::raw(f)` brackets `f` even if it fails. `OPOST` stays on, so `\n`
still becomes `\r\n`. `decode` (pure) maps byte sequences to key names
(`ESC [ A` → `up`); after a lone `ESC` the reader waits 0.1 s
(`VMIN=0`, `VTIME=1`) to distinguish the Esc key. `Input` is the single
reader of stdin shared by `read_line` and `read_key`, reading keys byte by
byte so unread input stays for the next program. `width` counts display
columns (`unicode-width`) excluding escape sequences. Non-Unix: no raw
mode yet.

Host failures (closed stdout, `read_key` outside raw mode) are R0501. The
single effect interface is the basis for planned hosts that trace,
simulate (`--dry-run`), record (`--record`) or replay (`--replay`)
effects (§13.6).

## 7.10 Loops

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
`("keys",)` or `("every", s)`. `state::run` opens a marked state as a source
(`Loop::make_source`), records a `Source` per state in `Running`, and
switches raw mode on for keys (off in `Driver::close`, or as soon as the
input ends). `VmLoop::wait` looks, in this order, at tasks that items wait
for (`Loop::pending_tasks`, `task::finished`, `task::wait`), at ticks that
are due (one per call: none is merged), then asks `Host::next_event` with
the time limit cut at the next tick. A key or tick becomes a `Pulse`, which
`Driver::input` turns into the source's next value (`count + 1`, `key`).
`defer(when=t)` passes `t` as the fifth argument of `state::later`
(`Ready::Task(t.id)`); when the task has ended, `Driver::work` calls the
work with the states and then the function it returns with the result.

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

## 7.11 Change points

| Change | Location |
|--------|----------|
| execute a new opcode | `Vm::execute` |
| int/float arithmetic | `int_arith`, `float_arith`; dispatch `arith` |
| `==`, `<` | `values_equal`, `less` |
| calls | `Vm::call`, `Vm::tail_call`, `LOOP` arm, `Vm::do_return`, `Frame` |
| what an annotation accepts | `find_mismatch`, `chunk::Type`; function types: `signature.rs` |
| new built-in | function + entry appended to `NATIVES` (`builtins.rs`); declare type/docs in `compiler/src/std/` |
| limits | `MAX_FRAMES`, `MAX_STACK`, `MAX_REENTRY`, `VM_STACK_BYTES` |
| new effect | `Host` method + `StdHost`, `TestHost`, `DapHost` |
| keys, raw mode, text width | `tty.rs` |
| what a loop frame does, when it wakes or ends | `state_loop::run`, `frames`, `wake`, `apply` |
| a new source of a loop | std `@state` type + marking native; `Source`, `source_of`, `VmLoop::wait`, `Driver::input` (`state.rs`) |
| number formatting | `impl Display for Value` |
