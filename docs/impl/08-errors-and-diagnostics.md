# 8 Errors and diagnostics

**Abstract.** Compile-time errors are `Diagnostic` values collected by
every stage without stopping; the pipeline halts after the first stage
that produced any. Runtime failures are `RuntimeError`s raised at the
failing instruction and enriched with a stack trace during unwinding.
Recoverable failures are not errors at all but `err` values carrying
their own origin and propagation history. Both kinds of errors share one
rendered format with a stable code.

Files: [`compiler/src/diagnostic.rs`](../../compiler/src/diagnostic.rs),
[`vm/src/error.rs`](../../vm/src/error.rs).

## 8.1 Error flow

```mermaid
flowchart TD
    subgraph compile["compile time"]
        L[lexer] --> P[parser] --> M[modules] --> R[resolver] --> C[codegen]
    end
    L & P & M & R & C -->|"Vec#lt;Diagnostic#gt;<br/>(stage stops pipeline)"| RD["render()"]
    RD --> E2["stderr, exit 2"]
    C --> VM["Vm::execute"]
    VM -->|"Err(RuntimeError)<br/>at pc−1"| H{"debug hook?"}
    H -->|"on_error (frames intact)"| U
    H -->|no| U["Vm::unwind: trace"]
    U --> RR["render_runtime()"] --> E1["stderr, exit 1"]
    VM -->|"err value"| T["TRY: propagate,<br/>append Site"]
    T -->|"reaches top level"| R601["R0601 with trail"] --> U
```

## 8.2 Error codes

Codes are stable once used by a golden test. Catalogues: `E_CODES`
(`diagnostic.rs`; retired: `E_RETIRED = ["E0202"]`) and `ErrorKind::ALL`
(`error.rs`); the design catalogue is `.memory/plan-stage-1.md` §5.
`compiler/tests/codes.rs` requires a golden test per live code (§10.6).
Find a producer with `grep -rn '"E0101"' compiler/src`.

| Range | Stage | Codes |
|-------|-------|-------|
| E00xx | lexer | E0001 unexpected character · E0002 int literal out of range · E0003 inconsistent dedent · E0004 unterminated string · E0005 invalid escape · E0006 tabs and spaces mixed · E0007 unterminated interpolation · E0008 empty interpolation · E0009 syntax not supported yet · E0010 malformed number · E0011 invalid regex · E0012 malformed format spec · E0013 unterminated command · E0014 shell syntax in a command · E0015 malformed command |
| E01xx | parser | E0101 unexpected token · E0102 `if` without `else` · E0103 unclosed delimiter · E0104 block ends with `let`/`fn` · E0105 nested too deeply |
| E02xx | resolver | E0201 undefined name (did-you-mean) · E0202 *retired* · E0203 top-level name used before its definition · E0204 local mutual recursion · E0205 wrong arity to a known fn · E0206 `_` as a value · E0207 defined twice · E0208 `?` directly inside a comprehension |
| E03xx | codegen | E0301 limit exceeded (registers, constants, jumps, elements, captures) |
| E04xx | types | E0401 literal does not match its annotation · E0402 unknown type name · E0403 malformed type (e.g. wrong number of type arguments) · E0404 value of a type that can never match its annotation (argument, `let`, result, default) · E0410 missing parameter/return annotation |
| E042x | arguments | E0421 defaulted parameter passed by position · E0422 keyword arguments to a callee unknown at compile time · E0423 required after defaulted parameter · E0424 unknown keyword (did-you-mean) · E0425 duplicate keyword |
| E05xx | modules | E0501 module not found · E0502 import cycle · E0503 name not found in module/type, or private · E0504 import collision · E0505 module used as a value · E0506 statement in an imported file · E0507 unknown module or type before `::` |
| E06xx | overloads, match | E0601 members differ in parameters · E0602 ambiguous/duplicate members · E0603 `overload` without first member or not top level · E0604 unreachable arm · E0605 wrong number of patterns · E0606 malformed text pattern |
| E07xx | types, methods | E0701 type contains itself without end · E0702 `self` declared or outside a method · E0703 unknown method/field of a known type · E0704 wrong constructor arguments / constructor as value · E0705 method named like a special method but not fitting it |
| E08xx | recursion | E0801 own call in `@tail` fn not in tail position · E0802 non-tail own call not naming every accumulator · E0803 unknown/repeated/misplaced decorator · E0804 malformed `@acc` |
| E09xx | state (S38) | E0901 malformed/misplaced `@state` · E0902 `.previous` with `keep=0` · E0903 wrong `set`/`immediate_set` · E0904 dropped new state · E0905 `state<X>` of a type without `@state` · E0906 `with` of a non-state · E0907 `defer` outside a loop · E0908 malformed `defer` · E0909 misplaced `on` · E0910 `defer` directly in a loop body · E0911 `on` of a non-field |
| R01xx | arithmetic | R0101 integer overflow · R0102 division/modulo by zero · R0103 float → int out of range · R0104 negative exponent · R0105 repetition too large |
| R02xx | types | R0201 operand type mismatch · R0202 not callable · R0203 condition not a bool · R0204 value does not match annotation · R0205 values not ordered / functions compared · R0206 wrong argument type to a built-in, or invalid dict key · R0207 wrong number of arguments (unknown callee) · R0208 `?` on a non-result (incl. `none`) · R0209 no overload accepts the arguments (lists candidates) · R0210 no `match` arm / fn clause fits · R0211 no such method |
| R03xx | resources | R0301 stack overflow (>200 000 frames, >2²⁰ slots, or >200 nested callbacks) · R0302 global read before set |
| R04xx | data | R0401 index out of range / missing key / missing field (did-you-mean) · R0402 `unwrap` of `none` · R0403 `unwrap` of `err` |
| R05xx | host | R0501 output/input failed, key read outside raw mode, input read in a task, a task or command that cannot start |
| R06xx | results | R0601 unhandled `err` at top level |
| R07xx | assertions | R0701 assertion failed |
| R08xx | interruption | R0801 stopped from outside (debugger Stop, §13.5) |
| R09xx | internal | R0901 bad bytecode / internal error |
| R10xx | state | R1001 `commit` rejected a new value · R1002 a loop changed for more than 100 frames with no outside cause · R1003 `set`/`defer` in `commit`, open state used after its loop |

## 8.3 Compile-time diagnostics

```rust
pub struct Diagnostic {
    pub code: &'static str,             // "E0101"
    pub message: String,                // one line
    pub primary: Span,
    pub label: String,                  // under the primary underline; "" → "here"
    pub secondary: Vec<(Span, String)>,
    pub help: Vec<String>,              // "help: …" lines
}
// Diagnostic::new(code, msg, span).label(..).with(span2, "to close this `(`").help(..)
```

**Collection policy.** No stage stops at its first error: the lexer and
codegen push and continue, the parser recovers per line (§4.6), the
resolver reports all names. `compile_program` runs stage by stage over all
files and stops after the first stage with errors, since later stages
would report consequences.

**Rendering** — `render(sm, diags, color)`:

```text
error[E0101]: expected an expression, found end of line
   ╭─[ parse_error.vl:2:4 ]
   │
 2 │ 3 *
   │    ┬
   │    ╰── expected an expression here
───╯
```

| Aspect | Implementation |
|--------|----------------|
| header `error[CODE]: message` | written by valo; `snippet` drops ariadne's own `Error:` header line (a unit test detects an ariadne change) |
| source box | `ariadne` with `IndexType::Byte` (spans are byte offsets) |
| span safety | `clamp` into the text so EOF spans never panic ariadne |
| colour | `ColorChoice` (`--color auto|always|never`): `auto` colours iff stderr is a terminal and `NO_COLOR` is unset |
| volume | at most `MAX_SHOWN = 20`; then `error: N more errors not shown` |

## 8.4 Runtime errors

```rust
pub enum ErrorKind { IntOverflow, DivisionByZero, FloatToInt, NegativeExponent, TooLarge,
    TypeMismatch, NotCallable, ConditionNotBool, AnnotationMismatch, NotComparable,
    NativeArgType, WrongArgCount, NotResult, NoOverload, NoArm, NoMethod,
    IndexOutOfRange, UnwrapNone, UnwrapErr, UnhandledErr, StackOverflow, GlobalUninit,
    AssertionFailed, Interrupted, HostIo, Internal }      // .code() "R0101"…, .label(), ALL

pub struct RuntimeError {
    pub kind: ErrorKind,
    pub message: String,               // "division by zero: 7 // 0"
    pub notes: Vec<String>,            // "left: 4", "right: 5", "help: …"
    pub trace: Vec<TraceEntry>,        // innermost first
    pub trail: Option<Box<ErrTrail>>,  // R0601: context chain, origin, `?` sites
    pub access: Option<Box<Access>>,   // R0401: index/key and length
    pub label: Option<&'static str>,   // overrides ErrorKind::label
}
pub struct TraceEntry { pub fn_name: Rc<str>, pub span: SrcSpan, pub tail_calls: u32, pub native: bool }
```

All wording lives in named constructors in `error.rs`
(`RuntimeError::division_by_zero`, `operand_types`, …); the VM only says
what failed. Messages include operand values (`Value::describe`: `type
(value)`, previews cut at 40 characters), since values are what the
source does not show.

`Vm::unwind` builds the trace: per frame (newest first) the span at
`pc − 1` (for callers: the pending call) and `tail_calls`, with
`<native NAME>` entries interleaved from `native_marks`; then clears the
frames. `render_runtime(sm, err, color)` prints the header, a source box
for the innermost instruction (label `ErrorKind::label`), notes, and the
trace:

```text
error[R0102]: division by zero: 10 // 0
   ╭─[ trace3.vl:1:27 ] …
stack trace (most recent call first):
  0: inner  at trace3.vl:1:27
  1: middle at trace3.vl:2:28
  2: outer  at trace3.vl:4:13
  3: <main> at trace3.vl:7:7
```

| Feature | Rule |
|---------|------|
| tail calls | a frame that replaced others prints `(... N tail calls elided ...)` |
| long traces | > 15 entries: innermost `TRACE_HEAD = 10`, `... N frames omitted ...`, outermost `TRACE_TAIL = 5` (VM keeps all) |
| callbacks | `<native map>` line without position between callback and caller |
| `assert` | message quotes the asserted source text (sliced via the `ASSERT` span); `ASSERT A 1` adds `left:`/`right:` notes |
| `INDEX` errors | the access path is the source text of the failing `INDEX` minus its last `[…]` plus the actual index: `rows[r][3]: index out of range (len 2)` |

## 8.5 Errors as values

Library failures return `err(…)`; `?` propagates. `ErrVal` records the
origin `Site` (fn, span: the `err(…)` call or failing built-in), every `?`
site that passed it on, and `context(r, msg)` messages. Only an `err`
reaching top level — through `?` in top-level code or as the value of a
top-level expression line (lenient `TRY`, Q23) — stops the program:

```text
error[R0601]: unhandled err: 'bad port'
   ╭─[ context_chain.vl:9:1 ] …
  context (outermost first):
    loading config
    parsing port
  origin: inner at context_chain.vl:1:29
  propagated by `?` in:
    middle at context_chain.vl:3:13
    outer at context_chain.vl:6:13
    <main> at context_chain.vl:9:1
stack trace (most recent call first):
  0: <main> at context_chain.vl:9:1
```

This is Zig's error-return trace (Q21): the stack trace shows only
`<main>` because the producing frames have returned, but the value
carries its path. `?` on a non-result is R0208; `unwrap` of `none`/`err`
is R0402/R0403.

## 8.6 Exit codes

| Code | Meaning | Source (`compiler/src/main.rs`) |
|-----:|---------|-------------------------------|
| 0 | success (also `--help`, `--version`) | |
| 1 | runtime error; `valo fmt --check`: file would change | `EXIT_RUNTIME`, `EXIT_UNFORMATTED` |
| 2 | compile error | `EXIT_COMPILE` (`report`) |
| 64 | usage error, unreadable main file, `valo build` (unimplemented) | `EXIT_USAGE` (BSD `EX_USAGE`) |
| 70 | formatter internal error | `EXIT_INTERNAL` (`EX_SOFTWARE`) |

Distinct codes let cron/systemd/shell distinguish "script is wrong" (2)
from "script failed while running" (1).

## 8.7 Change points

| Change | Location |
|--------|----------|
| new compile error | `Diagnostic::new("E0xxx", …)` in the stage; entry in `E_CODES`; `.memory/plan-stage-1.md` §5; golden test |
| new runtime error | `ErrorKind` variant + `code`, `label`, `ALL`; constructor in `error.rs`; golden test |
| reword | runtime: its constructor in `error.rs`; compile: grep the code |
| layout | `render` (compile), `render_runtime` (runtime, `TRACE_HEAD`/`TRACE_TAIL`) |
