# Phase 3 — Accumulators (`@acc`) and checked tail recursion (`@tail`)

Status: **done** 2026-11-29 (commits `c5cb1ae` A0 … `374c602` A4). Source: `plan-stage-3.md`. Syntax rules: `decisions.md` S31 (Round 8; rules 1–16 there).
Marks: **U** user, **D** agent default approved with the plan.

## Problem (reproduced before the phase)
| problem | before | after |
|---|---|---|
| accumulators as defaulted params leak | `fib(10, a=100)` = 3455; positional via `any`: `f(10, 100, 7)` = 3785 | E0424 / E0205; R0207 for unknown callees |
| forgotten value resets silently | `bad(n - 1, a=b)` without `b` → 1 instead of 55 | tail: keeps value; elsewhere E0802 |
| lost tail call silent | `n * fact(n - 1)`, `fact(n - 1)?` compile, then R0301/R0208 | `@tail` → E0801 |
| list accumulators quadratic | 4k→32k appends 0.09→5.5 s | 3.2: linear |
| typed list param rechecked each step | 0.20→12.4 s | 3.2: linear |

## Decisions
- **D** decorators are compile-time declarations (like Rust attributes), not wrapper fns; closed set `@acc`, `@tail`; user decorators **not planned** (would need rebindable fn names; every static guarantee relies on the name = the fn). Python reasons considered: `@d` runs once at def (start values must run per call), wrapper cannot tell own call from outside call, wrappers hide signature, PEP 318 placement, PEP 614 any-expression (not adopted).
- **U** no `recur` ("a workaround"); a fn calls itself by name; new values by keyword; declarations stay out of the parameter list.
- **U** `@acc(…)` decorator, not a body line (decided 2026-11-29). Comparison: decorator works for `= expr` and `|` clauses and shares form with `@tail`; body line reads more naturally "per call" and lets start values follow params but needs a block and an exception to clause syntax. Rule 3 (start values per outside call, fn scope) covers the decorator's weak point; docs must say so.
- Dropped (with reason): `recur` (U) · `acc` in header/params/`(n: int, | a = 0)` (U: separate from params) · `acc.a`, positional updates (U: keywords) · mutable `a += x` (breaks S5, D5) · always restart when omitted (today's silent bug) · always carry when omitted (naive `fib(n-1) + fib(n-2)` double counts) · automatic rewrite of `n * fact(n - 1)`.
- Prior art: Racket `for/fold`, named `let`; Kotlin `tailrec`, Scala `@tailrec`, Rust RFC 3407 `become`; Clojure `recur` (rejected). Next natural decorator: `@memo` (needs purity, S22).
- Questions (all answered 2026-11-29): Q1 declaration → **U** decorator · Q2 non-tail own call omitting accs → error E0802 · Q3 `@tail` → separate (not implied by `@acc`) · Q4 acc types → optional · Q5 user decorators → not planned · Q6 speed (A3) → part of this phase.

## Key considerations
- **Own call** = direct call resolving to the enclosing fn (compare `sig_key`: `Res::Global`, `SelfRef`, `Upvalue`); shadowing `let fib` / param makes it an outside call. In method `m` of `t`: `x->m()` with `x` known `t`.
- **Calling convention**: accumulators are NOT trailing params (reachable by position via unknown callees; would change arity/fn types/`<fn f/1>`). `Proto.accs`; registers: `self`?, params, accs, dst. Opcodes `CALLOWN 46`, `TAILOWN 47` (B = arity + accs, no `check_args`, only for own calls; new opcodes rather than a flag so CALL's disasm stays). Trap: `Missing` fill must reach `arity + accs`. Prologue order: param defaults → param checks → acc start values (JMPIFSET) → acc checks → body. Omitted acc in tail own call = MOVE from own register (`Slot::Keep`).
- **Types**: do not infer an untyped acc's type from its start value (`@acc(top = none)` may become int → false E0404/E0703); untyped = unknown. A typed `list<int>` acc is deep-checked every call: leave it untyped.
- **Tail position, one definition**: resolver threads a tail context (`Pos`/`Used`) and records own calls; codegen asserts agreement (`FuncState::call`), so drift fails tests. Desugaring runs first.
- **Limits**: only linear self-recursion is a loop; mutual recursion carries no accs; `fib(92)` overflows (computes `fib(93)` on the last step); `fib(-1)` never ends (guard); `map(kids, walk)` starts over, `map(kids, k => walk(k))` is E0802.

## 3.1 acc-tail (A0, A1, A2, A4) — done
Goldens: `recursion/tail-decorator`, `recursion/accumulators`.
- A0: S31 recorded in decisions.
- A1 `@tail`: token `@`; `FnDef.tail`; decorators before `pub`/`fn` and on methods/local fns; E0803 for unknown (did-you-mean), repeated, wrong target (`let`, `def`, overload member, end of file, other indentation, same line). `Resolved.own_calls`; help rebuilt from the tree (`short_call`), start value suggested only for `*` (`1`). No codegen/VM change; no golden changed.
- A2 `@acc`: `FnDef.accs: Vec<Param>` (start value in `default`), parsed apart from `params()`; accs are locals after params, not in `Sig`; `OwnCall{tail, nested}`; `CallPlan.accs` (0 = plain call). E0802 not reported where E0801 is; in a default/start value its help is "pass start values". Extra positional arg in own call → E0205 "accumulators are passed by name". R0204 text "accumulator out of digits". `?` in a start value leaves the fn. TAILOWN in a lambda's tail replaces the lambda frame.
- A4 tooling/docs: LSP completion (only keyword args at the cursor: defaulted params + accs inside the fn); `doc_above` skips decorators; `@acc(` is no call for signature help; VS Code grammar `@name`; R0301 help names `@acc` (golden `recursion/tail-calls/deep_nontail` changed).
- Errors: E0801 own call in `@tail` fn not a tail call · E0802 non-tail own call does not name every accumulator · E0803 unknown/repeated/misplaced decorator · E0804 malformed `@acc` (no start value, empty, `_`) · reused E0205, E0207, E0401, E0424, E0206; R0204.

## 3.2 own-loops (A3) — done
Goldens: `recursion/own-loops`.
- **TAKE (48)**: after a tail own call nothing reads the old frame: a param/acc read exactly once in all args, not in a lambda, whose slot gets a new value, is moved (leaves Unit). Reads counted by register. Not covered: `let ys = out->append(x)` before the call (needs liveness). `s = s + c` on str stays quadratic (collect a list, `->join`). Debugger may show `()` for a taken local.
- **LOOP (49)**: tail own call stays in the frame: check only args that are not the same param/acc, move `R[A..A+B]` to `R[0..B]`, `tail_calls += 1`, backward JMP behind the prologue (`jump_back`). Not when an ordinary default is omitted; not through a family dispatcher. Plain fns profit too. `Proto.loop_start` is a LineTable line start (breakpoint on one-liner stops every step). R0204 of an arg points at the arg, one elided tail call less.
- Checked: 3000 random programs equal with/without A3. Measured (release, 4k/8k/16k/32k): `out->append(n)` untyped 0.041…2.400 s (58×) → 0.002…0.006 (4.1×); index loop over `xs: list<int>` 59× → 4.1×; typed `list<int>` acc stays quadratic (58×, a third of the time).
