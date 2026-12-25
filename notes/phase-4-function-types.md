# Phase 4 — Strict function signatures

Status: **done** 2026-11-29 (commit `9bdc12a`). Source: `plan-stage-4.md`. Rules: `decisions.md` S32 (Round 9). Supersedes "function types by arity only" (D13). No new syntax.

## Problem
`f: int -> int` parsed, but `find_mismatch` compared only the argument count: `app(bad, 3)` with `fn bad(n: int) -> str` entered and failed later (R0201 inside); calls through `f` were not checked at compile time and gave no result type.
**Goal:** a function that does not fit its declared signature never enters; afterwards `f` is used/captured/passed (also to `map`) with no per-call check.

## Decisions
- **U1** a function whose types are not fully declared is rejected (R0204) with a help to annotate; a lambda written where the type is known takes its types from there.
- **U2** `any` as a param in a function type = any value (top type both sides); "some type" = a type variable.
- Rules (S32): 1 contravariant params / covariant result, recursively (direction flips per level) · 2 unannotated lambda param = `any`, unknown result = `any` (fits only `any`/type var) · 3 type var of the *expected* type accepts anything (S20 MVP); type vars of the *passed* fn instantiated (first use binds) · 4 error type of `T ! E` unchecked; records/classes by identity; aliases followed · 5 lambda types from: known callee param/field, `let` annotation, default's param, `fn` result, surrounding fn type; through blocks/`if`/`match`/list/tuple/dict/`ok(…)`; own annotations win; union only if exactly one member is a fn type of that arity · 6 `_` partial of a known callee has its types · 7 overload dispatch stays arity-only (`Type::outer`), then member check strict; a family as value fits if one member fits · 8 calls through a declared fn type checked at compile time at any nesting (E0205, E0401, E0404), result type known unless it may hold a record/class; keywords stay E0422 · 9 pattern `f: int -> int` matches by the same rules.
- Comparison taken: Haskell check-once-at-boundary + inherited lambda types; Lua metadata in the Proto (CLOSURE/GETUPVAL/CALL unchanged, no new opcode). Deliberately not Haskell equality (valo has unions/`any`).
- Not planned: contract wrappers / per-call checks · lambda result syntax / inferring an undeclared lambda's result · higher-rank type variables.

## 4.1 strict-signatures (F0–F4) — done
Goldens: `types/function-types/runtime` (F1), `.../lambdas` (F2), `.../compile-time` (F3).
- F0: S32 recorded.
- F1: `FnSig{params, declared, ret}`; `Proto.sigs` (dispatcher: one per member); `Program.natives: Vec<FnSig>` (headers live in compiler; VM must not depend on it). `fn_fits` in `vm/src/signature.rs` (one implementation for runtime, compile time, coverage); `type_fits` stays in `pattern.rs` (coverage treats type vars differently). `find_mismatch` takes `TypeEnv{types, natives}` (empty natives = arity fallback for hand-built tests). `Types::lower` collapses a union to `Any` only for a real `any`. `Type::outer` of a fn type uses type vars. Coverage: `f: int -> int` vs `g: str -> str` not covered. R0204 note `its signature is …`, help for undeclared result.
- F2: `Resolver::expect` records `expected: NodeId → Type` before resolving lambdas (from `binding`, defaults, fn results, calls; natives and families skipped; type vars → `any`); `Resolved.lambda_types`; codegen CHECKTYPE for inherited params + `ret_type`, so the signature holds wherever the lambda goes. Desugar leaves lambda args of partials inline. Lambda inheriting a type var gets `any` (`erased`). F1 alone broke `twice(x => x + 1, 1)`, hence same commit series.
- F3: `call` with no sig: callee type `Type::Fn` → rule 8 (captured names, fields, `fs[0](x)`); `infer` gives fn results; E0404 if the argument is a *definition* (fn, native, annotated lambda) that fails `fn_fits` (a value merely *declared* `str -> str` stays a runtime check).
- F4: docs (syntax §16, grammar §7.4), `prune` header `drop: (str, any) -> bool`, LSP hover of inherited lambda param types. No grammar/TextMate change.
- Notes: a call through a fn type gives no known type if the result may hold a record/class (dishonest generic `fn lie<T>(x: any) -> T = x`, golden `.../compile-time/generic_result`); `infer` does not give fn names a fn type (`Resolver::definition` looks at the argument). Limits: outer fn's type vars count as instantiable in a nested fn's signature; equal recursive aliases of different names do not fit.
- Golden changes: `functions/calls/arity_dynamic` (R0207 → E0205; R0207 kept via an `any` value), `types/annotations/fn_type` (E0404; runtime case in `.../runtime/arity`), `functions/closures-partials/partial_arity_dynamic` (note), `match/expressions/types`.
- Speed (release, 3M calls): mutual recursion with equal `f: int -> int` 0.252 → 0.279 s (+11 %, ~9 ns/check after fast path; 5 % target not met); own loop 0.479 → 0.456; generic fn instantiated per call 0.255 → 0.398. 10^6 tail calls: 10 MB.
- Verification done: `fn_fits` unit tests (variance, bindings, recursive aliases stop at `MAX_STEPS`); 10^6-step CPS loop flat; all `examples/` and `tooling/vscode/samples/showcase.vl` run.
