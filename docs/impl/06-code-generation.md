# 6 Name resolution and code generation

Code: `resolve.rs`, `codegen.rs`, `types.rs`, `overload.rs`, `pattern.rs`. One pass per function from the desugared AST. See results with `--dump resolved` and `--dump bytecode`.

## 6.1 Register allocation

Temporaries nest, so registers are a stack: `alloc` takes the next one, `free_to(r)` gives back. The central function compiles **into a register the caller chose**: `FuncState::expr_at(e, dst, tail)`. `a op b`: `a → dst; t = alloc(); b → t; OP dst dst t`. Evaluation is strictly left to right, so operands are never reordered to save registers.

Limits (E0301): 255 registers (`MAX_REGS`), 65536 constants, jumps of 2²³. After the error `alloc` returns a dummy, so all errors come in one run.

## 6.2 Resolver

Walks all modules in order with a stack of `FnScope`s and fills `Resolved`:

| Table | Content |
|---|---|
| `names` | `NodeId` → `Res::{Local, Global, Upvalue, SelfRef}` |
| `lets` | slot of each `let` |
| `globals`, `locals`, `uses` | definitions and uses with spans (language server) |
| `calls` | `CallPlan`: argument → parameter slot (`Arg`, `Missing`, `Spread`, `Keep`) |
| `captures` | what each closure captures |
| `sigs`, `known`, `families` | known signatures, overloads |
| `types`, `type_defs`, `type_names` | user types; a type name is found by its **position**, since files may use one name for different types |
| `methods`, `own_calls`, `lambda_types`, `hooks` | method slots, own calls, types of lambdas from their context, calls of special methods |
| `scopes` | names per module, for lookup by spelling |

- Top-level names of all modules share one table of global slots; slots `0..N` are the natives.
- The right side of a `let` is resolved before its name exists. A name of an enclosing function becomes a capture of every function in between.
- **Known types** (`Resolver::infer`): forward only, an under-approximation; "unknown" is always a correct answer. It picks static method calls, reports E0703 and E0404. One flow goes inward: `Resolver::expect` gives a lambda the type its context asks for (S32).
- Tail positions are computed twice, here (`Pos`, for E0801 and E0802) and in `expr_at`; an assertion compares them.

## 6.3 FuncState

One per function. `emit(instr, span)` is the only way to append code. `constant` keeps constants once; `emit_jmp` and `patch_here` for forward jumps; `declare_local` and `close_locals` for debug ranges; `finish` gives the `Proto` or the diagnostics.

## 6.4 Program and module compilation

`compile_module`, for each file: closures of all top-level fns first (hoisting), then the lines in order. An expression line ends with a lenient `TRY` so that no `err` vanishes (Q23), plus `ECHO` with `--echo`. The final `RETURN` has the position of the line after the last; the debugger skips it.

## 6.5 Blocks and locals

A `let` is compiled directly into the next register, which is written once and freed at the end of the block. Reading a local is a `MOVE`, or nothing if it is already in place.

## 6.6 Control flow

`if`: `c → dst; TEST dst 0; JMP else; a → dst; JMP end; b → dst`. `and` is the same without an else, `or` with `TEST dst 1`; a right operand that is not a bool by construction gets a `TEST dst 0; JMP +0` as check. Chains `a < b <= c` compute each operand once and stop early. `assert` of a single comparison passes both sides (`ASSERT t 1`).

## 6.7 Functions and calls

**Function**: parameters in `R0…`, accumulators after them; prologue: defaults (`JMPIFSET`), checks (`CHECKTYPE`), start values of accumulators; then the body (`loop_start`) and `RETURN`. Defaults are computed by the callee, because they may use earlier parameters and must work for calls through values (D28).

**Call**: `FuncState::call` reserves consecutive registers for callee and arguments first, so they can be filled in source order in spite of keywords and pipes.

**Tail calls**: `tail` is passed through fn bodies, `if`, `match` and last lines; not through `and`/`or`, nor in `<main>`.

**Own calls** (S31, `Resolver::own_call`): only they pass accumulators (`CALLOWN`, `TAILOWN`), so `arity` does not count them. An accumulator that a tail own call does not name is `Slot::Keep`.

**Own loops** (`FuncState::own_loop`): a tail own call that leaves out no ordinary default is checks of the changed arguments, `LOOP`, `JMP`. Parameters passed on unchanged are not checked again (a `list<T>` check would make loops quadratic). `own_tail_call` turns the last read of a register that gets a new value into `TAKE`, so an accumulator list has one owner and `append` works in place.

## 6.8 Closures

`FuncState::closure` turns the capture list into `Proto::upvals`: `UpvalSrc::Reg` (register of the enclosing function), `Upval` (its own capture), `Current` (itself). A local fn reaches itself with `GETSELF`, never by capture: no `Rc` cycle. Names in traces: `<lambda@l:c>`, `<partial f@l:c>`, or the `let` a lambda is bound to. The call inside a partial is a tail call.

## 6.9 Strings, `none`, `?`

An interpolated string is one `CONCAT` over consecutive registers. `e?` is `TRY`, test, return and record of the place in one (D26); in a lambda it returns from the lambda.

## 6.10 Type annotations

`Types::lower` makes `chunk::Type`; aliases are substituted, type arguments of records and classes erased.

| Site | Check |
|---|---|
| parameter | `CHECKTYPE` after the defaults |
| `let x: T` | `CHECKTYPE` after the value |
| result | `Proto::ret_type` at `RETURN` |
| lambda in a typed context | from `lambda_types` |
| a literal, also nested in collection literals | while compiling with the VM's own `find_mismatch` (E0401), then no instruction |
| `any`, type variables | none |

## 6.11 Overloads

`compile_family`: the members plus a **dispatcher** that owns the global slot, tests the arguments with `ISTYPE` (outer types) and tail-calls a member. Order by specificity over `overload::Kinds`; overlaps are E0602. Omitted arguments pass through as `Missing`.

## 6.12 Match

`FuncState::match_expr`: each test is followed by a `JMP` to the next arm, which it skips on success. A literal is tested for its type first, as `EQ` of different types is R0201. A bound name is another name for the subject's register. Ends with `NOMATCH` unless `pattern::always_taken`. E0604 (`pattern.rs`) compares arms in pairs only: `true` and `false` together do not count as everything.

## 6.13 Collections, records and methods

- Literals go through consecutive registers: 255 elements, 127 pairs (E0301).
- A constructor is a prototype (`compile_constructor`): defaults, a check per field, `NEWOBJ`. `**d` fills the other fields with `GETFIELD`.
- `x->m(a)`: with a known type `GETGLOBAL` of the slot `disk->m` (or the native `str->m`), with `x` as first argument; else `METHOD` looks it up at run time.

## 6.14 Local optimisations and non-goals

Constants once, small ints as immediates, `-literal` folded. No constant folding and no dead code removal: semantics are defined once, in the VM.

## 6.15 Change points

| Change | Place |
|---|---|
| kind of expression | `FuncState::expr_at` |
| branching construct | `emit_jmp`, `patch_here`; see `if_expr`, `logic`, `compare` |
| meaning of a name | `resolve.rs`; loading: `FuncState::name` |
| functions, calls, own calls | `compile_function`, `FuncState::call`, `own_tail_call`, `own_loop` |
| annotation checks | `Types::lower`, `check_annotation`, `check_literal` |
| overloads, match | `compile_family`, `overload.rs`; `match_expr`, `pattern.rs` |
