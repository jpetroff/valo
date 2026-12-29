# 7 Virtual machine

Code in `vm/src/`: `vm.rs` (frames, dispatch, arithmetic, checks), `value.rs`, `signature.rs` (function types), `builtins.rs` + `collect.rs`, `text.rs`, `format.rs`, `json.rs`, `codec.rs` (natives), `host.rs`, `files.rs`, `net.rs`, `event.rs`, `tty.rs` (effects), `capability.rs`.
A fetch–decode–execute loop; calls do not recurse in Rust; every failure is a `RuntimeError`, never a panic.

## 7.1 State and frame layout

One `Vec<Value>` holds the registers of all frames. A frame's registers start at `base`; slot `base − 1` holds the running function, so arguments are passed in place and `RETURN` writes the result where the caller expects it. `Frame`: `closure`, `base`, `pc`, `tail_calls` (for traces), `reentry` (its `RETURN` ends a nested loop), `ret_checks` (§7.5).

`Vm::run`: fill the slots of the natives, then run each of `inits` and `main` as the **only** frame (`run_top_level`): so `TRY` knows the top level. Then join tasks (§14.2).

**Called from outside** (embedding): `Vm::init` runs the top-level code once, `Vm::invoke(slot, args)` calls an export. Every call starts and ends with empty stacks; globals stay. After a fault the program can be called again; `env::exit` or a failed start closes it (`Phase`). Tests: `compiler/tests/invoke.rs`.

## 7.2 Values

- Inline: `Unit Bool Int Float None`, `Native(NativeId)`, `Missing` (an omitted argument; must never reach user code). Behind `Rc`: `Str Regex List Tuple Dict Closure Obj Ok Err`.
- `Obj` is a record, or a class with one field; `Value::unwrapped` gives what a class wraps.
- `Dict` is an `IndexMap<Key, Value>`; `Key` only from str, int, bool and tuples of them (R0206).
- `ErrVal`: payload, context, origin `Site`, `?` sites.
- `==` of the language is `values_equal`; the derived `PartialEq` is for tests.
- `Display` cannot run valo code: for output use `Vm::display`, which calls `str` methods.

## 7.3 Dispatch loop

`Vm::execute`. `pc` is advanced **before** an instruction runs: jumps count from the next one, the failing one is `pc − 1`. Bad opcodes, registers or jumps are R0901. Without a debugger the hook costs one `Option` test.

## 7.4 Arithmetic and comparison semantics

Defined once: `arith` (types), `int_arith`, `float_arith`, `values_equal`, `less`.

- Ints `checked_*` (R0101); `//` and `%` floor, also for floats; zero divisor R0102; `i64::MIN // -1` is R0101; negative exponent R0104.
- `/` always gives a float and is the only operator that mixes int and float; other mixes R0201.
- `==` of different types is R0201, except with `none`; functions R0205. `<` on int, float, str; else R0205.
- Records and classes: `Vm::operator` calls the method of that name.

### Text

`text.rs`; formats: `format.rs`. `Pat` is a str or a regex. `TextPattern::values` cuts off the fixed prefix and suffix, then finds the fixed texts between holes from left to right: linear, and complete.

## 7.5 Type checks

`find_mismatch(v, ty, env, path)` serves `CHECKTYPE`, `ISTYPE`, `RETURN` and the compiler (literals). Collections element by element with the path in the message; records by `TypeId`; type variables accept all.

**Function types** (`signature.rs`, `fn_fits`): declared signatures are compared, parameters contravariant, result covariant; only at the check, never at calls.

**Results and tail calls**: `Frame::ret_checks` collects the prototypes whose result types a frame still owes after `TAILCALL`s to other functions, each once, so endless mutual recursion keeps it small.

## 7.6 Calls, tail calls and loops

- `CALL` of a closure: count check (R0207), pad with `Missing`, push a frame. Of a native: arguments are **moved** into a `Vec`, no frame. Of a host function: §16.2.
- `TAILCALL` moves callee and arguments down and reuses the frame. `LOOP` clears all other registers, so that no second reference keeps a list shared.
- Limits (R0301): `MAX_FRAMES` 200 000, `MAX_STACK` 2²⁰ slots, `MAX_REENTRY` 200.

## 7.7 Closures, results, collections, objects, hooks

- `TRY` on an `err` adds a `Site` and returns it; at the top level it becomes R0601 with the history (`RuntimeError::trail`).
- `METHOD`: the type's own method, else a native `TYPE->name` (`builtins::native_method`), else the same for the value a class wraps, which then replaces the receiver; else R0211.
- **Special methods** (S36): `Vm::hook_with` finds them and returns at once for values that are no objects. Operators through `arith` and `less`; `sort min max` through `Vm::less_than`; `iter` through `list_arg`, so every list built-in has it; `json` through `json_ready`. All run through `call_value`: at most `MAX_REENTRY` deep.

## 7.8 Built-ins, callbacks and standard modules

`builtins::NATIVES`: entries `NativeDef { name, params, effect, cap, f }`. The position is the `NativeId` and the global slot: **append only**, and the same table in every build. Names: `print`, `int::parse`, `fs::read`, `str->trim`.

- **Headers**: types and docs of natives are bodiless `pub fn`s in `compiler/src/std/*.vl` (`headers.rs`); a test compares them with `NATIVES`. Natives check their arguments again at run time (R0206).
- **Callbacks** (D7): `Vm::call_value(f, args)` pushes a frame with `reentry` and runs `execute` recursively. `native_marks` puts `<native map>` into traces. The VM runs on a thread with `VM_STACK_BYTES` (64 MiB) for this.
- **Collections** (`collect.rs`): input through `builtins::sequence`; predicates through one loop, `scan`; sameness through `Seen` (hash for dict keys, `values_equal` else). Shared helpers out of line keep the binary small.
- **Modules with valo code**: `json.vl`, `tree.vl`, `fs.vl`, `http.vl`, `proc.vl`, `task.vl`, `dom.vl`, … wrap natives in records; public natives that only they use have names such as `fs::open_id`. `tree.vl` walks with `@acc` loops, not `map`, because of `MAX_REENTRY`.
- `json.rs` builds values directly from a `serde_json` `Visitor` (key order); `minify`, `indent` only move whitespace. `codec.rs`: base64, hex, percent encoding, ISO dates, `random` (wyrand, state in `Vm::rng`, seed from `Host::seed`).

## 7.9 The host

`trait Host`: all effects. Required: stdout, stderr, lines, files; the rest has defaults that say "unsupported". Large areas are one method over an enum: `Host::fs(FsOp)`, `net(NetOp)`, `js(JsOp)`; the real versions `files::run`, `net::run` are shared by `StdHost` and `DapHost`.

| Host | |
|---|---|
| `StdHost` | the process. Output buffered; flushed before stderr, before reading, at the end. `Drop` restores the terminal |
| `TestHost` | everything in memory; keys and events from a `Script` on a virtual clock |
| `ScriptHost` | `valo --events`: real output, scripted keys, clock and network |
| `DapHost` | debugger: output as events, no terminal |
| `BrowserHost` | `tooling/web/src/lib.rs`: files in memory, `js`; waits by spinning; no keys, tasks, network |
| `RestrictedHost` | embedding: nothing until `.allow(Cap::Fs)` |

**Capabilities** (`capability.rs`): a `Cap` is a part that a build, target or host may lack; `NativeDef::cap` names the one a native needs. The compiler records what a program can reach (`Program::needs`), E0508 for what the `Target` lacks. `Vm::run` compares it with cargo features ∩ `Host::capabilities()` − `--deny` before running; `Vm::call` refuses optional ones that are missing (R0502). Each `Cap` is a cargo feature; a native left out points to `left_out`.

**Files**: open files are numbers in `files::Handles`, shared with tasks. `env::set` changes a list of overrides in `StdHost`, not the process (`set_var` is `unsafe`); commands get it.

**Network** (`net.rs`, feature `net`): a listener thread and a thread per connection, which never touch the VM. A connection parses a request (`httparse`; head ≤ 64 KiB, body ≤ 8 MiB, chunked: 411), puts it into the server's inbox and waits on a channel for its answer; the VM takes events with `NetOp::Next` and answers with `Reply` or `Upgrade`. After an upgrade the same thread runs the WebSocket (`tungstenite`, 20 ms read limit, queued messages in between). A socket has its request's number. `net::Fake` is the scripted network.

**Events** (`event.rs`): `next_event(timeout)` gives `Key`, `Resize`, `TaskDone`, `Timeout`, `InputEnd` or `End` (nothing can happen any more). `StdHost` polls stdin and a pipe that ending tasks write to, in slices of 0.1 s (which is how it sees a new window size). On the virtual clock waiting takes no time; a running task stops the clock.

**Terminal** (`tty.rs`): raw mode with `rustix`, output processing stays on. `decode` maps bytes to key names; a lone Esc is one after 0.1 s. One `Input` reads stdin for lines and keys, byte by byte, so nothing is taken from the next program. `restore_on_signals`: a thread waits for SIGTERM, SIGINT, SIGHUP, SIGQUIT, restores the terminal and lets the signal do its default; only `valo` and `valo-vm`, never embedded.

## 7.10 Loops

`with`: §15.

## 7.11 Change points

| Change | Place |
|---|---|
| opcode | `Vm::execute` |
| arithmetic; `==`, `<` | `int_arith`, `float_arith`, `arith`; `values_equal`, `less` |
| calls | `Vm::call`, `Vm::tail_call`, `Vm::do_return`, `LOOP` arm |
| what an annotation accepts | `find_mismatch`, `signature.rs` |
| built-in | end of `NATIVES`, header in `compiler/src/std/`, `Cap` if it has an effect |
| effect | `Host` + `StdHost`, `TestHost`, `DapHost` |
| printing of numbers | `Display for Value` |
