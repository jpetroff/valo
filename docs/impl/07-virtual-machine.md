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
[`collect.rs`](../../vm/src/collect.rs),
[`codec.rs`](../../vm/src/codec.rs),
[`signature.rs`](../../vm/src/signature.rs),
[`text.rs`](../../vm/src/text.rs), [`format.rs`](../../vm/src/format.rs),
[`json.rs`](../../vm/src/json.rs), [`host.rs`](../../vm/src/host.rs),
[`net.rs`](../../vm/src/net.rs),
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
arguments are passed in place without copying. `Vm::run(program)`:

1. fill global slots of natives with `Value::Native(id)` (`GlobalKind`);
   user slots stay `None`;
2. if a hook is attached, build the `LineTable`;
3. for each of `inits`, then `main` (`run_top_level`): clear the stack,
   size it to `1 + num_regs`, push the only frame (`base = 1`), `execute`.
   On error: `debug_error` (hook), then `unwind` (trace) — §8.4.

Modules are not called from `<main>`; each runs as the sole frame, which
is how `TRY` detects top level (R0601). Globals persist across them.

**Called from outside** (12.2). An application starts a program once and then
calls its public functions: `Vm::init(program)` runs the top-level code,
`Vm::invoke(slot, args)` calls the function in the slot of an `Export`. Each
call starts and ends with empty `stack`, `frames`, `native_marks` and `loops`;
globals stay. A fault leaves with its trace and the program can be called
again; `env::exit`, a failed start and a panic of the host close it
(`Phase`). A `?` in the called function returns the `err` to the caller
(`Vm::invoked`), where a top-level or task `?` ends the run with R0601.
There are no tasks: `init` removes the capability. The VM holds
`Rc<Program>`, so starting one of a program that is already decoded costs
its globals and its top-level code. Tests: `compiler/tests/invoke.rs`.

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

`builtins::NATIVES: &[NativeDef { name, params, effect, f }]` (205 entries after 11.7;
global slots `0..205`). Names may be namespaced: `int::parse` (namespace of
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

**Codecs, dates, random numbers** (11.7, `codec.rs`). No crates: base64
(also the WebSocket handshake's), hex and percent encoding of a str's UTF-8
bytes (decoding back to a str is an `err` unless the bytes are UTF-8);
`time::iso`/`parse_iso` over `civil_from_days`/`days_from_civil` (Howard
Hinnant's algorithms; offsets are parsed, no zone database); `random` is
wyrand with its state in `Vm::rng`, seeded at first use by `Host::seed`
(time, pid and a per-VM counter, so tasks differ; `TestHost` and the
`--events` host give a fixed seed), ranges by multiplying (`below`: a
128-bit product, no division bias worth a loop).

**Collection helpers** (11.3, `collect.rs`). The lodash-like prelude
functions (`zip`, `find`, `uniq`, `group_by`, `partition`, `take`, …, the
deep paths `get_in`/`set_in`/`update_in`) and the dict and list methods
of 11.3 (`merge`, `pick`, `union`, `insert`, …) are natives listed at the
end of `NATIVES`. Sequences come through `builtins::sequence` (list, tuple,
str, or an `iter` hook; the resolver's `hooks_of` names them so E0404 does
not fire for a record with `iter`). Every predicate goes through one loop,
`scan`, which stops at the first answer that settles the result (`any`,
`all`, `find`, `take_while`). "The same value" (`uniq`, `union`,
`intersect`) is `Seen`: dict keys by hash (a `Dict` used as a set, no new
map type), anything else by `values_equal` against each value seen, and
values of different types are never the same. Results are new values;
`set_in` copies only the containers along the path (`Rc::make_mut`).
Size: these 39 natives cost ~56 KB of text; shared out-of-line helpers
(`scan`, `distinct`, `part`, `three` instead of `try_into().expect`, which
pulled in the `Debug` code of `Value` and `Proto`) took the first cut from
+125 KB to +76 KB.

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
    // 11.1: the program and its environment (`env`)
    fn vars(&self) -> Vec<(String, String)>;                        // any order; env::vars sorts
    fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()>;
    fn main_file(&self) -> Option<String>;
    fn args(&self) -> Vec<String>;
    fn pid(&self) -> i64;
    fn cwd(&self) -> io::Result<String>;
    fn platform(&self) -> &'static str;
    // 11.2: every other file operation, one enum (`vm/src/files.rs`)
    fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut>;
    // 11.4: HTTP servers and WebSockets, one enum (`vm/src/net.rs`)
    fn net(&mut self, op: NetOp<'_>) -> io::Result<NetOut>;
    // … time, commands, share (S37)
}
```

New effects get a default that says `Unsupported`. A program never gets
there: `Vm::call` asks first (below).

**Capabilities** (12.8, `capability.rs`). A `Cap` names a part of the standard
library a build, a target or a host may lack; `NativeDef::cap` says which one a
native needs, and `None` means it works everywhere. The compiler records what a
program can reach in `Program::needs` (`capabilities.rs`, after code
generation) and reports E0508 for what its `Target` lacks. `Vm::run` compares
`needs.required` with `Caps::here()` (cargo features ∩ operating system) ∩
`Host::capabilities()` − `Options::deny` before any code runs, and `Vm::call`,
the one place that calls a native, refuses the rest with R0502 (only
capabilities compiled as optional get that far). `Host::capabilities` is empty
by default. Every capability is a cargo feature. The table `NATIVES` is the
same in all builds, since a `NativeId` is a position in it: a native that is
left out points to `left_out` (`gate`), and the linker drops its code.

`fs` is one method over `FsOp` (exists, stat, list, append, mkdir,
remove, rename, copy, chmod, touch, absolute, temp_dir, open, read_line,
write, close) instead of sixteen trait methods; `files::run` is the real
version that `StdHost` and `DapHost` share. Open files are numbers into a
`files::Handles` table (`Arc<Mutex<…>>`), which `share` hands to tasks, so a
`fs::file` record works in a task too; `std/fs.vl` wraps the numbers in the
record and its methods, like `task` and `proc`. `env::set` changes a list
of overrides in `StdHost` (not the process: `set_var` is `unsafe`), which
`env::get`/`vars` read and every command gets.

**Network** (11.4, `net.rs`, cargo feature `net`, on by default). `net` is
one method over `NetOp` (listen, next, reply, upgrade, send, close a
socket, close a server); `net::run` is shared by `StdHost` and `DapHost`,
and no other host offers `net`. A server is a listener thread and
a thread per connection; they never touch the VM. A connection reads a
request (`httparse`; head ≤ 64 KiB, `Content-Length` body ≤ 8 MiB,
chunked → 411, `Expect: 100-continue` answered), puts it in the server's
inbox (a `Mutex<VecDeque>` + `Condvar`) with a channel for its answer, and
waits on that channel; the VM thread takes events with `Next` (blocking up
to a time limit) and answers with `Reply` or `Upgrade`. After `Upgrade`
the same channel carries what the program sends on the WebSocket: the
connection thread writes the `101` handshake (`Sec-WebSocket-Accept` by
`sha1_smol` + base64 here; `tungstenite`'s handshake feature would pull in
the `http` crate), then reads frames with `tungstenite` (default features
off) with a 20 ms read limit, sending queued messages between reads.
Request and socket numbers are the same (a socket keeps its request's
number); servers live in a `net::Servers` table shared with tasks. Without
the feature, `net::run` says "this build has no network" and no network
crate is linked. `std/http.vl` wraps the numbers in the records `server`,
`request`, `socket`, `event`, `response`, and writes `serve`, `route`,
`reply` in valo.

*As a source* (11.5): `http::incoming` marks a `listener` state with
`("net", server, convert)` (`state::listener_of`, like `tty::keys_of`), and
`state::run` opens it as `Source::Net`. `VmLoop::wait` looks at every open
server with `Next` and time limit 0 before ticks, keys and tasks; with one
server and nothing else to wait for it blocks in `Next` until the next
tick or the `while` deadline; with more, the wait goes in slices of 20 ms
(`NET_SLICE`). An event becomes a `Pulse` with `What::Net`; `input` calls
`convert` (valo: the `request`, `message` or `socket` record) and sets
that field and `count`. `Driver::input` returns a mask of the fields the
event changes, so a message is not a change of `request`; the loop clears
those flags of a new server's state in frame 0 (`Loop::not_changed`).
Closing the state (`close_group`, `VmLoop::close`) closes the server.
`NetOut::Ended` (from `net::Fake` only) ends the source.

*Scripted* (`net::Fake`): the network of `ScriptHost` (`valo
--events`) and of a `TestHost` whose `net` is set. `Script::parse` puts
`request`/`socket`/`message`/`close` lines into `Script::net`; `Fake`
hands them out on the virtual clock (`Script::next_net`), numbers requests
from 1 in order, checks replies like the engine (same messages), and
returns a line `[http] …` for each answer, which the host prints.

| Implementation | Behaviour |
|----------------|-----------|
| `StdHost` | process streams; servers (`net`); stdout buffered, flushed before any stderr write, before reading a line or key, on leaving raw mode, and by the CLI at exit; `Drop` restores the terminal |
| `TestHost` | in-memory stdout/stderr, scripted stdin lines and keys, variables, window size, in-memory file system; with `net` set, the script's network (`net::Fake`) |
| `DapHost` (`tooling/dap/src/host.rs`) | output → DAP `output` events; stdin at EOF; no terminal; adapter's environment; `next_event` sees tasks and time, no keys |
| `BrowserHost` (`tooling/web/src/lib.rs`, wasm32-unknown-unknown) | a `TestHost` inside for files, variables, arguments and stdin (seeded from and returned to JavaScript); output also to JS callbacks; `now` = `Date.now()`; `sleep`/`next_event` spin (no keys, no tasks); `platform` = `browser`; `js` via `Reflect`/`JSON`/`eval`. Its `MemLoader` reads imports from the `files` option, and libraries from `libs/` there or built in (`term`, `layout`, `prompt` by `include_str!`) |
| `RestrictedHost` (`restricted.rs`, 12.8) | for applications: offers nothing until `.allow(Cap::Fs)`; output dropped, captured up to a limit or passed on; no tasks |
| `ScriptHost` (`valo --events FILE`) | `StdHost` output with `TestHost` keys, size, virtual clock and scripted network: golden tests of programs that wait |

**JavaScript** (11.6). `Host::js(JsOp) -> io::Result<String>`: `Get`,
`Set`, `Call` (the function's object is `this`) and `Eval`, with values as
JSON text both ways (`json::encode` / `json::parse` on the VM side,
`JSON.parse` / `JSON.stringify` on the JavaScript side; `undefined` and what
has no JSON form become `null`). Only `BrowserHost` has it; elsewhere it is
not offered, and `js::available()` (which also tries `Eval("0")`) is false. The
std module `dom` is valo code that builds JavaScript for `js::eval`, with
selectors and values quoted by `json::encode`.

**Events** (10.1, `event.rs`). `next_event(timeout)` returns `Key`,
`Resize`, `TaskDone(id)`, `Timeout`, `InputEnd` (raw mode, input ended) or
`End` (no limit and nothing can happen); with a limit of 0 it returns what is
there already, keys included. `StdHost` polls stdin (in raw mode)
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
mode.

**Signals in raw mode** (`tty::restore_on_signals`). `valo` and `valo-vm`
build their host with `StdHost::restoring_on_signals`. At the first
`enter_raw` it starts a thread that waits (`signal-hook`, as `unsafe` is
forbidden) for SIGTERM, SIGINT, SIGHUP and SIGQUIT, restores the terminal
from `BEFORE_RAW`, and lets the signal's default action end the process, so
its exit status is the usual one. The thread also works while the VM is
busy. It holds the lock of `BEFORE_RAW` to the end, so that no other thread
switches raw mode on again. Embedded programs do not do this: signals belong
to the application.

Host failures such as closed stdout or `read_key` outside raw mode produce R0501. Tests and the debugger provide their own implementations of `Host`.

## 7.10 Loops

`with` loops over states (S38, phase 10) run in `vm/src/state_loop.rs` (the
scheduling) and `vm/src/state.rs` (the natives and the VM's driver). They have
their own chapter: [§15 State loops](15-state-loops.md).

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
| loops over states (S38) | [§15.5](15-state-loops.md#155-change-points) |
| number formatting | `impl Display for Value` |
