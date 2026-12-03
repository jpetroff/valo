# Chapter 7 — The Virtual Machine

## 7.1 Theory: fetch, decode, execute

A bytecode interpreter is a loop that imitates a CPU:

```text
loop:
    instr = code[pc]; pc += 1          fetch
    op, A, B, C = decode(instr)        decode
    switch op: ...                     execute
```

Two pieces of state matter:

- the **program counter** `pc`: index of the next instruction;
- the **registers**: here, slots of one growable array of values, the
  **value stack**. Each function activation (a **frame**) owns a contiguous
  window of it; register `R[i]` of a frame is `stack[base + i]`.

```text
value stack:  [ fn slot | R0 | R1 | R2 | ... ]
                 base-1   ^base
```

Slot `base - 1` holds the function being run (a Lua convention). A callee's
window starts right after its function slot, where the caller put the
arguments, so arguments are passed without copying (section 7.6). `<main>`
is the first frame, with `base = 1`.

## 7.2 Values

File: [`vm/src/value.rs`](../vm/src/value.rs)

```rust
pub enum Value {
    Unit,                  // ()  — also the initial content of every register
    Bool(bool),            // true / false
    Int(i64),              // valo int
    Float(f64),            // valo float
    Closure(Rc<Closure>),  // a valo fn: Closure { proto, captures }
    Native(NativeId),      // a built-in: index into builtins::NATIVES
}
```

Each register holds one `Value`. Rust's `enum` is a tagged union: the tag
says which variant it is, so the VM can check operand types at runtime
(**dynamic typing** at the VM level; valo's annotations add checks on top in
M10). Strings (M7) are `Str(Rc<str>)`: immutable UTF-8, shared by `MOVE` and
`LOADK` without copying; `+` joins two strings, `==`/`<` compare them (by
code point), and `CONCAT A B C` builds an interpolated string from
`R[B..B+C]` in one allocation, each part in its `Display` form. `print`
shows a string as its text; inside other values and in messages
(`left: 'a'`, the debugger) `Value::repr` quotes and escapes it.
`Regex(Rc<Re>)` is a compiled regex (S24).
`Value::clone` and `Value::store` (a register write) are written by hand: for a value
without an `Rc` they are a comparison and a copy, with no call. Nearly every instruction
does one or the other.
`None` is the empty value (an optional is a plain value or `none`, no
wrapper, S9); `Ok(Rc<Value>)` and `Err(Rc<ErrVal>)` are results (S10).
`ErrVal` holds the payload plus its history — context messages, the
origin `Site` (function + span) and one `Site` per `?` that passed it on —
which only grows by `Rc::make_mut`, so passing an unshared `err` up the
stack never copies it. Any value may be compared with `none` (`x == none`
is how an optional is tested); results compare by content.
Functions are values: `Closure` (compiled code plus captured values,
M6) and `Native` (a built-in), both of type
`function`, printed `<fn fact/1>` / `<native print/1>`.
`List(Rc<Vec<Value>>)` (M8) is printed `[1, 'a']` (elements in `repr`
form); `+` joins two lists into a new one, `==` compares element by
element. `Tuple(Rc<[Value]>)` (C0) is printed `(1, 'a')`, `(1,)`.
`Dict(Rc<Dict>)` (C0) is an `IndexMap` (a hash map that keeps the order of
insertion), printed `{'k': 1}`; its `==` ignores the order. A dict key is a
`Key`: a wrapper around a `Value` that can only be made from a str, int, bool or
tuple of these (`Key::new`), so `Hash` and `Eq` are safe to implement for it.
`Obj(Rc<Obj>)` (C1) is a record: its `RecordType` and its fields in order,
printed `disk(host='nas')`. A class (C2) is an `Obj` too, with the wrapped value as
its only field, printed `json({'a': 1})`. `Value::unwrapped` is what index, `.key`
and the built-ins look at.
Heap values are shared with
`Rc` — safe because valo values are immutable, and enough for memory
management because immutable values in a strict language cannot form cycles
(plan D3, feasibility report "reference counting, not a tracing GC").

`Value::type_name` gives the lowercase name used in messages (`int`,
`float`, `bool`), and `impl Display` the printed form (`42`, `()`, `true`).
Floats print with Rust's `{:?}`, which always shows that they are floats:
`1.0`, `0.30000000000000004`, `1e100`, `inf`, `NaN`.

The derived `PartialEq` on `Value` is for tests only: the language's `==`
(`values_equal` in `vm.rs`) has its own rules, below.

## 7.3 The interpreter

File: [`vm/src/vm.rs`](../vm/src/vm.rs)

```rust
pub struct Vm<'h> {
    stack: Vec<Value>,          // all registers of all frames
    frames: Vec<Frame>,         // call stack; last = running function
    host: &'h mut dyn Host,     // where effects go (7.6)
    options: Options,           // trace_exec
}

struct Frame { proto: Rc<Proto>, base: usize, pc: usize }
```

### Vm::run

For each prototype in `Program::inits`, then for `main` (`run_top_level`):

1. Clear the stack and size it to `1 + num_regs`, all `Unit`.
2. Push its frame with `base = 1`, `pc = 0`.
3. Call `execute()`. On error, `unwind()` attaches the stack trace (7.5) and
   the program ends.

The globals are shared, so a module's `SETGLOBAL`s are visible to the files
after it. Modules are *not* called from `<main>`: each must be the only frame,
because that is how `TRY` knows it is at the top level (R0601).

### Vm::execute — the loop

```rust
loop {
    let frame = self.frames.last_mut()...;          // fetch
    let instr = frame.proto.code[frame.pc]; frame.pc += 1;
    let op = instr.op()?;                           // decode
    let ra = base + instr.a() as usize;             // absolute index of R[A]
    match op {                                      // execute
        OpCode::LOADI => self.stack[ra] = Value::Int(instr.sbx() as i64),
        OpCode::LOADK => self.stack[ra] = /* consts[Bx] as a Value */,
        OpCode::ADD | OpCode::SUB | ... => self.stack[ra] = arith(op, &R[B], &R[C])?,
        OpCode::NEG => ...,
        OpCode::ECHO => self.host.write_stdout(...)?,
        OpCode::RETURN => return Ok(value),
        other => return Err(internal("opcode … not implemented yet")),
    }
    if trace_exec { print one trace line }
}
```

Notes:

- Rust's `match` on a dense `#[repr(u8)]` enum typically compiles to a jump
  table, the same dispatch technique as C's `switch` in `lvm.c`.
- `pc` is incremented *before* executing, so jumps are relative to the next
  instruction, and an error at instruction `i` is found at `pc - 1`.
- Every operation that can fail returns `Result`, and `?` exits the loop with
  the error. The VM never panics on user input; panics (`expect`) are
  reserved for internal invariants.
- Unimplemented opcodes produce `R0901` (internal error). The compiler never
  emits them, so this only happens with corrupt bytecode.

### --trace-exec

With `valo run file.vl --trace-exec`, `trace_instr` prints every executed
instruction and the register it wrote to stderr:

```text
[<main>] 0002 ADD 0 0 1 | R[0]=3
```

It is the VM's built-in debugger: compare it with `--dump bytecode` to see
exactly what happened.

## 7.4 Arithmetic semantics

The meaning of every operator is defined in one place: `arith` (type
dispatch) and `int_arith` (integer rules). Design decisions D8–D9:

| Operator | Rule | Example |
|----------|------|---------|
| `+ - *` | checked: overflow is error R0101, never wraps | `9223372036854775807 + 1` → R0101 |
| `//` | **floor** division (rounds toward −∞), like Python | `-7 // 2 = -4` (C/Rust: `-3`) |
| `%` | **floor** modulo: result has the divisor's sign | `-7 % 3 = 2`, `7 % -3 = -2` |
| `// %` by 0 | error R0102 | `7 // 0` |
| `**` | checked power; negative exponent is R0104 (an int result is impossible) | `2 ** -1` → R0104 |
| `-x` | checked: `-(-9223372036854775807 - 1)` overflows | R0101 |

`*` also repeats a str or list (S34), after a check of the size (R0105).

### Text

The text operators are calls of the natives in `text.rs`, which take operands of every
type: a wrong one is R0201 with the spelling of the operator. `Pat` is what is searched for, a
str or a regex. `TextPattern::values` fills the holes of a text pattern: it cuts off the
fixed start and end and then finds the other texts from left to right. This is linear, and no
other way to fill the holes can succeed where it fails. Format specs are in `format.rs`.

Why floor semantics? They keep the identity `x == (x // y) * y + x % y` *and*
make `%` useful for cyclic things (`-1 % 7 == 6`, a day-of-week). Rust's
built-in `/` and `%` truncate toward zero, so `int_arith` adjusts:

```rust
OpCode::IDIV => {
    let q = x.checked_div(y)?;                      // truncating, e.g. -7/2 = -3
    if x % y != 0 && ((x < 0) != (y < 0)) { q - 1 } else { q }   // floor: -4
}
```

Edge cases handled explicitly: `i64::MIN // -1` overflows (R0101);
`i64::MIN % -1` is 0 although Rust's `%` would overflow; `(-1) ** huge` and
`1 ** huge` work for exponents that do not fit `u32`.

The property test `floor_div_mod_identity` checks, for random `x` and `y`,
that `(x // y) * y + x % y == x` (computed in 128-bit to avoid overflow) and
that the remainder has the divisor's sign and is smaller in magnitude.

### Floats, true division and mixing (plan D9, D10)

`arith` dispatches on both operand types: int×int goes to `int_arith`,
float×float to `float_arith`. Float arithmetic is IEEE (overflow gives
`inf`, `inf - inf` gives `NaN`) with two Python rules on top: `//` and `%`
round toward −∞ like their int versions, and a zero divisor is R0102 rather
than `inf`. `/` (`DIV`) is the one operator that accepts ints: it converts
them and always returns a float (`7 / 2 == 3.5`, `6 / 3 == 2.0`). Every
other int/float mix is R0201 with a hint — valo never converts silently.

### Comparisons, conditions and globals

- `EQ`/`NE` (`values_equal`): both sides must have the same type, else
  R0201; floats follow IEEE, so `NaN == NaN` is false.
- `LT`/`LE` (`less`): ints and floats (strings in M7). Bools and `()` have no
  order (R0205).
- `TEST`, `ASSERT` and `NOT` require a bool (R0203, R0203, R0201): valo has
  no "truthy" values.
- `JMP` sets `pc` relative to the next instruction.
- `ASSERT` fails with R0701; the CLI adds the asserted source text and, for
  `ASSERT A 1`, the notes `left: …` and `right: …`.
- Globals are `Vec<Option<Value>>`, one slot per top-level `let`, sized from
  `Program.globals`. `None` means "not set yet" (R0302 on read) — an internal
  state, not a language-level nil.

## 7.5 Runtime errors and stack traces

When `execute` returns `Err(e)`, `Vm::unwind` fills `e.trace` with one
`TraceEntry { fn_name, span }` per active frame, innermost first; the span is
`proto.spans[pc - 1]`, the instruction that was executing. The CLI renders it
(chapter 8):

```text
error[R0102]: division by zero: 7 // 0
   ╭─[ div_zero.vl:2:1 ]
   │
 2 │ 7 // (2 - 2)
   │ ──────┬─────
   │       ╰─────── divisor is zero
───╯
stack trace (most recent call first):
  0: <main> at div_zero.vl:2:1
```

The trace lists every active call, innermost first — the main tool for
debugging scripts on remote machines.

## 7.6 Calls and frames

```rust
struct Frame { closure: Rc<Closure>, base: usize, pc: usize, tail_calls: u32 }
```

`Vm::frames` is the call stack; the last frame runs. Calls between valo
functions never recurse in Rust: `CALL` pushes a frame and the same loop
continues in the callee, `RETURN` pops it and continues in the caller.

```text
CALL A B   (callee in R[A], arguments in R[A+1..=A+B])

 caller window:  [ R0 … R[A]=g  R[A+1]  R[A+2] … ]
 callee window:              g | R0'    R1'    R2' …     base' = base + A + 1

RETURN X (in g):  stack[base'-1] = R'[X]   → the caller finds the result in R[A]
                  pop frame; cut the stack back to the caller's window
```

- **valo function** (`Value::Closure`): the argument count must be between
  `proto.required` and `proto.arity`, else R0207. Omitted trailing
  parameters are filled with the internal sentinel `Value::Missing`; the
  callee's prologue (`JMPIFSET p skip` + the default expression) replaces
  it before the body runs, so `Missing` never reaches user code (the compiler already rejects most such calls with
  E0205; R0207 catches calls through a function *value*). The stack grows to
  `base' + num_regs` and a frame is pushed.
- **built-in** (`Value::Native`): its `NativeDef` (`builtins.rs`) gives the
  name, parameters and a Rust function `fn(&mut Vm, Vec<Value>) -> Result<…>`.
  The arguments are *moved* off the stack into the `Vec` (plan D12), padded
  with `Missing` for omitted keyword parameters, the
  function runs, and its result goes to `R[A]`. No frame is pushed: an error
  inside a built-in is reported at the call.
- anything else: R0202 "cannot call a value of type int".
- **Limits**: more than `MAX_FRAMES` (200 000) frames or `MAX_STACK` (2^20)
  slots is R0301, a clean error instead of exhausting memory.
- **`TAILCALL A B`** (M5) does what CALL does, but moves the callee and its
  arguments down to `base-1…` and reuses the running frame (`pc = 0`, new
  closure, `tail_calls += 1` for the trace). The stack is cut to the new
  function's window, so memory stays flat however many times a tail-recursive
  loop runs. A built-in in tail position is called normally and the frame
  then returns its result (`Vm::do_return`, shared with `RETURN`).
- **Accumulators** (A2) are slots after the parameters that callers cannot reach.
  Every call fills what it does not pass up to `arity + accs` with `Missing`, so the
  prologue computes the start values like defaults. Only `CALLOWN` and `TAILOWN`, which
  the compiler emits for calls of a fn by itself, pass them (and skip the
  argument count check). Nothing at run time tells own calls from outside calls.
- **`LOOP A B`** (A3) is a tail call of the running fn by itself that stays in the frame:
  `R[0..B] = R[A..A+B]`, then every other register is cleared, so that no stale
  register holds a second reference to a list. A `JMP` back to the body follows.
  `tail_calls` grows as for `TAILCALL`. **`TAKE A B`** is a `MOVE` that leaves `()`
  behind.
- **`MATCHTEXT A Bx`** (T4) matches a str with a text pattern. `R[A]` is a copy of the
  subject, which the first hole replaces; the others go to the registers after it. Like
  `ISTYPE` it skips the next instruction, a jump to the next arm, if the str fits.
- **`RETURN` cuts the stack** back to the caller's window, so values of
  finished calls are freed at once (with `Rc`, a value lives as long as a
  stack slot still points to it).

**Type annotations** (M10). `CHECKTYPE A Bx` checks `R[A]` against
`proto.checks[Bx]` with `find_mismatch`: scalars by tag (strictly: an
`int` is not a `float`), `list<T>` element by element (the error names the
path, `element [2][2]`), `T | none`, `T ! E` (any `err`; `ok(v)` needs
`v: T`), function types by signature (below); type variables and `any` accept
everything. Return types work differently, because of tail calls: a frame
keeps `ret_checks`, the annotated functions it replaced by `TAILCALL`
with a *different* function — the frame now returns on behalf of them too.
`do_return` checks the running function's own return type and every entry
before it pops the frame, so an R0204 trace still shows the function that
returned. A plain call leaves the list empty (no allocation), and entries
are deduplicated by prototype, so self- and mutual recursion stay flat
(`m10/ret_tail`: 100 000 tail calls).

**Function types** (S32, `signature.rs`). A prototype carries its declared
types (`Proto::sigs`), a built-in has an entry in `Program::natives`.
`find_mismatch` compares the function type with them (`fn_fits`): parameters
contravariantly, the result covariantly. Types are compared, not values, and
only when the function is checked: `CALL` and `GETUPVAL` know nothing of it. A
captured parameter needs no second check, since closures copy immutable values.
(Lua keeps only `numparams` in its `Proto`: a call fills missing arguments with
`nil`, and a wrong function fails wherever it is used. Haskell checks an
argument's type once, too, but when compiling.) The variables of a generic
function are found by matching (`Fit::vars`), as Haskell instantiates them.
A dispatcher has one signature per member. Overload dispatch itself (`ISTYPE`)
compares only the number of parameters (`Type::outer`).

**Closures** (M6). `CLOSURE A Bx` builds `Closure { proto, captures }` for
child prototype `Bx`, copying one value per entry of the child's
`Proto::upvals` from where the *running* function has it: a register
(`UpvalSrc::Reg`), its own captures (`Upval`) or its own closure
(`Current`). `GETUPVAL A B` reads `captures[B]` of the running closure,
`GETSELF A` loads the running closure itself (a local fn calling itself).

```text
fn make_adder(n: int) -> int -> int = x => x + n
   make_adder(5):  CLOSURE 1 0   ; upvals: n <- R0   → Closure { proto: <lambda>, captures: [5] }
   add5(3):        GETUPVAL 1 0  ; n = 5, from the closure, not from a register
```

Because captures are copies of immutable values, there are no open
upvalues, no `CLOSE`, and no `RefCell`: Lua needs those only because its
locals can be assigned after a closure captured them. No `Rc` cycle can
form either: a closure never captures itself (`GETSELF` instead), and a
lambda that captures its enclosing local fn (`Current`) points *to* it,
never back.

**`TRY A B C`** (postfix `?`, M7): for `ok(v)` in `R[B]`, `R[A] = v`.
For an `err` it appends the current position to the `err`'s `propagated`
list and returns the `err` from the running frame (the same `do_return`
as `RETURN`); in top-level code there is nowhere to return to, so it is R0601
with the `err`'s history in `RuntimeError::trail`. Any other value is
R0208, unless `C = 1` (the lenient form after a top-level line), which
lets it through. The `err` built-in takes its origin from
`Vm::current_site` — natives have no frame, so the innermost frame is the
one that called `err(…)`.

**`NEWLIST A B C`** (M8) moves `R[B..B+C]` into a new list in `R[A]`;
**`INDEX A B C`** reads `R[B][R[C]]` — a list or tuple and an int in `0..len`
(no negative indices), or a dict and a key. Out of range and a missing key are
R0401, and the error carries the index and the problem in
`RuntimeError::access` so the CLI can print
`rows[1][3]: index out of range (len 2)`. **`NEWTUPLE A B C`** and
**`NEWDICT A B C`** (C0) are like `NEWLIST`; a value that cannot be a key is
R0206. **`GETFIELD A Bx`** (C0) replaces `R[A]` with its field `K[Bx]`:
`vm::field` is the one place that decides what fields a value has: the keys of a
dict, or the fields of a record. **`NEWOBJ A Bx`** (C1) makes a record of type
`Bx` from `R[0], R[1], …`. **`METHOD A Bx`** (C2, Lua's `SELF`) puts the method
`K[Bx]` of the type of `R[A+1]` into `R[A]`; if only a wrapped value has it, that
value becomes `R[A+1]`. A value that is no `Obj` has the methods of its built-in type
(C3): natives called `str->trim`, found by `builtins::native_method`. The `self` of a
method is not counted in messages about
arguments (`Proto::is_method`). `find_mismatch` looks a `Type::Named` up in the
program's types: an alias is checked like the type it stands for, a record by
its `TypeId`. If a value does not fit a union, but one member fits from the
outside, the message names the part inside it that is wrong.

**Hooks and operators** (C3). `Display` cannot call valo code, so `print`, `str`,
`CONCAT` and `ECHO` use `Vm::display`: `Value::show` writes the text, and asks
`Vm::hook` for that of every record and class on the way. Messages and the debugger
keep `Display`, which is `show` without a hook. When `arith` or `less` does not know
its operands, `Vm::operator` looks for a method called like the operator. The other
special methods (S36) go through `Vm::hook_with`, which returns `None` at once for
anything but a record or class: `INDEX` tries `fn []` (`INDEX_METHOD`), `NEG` tries
`fn -()` (`NEG_METHOD`), and natives ask for theirs (`len`, `contains`, `get`, `int`,
`float`, `slice`, `head`, `last`). `list_arg` asks for `iter`, so every list built-in,
and with them comprehensions, go through a value that has one. `sort`, `min` and
`max` compare with `Vm::less_than`, which knows the method `<`. All use `call_value`
(below), so they nest at most `MAX_REENTRY` deep. Built-in values do not pay for any
of this.

**Built-ins that call back into valo** (M8, plan D7). `map(xs, f)` must
run `f`, a closure, from inside Rust code. `Vm::call_value(f, args)` puts
`f` and its arguments on top of the stack like a `CALL` window, pushes the
frame with `reentry = true` and runs `execute` *again* — a nested dispatch
loop — which returns when that frame's `RETURN` runs (`do_return` sees the
flag). Tail calls inside the callback work as usual (the reused frame keeps
the flag). Every running built-in is remembered in `Vm::native_marks`
(its id and the frame depth when it was called), so `unwind` can put a
`<native map>` line between the callback's frames and its caller. Each
nesting level is a Rust recursion, so it is capped at `MAX_REENTRY` (200)
→ R0301, and the CLI and the debugger run the VM on a thread with a 64 MiB
stack (`VM_STACK_BYTES`). Arguments are owned: a list nothing else holds
is consumed in place (`append` pushes onto it without copying).

The VM's table knows names and parameters. Types and documentation are in the
compiler, as valo **headers**: `compiler/src/std/fs.vl` declares
`pub fn read(path: str) -> str ! err` without a body, which only a header may
do. `headers.rs` embeds and parses these files; a test keeps them in step with
`NATIVES`. The compiler uses them for E0401, the language server for hover and
signature help. At run time a native still checks its own arguments (R0206).

A standard module may also have valo code (C4): `std/json.vl` defines `json::value`,
`json` and its methods, and declares the natives `json::parse`, `json::encode`,
`json::minify`, `json::indent`, `json::escape` and `json::unescape`, which its code
calls. `modules.rs` loads it like an imported file
(`Walk::std_module`, `SourceFile::std`); the debugger shows its frames but does not
stop in it. The natives are in `vm/src/json.rs`: `serde_json` reads the text, and a
`Visitor` builds the values directly, because its own object type does not keep the
order of the keys. Before `json::encode` writes a value, `json_ready` (`builtins.rs`) replaces each
record or class that has a method `json` with its result (S36), and `minify`/`indent`
(`json::reformat`) only move the space between the tokens of the text.

`std/tree.vl` (X4) is a std module in valo alone, without natives. Its walks are
loops (`@tail`, `@acc`) over linked records (`place`, `row`, `cell`), not
recursions through comprehensions: those run in the native `map`, so they nest
at most `MAX_REENTRY` deep, and a tree may be thousands of levels deep. Its
results grow as accumulators, which an own tail call moves (`TAKE`), so
`out->append(x)` does not copy the list. A std header may declare a generic type
with `def name<T> as` (`Parser::def_as_follows`); `def name<T>` without `as` still
holds the methods of a built-in type.

Globals start empty except the built-in slots: `run` fills them with
`Value::Native(id)` from `GlobalDesc::kind` before `<main>` starts.
`<main>`'s first instructions create the top-level fns (`CLOSURE` +
`SETGLOBAL`), so every fn exists before any top-level line runs.

## 7.7 The host: one door to the outside world

File: [`vm/src/host.rs`](../vm/src/host.rs)

```rust
pub trait Host {
    fn write_stdout(&mut self, s: &str) -> io::Result<()>;
    fn write_stderr(&mut self, s: &str) -> io::Result<()>;
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
    fn read_line(&mut self) -> io::Result<Option<String>>;     // M7: None at end of input
    fn read_file(&mut self, path: &str) -> io::Result<String>;  // M7
    fn write_file(&mut self, path: &str, content: &str) -> io::Result<()>; // M7
    // S35; each has a default: no variables, no terminal
    fn env(&self, name: &str) -> Option<String>;
    fn is_terminal(&self, stream: Stream) -> bool;
    fn size(&self) -> Option<(u16, u16)>;                       // columns, rows
    fn is_raw(&self) -> bool;
    fn enter_raw(&mut self) -> io::Result<()>;
    fn leave_raw(&mut self) -> io::Result<()>;
    fn read_key(&mut self) -> io::Result<Option<String>>;       // None at end of input
}
```

The VM never touches `std::io` directly. Every effect goes through the
`Host` it was given:

- `StdHost` — the real process streams (used by `valo run`). Stdout is
  buffered (`BufWriter`): flushed before anything is written to stderr, before
  a line or a key is read (so a question is visible), at the end of raw mode, and
  by the CLI when the program ends, normally or with an error;
- `TestHost` — collects output in two `String`s, serves scripted stdin
  lines, keys, variables, a window size and an in-memory file system (used by
  unit tests);
- `DapHost` (`tooling/dap/src/host.rs`) — output becomes Debug Console
  events; stdin reports end of input, and there is no terminal, until the debugger
  runs programs in one (D6). Variables are those of the adapter.

**Keys** (S35, [`vm/src/tty.rs`](../vm/src/tty.rs)). Normally a terminal collects a
line, echoes it, and turns Ctrl+C into a signal. *Raw mode* switches that off with
`tcsetattr` (crate `rustix`), so every byte arrives at once. `Input::enter_raw` keeps the
old settings, and `leave_raw` puts them back. The native `tty::raw(f)` calls both around
`f`, also when `f` fails; `Drop for StdHost` does it after a panic. Ctrl+C is a byte
like any other then, so it cannot end the program in between. What a program prints still
gets `\r\n` at line ends (`OPOST` stays on).

`decode` turns bytes into the name of a key, and is a function without effects: `ESC [ A`
is `up`. The key Esc sends an `ESC` alone, so after one `Input::read_key` waits for a tenth
of a second whether more comes (`VMIN=0`, `VTIME=1`). `Input` is the only reader of stdin:
`read_line` and `read_key` share its buffer, and a key is read byte by byte, so that the
rest is left to the next program. Other systems than Unix have no raw mode yet
(`cfg(not(unix))`).

`width` counts the columns of a text (crate `unicode-width`), without escape sequences.

This is the seed of a key valo feature from the feasibility report: because
*all* effects pass through one interface, a different host can log them
(`--trace`), pretend to perform them (`--dry-run`), record them to a file
(`--record`) or answer them from a recording (`--replay`).

A write failure (e.g. stdout is a closed pipe) becomes R0501 instead of a
crash. So does `tty::read_key` outside of `tty::raw`.

## 7.8 Where to change things

| Task | Where |
|------|-------|
| execute a new opcode | `Vm::execute`, new `match` arm |
| float arithmetic | `float_arith`; type dispatch in `arith` |
| what `==` / `<` accept | `values_equal`, `less` |
| how calls work | `Vm::call` (CALL), `Vm::tail_call` (TAILCALL), the `LOOP` arm, `Vm::do_return` (RETURN), `Frame` |
| what an annotation accepts | `find_mismatch` (`vm.rs`), `chunk::Type` |
| add a built-in | `builtins.rs`: a function + an entry appended to `NATIVES` (a name like `int::parse` puts it into the namespace of a built-in type, `fs::read` into a standard module); then declare its types and documentation in `compiler/src/std/` |
| recursion limits | `MAX_FRAMES`, `MAX_STACK` |
| a new effect | method on `Host` + `StdHost`, `TestHost` and `DapHost` |
| keys, raw mode, the width of a text | `tty.rs` |
| change number formatting | `impl Display for Value` |

## 7.9 Exercises

1. Run `valo run f.vl --echo --trace-exec` on `2 ** 3 ** 2` and match each
   trace line to the disassembly.
2. Write a VM unit test (in `vm.rs`, using `ProtoBuilder`) that executes
   `NEG` on `i64::MIN` loaded via `LOADK`, and asserts `ErrorKind::IntOverflow`.
3. Why does `Vm::execute` clone the `Rc<Proto>` (`let proto =
   Rc::clone(&frame.closure.proto)`) instead of keeping a reference to the frame?
   (Hint: chapter 1, *Ownership and borrowing*, the "cannot borrow as mutable"
   error.)

## 7.10 Further reading

- *The Implementation of Lua 5.0*, §7.
- *Crafting Interpreters*, ch. 15 "A Virtual Machine".
- Python Language Reference, "Binary arithmetic operations" — the floor
  division definition.
- Lua 5.4 source: `lvm.c` (`luaV_execute`), `luaV_idiv`, `luaV_mod`.
