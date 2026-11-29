# Strict function signatures for function parameters (S32, milestones F0–F4)

For implementing agents. Status: APPROVED by the user 2026-11-29; F0–F4 done 2026-11-29.

## Notes from the implementation
- `type_fits` stays in `pattern.rs`: coverage treats type variables differently from `fn_fits` (`vm/src/signature.rs`). `FnSig` has `declared` instead of `required`.
- `Type::outer` of a function type uses type variables: with `any` parameters, dispatch would reject every typed function.
- A call through a function type gives no known type if the result may hold a record or class: a dishonest generic body (`fn lie[T](x: any) -> T = x`)
  made `infer` bind a method of the wrong type (golden `f3/generic_result`).
- What a lambda inherits from a type variable is `any` in its signature (`erased` in `codegen.rs`), else it would count as generic.
- `infer` does not give names of fns a function type; `Resolver::definition` looks at the argument itself (E0404). The disassembler does not show `sigs`.
- Goldens changed: `m4/arity_dynamic` (E0205), `m10/fn_type` (E0404 now; run-time case in `f1/arity`), `m6/partial_arity_dynamic` (note),
  `o2/types` (an undeclared lambda is no `int -> int`; a declared fn added).
- Limits: type variables of an enclosing fn count as instantiable in a nested fn's signature; equal recursive aliases of different names do not fit.
- Speed (release, best of 7, 3 million calls): mutual recursion with an equal `f: int -> int` 0.252 → 0.279 s (+11 %, about 9 ns per check, after the
  fast path; the 5 % of the plan is not met for this empty function); own loop 0.479 → 0.456 s; generic fn instantiated per call 0.255 → 0.398 s.
  10^6 tail calls: 10 MB, as before.

## Context

`f: int -> int` already parses, and aliases work (`def op as int -> int`). But `find_mismatch` (`vm/src/vm.rs:222`) only compares the **number** of arguments. Reproduced on the debug build:

```
fn bad(n: int) -> str = str(n)
fn app(f: int -> int, n: int) -> int
    fn inner(k: int) -> any = f(k)     # nested fn captures f
    print(inner(n) + 1)                # R0201 here: str + int
    1
print(app(bad, 3))                     # should be rejected here
```

Same for a function type inside one, `g: (int -> int) -> int`. Calls through `f` are not checked at compile time either: `f('a')` in a nested fn compiles, and infers no result type.

**Goal:** a function that does not fit its declared signature never enters. After that, `f` can be used directly, captured by nested fns, or passed on (also to `map`), with no check per call.

**Decided by the user (2026-11-29):**
- U1. A function whose types are not fully declared is **rejected** (R0204), with a help to annotate it. A lambda written where the type is known takes its types from there.
- U2. `any` as a parameter in a function type means **any value**; a type variable means "some type".

## What Haskell and Lua do

| | Haskell | Lua 5.4 VM | Valo |
|---|---|---|---|
| Where the signature is checked | Compile time, argument against declared parameter type | Nowhere. `Proto` has only `numparams`; missing args become `nil`; a non-callable fails in `luaD_precall` → `luaG_callerror` | When the function is passed; earlier if known at compile time |
| Lambda as argument | Inherits types in checking mode | — | Same: the expected type is pushed into the lambda (F2) |
| Generic function as argument | Instantiated to the expected type; nothing below an arrow without eta-expansion (simple subsumption) | — | One-sided matching of its type variables (F1) |
| Parameter used in a nested fn | Lambda-bound = monomorphic; a nested fn that captures it is not generalised over its type (`MonoLocalBinds`) | Upvalue: `singlevaraux` adds one `Upvaldesc {instack, idx}` per level; `OP_CLOSURE`/`pushclosure` links shared `UpVal`s, open then closed | Captured by value, immutable, so one check on entry stays true. `Res::Upvalue` already keeps the binding, so its type is known at every depth |
| Outer type variable in a nested fn | Only with an explicit outer `forall` | — | Already in scope (`FnCtx.type_params`); unchanged |

Taken: Haskell's *check once at the boundary* and its inherited lambda types; Lua's *metadata lives in the Proto* (`CLOSURE`, `GETUPVAL`, `CALL` stay unchanged, no new opcode).
Deliberately different from Haskell: argument types are contravariant and results covariant (Valo has unions and `any`, so plain equality would be too narrow).

## Rules (S32)

1. `(P1, …, Pn) -> R` accepts a function that takes `n` arguments, where each `Pi` fits its parameter `i` (contravariant) and its result fits `R` (covariant). Function types inside are compared the same way, so the direction flips at each level.
2. An unannotated lambda parameter counts as `any` (accepts everything). An unknown result counts as `any`, which fits only `any` or a type variable.
3. `any` is the top type on both sides (U2). A type variable of the **expected** type accepts anything (still S20 MVP). Type variables of the **passed** function are instantiated: first use binds, later uses must fit.
4. The error type of `T ! E` stays unchecked. Records and classes compare by identity; aliases are followed.
5. A lambda takes types from: a parameter or field of a known callee, a `let` annotation, a default's parameter, a `fn` result type, and a function type around it (`int -> int -> int`). Pushed through blocks, `if`, `match`, list, tuple, dict and `ok(…)`. Its own annotations win. From a union, only if exactly one member is a function type of that arity.
6. A `_` partial of a known callee has the callee's types (`let inc = add(_, 1)` is `int -> int`).
7. Overload dispatch is unchanged: arity only (`Type::outer`). Then the member's own check is strict. A family passed as a value fits if one member fits.
8. A call through a value with a declared function type, at any nesting depth, is checked at compile time: count E0205, arguments E0401/E0404; its result type is known. Keywords stay E0422.

```
fn compose[A, B, C](f: A -> B, g: B -> C) -> (A -> C) = x => g(f(x))   # ok
app(x => 'a', 3)          # R0204: return value of <lambda@…>: expected int, got str
app((x: str) => 1, 3)     # E0404
let g = x => h(x)
app(g, 3)                 # R0204, note: its signature is any -> any
                          # help: let g: int -> int = …
fn m(f: int -> int) -> int
    fn inner() -> int = f('a')     # E0401, f is captured
    inner()
```

## Implementation

### F0 Record
Copy Rules to `.memory/decisions-syntax.md` as Round 9 / S32, with U/D marks, and this plan to `.memory/plan-stage-4.md`.

### F1 Signatures in the VM and the strict check
- `vm/src/chunk.rs`: `FnSig { params: Vec<Type>, required: usize, ret: Type }`. `Proto.sigs: Vec<FnSig>` (one; a dispatcher has one per member). `Program.natives: Vec<FnSig>` by `NativeId`: the headers live in the compiler, and the VM must not depend on it.
- Move `type_fits` and `MAX_STEPS` from `compiler/src/pattern.rs` to the VM, next to `Type`. Add `fn_fits(params, ret, &FnSig, types)` with variable bindings (rules 1–4). One implementation for run time, compile time and match coverage.
- `find_mismatch`: replace `types: &[TypeDesc]` by a `Copy` struct `TypeEnv { types, natives }` (call sites: `CHECKTYPE`, `ISTYPE`, `do_return`, `types.rs`, `pattern.rs`, tests). `Type::Fn` arms use `fn_fits`; an empty natives table (hand-built test programs) falls back to arity.
- `compiler/src/types.rs` `lower`: collapse a union to `Any` only for a real `any`; keep `T | none`, else rule 3 is lost. `Type::accepts_all` becomes true for a union with such a member, so no extra `CHECKTYPE` appears.
- `pattern.rs` coverage, `Fn` arm: a pattern's type variable must not count as covering. Parameter `a` is covered only if it accepts all or equals `b`, results by `type_fits`. Change the test `("f: int -> int", "g: str -> str")` to *not covered*.
- `codegen.rs`: fill `sigs` in `compile_function`, `compile_constructor` and `compile_family`; `Program.natives` from `Sig::of_native`.
- `vm/src/error.rs` `annotation_mismatch`: for a function, `note: its signature is …`; if its result is undeclared, the help of U1.

### F2 Expected types for lambdas (same commit series as F1; F1 alone breaks `twice(x => x + 1, 1)`)
- `resolve.rs`: `expect(&Expr, &Type)` walks down per rule 5 and records lambda nodes in `expected: HashMap<NodeId, Type>`, before they are resolved. Called from `binding`, `params` (defaults), `fn_def` (result), and the calls.
- `call` and `method_call` find the signature **before** `self.args`, and call `expect` per positional/keyword argument. Skip natives (they check results themselves; keeps their messages) and families. Type variables become `any` here.
- `lambda`: unannotated parameters get the expected type (`local_is`, so `x->m()` and E0404 profit). `Resolved.lambda_types: HashMap<NodeId, FnSig>` goes to codegen.
- `codegen.rs` `lambda`/`prologue`: `CHECKTYPE` for inherited parameters, `ret_type` for the result. So the signature holds wherever the lambda goes, also through `map`. R0204 of a parameter needs a span: use the parameter's.
- `desugar.rs` `partial`: leave lambda arguments inline instead of binding them to `$a0` (building one has no effect; bindings are immutable), else `app(x => x + 1, _)` loses rule 5.
- Rule 6: for `LambdaOrigin::Partial`, read the parameter types off the `CallPlan` slots of its body.

### F3 Compile-time checks
- `call`, branch `None`: if `type_of(callee)` (through `head`) is `Type::Fn`, check per rule 8. Works for captured names, fields and `fs[0](x)`, since `infer` already resolves them. Share the wording of `wrong_count`, `literal_mismatch`, `never_fits`, which need a `Type` instead of an annotation.
- `infer`: `Call` without a signature → the function type's result. A `Name`/`Path` of a known fn → its `Type::Fn`.
- `never_fits`: E0404 also if the argument is a *definition* (fn, native, annotated lambda) and `fn_fits` fails. A value that is only *declared* `str -> str` may hold a more general function, so that stays at run time.

### F4 Docs and tooling
`docs/lang/syntax.md` §16 and `grammar.md` §7.4 ("by arity only"), chapters 5, 6, 7, the comments on `Type` in `chunk.rs`, `prelude.vl`/`json.vl` headers if needed (`prune`: `drop: (str, any) -> bool`; document rule 3). Disassembler: show `sigs`. LSP hover: inherited lambda parameter types. No grammar or TextMate change (no new syntax).

## Not planned
- Contract wrappers around functions, or checks at each call: not needed under U1.
- Consistent type variables across arguments (`f: T -> T` with `x: T`): waits for HM (S20).
- Lambda result syntax; inferring an undeclared lambda's result from its body.
- Higher-rank type variables (`RankNTypes`).

## Compatibility
Programs that pass undeclared or conflicting functions stop working; this is the point.
- Known golden change: `m4/arity_dynamic` (`f(x)` on `(int, int) -> int`): R0207 → E0205.
- Keep R0207 covered through an `any` value (`tests/codes.rs` needs a golden per code).
- Any other golden change must be explained in the commit.

## Verification
1. Goldens first, by hand, in `compiler/tests/golden/f1`–`f3`: the Context program; every rule; two and three nesting levels; capture then `map(xs, f)`; function type inside a function type, both directions; natives (`app(str, 3)` rejected, `app(len, …)`), generic fn instantiated, family, partial, alias, default, record field, `list[int -> int]`, `ok(lambda)`, union with `none`; overloads with function parameters (a lambda there needs `let g: …`).
2. VM unit tests for `fn_fits` (variance, bindings, recursive aliases stop at `MAX_STEPS`); coverage tests in `pattern.rs`.
3. Tail calls: 10^6 steps of a CPS loop with `k: int -> int` in flat memory. Snapshots: no new opcode; only the `checks` of inherited lambdas change.
4. `cargo test --workspace`, `cargo clippy --all-targets`, `cargo fmt --check`. (`target/release` is stale, it rejects `'`: rebuild before measuring.)
5. Speed: a non-own-loop call with `f: int -> int`, before and after. Expect one `Type` comparison per entry; if above 5 %, add a fast path for equal types.
6. Run every program in `examples/` and `tooling/vscode/samples/showcase.vl`.

## Sources (read 2026-11-29)
GHC user guide: rank polymorphism, scoped type variables, let generalisation · Haskell 2010 report §4.4.1, §4.5 · Lua 5.4: `lobject.h`, `lfunc.c`; `lparser.c`, `ldo.c`, `lvm.c`, `ltm.c`, `ldebug.c` (the relevant functions only).
Variance rule: not stated on the GHC pages read; it is this plan's choice.
