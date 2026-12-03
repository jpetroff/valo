# valo plan: accumulators (`@acc`) and checked tail recursion (`@tail`)

For implementing agents. Status: APPROVED by the user 2026-11-29 (revision 2, all §10 defaults accepted). A0–A4 done.

- Assumes `plan-stage-2.md` (I0–C4) is done. Checked on branch `i0-c4` (content of 329d7cc), debug build.
- First step (A0): copy §3 to `decisions-syntax.md` as "Round 8, S31". That file then owns the syntax and this one the milestones.
- Marks: **U** = user, **D** = agent default, approved with the plan (2026-11-29) but not chosen one by one.
- Revision 2, user's answers: no `recur` ("a workaround"), a function calls itself by its own name; new values are keyword arguments;
  declarations stay out of the parameter list: a line in the body, or a decorator above the fn. Then (2026-11-29): the `@acc` decorator.

## 1. Short answer

```
@acc(a = 0, b = 1)
fn fib(n: int) -> int
    | 0 ~> a
    | n ~> fib(n - 1, a=b, b=a + b)

print(fib(10))          # 55; callers see only fib(n)
```
- `@acc(...)` declares private values of the function and their start values. Only the function reads or sets them.
- Recursion is an ordinary call by the own name. New values go by keyword; in a tail call an omitted accumulator keeps its value.
- Returned values are the caller's only view: `a`, or `(a, b)` for several.
- `@tail` (optional) makes the compiler check that every own call is a tail call.

| step | n | a | b |
|---|---|---|---|
| start | 4 | 0 | 1 |
| call | 3 | 1 | 1 |
| call | 2 | 1 | 2 |
| call | 1 | 2 | 3 |
| call | 0 | **3** | 5 |

### What is wrong today (all reproduced)
Proper tail calls exist (M5), and `fn fib(n: int, a: int = 0, b: int = 1) -> int` with `fib(n - 1, a=b, b=a + b)` already runs.

| Problem | Today | With this plan |
|---|---|---|
| Accumulators leak | `fib(10, a=100)` = 3455; by position through an `any` value: `f(10, 100, 7)` = 3785 | E0424 / E0205; R0207 for unknown callees |
| A forgotten value resets silently | `bad(n - 1, a=b)` without `b` gives 1 instead of 55 | tail call: keeps its value; elsewhere: E0802 |
| A lost tail call is silent | `n * fact(n - 1)`, `fact(n - 1)?` compile, then R0301 / R0208 | `@tail`: E0801; with `@acc` mostly E0802 |
| List accumulators are quadratic | 4k/8k/16k/32k appends: 0.09/0.35/1.4/5.5 s; as `list<int>`: 0.19/0.74/3.0/11.6 s | A3: linear |
| A typed list parameter is rechecked each step | index loop over `xs: list<int>`: 0.20/0.80/3.1/12.4 s; over `xs: any`: 0.06 s at 32k | A3: linear |

## 2. How Python decorators work, and what carries over

| Python | Consequence for valo |
|---|---|
| `@d` above `def f` means `f = d(f)`, run **once, when `def` runs**, in the scope around the function. Stacked ones apply bottom-up | `@acc(out = [])` would read as one list shared by all calls. Python has this trap with defaults ("created exactly once, when the function is defined"). valo defaults run per call (S19): start values must too |
| The name is rebound to the result, so a recursive call inside goes through the wrapper (this is why `@cache` works on recursive `fib`) | A wrapper cannot tell an outside call (start) from an own call (continue) without extra run-time state. This is the central question; the compiler can answer it (rule 5) |
| Names are lexical: the body cannot see the wrapper's locals | A library decorator could never make `a` readable in the body. `@acc` must be known to the compiler |
| A wrapper hides name, signature and docs unless it uses `functools.wraps` | A compile-time declaration keeps name, arity, hover, traces |
| PEP 318 put decorators above: visible before the code, out of the signature. Rejected: after the argument list (hides key facts), inside the body ("peeking inside"; not run when the function runs), between `def` and the name, a keyword block | Above the header suits `@tail`. For accumulators the arguments against "inside the body" are weaker: they ARE private and ARE set per call (§4) |
| `@` was chosen because it was unused and older versions fail loudly | Same here: `@` is E0001 today |
| PEP 614: any expression may follow `@` | Not adopted: fixed names only |

**Decision (D):** valo decorators are **compile-time declarations** (like Rust's built-in attributes), not functions that wrap functions.
The set is closed: `@acc`, `@tail`. User-defined decorators are not planned. They would need rebindable fn names, and every static guarantee (E0205, keyword arguments, known types) depends on the name meaning the fn itself.

## 3. Syntax and rules (proposed S31)

```
decorated := (decorator NEWLINE)+ ('pub')? 'fn' …            # same indentation as the fn
decorator := '@' 'tail' | '@' 'acc' '(' acc (',' acc)* ','? ')'
acc       := NAME (':' type)? '=' expr
```
### Declaration
1. **D** One decorator per line, any order, each at most once, directly above the fn (no blank line rule; comments and `##` may stand between).
   Line breaks are free inside `( )`. `acc` and `tail` are ordinary names elsewhere (goldens use `acc` as a parameter and a type). No new keyword; new token `@`.
2. **U** Declared with `@acc(…)` above the fn. An accumulator is not a parameter: not in the signature, fn type, hover, arity, `_` or overload choice. It works with all bodies:
   `= expr`, block, `|` clauses.
3. **D** The start value is required. It runs on **each outside call**, left to right, after parameter defaults and checks, in the scope
   of the fn: it may use parameters, `self` and earlier accumulators. The type is optional, as for `let`; if given, checked on every call (D13).
4. **D** Allowed on top-level, local and `pub` fns and methods. Not on `overload` families (the dispatcher passes public arguments only; E0803,
   help: "put the loop in a helper fn"), std headers, `def`, `let`, lambdas. Clashes with parameters or each other: E0207. `_`: E0804.

### Own calls
5. **U/D** An **own call** is a direct call that resolves to the enclosing fn: `fib(…)`, piped `x |> fib(…)`, also from lambdas, comprehensions and
   local fns written inside it. In a method `m` of type `t`: `x->m(…)` if `x` is known to be a `t` (C2).
   Everything else is an **outside call** and starts fresh: other functions, other modules, values (`let g = fib`, `map(xs, fib)`), unknown receivers.
6. **U** Own calls may set accumulators by keyword. From outside that is E0424 with the help "`a` is an accumulator of `fib`; only `fib` sets it".
7. **D** **Tail own call:** an omitted accumulator keeps its current value. `fib(n - 1)` continues.
8. **D** **Any other own call** must name **every** accumulator, else E0802. Both readings are plausible there (start over, or carry on), so
   the author writes which. Moving a call in or out of tail position can thus give an error, but never changes the result silently.
   To start over: pass start values (`fib(3, a=0, b=1)`) or call through a value (`let g = fib`).
9. **D** Arguments are evaluated as in any call, with the OLD values, then the callee gets its own: `a=b, b=a + b` is correct in any order.
   Ordinary defaulted parameters are unchanged: omitted = default again (S19).
10. Own calls in lambdas are never tail calls of the fn, so they name everything. Useful for passing state **down** a tree:
    `map(kids, k => walk(k, depth=depth + 1))`. A partial `fib(_, a=a, b=b)` is an own call too.
11. Tail positions are those of M5 (`FuncState::expr_at`): body, `if` branches, `match`/clause arms, last line of a block. Not: operands (also right of
    `and`/`or`), call arguments, literals, conditions, guards, `let`, `f(…)?`, defaults, start values.

### `@tail`
12. **D** Every own call in the fn must be a tail call, else E0801. Works without `@acc`. No run-time meaning: tail calls are already guaranteed.
    ```
    error[E0801]: `fact` is `@tail`, but this call is not the last thing it does
     3 │     else: n * fact(n - 1)
       │           ─── ────┬─────
       │            │      ╰─ its result is still needed
       │            ╰─ by this operation
     Help: carry the rest in an accumulator: `@acc(r = 1)`, then `fact(n - 1, r=…)`
    ```
    The help must not invent the new expression: moving `n * …` is only valid for associative operations.
13. `@acc` does not imply `@tail` (tree functions need non-tail calls; Q3).

### Reading and returning
14. **U** Only the fn reads accumulators, by plain name. Lambdas and local fns inside capture the current value (D5); an escaping lambda keeps it.
15. **U** Nothing is returned automatically. Several: `-> (int, int)` and `(a, b)`, or a record. `let (x, y) = …` does not exist (S5), so callers
    write `r[0]`. Destructuring `let` is the natural companion, separate work.
16. Immutable within one call (S5). `let a = …` may shadow one; the keyword `a=` still names the accumulator.

### More examples
```
@tail
@acc(r = 1)
fn fact(n: int) -> int = if n <= 1 then r else fact(n - 1, r=r * n)

@acc(i = 0, total = 0, top: int | none = none)
fn stats(xs: list<int>) -> (int, int | none)
    if i == len(xs): (total, top)
    else: stats(xs, i=i + 1, total=total + xs[i], top=larger(top, xs[i]))

@acc(out = [])
fn read_all() -> list<str>                     # `import io`
    match io::read_line():
        none ~> out
        s ~> read_all(out=out->append(s))

def tree as
    v: int
    left: tree | none = none
    right: tree | none = none
    @acc(total = 0)
    fn sum() -> int
        let t = total + self.v
        let l = match self.left:
            x: tree ~> x->sum(total=t)         # not a tail call: names every accumulator
            _ ~> t
        match self.right:
            x: tree ~> x->sum(total=l)         # tail call
            _ ~> l
```

## 4. Declaration: decorator or body line

| | `@acc(a = 0, b = 1)` above | `acc a = 0, b = 1` as first body line(s) |
|---|---|---|
| Separate from parameters (**U**) | yes | yes |
| One-liner `= expr` | yes | no, needs a block |
| `\|` clauses | yes | needs an exception to "every line starts with `\|`" |
| Header stays what callers see | yes | yes |
| Start value may use parameters | yes, but written before they are declared | yes, natural reading |
| Reads as "per call, private" | less: Python readers expect "once, at definition" | yes |
| Room for `@tail` and others | same form | needs something else for `@tail` |

**DECIDED (U, 2026-11-29): the decorator.** It fits every body form and shares its form with `@tail`. The body line is rejected; do not offer both.
The table stays as the reason. Its weak points are handled by rule 3 (start values run per outside call, in the scope of the fn); docs must say so.

Dropped: `recur` (**U**) · `acc(...)` in the header, `acc` on parameters, `(n: int, | a = 0)` (**U**: separate from parameters) · `acc.a` and
positional updates (**U**: keywords) · mutable `a += x` (breaks S5, D5) · always restart when omitted (today's silent bug) · always carry when omitted
(naive `fib(n - 1) + fib(n - 2)` would double count) · automatic rewrite of `n * fact(n - 1)`.

Prior art: Racket `for/fold` and named `let` (private name, several accumulators) · Kotlin `tailrec`, Scala `@tailrec`, Rust RFC 3407 `become` (checked
tail calls; `@tail` is the same idea) · Clojure `recur` (rejected here).

### Other hidden helpers
`memo` as `@memo` (Python `@cache`; the other answer to naive `fib`) is the natural next decorator; it needs purity (S22 inference is not implemented).
Step counters and implicit result lists are not built in: `@acc(i = 0)`, `@acc(out = [])` say it. Hidden names are reserved (`self`) or declared by the author.

## 5. Key considerations

### 5.1 Own name = the fn itself
Global fn slots and local fns are immutable, so an own call always reaches this very proto. Compare `sig_key(res)` with the enclosing fn's key: this covers
`Res::Global`, `SelfRef` and `Upvalue` (a lambda inside a local fn). A shadowing `let fib = …` or parameter makes it an outside call; that is correct.

### 5.2 Calling convention
Accumulators must NOT be ordinary trailing parameters (§1: reachable by position through unknown callees; would change arity, fn-type checks, `<fn f/1>`).
- `Proto.arity`/`required` stay public. New `Proto.accs: u8`. Registers: `self`?, parameters, accumulators, `dst`.
- New opcodes `CALLOWN = 46, AB` and `TAILOWN = 47, AB`: like CALL/TAILCALL, but B = arity + accs and no `check_args`. Emitted only for own calls.
  New opcodes rather than a flag in C: changing CALL's format would re-bless every disasm snapshot.
- Outside calls: `check_args` unchanged (R0207). **Trap:** the `Missing` fill must reach `arity + accs` (`vm.rs:974` and `vm.rs:1023`); otherwise accumulators
  start as `()`. `call_value` goes through `call` and is covered.
- Prologue: parameter defaults → parameter checks → accumulator start values (`JMPIFSET`) → accumulator checks → body. (`prologue()` does defaults, then
  checks; start values must come after the parameter checks, or a wrong argument fails in a start value.)
- An omitted accumulator of a tail own call: `MOVE` from its own register (`Slot::Keep`).
- `ret_checks`, traces ("N tail calls elided"), breakpoints: as TAILCALL today, pc restarts at 0.

### 5.3 Types
- **Trap:** do not infer an untyped accumulator's type from its start value (`Resolver::infer`): `@acc(top = none)` may become an int. A wrong known type gives false
  E0404/E0703 or the wrong method. Without annotation = unknown (dynamic `METHOD`, no keyword arguments).
- Literal arguments and start values: E0401 as for calls and defaults.
- A typed `list<int>` accumulator is checked deeply on every call. Guidance: leave it untyped; the return type checks the result once.

### 5.4 Tail position: one definition
Today only codegen knows it (`expr_at`). The resolver needs it for rules 7, 8, 12 and knows the reason (operand, `?`, lambda, argument). Thread a tail
context through `Resolver::expr`; record "tail own call" in `Resolved`; codegen asserts agreement (internal error), so drift fails tests.
Desugaring runs first: pipes are calls, comprehensions and partials are lambdas.

### 5.5 Speed (A3)
- **Taken values.** `MOVE` clones, so in `out->append(x)` the register of `out` is a second reference and `make_mut` copies. After a tail own call nothing
  reads the old frame: a parameter or accumulator read exactly once in all its arguments, not in a lambda, whose slot gets a new value, is moved
  (opcode `TAKE = 48, AB`, leaves `Unit`). Not covered: `let ys = out->append(x)` before the call (needs liveness). `str` is `Rc<str>`: `s=s + c` stays
  quadratic; collect a list and `->join`. The debugger may show `()` for a taken local if a later argument fails.
- **Kept values.** A tail own call can stay in the frame: check only arguments that are not the same parameter/accumulator, at the call; then
  `LOOP = 49, AB` (move `R[A..A+B]` to `R[0..B]`, clear the rest, `tail_calls += 1`) and a backward `JMP` behind the prologue. Removes the recheck of
  `xs: list<int>`. Needs: a backward jump helper (`emit_jmp`/`patch_here` are forward only; `JMP` is signed), skipping only if no
  ordinary default is omitted (rule 9), and `Proto.loop_start` marked as a line start in `LineTable` (else a breakpoint on a one-liner stops once).
- Both change no result except where R0204 points. Plain fns without `@acc` profit too.

### 5.6 Limits
- Only linear self-recursion is a loop. Naive `fib` must be rewritten by the author. Mutual recursion carries no accumulators.
- `fib(92)` overflows (R0101, reproduced) although the result fits: the last step also computes `fib(93)`. `fib(-1)` never meets `0`; add a guard.
- `map(kids, walk)` starts over, `map(kids, k => walk(k))` is E0802. Document the difference.

## 6. Milestones

`A0 → A1 → A2 → A3 → A4`, one commit each, new branch from `i0-c4` (329d7cc or later). Goldens first, by hand.

### A0 Syntax record — DONE 2026-11-29
Write S31 in `decisions-syntax.md` (Round 8). No code.

### A1 Decorators and `@tail` — DONE 2026-11-29
- Notes: `Resolved.own_calls` (call node → is it a tail call); members of overload families have no own calls (`Resolver::own_fn`), `@tail` there is
  E0803 from `Resolver::family`. `Pos` / `Used` in `resolve.rs` carry the tail context and the reason; the resolver has no source text, so the help
  writes the call from the tree (`short_call`, long parts as `…`). The start value is suggested only for `*` (`1`), else `…`.
- `@tail` inside a block without a fn, at the end of the file, indented differently or on the line of the fn: E0803. `let n = @tail x => x`: E0101.
- `token.rs`/`lexer.rs`: `@`. `ast.rs`: `FnDef.tail: Option<Span>`, Display. `parser.rs`: `item` (before `pub`) and `method` (before `fn`), collect decorators,
  then NEWLINE and the fn; E0803 for unknown (did-you-mean), repeated, wrong target or arguments. `Parser::block` items too (local fns).
- `resolve.rs`: own calls (5.1), tail context (5.4), E0801. No codegen or VM change.
- Exit: no existing golden or snapshot changes.

### A2 `@acc` — DONE 2026-11-29
- Notes: `FnDef.acc_span` beside `accs`; `Resolved.own_calls` holds `OwnCall { tail, nested }`, `CallPlan.accs` the number of accumulator slots (0 = a plain
  call, so fns without `@acc` keep `CALL`/`TAILCALL`). `FuncState::call` asserts that the resolver's tail positions are its own.
- Accumulators get their types and E0207 from `Resolver::params`. `OpCode::CALLOWN`/`TAILOWN` check the number of slots (R0901), since only codegen emits them.
- A `TAILOWN` in a lambda's tail position replaces the lambda's frame; `Slot::Keep` occurs only in tail own calls of the fn itself.
- E0802 is not reported where E0801 already is. In a parameter default or start value its help is "pass start values" (the accumulators are not visible in a default).
- A positional argument too many in an own call: E0205 with the help "accumulators are passed by name"; with a defaulted parameter in between it is E0421, as before.
- R0204 says "accumulator out of digits" (no backticks, like the other R0204 texts). E0404 also covers annotated accumulators.
- `?` in a start value leaves the fn, as in a default.
- `ast.rs`: `FnDef.accs: Vec<Param>` (start value in `default`); parsed separately from `params()`, which demands types (E0410).
- `resolve.rs`: accumulators are locals declared after the parameters, not in `Sig` (`Sig::new(&d.params)` stays; give `Sig` a name list for the help of E0424).
  `plan_call` with the accumulators for own calls, `Slot::Keep`, E0802. Methods: `Resolved.methods` slot equals the own slot.
- `codegen.rs`: `compile_function` (called at `codegen.rs:304`, `1112`, `1290`, `1352`; lambdas pass none), `prologue`, `call`.
- `vm`: `Proto.accs`, two opcodes, `Missing` fill, `disasm.rs`.
- Exit: all examples above; `fib` in three body forms; 10^6 steps in flat memory.

### A3 Speed (5.5) — DONE 2026-11-29
- Notes: `FuncState::own_tail_call` (which slots change, which reads are last ones), `reads`/`captured`, `own_loop`, `jump_back`; `Expr::children` in `ast.rs`.
  Reads are counted by *register*, since a pattern name may be another name of a parameter's register; `TAKE` is marked per name node.
- `LOOP` reuses the prologue's type checks (`slot_checks`). It does not load the callee. Plain fns use it, too, unless a default is omitted; a fn call through a
  family's dispatcher does not. R0204 of an argument points at the argument now, and counts one elided tail call less.
- `LineTable`: the line of the body starts at `Proto.loop_start`, not in a prologue on the same line.
- Snapshots changed because they contain tail own calls: `tail_calls`, `match_arms`, `methods` (and `accumulators` from A2).
- Checked: 3000 random programs give the same result with and without A3.
- Measured (release, best of 3, seconds, 4k / 8k / 16k / 32k steps; whole process):

| Loop | before (A2) | after |
|---|---|---|
| `out->append(n)`, untyped accumulator | 0.041 / 0.154 / 0.596 / 2.400 (58×) | 0.002 / 0.002 / 0.003 / 0.006 (4.1×) |
| index loop over `xs: list<int>` | 0.042 / 0.161 / 0.625 / 2.472 (59×) | 0.002 / 0.003 / 0.004 / 0.007 (4.1×) |
| the same two as plain fns (`any` list; positional) | 58–60× | 4.1×, 3.8× |
| `out->append(n)`, accumulator typed `list<int>` | 0.062 / 0.236 / 0.943 / 3.690 (59×) | 0.022 / 0.084 / 0.313 / 1.247 (58×) |
| 100 × n steps with one int accumulator | 0.041 … 0.312 | 0.035 … 0.278 |

  Start-up is most of the small times; 40k → 320k steps: 7.3× and 7.0×. Exit met for the two loops. A *typed* list accumulator that changes is still
  checked deeply on every call (5.3), so it stays quadratic, with a third of the time.
`TAKE`, then `LOOP`. Measure before and after, release build. Exit: 4k → 32k of the two §1 loops scale about linearly (≤ 12×, was about 60×). May be skipped.

### A4 Tooling and docs — DONE 2026-11-29
- Notes: the LSP had no completion at all; `Analysis::completion` offers keyword arguments of the call at the cursor (parameters with a default, and
  accumulators if the cursor is inside the fn, found by text and indentation: `enclosing_fns`). Nothing else is completed. The smoke test for an
  unsupported request now asks for `references`.
- `doc_above` passes over decorators, so `##` lines above `@acc` still belong to the fn. `@acc(` is no call for signature help.
- R0301's help names `@acc`: golden `m5/deep_nontail` changed for it.
VS Code grammar (`@name`), LSP (hover without accumulators, completion of `a=` inside only), `docs/lang/syntax.md` ("Recursion, hoisting and tail calls":
replace the `acc: int = 0` example), `grammar.md`, chapters 3, 4, 6, 7, README, R0301 help (`vm/src/error.rs:717`: mention `@acc`).

## 7. Errors

| Code | Meaning |
|---|---|
| E0801 (new) | own call in a `@tail` fn is not a tail call |
| E0802 (new) | non-tail own call does not name every accumulator |
| E0803 (new) | unknown, repeated or misplaced decorator |
| E0804 (new) | malformed `@acc`: no start value, empty, `_` |
| E0205, E0207, E0401, E0424, E0206 | reused |
| R0204 | "accumulator `out` of `digits`" |

`E0801` is free; `R0801` is the debugger's. `compiler/tests/codes.rs` needs a golden per new code.

## 8. Tests (goldens `a1/`–`a3/`)

- a1: `@tail` ok in clauses, `match`, block, method, local fn, pipe. Errors: operand, `and`/`or`, argument, `let`, guard, `f()?`, lambda, comprehension.
  Decorator errors: unknown, twice, on `let`/`def`, on `overload`, at the end of file, wrong indentation.
- a2: `fib` (0, 1, 10, 91) in three body forms; swap `a=b, b=a`; omitted keeps; two results; start value from a parameter; start value runs once per outside call
  (prints); untyped accumulator changing type; typed one that may not (R0204); escaping lambdas `[3, 2, 1]`; tree `sum` = 6; `walk` with `depth` through a lambda;
  `pub` across modules; local fn called from its own lambda; shadowed own name.
- a2 errors/privacy: E0802 for `fib(n - 1) + fib(n - 2)` and from a lambda; `fib(10, a=1)` E0424; `fib(10, 1)` E0205; `f(10, 1)` through `any` R0207;
  `map(xs, fib)`, fn type `int -> int`, `fib(_)` from outside work.
- a2 compatibility: `acc`, `tail` as parameter, local, type and fn names.
- a3: 10^5 list steps; a kept list is unchanged (`let before = xs`); a lambda capture prevents taking; snapshots; breakpoint on a one-liner stops every step.
- As always: `cargo test --workspace`, `clippy --all-targets`, `fmt --check`.

## 9. Sources (read 2026-11-29)
Python: compound statements (decorators; part read as a summary), PEP 318, PEP 614, functools, execution model, programming FAQ ·
Rust reference, attributes · Clojure special forms · Racket `let`, `for/fold` · Kotlin tail-recursive functions · Scala `@tailrec` (summary) · Rust RFC 3407.

## 10. Questions (all answered 2026-11-29: Q1 by the user's choice, Q2–Q6 by accepting the default)

| Q | Question | Options | Answer |
|---|---|---|---|
| 1 | Declaration (§4) | `@acc(…)` above / `acc …` body line | **DECIDED: decorator** |
| 2 | Non-tail own call that omits accumulators | error E0802 / start over / carry | error |
| 3 | `@tail` | separate / implied by `@acc` / none | separate |
| 4 | Accumulator types | optional / required as for parameters (S13) | optional |
| 5 | User-defined decorators | never planned / later | not planned |
| 6 | A3 | part of this plan / later | part |
