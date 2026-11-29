# Chapter 6 — Code Generation

## 6.1 Theory: from tree to instructions

**Code generation** walks the syntax tree and emits instructions for the
target machine. For a register machine, the central question is **register
allocation**: which register holds each intermediate value?

Optimising compilers build an intermediate representation, compute value
lifetimes and colour an interference graph. Simple compilers for register VMs
— Lua's among them — use a much simpler scheme that works because expression
temporaries have **nested lifetimes**: the temporary for `2 * 3` in
`1 + 2 * 3` is created after, and dies before, the one holding `1`. So
registers can be allocated like a **stack**:

- `free_reg` is the first unused register;
- *allocate* returns `free_reg` and increments it;
- *free* resets `free_reg` back down.

valo generates code **directly from the AST** in one pass (no intermediate
representation; plan D1), like Lua's `lcode.c`.

## 6.2 The core idea: compile into a destination

The central function has the signature

```rust
fn expr(&mut self, e: &Expr, dst: u8)      // compiler/src/codegen.rs, FuncState::expr
```

meaning "emit code that leaves the value of `e` in register `dst`". The
*caller* chooses the destination. Each expression kind is one case:

| Expression | Emitted code |
|------------|--------------|
| `Int(n)`, small | `LOADI dst n` |
| `Int(n)`, large | `LOADK dst k` with `consts[k] = n` |
| `-e` | code for `e` into `dst`; `NEG dst dst` |
| `-<literal>` | folded: `LOADI dst -n` (no `NEG`) |
| `a op b` | code for `a` into `dst`; `t = alloc()`; code for `b` into `t`; `OP dst dst t`; `free_to(t)` |

The binary rule is the whole register-allocation strategy: the left operand
reuses the destination, the right operand gets one fresh temporary, which is
released as soon as the operator has consumed it.

### Worked example

`(1 + 70000) * -3 - 2 ** 2` (the snapshot test `three_op_expression`):

```text
expr(Sub, dst=0)
├─ expr(Mul, dst=0)
│  ├─ expr(Add, dst=0)
│  │  ├─ expr(1, dst=0)           LOADI 0 1
│  │  ├─ t=1: expr(70000, 1)      LOADK 1 0        ; 70000  (constant pool)
│  │  └─                          ADD   0 0 1      free R1
│  ├─ t=1: expr(-3, 1)            LOADI 1 -3       (folded negation)
│  └─                             MUL   0 0 1      free R1
├─ t=1: expr(Pow, dst=1)
│  ├─ expr(2, 1)                  LOADI 1 2
│  ├─ t=2: expr(2, 2)             LOADI 2 2
│  └─                             POW   1 1 2      free R2
└─                                SUB   0 0 1      free R1
                                  LOADUNIT 0 ; RETURN 0
```

Three registers in total (`regs=3` in the disassembly): `R2` was needed only
because the right operand of `-` was itself a binary expression. In general,
this scheme needs one register plus one per level of the deepest chain of
nested *right* operands. Sethi and Ullman showed that evaluating the
"heavier" subtree first can need fewer registers; valo keeps strict
left-to-right evaluation because the order of side effects (M4+) must match
the source.

## 6.3 FuncState

File: [`compiler/src/codegen.rs`](../compiler/src/codegen.rs)

```rust
struct FuncState {                  // Lua: FuncState in lparser.h
    proto: Proto,                   // the prototype being filled (chapter 5)
    free_reg: u16,                  // first free register
    max_reg: u16,                   // high-water mark → proto.num_regs
    int_consts: HashMap<i64, u16>,  // value → constant index (deduplication)
    diags: Vec<Diagnostic>,         // code generation errors
}
```

| Method | Job |
|--------|-----|
| `new(name, def_span)` | empty prototype |
| `emit(instr, span)` | append to `proto.code` **and** `proto.spans` — the only way instructions are added, so the span table is always complete |
| `alloc(span) -> u8` | next register; E0301 if more than 255 are needed |
| `free_to(reg)` | release `reg` and everything above |
| `int_const(n, span) -> u16` | index of `n` in the pool, adding it once |
| `load_int(n, dst, span)` | `LOADI` if `n` fits in `i16`, else `LOADK` |
| `expr(e, dst)` | the recursive compiler (6.2) |
| `finish(self)` | set `num_regs`, return the `Proto` or the errors |

The register counters are `u16` although registers are `u8`: that way
`free_reg` can reach 255 and be detected as "too many" without overflowing.
`alloc` keeps returning a dummy register after reporting E0301 so that code
generation finishes and reports all errors at once.

### Compiling the program — `compile`

```rust
pub fn compile(modules: &[Module], resolved: &Resolved, sm: &SourceMap, opts: Options)
    -> Result<Program, Vec<Diagnostic>>
```

`compile` calls `compile_module` for every file, in dependency order (chapter
4). The last one is the main file:

1. Create the `<main>` `FuncState` (`<module json>` for an imported file).
2. For each top-level expression: allocate `R0`, compile into it, emit `ECHO`
   if `--echo` was given, free `R0` again. For each top-level `let`: compile
   the initialiser into a temporary and store it with `SETGLOBAL`.
3. Emit `LOADUNIT r; RETURN r` (every function returns a value; a script's
   result is `()`).
4. `finish()`. `compile` wraps all of them in a `Program` with the globals
   table, the file names and the line indexes.

The globals of all files live in one table, so `json::new(x)` is the same
`GETGLOBAL` + `CALL` as a call within the file. A module's fns and globals are
named `json::new` (`Module::qualified`) in traces and the debugger.

## 6.4 Names: the resolver, globals and locals

File: [`compiler/src/resolve.rs`](../compiler/src/resolve.rs)

Before code generation, the **resolver** decides what every name refers to.
It walks the tree with a stack of scopes (the top level, then one per
indented block) and records, keyed by `NodeId`:

- for every `let`: the slot it defines — a **global** (`Res::Global(GlobalId)`)
  at top level, a **local** (`Res::Local(BindingId)`) inside a block;
- for every name: the slot it reads.

Shadowing (syntax.md S5) falls out of the order of work: the initialiser of
`let x = x + 1` is resolved *before* the new `x` is pushed, so it reads the
previous one; the new binding gets a new slot. Lookup searches the innermost
scope first and, inside a scope, the newest binding first. Errors: E0201
undefined name (with a "did you mean" from an edit-distance search over the
visible names), E0203 a top-level name used above its `let`, E0206 `_` used
as a value. `valo check f.vl --dump resolved` prints the result.

Code generation then only looks names up:

- a **global** is an index into the VM's globals array: `SETGLOBAL r g`
  after the `let`, `GETGLOBAL dst g` at each use. Top-level bindings are
  globals (plan D4) so that functions (M4) can reach them by index;
- a **local** lives in a register: the `let` allocates the next free register
  and compiles the initialiser straight into it (`FuncState::locals` maps the
  binding to it); a use is `MOVE dst r`, or nothing if it is already in `dst`.

## 6.5 Blocks: registers live as long as their scope

`FuncState::block(items, dst)` remembers `free_reg`, gives each `let` the next
register, compiles a middle expression line into a temporary, the last line
into `dst`, and finally releases everything above the remembered mark. The
next block reuses the same registers — the test `block_registers_are_reused`
checks `regs=4` for two sequential blocks against a hand count. Because
bindings are immutable, a local's register is written exactly once.

For the debugger, codegen also writes down *which name lives in which
register when* (`FuncState::declare_local` and `close_locals` →
`Proto::locals`): a `let` is live from the instruction after its
initialiser to the end of its block, a parameter for the whole function.
`--dump bytecode` prints this as the `locals:` table; chapter 13 explains
how the Variables view uses it.

## 6.6 Jumps: `if`, `and`/`or`, comparison chains

A conditional jump is Lua's pair `TEST A B; JMP sJ`: `TEST` skips the `JMP`
unless `R[A] == B`. The jump distance is unknown when the `JMP` is emitted, so
`emit_jmp` writes a placeholder and returns its index, and `patch_here`
fills in the offset once the target is reached (**backpatching**; offsets
beyond ±8M instructions are E0301).

```text
if c then a else b            a and b                  a < b <= c
  c → dst                       a → dst                  a → dst;  b → t1
  TEST dst 0                    TEST dst 0               LT dst dst t1
  JMP else                      JMP end                  TEST dst 0
  a → dst                       b → dst                  JMP end
  JMP end                       [TEST dst 0; JMP +0]     c → t2
else: b → dst                 end:                       LE dst t1 t2
end:                                                   end:
```

- The condition uses `dst` itself: both branches overwrite it.
- `or` is the same as `and` with `TEST dst 1` (jump when true).
- `and`/`or` operands must be bools. `TEST` checks the left one; the right
  one is checked by `TEST dst 0; JMP +0` (both outcomes continue at the same
  place) unless it is a bool by construction (a comparison, `not`, a bool
  literal, another `and`/`or`).
- In a chain each operand is evaluated once, left to right, and a false link
  skips the rest — so `5 < 1 < 1 // 0` is `false`, not an error.
- `a > b` is emitted as `LT dst b a` (one opcode pair for four operators).
- `assert e` evaluates `e` into a register `t` and emits `ASSERT t 0`. If `e`
  is a single comparison, its two sides go to `t+1` and `t+2` and the
  instruction is `ASSERT t 1`, so a failure can print both values.

## 6.7 Small optimisations

- **Constant pool deduplication**: `100000 + 100000` stores `100000` once
  (test `constants_are_deduplicated`). The key is `ConstKey`: floats by bit
  pattern, so `0.0` and `-0.0` are distinct constants.
- **Immediate operands**: integers −32768…32767 go directly into the
  instruction (`LOADI`), avoiding a memory access to the pool.
- **Negative literal folding** (ints and floats): `-3` becomes `LOADI 1 -3` rather than
  `LOADI 1 3; NEG 1 1`. The tree is `Unary(Neg, Int(3))`; the fold is safe
  because the lexer only produces non-negative literals ≤ `i64::MAX`, whose
  negation always fits.

These are *peephole-style* decisions made locally while emitting. Anything
more (constant folding of whole expressions, dead code removal) would be the
job of a separate pass, not planned for the MVP.

## 6.8 Functions and calls

**One `FuncState` per function.** `compile_function` compiles a `fn` into its own
`Proto`: each parameter gets the next register (`R0…R(arity-1)`, recorded in
`FuncState::locals` like a `let`), the body goes into the next register, and
`RETURN` returns it. The finished prototype becomes a child of `<main>`
(`Proto::protos`); `CLOSURE r k` turns child `k` into a function value at
runtime.

**Hoisting.** Before any top-level line, `<main>` creates every top-level fn
and stores it in its global slot, so a call may appear above the definition
and fns may call each other in any order:

```text
0000  CLOSURE   0 0    ; <fn sq/1>
0001  SETGLOBAL 0 3    ; sq          (slots 0..2 are the built-ins)
```

**The call window.** For `f(a, b)` into `dst`, `FuncState::call` first
reserves consecutive registers `base, base+1, base+2` (callee and arguments;
`base = dst` when `dst` is the topmost register, which saves a `MOVE`), then
evaluates into them, then emits `CALL base 2`. Reserving first means the
pieces can be evaluated in any order without moving values afterwards: a
call made from a pipe (`x |> f(a)`, rewritten by `desugar.rs` to `f(x, a)`
with `piped = true`) evaluates `x` *before* `f` (Q17); keyword arguments
(M4b) will be evaluated in source order straight into the slots of their
parameters.

**Keyword arguments and defaults** (M4b, plan D28). Parameters with a
default are passed by name. For a call to a known fn the resolver records a
`CallPlan`: which argument fills which parameter. `call` then makes window
slot `k` parameter `k`, evaluates the arguments *in source order* into their
slots, and puts `LOADMISSING` into a slot nobody filled; trailing omitted
parameters are not passed at all (the VM pads them). The callee computes a
missing value itself, in a prologue before its body:

```text
fn f(a: int, b: int = 1, c: int = a * 2)      f(1, c=3)
  JMPIFSET  1 +1   ; b passed? skip              GETGLOBAL 0 f
  LOADI     1 1                                  LOADI     1 1      a
  JMPIFSET  2 +3   ; c passed? skip              LOADI     3 3      c (slot 3)
  MOVE 2 0; LOADI 3 2; MUL 2 2 3                 LOADMISSING 2      b omitted
  … body …                                       CALL      0 3
```

Defaults are compiled callee-side (not copied to every call site) because
they may use earlier parameters, must work for calls through a function
value, and are evaluated anew at each call.

```text
print(sq(3))             5 |> add(1)  into R0
  GETGLOBAL 0 print        LOADI     1 5      piped value first
  GETGLOBAL 1 sq           GETGLOBAL 0 add    then the callee
  LOADI     2 3            LOADI     2 1      then the other arguments
  CALL      1 1            CALL      0 2
  CALL      0 1
```

**Tail calls** (M5). `FuncState::expr_at(e, dst, tail)` carries one more
fact: whether `e`'s value is the function's result. That holds for the fn
body, for both branches of an `if` in tail position and for the last line
of a block in tail position — not for `and`/`or` operands, comparisons or
anything in `<main>`. A call in tail position is emitted as `TAILCALL`,
which makes the callee *replace* the current frame:

```text
fn loop(n: int, acc: int) -> int =                 GETGLOBAL 2 loop
    if n == 0 then acc else loop(n - 1, acc + n)   … arguments …
                                                   TAILCALL  2 2
```

So a loop written as recursion runs in one frame; `1 + loop(…)` is not a
tail call (the addition still needs the result) and stays `CALL`.

**Own calls and accumulators** (A2, S31). An *own call* is a call of a fn inside
itself. The resolver finds them (`Resolver::own_call`, `Resolved::own_calls`): the
callee has the same `SigKey` as one of the fns being resolved. It also knows the tail
positions, which it passes down with each expression (`Pos`), because E0801 and E0802
need to say *why* a call is no tail call. Code generation has its own idea of tail
positions (`expr_at`) and asserts that both agree.

Accumulators are locals in the registers after the parameters. They are no
parameters, because a call through an unknown value could then pass them by
position. So `Proto::arity` does not count them, and only own calls, where the
compiler knows the callee, pass them, with opcodes of their own:

```text
@acc(a = n, b: int = 1)        0000 CHECKTYPE 0 0     parameter n
fn f(n: int) -> int            0001 JMPIFSET  1 1     a passed? (own call)
    if n == 0: a               0002 MOVE      1 0     a = n
    else: f(n - 1, a=b)        0003 JMPIFSET  2 1
                               0004 LOADI     2 1     b = 1
                               0005 CHECKTYPE 2 1     accumulator b
```

The plan of such a call (`CallPlan::accs`) has a slot for every parameter and
accumulator; one that a tail call leaves out is `Slot::Keep`, a `MOVE` from its own
register. Start values come after the checks of the parameters they may use.

**Own loops** (A3). A tail own call need not even leave its frame
(`FuncState::own_loop`): check the arguments that are not the same parameter again,
`LOOP` them down to the parameters, and `JMP` back to the first instruction of the
body, past the prologue.

```text
    else: sum(xs, i=i + 1)         MOVE 3 0 / TAKE 4 1 / LOADI 5 1 / ADD 4 4 5
                                   LOOP 3 2
                                   JMP  -15        ; to the body
```

`xs: list[int]` is not checked again: a check of a list looks at every element, so a
loop over its indices used to take quadratic time. It is not possible if an ordinary
default is omitted, since the prologue computes it.

A list grows in place only if nothing else refers to it (`Rc::make_mut`), but
`MOVE` copies a reference: in `f(n - 1, out=out->append(n))` the register of `out`
holds a second one. After a tail own call nobody reads the old frame, so a slot that
gets a new value, and that the arguments read exactly once, is moved out of its register
by `TAKE` (`FuncState::own_tail_call`). Reads are counted by register: a name in a pattern
may be another name of a parameter (`| ys, n ~> f(xs->append(n), len(ys))`). What a
lambda in the arguments captures is not taken.

## 6.9 Closures: lambdas, local fns and captures (M6)

A lambda (`x => x + n`) and a `fn` inside a block are compiled exactly like
a top-level fn — `compile_function` builds a child `Proto`, `CLOSURE dst k`
turns it into a value — with one addition: they may use locals of the
functions around them. Those values are **captured**.

**Who captures what is decided by the resolver.** Lookup walks a stack of
functions (`FnScope`s, innermost last). A name found in an enclosing
function's scopes becomes a capture of *every* function in between (Lua's
`singlevar`), and the use becomes `Res::Upvalue { index }`:

```text
fn outer(a: int) -> int                  captures (valo check --dump resolved)
    fn mid(b: int) -> int                  mid     #0 a <- local#0      (a register of outer)
        let f = c => a + b + mid(0)         lambda  #0 a <- upval#0      (mid's own capture)
        f(1)                                        #1 b <- local#2      (a register of mid)
    mid(10)                                         #2 mid <- self       (mid's closure)
```

**The enclosing function fills in the descriptors.** Only the function that
executes `CLOSURE` knows where each value lives, so `FuncState::closure`
turns the resolver's list into `Proto::upvals`: `UpvalSrc::Reg(r)` for its
own local in `R[r]`, `Upval(i)` for something it captured itself,
`Current` for its own closure. In the callee a captured name compiles to
`GETUPVAL dst i`; a local fn naming *itself* compiles to `GETSELF dst`
(the running closure), so it never needs to capture itself:

```text
function mid arity=1 regs=5 upvals=1        function f arity=1 regs=4 upvals=3
  CLOSURE   2 0    ; <fn f/1>                 GETUPVAL  1 0    ; a
  …                                           GETUPVAL  2 1    ; b
upvals:                                       …
  0   a   <- R0                               GETUPVAL  2 2    ; mid
                                            upvals:
                                              0 a <- upval 0, 1 b <- R0, 2 mid <- self
```

Captures are **copies** (plan D5): bindings are immutable, so a copy taken
when the closure is created is as good as a reference. That removes Lua's
open upvalues and `CLOSE` instruction, and a closure that captured `x`
keeps the old value after `let x = …` shadows it.

**Names** (plan D23): a local fn keeps its name; a lambda bound directly by
`let` takes the binding's name (`let sq = x => …` shows as `<fn sq/1>`);
any other lambda is `<lambda@line:col>`; a `_` partial is
`<partial f@line:col>`.

**`_` partials are lambdas made by `desugar.rs`.** `add(1, _)` becomes a
block that evaluates the fixed argument once and ends with a lambda that
captures it (a lambda argument stays in the call, where it finds its types); `x |> f(a, _)` puts `x` into the `_` slot and makes no lambda:

```text
let inc = add(1, _)                         print(5 |> add(2, _))
  LOADI     1 1        ; $a0 = 1              LOADI     3 5      piped value first
  CLOSURE   0 1        ; <partial add@2:11>   GETGLOBAL 1 add
  SETGLOBAL 0 4        ; inc                  LOADI     2 2
function <partial add@2:11> upvals=1          CALL      1 2
  GETGLOBAL 1 3 ; add / GETUPVAL 2 0 ; $a0 / MOVE 3 0 / TAILCALL 1 2
```

The call inside the partial is a tail call, so a loop driven through a
partial still runs in constant stack space.

## 6.10 Strings, `none` and `?` (M7)

A string literal is a constant (`Const::Str`, deduplicated like numbers)
loaded with `LOADK`. An interpolated string puts every part — text pieces
as constants, expressions compiled normally — into consecutive registers
and joins them with one `CONCAT` (plan D25; `FuncState::interp`):

```text
print('n = {n}, next {n + 1}')
  GETGLOBAL 0 0      ; print
  LOADK     2 1      ; 'n = '
  GETGLOBAL 3 6      ; n
  LOADK     4 2      ; ', next '
  GETGLOBAL 5 6      ; n
  LOADI 6 1; ADD 5 5 6
  CONCAT    1 2 4    ; R1 = R2 ++ R3 ++ R4 ++ R5
  CALL      0 1
```

The alternative — rewriting to `'n = ' + str(n) + …` — would allocate an
intermediate string per `+`.

**`none` and `?`.** `none` is `LOADNONE dst`. `e?` compiles `e` into `dst`
and adds `TRY dst dst 0`: one fused instruction instead of a test, a jump
and a `RETURN`, because it also records the `?`'s position on the `err`
(plan D26). Every expression line of `<main>` ends with a *lenient*
`TRY dst dst 1`, which lets every value through except an `err`: a result
that nobody looked at must not vanish silently (Q23). `?` inside a lambda
returns from the lambda — `TRY` acts on whatever frame runs it.

## 6.11 Lists, tuples and dicts (M8, C0)

A list literal works like an interpolated string: every element is
compiled into the next free register, then one `NEWLIST dst base n` moves
them into a new list (so at most 255 elements per literal, E0301). An index
`xs[i]` compiles the base into `dst`, the index into a temporary, and emits
`INDEX dst dst tmp` with the span of the *whole* expression — the CLI reads
that span's source text to name the access path in R0401. Comprehensions
and `in` never reach codegen (they are calls after `desugar.rs`); the
built-in they call is `ExprKind::Builtin(id)`, compiled to
`GETGLOBAL dst id`, because built-in slots are numbered `0..N` and never
written:

```text
let map = 0                                GETGLOBAL 0 21   ; map  (the built-in)
[x * y for x in xs if x in [1, 3]]         GETGLOBAL 3 22   ; filter
                                           GETGLOBAL 4 32   ; xs
                                           CLOSURE   5 0    ; <fn <comprehension@4:1>/1>
                                           CALL      3 2
```

Tuple and dict literals are compiled by the same function
(`FuncState::sequence`): `NEWTUPLE dst base n`, and `NEWDICT dst base n` over `n`
key/value pairs in `2n` registers (so at most 127 entries per literal).
`d.key` is `GETFIELD dst k`, which replaces the dict in `dst` with its value:
with only two operands, the name may be any of 65536 constants, which a long
script needs.

```text
let cfg = {'port': 22}                     LOADK     1 0    ; 'port'
                                           LOADI     2 22
                                           NEWDICT   0 1 1
                                           SETGLOBAL 0 42   ; cfg
cfg.port                                   GETGLOBAL 0 42   ; cfg
                                           GETFIELD  0 0    ; 'port'
```

## 6.11a Records (C1)

The resolver numbers the types (`Resolved::types`) before it looks at any
annotation, and records which type a name means by the *position* of the name
(`Resolved::type_names`): the same name may mean different types in two files.
A record also gets a global slot, for its constructor. `compile_constructor`
makes it: the prologue of a fn (defaults, `CHECKTYPE` per field), then `NEWOBJ`,
which takes the fields from the registers of the parameters. It is only ever
called with a `CallPlan` with one slot per field, so the VM needs no keyword
arguments: an omitted field is `LOADMISSING`, and with a spread the other fields
are read from the record (`Slot::Spread`):

```text
disk(**d, used=2)                          GETGLOBAL 0 42   ; disk
                                           GETGLOBAL 4 43   ; d
                                           CHECKTYPE 4 0    ; `**` in disk(…): disk
                                           LOADI     3 2
                                           MOVE      1 4
                                           GETFIELD  1 1    ; 'host'
                                           MOVE      2 4
                                           GETFIELD  2 2    ; 'mount'
                                           CALL      0 3
```

## 6.11b Methods and known types (C2)

A method is a function with a global slot (`disk->full`), like a top-level fn,
and `self` in its first register. In a call the receiver is the first argument:

```text
d->full(k=1)      known type        x->full()         unknown type
  GETGLOBAL 1 d                       MOVE   1 x
  GETGLOBAL 0 disk->full              METHOD 0 'full'
  LOADI     2 1                       CALL   0 1
  CALL      0 2
```

`METHOD` looks the method up in the type of the value. Which of the two is
emitted is decided by the resolver: `Resolver::expr` records what each expression
is known to be (`infer`), from its children. That is not type inference: nothing
flows backwards, and "unknown" is always an answer. What it says must be true,
so it only uses what the VM checks (annotations, fields, declared results) or what
the operation implies. A method that a class gets from the value it wraps is
always called with `METHOD`, which also replaces `self`. The methods of the built-in
types (C3) have the global slots of their natives: `s->trim()` on a known str is
`GETGLOBAL 0 str->trim`. Operators compile as always; the VM finds their methods. What
`infer` takes for the type of `a + b` is the declared result of the method.

The same types give E0703 (no such member) and E0404 (an argument whose kinds of
values, `overload::Kinds`, are disjoint from the parameter's, or a known function
that does not fit a function type, S32). The result of a call through a function
type is known unless it may hold a record or class: a generic function can
promise more than its body keeps (`f3/generic_result`), and a method must not be
chosen by that.

**Types of lambdas** (S32). One thing does flow inwards: before an expression is
resolved, `Resolver::expect` notes the type that its place asks for, and a lambda
takes its parameters and result from there (`Resolved::lambda_types`). They become
`CHECKTYPE`s and `Proto::ret_type`, like annotations, and `Proto::sigs`. A `_`
partial has the types of its callee (`partial_types`), which checks them itself.

## 6.12 Type annotations (M10)

`Types::lower` (`types.rs`) turns an annotation (`TypeExpr`) into the VM's `chunk::Type`:
`int` → `Type::Int`, `list[T]` → `List`, `(A, B)` → `Tuple`, `dict[K, V]` → `Dict`, `A | B | none` → one flattened
`Union`, `T ! E` → `Result`, a type made by `def` → `Named` (an index into
`Program::types`, C1), any other name → `Var` (a type variable, or
`err`; both accept everything). Then:

- **parameters**: after the defaults prologue, one `CHECKTYPE i k` per
  annotated parameter, so a computed default is checked too, and so is a
  call through a function value (the check is in the callee);
- **`let x: T = e`**: `CHECKTYPE` right after the initialiser;
- **return type**: `Proto::ret_type`, checked by the VM at `RETURN`;
- **literals**: if `e` (or a parameter default) is a literal, the check runs
  *now*, with the VM's own `find_mismatch`; a mismatch is E0401
  (`let ratio: float = 1` → "write it as a float: 1.0"), a match needs no
  instruction;
- `any` and type variables emit nothing.

```text
fn sq(x: int) -> int = x * x
  function sq arity=1 regs=3 consts=0 protos=0 -> int
    0000  [1:7]   CHECKTYPE 0 0      ; parameter x of sq: int
    0001  [1:24]  MOVE      1 0
    …
```

### Overloads (O1)

File: [`compiler/src/overload.rs`](../compiler/src/overload.rs)

A family (`fn add` + `overload fn add`) compiles to its members and one
**dispatcher**, a function that looks at its arguments and tail calls a member.
Only the dispatcher has a global slot; it captures the members as upvalues.

```text
function add arity=2 overloads=2        the dispatcher
  ISTYPE   0 0      ; a: int            skip the next instruction if R0 is an int
  JMP      to 7                         not an int: try the next member
  ISTYPE   1 1      ; b: int
  JMP      to 7
  GETUPVAL 2 0      ; $add              the int member
  MOVE     3 0; MOVE 4 1
  TAILCALL 2 2
  …                                     pc 7: the float member, the same way
  NOMATCH  0 2                          R0209
```

Because it is a tail call, dispatch adds no frame, and the VM does not count it
as an elided tail call (`Proto::overloads` marks a dispatcher). Omitted
parameters are passed on as `Missing`, so each member computes its own
defaults. Calls need nothing special: the family is an ordinary function value.

The order of the tests is fixed while compiling. An outer type is a set of
*kinds* of values (`overload::Kinds`): `int | none` is `{int, none}`, `any` is
everything. A member is more specific if each of its sets is contained in the
other's; those members come first. Two members that overlap otherwise are
E0602.

### Match (O2)

`FuncState::match_expr` compiles the arms one after the other. Each test is
followed by a jump to the next arm, which the test *skips* when it succeeds:

| pattern      | code |
|--------------|------|
| `n: T`       | `ISTYPE r k; JMP next` |
| `1`, `'a'`   | `ISTYPE r k; JMP next`, then `EQ tmp r lit; TEST tmp 0; JMP next` |
| `true`       | `ISTYPE r k; JMP next; TEST r 0; JMP next` |
| `none`, `()` | `ISTYPE r k; JMP next` |
| `ok(p)`      | `UNPACK q r 0; JMP next`, then `p` against `R[q]` |
| `n`, `_`     | nothing |

A literal tests the type first, because `EQ` of two types is R0201. A bound name
costs nothing: it is another name for the register that holds the value (a
local is matched in its own register, since locals never change). The guard is
an ordinary `TEST`. `NOMATCH … 1` (R0210) ends the match, unless the last arm
takes every value (`pattern::always_taken`).

**Clauses** (O3) need nothing new. The parser turns the body of
`fn gcd(a: int, b: int)` + `| a, 0 ~> …` into a `Match` whose subjects are the
names `a` and `b` (`Match::clauses`). Parameters are matched in their own
registers, so no value is copied, and `NOMATCH 0 2 2` reports them.

[`pattern.rs`](../compiler/src/pattern.rs) finds unreachable arms (E0604) for
the resolver: arm `i` is unreachable if one earlier arm without a guard
*covers* it. Arms are compared one to one, so `true` and `false` together do
not count as covering a bool.

## 6.13 What codegen does *not* do

- It does not infer types: `1 + 2.0` compiles, and the VM reports R0201
  (`arith`, chapter 7). Annotations are checked when the program runs
  (above); static checking arrives post-MVP.
- It does not decide *meaning* of operators: `IDIV` is emitted for `//`; what
  `//` does with negative numbers is defined once, in the VM.

## 6.14 Where to change things

| Task | Where |
|------|-------|
| compile a new expression kind | `FuncState::expr`: new `match` arm |
| map a new operator to an opcode | the `let opcode = match op { … }` in the `Binary` arm |
| how names are loaded | `FuncState::name` (`GETGLOBAL` / `MOVE` / `GETUPVAL` / `GETSELF`); what they mean: `resolve.rs` |
| a new branching construct | `emit_jmp` + `patch_here`; see `if_expr`, `logic`, `compare` |
| register lifetime of locals | `FuncState::block` |
| how a fn or lambda is compiled | `compile_function` (parameters, body, `RETURN`) |
| what a closure captures | `resolve.rs` (`lookup_in`), then `FuncState::closure` (descriptors) |
| how `_` partials are rewritten | `desugar.rs` (`Desugar::partial`) |
| how calls are compiled | `FuncState::call` (the argument window) |
| point runtime errors at the operator | pass `*op_span` instead of `e.span` to the arithmetic `emit` |
| annotation checks | `Types::lower`, `FuncState::check_annotation`, `check_literal` |

## 6.15 Exercises

1. Compile `1 + (2 + (3 + 4))` and `((1 + 2) + 3) + 4` with
   `valo check f.vl --dump bytecode`. Compare `regs=`. Why do they differ?
2. Implement constant folding for `Binary` with two `Int` children (compute at
   compile time with `valo_vm::vm::int_arith`). Which runtime errors must you
   preserve, and how? (Hint: `1 // 0` must still fail at runtime, or become a
   compile error — a language design decision.)
3. `a + b` with two locals emits `MOVE 0 1; MOVE 3 2; ADD 0 0 3`. Change the
   `Binary` arm so that an operand which is a local is used from its own
   register (`ADD 0 1 2`). Which snapshot changes?

## 6.16 Further reading

- *The Implementation of Lua 5.0*, §6 (register allocation in the compiler).
- Lua 5.4 source: `lcode.c` — `luaK_exp2nextreg`, `freereg`, `luaK_code`.
- *Crafting Interpreters*, ch. 17 (code generation for a stack machine — a
  useful contrast).
- Sethi & Ullman, "The Generation of Optimal Code for Arithmetic
  Expressions", JACM 1970.
