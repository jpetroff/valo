# 6 Name resolution and code generation

**Abstract.** Code is generated directly from the desugared AST in one
pass per function (no IR, D1), after a resolver pass that binds every name
to a global slot, a register-resident local, a capture or the running
closure, and records call plans, tail positions, known types and capture
lists in side tables. Registers are allocated as a stack, exploiting the
nested lifetimes of expression temporaries; control flow uses
`TEST`/`JMP` pairs with backpatching. Annotations are lowered to runtime
checks; overloads and `match` compile to type tests.

Files (all `compiler/src/`): [`resolve.rs`](../../compiler/src/resolve.rs),
[`codegen.rs`](../../compiler/src/codegen.rs),
[`types.rs`](../../compiler/src/types.rs),
[`overload.rs`](../../compiler/src/overload.rs),
[`pattern.rs`](../../compiler/src/pattern.rs).

```rust
pub fn resolve(modules: &[Module]) -> Result<Resolved, Vec<Diagnostic>>;
pub fn resolve_all(modules: &[Module]) -> (Resolved, Vec<Diagnostic>);   // partial result + errors (LSP)
pub fn compile(modules: &[Module], resolved: &Resolved, sm: &SourceMap, opts: Options)
    -> Result<Program, Vec<Diagnostic>>;
```

## 6.1 Register allocation

Within an expression, temporaries have nested lifetimes, so registers are
a stack: `free_reg` is the first free register, `alloc` returns and bumps
it, `free_to(r)` resets it. The central function compiles *into a
caller-chosen destination*:

```rust
fn expr(&mut self, e: &Expr, dst: u8)            // FuncState::expr → expr_at(e, dst, tail = false)
```

| Expression | Code |
|------------|------|
| small int | `LOADI dst n` |
| other int, float | `LOADK dst k` |
| `-lit` | folded: `LOADI dst -n` / `LOADK` |
| `-e` | `e → dst; NEG dst dst` |
| `a op b` | `a → dst; t = alloc(); b → t; OP dst dst t; free_to(t)` |

The left operand reuses `dst`; the right gets one fresh temporary. The
register need is 1 + the depth of the deepest chain of nested right
operands. Sethi–Ullman reordering would need fewer registers but is not
applied: evaluation order is strictly left to right, matching source
order of effects. Worked example (`three_op_expression` snapshot),
`(1 + 70000) * -3 - 2 ** 2`:

```text
LOADI 0 1; LOADK 1 0 (70000); ADD 0 0 1; LOADI 1 -3; MUL 0 0 1;
LOADI 1 2; LOADI 2 2; POW 1 1 2; SUB 0 0 1                    regs = 3
```

Limits: more than 255 registers (`MAX_REGS`), 65536 constants, or a jump
beyond ±2²³ is E0301. `alloc` keeps returning a dummy register after the
error so that all errors are reported in one run; counters are `u16` so
that 255 is detectable without overflow.

## 6.2 Resolver

The resolver walks all modules in dependency order with a stack of
function scopes (`FnScope`), each a stack of block scopes, and produces
`Resolved`:

| Table | Content |
|-------|---------|
| `names: NodeId → Res` | `Local(BindingId)`, `Global(GlobalId)`, `Upvalue { index }`, `SelfRef(BindingId)` |
| `lets: NodeId → Option<Res>` | slot defined by each `let` |
| `globals`, `locals`, `uses` | definitions and every name use with span (LSP, `--dump resolved`) |
| `calls: NodeId → CallPlan` | `slots: Vec<Slot>` (`Arg(i)`, `Missing`, `Spread`, `Keep`), `spread`, `accs` |
| `captures: NodeId → FnCaptures` | what each lambda/local fn captures |
| `sigs`, `known` | signatures of known functions by `SigKey` |
| `families` | overload families |
| `types`, `type_defs`, `type_names: Span → TypeId` | user types; a type name is resolved by *position* (same name may differ between files) |
| `methods`, `own_calls`, `lambda_types`, `inherited`, `hooks: Span → GlobalId` | method slots, own calls (A2), lambda types from context (S32), special-method calls (S36) |
| `scopes` | per-module scopes for lookup by spelling (LSP) |

Rules:

- Top-level `let`/`fn`/`def` → global slots (D4); globals of all modules
  share one table, qualified for display as `json::new`
  (`Module::qualified`). Slots `0..N` are the natives (`GlobalKind::Native`),
  never written. Inside blocks, `let` → local.
- Shadowing (S5): the initialiser of `let x = x + 1` is resolved before the
  new binding is pushed; lookup is innermost scope first, newest binding
  first.
- A name found in an enclosing function becomes a capture of *every*
  function in between (Lua's `singlevar`), and the use becomes
  `Res::Upvalue`.
- Known types (`Resolver::infer`): a forward-only, sound
  under-approximation of each expression's type from annotations, fields,
  declared results and operator semantics ("unknown" is always valid).
  Used to choose static method calls, report E0703/E0404 (arguments,
  annotated `let`s, declared results, defaults), and record
  special-method calls (`hooks`). One flow is inward: `Resolver::expect`
  passes the type required by the context to lambdas
  (`Resolved::lambda_types`, S32).
- Tail positions are tracked (`Pos`) so E0801/E0802 can say why a call is
  not a tail call; codegen recomputes tail positions (`expr_at`) and
  asserts agreement.

Resolver errors: E0201 undefined name (did-you-mean by edit distance over
visible names), E0203 top-level name used above its definition, E0204
local mutual recursion, E0205 wrong arity to a known fn, E0206 `_` as a
value, E0207 defined twice, E0208 `?` in a comprehension, E0402/E0403
types, E0404, E0421–E0425 keyword arguments, E05xx modules, E06xx
overloads/match, E0701–E0705 types and methods, E0801–E0802 recursion
(§8.2).

## 6.3 FuncState

One `FuncState` per function being compiled (Lua's `FuncState`):

```rust
struct FuncState<'r> {
    resolved: &'r Resolved, sm: &'r SourceMap,
    locals: HashMap<BindingId, u8>,      // binding → register
    proto: Proto,                        // being filled (§5.3)
    free_reg: u16, max_reg: u16,         // stack allocator; max → proto.num_regs
    consts: HashMap<ConstKey, u16>,      // constant dedup
    slot_checks: Vec<Option<u16>>, body_start: usize,
    last_reads: HashSet<NodeId>,         // reads eligible for TAKE (§6.7)
    diags: Vec<Diagnostic>,
}
```

| Method | Role |
|--------|------|
| `emit(instr, span)` | the only way to append code; appends to `code` and `spans` together (invariant: equal lengths) |
| `alloc`, `free_to` | register stack |
| `constant(k, span)` | deduplicated pool index |
| `load_int`, `load_float`, `load_str` | immediates vs. pool |
| `expr_at(e, dst, tail)` | the recursive compiler |
| `emit_jmp`, `patch_here` | backpatching |
| `declare_local`, `close_locals` | `Proto::locals` debug ranges |
| `finish(self)` | sets `num_regs`, returns `Proto` or diagnostics |

## 6.4 Program and module compilation

`compile` calls `compile_module` per module in dependency order (main
last). For each:

1. Create `<main>` (main file) or `<module NAME>` (`FuncState`).
2. **Hoisting:** for every top-level fn, `CLOSURE r k; SETGLOBAL r g`
   before any other line, so fns may be called above their definition and
   be mutually recursive.
3. Each top-level expression: compile into `R0`, `ECHO` if `--echo`, then
   lenient `TRY R0 R0 1` (an unobserved `err` must not vanish, Q23).
   Each top-level `let`: compile into a temporary, `CHECKTYPE` if
   annotated, `SETGLOBAL`.
4. `LOADUNIT r; RETURN r`, positioned on the line after the last (the
   debugger skips it, §13.5).

The `Program` collects the module protos as `inits`, the main proto, the
global table, types, native signatures and the file table.

## 6.5 Blocks and locals

`FuncState::block(items, dst)` records `free_reg`, gives each `let` the
next register (initialiser compiled directly into it), compiles
intermediate expression lines into a temporary and the last line into
`dst`, then frees back to the mark. Sequential blocks reuse registers
(`block_registers_are_reused`). Because bindings are immutable, a local's
register is written exactly once; a use is `MOVE dst r` or nothing if
`r == dst`.

Debug ranges: a `let` is live from the instruction after its initialiser
to the end of its block; a parameter for the whole function.

## 6.6 Control flow

Conditional branch = `TEST r B; JMP off`. Forward targets are unknown at
emission: `emit_jmp` writes a placeholder and returns its pc;
`patch_here(pc)` fills in the offset.

```text
if c then a else b          a and b                    a < b <= c
  c → dst                     a → dst                    a → dst; b → t1
  TEST dst 0                  TEST dst 0                 LT dst dst t1
  JMP else                    JMP end                    TEST dst 0
  a → dst                     b → dst                    JMP end
  JMP end                     [TEST dst 0; JMP +0]       c → t2
else: b → dst               end:                         LE dst t1 t2
end:                                                   end:
```

- The condition is computed into `dst`; both branches overwrite it.
- `or` is `and` with `TEST dst 1`.
- `and`/`or` operands must be bools. The right operand is checked with
  `TEST dst 0; JMP +0` unless it is bool by construction (comparison,
  `not`, bool literal, nested `and`/`or`).
- Chains evaluate each operand once, left to right, short-circuiting
  (`5 < 1 < 1 // 0` is `false`).
- `a > b` ≡ `LT dst b a`; `a >= b` ≡ `LE dst b a`.
- `assert e`: `e → t; ASSERT t 0`; if `e` is a single comparison, both
  sides go to `t+1`, `t+2` and the instruction is `ASSERT t 1` so the
  failure prints them.

## 6.7 Functions and calls

**Functions.** `compile_function` builds a child `Proto`: parameters in
`R0…R(arity−1)`, accumulators after them, then a prologue (defaults,
checks), the body into the next register, `RETURN`.

```mermaid
flowchart LR
    A["JMPIFSET p skip<br/>default of p<br/>(per defaulted param)"] --> B["CHECKTYPE i k<br/>(per annotated param)"]
    B --> C["accumulator start values<br/>JMPIFSET + init + CHECKTYPE"]
    C --> D["body → R(n)<br/>loop_start"] --> E["RETURN R(n)"]
```

**Call window.** For `f(a, b)` into `dst`, `FuncState::call` reserves
consecutive registers `base..base+2` for callee and arguments (`base =
dst` when `dst` is topmost, saving a `MOVE`), evaluates into them, then
emits `CALL base 2`. Reserving first permits any evaluation order: a
piped value is evaluated before the callee (Q17); keyword arguments are
evaluated in source order into their parameters' slots.

```text
print(sq(3))              5 |> add(1)            f(1, c=3) with fn f(a, b = 1, c = a * 2)
  GETGLOBAL 0 print         LOADI 1 5              GETGLOBAL 0 f
  GETGLOBAL 1 sq            GETGLOBAL 0 add        LOADI 1 1        a
  LOADI 2 3                 LOADI 2 1              LOADI 3 3        c → slot 3
  CALL 1 1                  CALL 0 2               LOADMISSING 2    b omitted
  CALL 0 1                                         CALL 0 3
```

**Keyword arguments and defaults** (M4b, D28). For a call to a known fn
the resolver's `CallPlan` maps arguments to parameter slots;
`Slot::Missing` emits `LOADMISSING`; trailing omitted parameters are not
passed (the VM pads with `Missing`). Defaults are computed by the callee
(`JMPIFSET` prologue): they may depend on earlier parameters, must work
for calls through function values, and are evaluated per call.

**Tail calls** (M5). `expr_at(e, dst, tail)` propagates tail position
through fn bodies, both `if` branches, `match` arms and the last line of a
block — not through `and`/`or`, comparisons, or anything in `<main>`. A
call in tail position is `TAILCALL`.

**Own calls and accumulators** (A2, S31). An own call is a call of a fn
inside itself (same `SigKey`; `Resolver::own_call`). Accumulators are
registers after the parameters that only own calls pass (`CALLOWN`,
`TAILOWN`), so `Proto::arity` excludes them and calls through unknown
values cannot reach them. In a tail own call, an accumulator not
mentioned is `Slot::Keep` (a `MOVE` from its own register).

**Own loops** (A3, `FuncState::own_loop`). A tail own call that omits no
ordinary default compiles to: checks of arguments that are not the same
parameter, `LOOP A n` (shift the new values down), `JMP` back to
`loop_start` (past the prologue). Unchanged `list<T>` parameters are not
re-checked, avoiding quadratic cost. `own_tail_call` replaces the last
read of a register that receives a new value by `TAKE`, so a list held
only by that register stays unshared and `append` mutates it in place
(`Rc::make_mut`). Reads are counted per register; captured values are
never taken.

```text
else: sum(xs, i=i + 1)      MOVE 3 0 / TAKE 4 1 / LOADI 5 1 / ADD 4 4 5
                            LOOP 3 2
                            JMP -15        ; to loop_start
```

## 6.8 Closures

Lambdas and local fns are compiled by `compile_function` like top-level
fns; `CLOSURE dst k` instantiates child `k`. Only the enclosing function
knows where each captured value lives, so `FuncState::closure` translates
the resolver's capture list into `Proto::upvals`:

| `UpvalSrc` | Captured from |
|------------|---------------|
| `Reg(r)` | enclosing function's register `r` |
| `Upval(i)` | enclosing function's own capture `i` |
| `Current` | enclosing function's own closure |

In the callee a captured name is `GETUPVAL dst i`; a local fn referring to
itself is `GETSELF dst` (it never captures itself, so no `Rc` cycle).

```text
fn outer(a: int) -> int                 captures (--dump resolved)
    fn mid(b: int) -> int                 mid     #0 a <- local#0
        let f = c => a + b + mid(0)       lambda  #0 a <- upval#0, #1 b <- local#2, #2 mid <- self
        f(1)
    mid(10)
```

Captures are copies (D5): bindings are immutable, so no open upvalues and
no `CLOSE`; a closure keeps the value it saw even if the name is later
shadowed.

Names (D23): a local fn keeps its name; a lambda bound directly by `let`
takes the binding name (`<fn sq/1>`); other lambdas `<lambda@l:c>`;
partials `<partial f@l:c>`; comprehension lambdas
`<comprehension@l:c>`. A partial's inner call is a tail call, so loops
through partials run in constant stack.

## 6.9 Strings, `none`, `?`

| Construct | Code |
|-----------|------|
| `'text'` | `LOADK dst k` (`Const::Str`, deduplicated) |
| `'a {x} b'` | parts into consecutive registers, one `CONCAT dst base n` (D25; `FuncState::interp`) — one allocation instead of one per `+` |
| `none` | `LOADNONE dst` |
| `e?` | `e → dst; TRY dst dst 0` — fused test/return that also records the `?` site (D26) |
| top-level expression line | lenient `TRY dst dst 1` |

`?` inside a lambda returns from the lambda (`TRY` acts on the running
frame).

## 6.10 Type annotations

`Types::lower` (`types.rs`) maps `TypeExpr` → `chunk::Type`: scalars,
`list<T>` → `List`, tuples, `dict<K, V>`, `A | B | none` → one flattened
`Union`, `T ! E` → `Result`, user types → `Named(TypeId)`, other names →
`Var` (type variable or `err`; accepts all). Generic aliases are
substituted (`Types::instance`, `substitute`); type arguments of records
and classes are erased.

| Site | Check |
|------|-------|
| parameter | `CHECKTYPE i k` after the defaults prologue (so computed defaults and calls through values are checked) |
| `let x: T = e` | `CHECKTYPE` after the initialiser |
| return type | `Proto::ret_type`, checked at `RETURN` |
| lambda in typed context | types from `Resolved::lambda_types` → `CHECKTYPE`, `ret_type`, `sigs` |
| literal initialiser / default / argument | checked at compile time with the VM's `find_mismatch`; mismatch → E0401 (`let r: float = 1` → "write it as a float: 1.0"); match → no instruction. A literal is a scalar (`literal_value`) or a list, tuple or dict literal of literals at any depth (`constant_value`, built like `NEWLIST`/`NEWTUPLE`/`NEWDICT` would); the message names the path (`element ['one']`, `mismatch_text`, shared with R0204) and the label points at the bad part. The container is still built at run time; only its check moves. A default is also checked at run time, for the values callers pass |
| `any`, type variables | nothing |

## 6.11 Overloads

A family (`fn add` + `overload fn add`, O1) compiles to its members plus a
**dispatcher** (`compile_family`) that owns the global slot and captures
the members as upvalues:

```text
function add arity=2 overloads=2
  ISTYPE 0 0 ; a: int     JMP to 7
  ISTYPE 1 1 ; b: int     JMP to 7
  GETUPVAL 2 0 ; $add     MOVE 3 0; MOVE 4 1; TAILCALL 2 2
  …                       (pc 7: next member)
  NOMATCH 0 2             R0209
```

Tests use outer types only (`Type::outer`). Member order is fixed at
compile time by specificity over `overload::Kinds` (a type as a set of
value kinds: `int | none` = {int, none}, `any` = all): a member whose sets
are all contained in another's comes first; other overlaps are E0602.
Dispatch is a tail call, so it adds no frame and is not counted as an
elided tail call (`Proto::overloads` marks dispatchers); omitted
parameters pass through as `Missing`.

## 6.12 Match

`FuncState::match_expr` compiles arms sequentially; each test is followed
by a `JMP next_arm` that the test skips on success.

| Pattern | Code |
|---------|------|
| `n: T` | `ISTYPE r k; JMP next` |
| literal `1`, `'a'` | `ISTYPE r k; JMP next; EQ t r lit; TEST t 0; JMP next` (type first: `EQ` of different types is R0201) |
| `true` | `ISTYPE r k; JMP next; TEST r 0; JMP next` |
| `none`, `()` | `ISTYPE r k; JMP next` |
| `ok(p)` / `err(p)` | `UNPACK q r 0/1; JMP next`, then `p` against `R[q]` |
| text pattern | `MATCHTEXT r k; JMP next` |
| `n`, `_` | nothing (a bound name aliases the subject register) |

Guards are ordinary `TEST`s. The match ends with `NOMATCH … 1` (R0210)
unless the last arm is irrefutable (`pattern::always_taken`). Clauses
(O3) are a `Match` over the parameter registers, ending in `NOMATCH 0 n 2`.
`pattern.rs` reports unreachable arms (E0604): arm *i* is unreachable if an
earlier unguarded arm covers it (pairwise only; `true` + `false` do not
jointly cover `bool`).

## 6.13 Collections, records and methods

| Construct | Code |
|-----------|------|
| `[a, b, …]` | elements into consecutive registers, `NEWLIST dst base n` (≤ 255 elements, else E0301) |
| `(a, b)`, `{k: v}` | `FuncState::sequence`: `NEWTUPLE dst base n`; `NEWDICT dst base n` over 2n registers (≤ 127 entries) |
| `xs[i]` | `INDEX dst dst t`, span of the whole expression (CLI names the access path in R0401) |
| `d.key` | `GETFIELD dst k` (in place) |
| built-in in a rewrite | `GETGLOBAL dst id` (`ExprKind::Builtin`) |
| record constructor | `compile_constructor`: prologue (defaults, `CHECKTYPE` per field), `NEWOBJ`; called only with a full `CallPlan`; `**d` fills other fields by `GETFIELD` (`Slot::Spread`) |
| `x->m(a)`, type known | `GETGLOBAL` of the method slot (`disk->full`, or the native `str->trim` for built-in types), receiver as first argument |
| `x->m(a)`, type unknown or class-inherited method | `MOVE base+1 x; METHOD base 'm'; …; CALL` |

```text
d->full(k=1)    (known)      x->full()   (unknown)
  GETGLOBAL 1 d                MOVE   1 x
  GETGLOBAL 0 disk->full       METHOD 0 'full'
  LOADI 2 1                    CALL   0 1
  CALL 0 2
```

Operators on records compile as ordinary opcodes; the VM dispatches to
operator methods (§7.7).

## 6.14 Local optimisations and non-goals

Peephole decisions made during emission: constant deduplication
(`constants_are_deduplicated`), immediates for −32768…32767, folding of
negated literals (safe because lexer literals are non-negative and ≤
`i64::MAX`). No constant folding, dead-code elimination or static type
inference: `1 + 2.0` compiles and fails at run time (R0201); operator
semantics (`//` on negatives) are defined once, in the VM.

## 6.15 Change points

| Change | Location |
|--------|----------|
| new expression kind | `FuncState::expr_at`, new arm |
| operator → opcode | `let opcode = match op { … }` in the `Binary` arm |
| name loading | `FuncState::name` (`GETGLOBAL`/`MOVE`/`GETUPVAL`/`GETSELF`); meaning: `resolve.rs` |
| branching construct | `emit_jmp`, `patch_here`; see `if_expr`, `logic`, `compare` |
| local lifetime | `FuncState::block` |
| function compilation | `compile_function`; captures: `lookup_in` (resolver), `FuncState::closure` |
| calls | `FuncState::call`; own calls: `own_tail_call`, `own_loop` |
| annotation checks | `Types::lower`, `FuncState::check_annotation`, `check_literal` |
| overloads / match | `compile_family`, `overload.rs`; `match_expr`, `pattern.rs` |
