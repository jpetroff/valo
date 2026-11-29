# valo plan: `recur` and accumulators

For implementing agents. Status: PROPOSED 2026-11-29. Nothing is implemented. **Do not start before the user approves §2 and §9.**

- Covers: checked self-tail-calls (`recur`) and private per-call accumulators (`acc(...)`).
- Assumes `plan-stage-2.md` (I0–C4) is done. Checked on branch `i0-c4` (3b518ee plus uncommitted work), debug build.
- After approval: copy §2 to `decisions-syntax.md` as "Round 8, S31". That file then owns the syntax and this one the milestones.
- Marks: **U** = from the user's request, **D** = agent default, PROVISIONAL.

## 1. Short answer

```
fn fib(n: int) acc(a = 0, b = 1) -> int
    | 0 ~> a
    | n ~> recur(n - 1, a=b, b=a + b)

print(fib(10))          # 55; callers see only fib(n)
```

- `acc(...)` declares hidden locals with start values, between the parameters and the return type.
- `recur(...)` runs the function again in the same frame. It takes the parameters by position and the accumulators by name.
  It is a compile error anywhere but in tail position.
- The caller gets an accumulator only if the function returns it: `a`, or `(a, b)` for several.

| step | n | a | b |
|---|---|---|---|
| start | 4 | 0 | 1 |
| recur | 3 | 1 | 1 |
| recur | 2 | 1 | 2 |
| recur | 1 | 2 | 3 |
| recur | 0 | **3** | 5 |

### What is wrong today
Proper tail calls exist (M5). This already runs: `fn fib(n: int, a: int = 0, b: int = 1) -> int`, with `fib(n - 1, a=b, b=a + b)`.
All of these were reproduced:

| Problem | Today | With this plan |
|---|---|---|
| Accumulators leak | `fib(10, a=100)` = 3455; even by position through an `any` value: `f(10, 100, 7)` = 3785 | E0424 / E0205; R0207 for unknown callees |
| Forgotten value resets silently | `bad(n - 1, a=b)` without `b` gives 1 instead of 55 | omitted = keeps its value |
| Not visibly a loop | `n * fact(n - 1)` and `fact(n - 1)?` compile, then overflow (R0301) or fail at run time (R0208) | E0801 with a hint |
| List accumulators are quadratic | 4k/8k/16k/32k appends: 0.09/0.35/1.4/5.5 s; annotated `list[int]`: 0.19/0.74/3.0/11.6 s | A3: linear |
| Methods with unknown receiver | `self.left->sum(acc=…)` is E0422 | `recur` needs no receiver (same `self` only) |

## 2. Syntax and rules (proposed S31)

### Declaration
```
header := 'fn' NAME type_params? '(' params ')' ('acc' '(' acc (',' acc)* ','? ')')? '->' type
acc    := NAME (':' type)? '=' expr
```
1. **D** The group is in the header, so it works with all three bodies: `= expr`, block, `|` clauses. Line breaks are free inside `( )`.
2. **D** `acc` is contextual: special only directly after the `)` of a fn header and before `(`. It stays an ordinary name
   (goldens use `acc` as a parameter and a type name). No accepted program has a name in that place.
3. **U** An accumulator is not a parameter: not in the signature, fn type, hover, arity, pipes, `_`, overload choice or keyword arguments.
4. **D** The start value is required. It runs once per outside call, left to right, after parameter defaults and checks;
   it may use parameters, `self` and earlier accumulators. It may not contain `recur`.
5. **D** The type is optional, as for `let`. If given, it is checked on start and on each new value (full check, D13).
   Guidance: leave list accumulators untyped; the return type checks the result once (§5.2).
6. **D** Allowed on top-level, local, `pub` and `overload` fns and on methods. Not on lambdas or std headers without a body.
   Name clashes with parameters or each other: E0207. `_` is not allowed.

### `recur`
7. **D** `recur` is a reserved word (no `.vl` file uses it), always followed by `(…)`. Works without `acc` too: a checked loop.
8. **D** Positional arguments: all required parameters, or none (= all stay). Keywords: defaulted parameters and accumulators.
   Anything omitted **keeps its current value** (unlike a normal call, which recomputes defaults: `f(n - 1)` loses `tag='kept?'` today).
9. **D** All arguments are evaluated left to right with the OLD values, then replaced together. `a=b, b=a + b` is correct in either order.
10. **D** Target: the nearest enclosing `fn` or method. Never a lambda, partial or comprehension body: E0801.
    In a method `self` stays the same object; another receiver needs a normal call `x->m()`.
11. **D** In an overload member, `recur` stays in that member (no new dispatch). Values are checked against its parameters.
12. **D** Tail positions are those of M5 (`FuncState::expr_at`): body, `if` branches, `match`/clause arms, last line of a block.
    Not tail: operands (also right of `and`/`or`), call arguments, literals, conditions, guards, `let`, `recur(…)?`, defaults.
13. **D** No `_`, no `**`, no `x |> recur(…)` and not a value (`let r = recur`). E0101 / E0206 / E0009 with a hint.

### Calls by name
14. **D** `fib(x)` inside `fib` is a fresh call with start values, exactly as from outside. Tree recursion is therefore unaffected.
15. **D** A call of the fn by its own name **in tail position, if it has accumulators**, is E0802: it would lose them. Help: "use
    `recur(…)`; to start over on purpose, bind it first: `let r = fib(…)`". Also after pipe desugaring. Not for `x->m()`, and not for an overload family (another member may be meant).

### Reading and returning
16. **U** Only the function reads accumulators, by plain name. Lambdas and local fns inside capture the current value (D5).
    An escaping lambda keeps that snapshot and cannot see later values.
17. **U** Nothing is returned automatically. Several values: `-> (int, int)` and `(a, b)`, or a record. `let (x, y) = …` does not exist yet (S5), so
    callers use `r[0]`. Destructuring `let` is the natural companion, but separate work.
18. Accumulators are immutable within one step (S5). `let a = …` may shadow one; `recur(a=…)` still names the accumulator.

### More examples
```
fn digits(n: int) acc(out = []) -> list[int] =
    if n == 0 then out->reverse() else recur(n // 10, out=out->append(n % 10))

fn stats(xs: list[int]) acc(i = 0, total = 0, top: int | none = none) -> (int, int | none)
    if i == len(xs): (total, top)
    else: recur(i=i + 1, total=total + xs[i], top=larger(top, xs[i]))    # xs stays

fn fact(n: int) acc(r = 1) -> int = if n <= 1 then r else recur(n - 1, r=r * n)

fn read_all() acc(out = []) -> list[str]                   # no parameters; uses `import io`
    match io::read_line():
        none ~> out
        s ~> recur(out=out->append(s))
```
```
error[E0801]: `recur` must be the last thing `fact` does
 2 │     else: n * recur(n - 1)
   │           ─── ─────┬──────
   │            │       ╰─ this call
   │            ╰─ its result is still needed here
 Help: carry the rest in an accumulator: `fn fact(n: int) acc(r = 1) -> int`, then `recur(n - 1, r=…)`
```
The help must not invent the new expression: reordering `n * …` is only valid for associative operations.

## 3. Alternatives considered

| Option | Verdict |
|---|---|
| `fn f(n: int, acc a: int = 0, acc b: int = 1)` | closest runner-up; looks passable, repeats the word, mixes with keyword parameters |
| body line `acc a = 0, b = 1` | impossible with `\|` clauses (mixing is E0101) and one-liners |
| `-> int with a = 0, b = 1` | `… b = 1 = expr` in one-liners; `with` was rejected (S17), and is a method name in golden `c2/class.vl` |
| mutable `a += x` | breaks S5 and capture by value (D5) |
| continue by name: `fib(n - 1, a=b)` | same spelling for "go on" and "start over": the bug of §1 |
| `recur(n - 1; b, a + b)` | `;` is not valo style; positions are unreadable from three accumulators on |
| `self(n - 1)` | `self` is the receiver in methods |
| `tailrec fn` annotation | checks, but hides nothing and says nothing at the call |
| `become f(…)` for any tail call | M5 already guarantees these; mutual recursion needs no help |
| automatic rewrite of `n * fact(n - 1)` | only valid for associative operations; with floats or methods it changes results |

Prior art (read 2026-11-29): Clojure `recur` (parallel rebind, error outside tail position, but exact arity: we allow omission) ·
Racket named `let` (name visible only inside) and `for/fold` (several accumulators, separate result expression) · Kotlin `tailrec` ·
Scala `@tailrec` (from a summary) · Rust RFC 3407 `become` (error if the guarantee cannot be kept).

## 4. Other hidden helpers

| Helper | Meaning | Proposal |
|---|---|---|
| `recur` | this fn, next step | A1 |
| `acc(…)` | private loop state | A2 |
| destructuring `let (a, b) = f(…)` | several results without `r[0]` | next after this plan |
| `recur` in lambdas | anonymous loops | later; needs a decision on lambda `acc` |
| `memo fn` | cache for tree recursion (naive `fib`) | later; needs purity (S22 inference is not implemented) |
| `step`/`depth` counter, implicit `out` with `yield` | built-in accumulator kinds | no: `acc(i = 0)`, `acc(out = [])` say it |

Naming rule: hidden names are either reserved (`self`, `recur`) or declared by the author (`acc` names). No magic lowercase locals.

## 5. Key considerations

### 5.1 Lowering: registers, not hidden parameters
Accumulators as trailing defaulted parameters would be callable by position through unknown callees (§1), and would change arity,
fn-type checks and overload shapes. Instead:
- Registers: `self`?, parameters, accumulators, then `dst`. `Proto.arity`/`required` count parameters only.
- Prologue: parameter defaults → parameter `CHECKTYPE`s → start values → accumulator `CHECKTYPE`s → **loop start** → body.
- New opcode `RECUR = 46, AB`: move `R[A..A+B]` to `R[0..B]` (all parameters and accumulators), set all other registers of the
  frame to `Unit`, `tail_calls += 1` (trace still says "N tail calls elided"). Followed by a backward `JMP` to the loop start.
- Clearing matters: a stale register would keep a big value alive, and a second reference defeats in-place `append`.
- `emit_jmp`/`patch_here` only go forward: add a backward variant. `JMP` is signed (`sj_offset`); the VM accepts it.
- `do_return`, `ret_checks`, `frame.closure` are untouched: the same proto keeps running. GETSELF and upvalues stay valid.
- Closures copy values when created, so overwriting registers is safe (verified: `[3, 2, 1]` from closures made in three steps).

### 5.2 Type checks
- Check each NEW value at the `recur` (temporaries, before `RECUR`), not at the loop start: the error points at the argument, and
  kept values are not checked again. Skip the check if the argument is just the same parameter/accumulator name.
- Literal arguments: E0401, as in calls.
- `list[T]` checks are deep, O(n) per step. They alone make a typed list accumulator quadratic; hence rule 5's guidance. No weaker check.
- **Trap:** do NOT infer an untyped accumulator's type from its start value (`Resolver::infer`, C2). `acc(top = none)` or `acc(x = 0)` may
  change type on `recur`; a wrong known type gives false E0404/E0703 or the wrong method. Without annotation = unknown
  (dynamic `METHOD`, no keyword arguments).

### 5.3 Where tail position is decided
Rule 12 must be one definition. The resolver reports E0801 (it knows the reason: operand, `?`, lambda, comprehension, argument) with a
tail context threaded through `expr`. `FuncState::expr` (non-tail path) treats `Recur` as an internal error, so a drift between
the two is caught by tests. Desugaring runs earlier: comprehensions and partials are lambdas by then (`LambdaOrigin` gives the wording, as E0208).

### 5.4 Linear list accumulators (A3)
`MOVE` clones, so in `out->append(x)` the register of `out` holds a second reference and `make_mut` copies. `recur` makes a last-use rule easy:
nothing after it reads the old frame. Rule: a parameter or accumulator read exactly once in all arguments of one `recur`, not inside a
lambda/local fn, and whose slot gets a new value, is *taken* (opcode `TAKE = 47, AB`: move, leave `Unit`) instead of copied.
- One textual read runs at most once (no loops inside expressions), so `if` inside an argument is fine.
- Not covered in v1: `let ys = out->append(x)` before `recur(out=ys)`. Needs general liveness. Say so in the docs.
- `str` is `Rc<str>`: `s=s + c` stays quadratic. Guidance: collect a list and `->join`.
- An outside caller that still holds the first list costs one copy, as it must: values are immutable.
- The debugger may show `()` for a taken local if a later argument fails. Accepted.

### 5.5 Debugger
`LineTable` marks the first instruction of each line. With defaults or start values on a one-liner that is in the prologue, so a breakpoint
would stop once, not per step. Add `Proto.loop_start: Option<u32>` and mark it as a line start too. Accumulators are ordinary `LocalInfo`s. Step over
stays in the same frame, as with TAILCALL.

### 5.6 Limits of the model
- Only linear self-recursion becomes a loop. Tree recursion (naive `fib`) must be rewritten by the author; `fib` is the case where that is easy.
- `fib(92)` overflows (R0101) although the result fits: the last step also computes `fib(93)`. Goldens use n ≤ 91.
- `fib(-1)` never hits `0`; it ends in R0101. Docs example: add a guard or `assert n >= 0` (block body).
- `recur()` without arguments in a fn without effects never ends. Not detected.
- Mutual recursion is unchanged (TAILCALL); accumulators do not cross functions.
- `recur` in a `T ! err` fn returns the result as it is: `recur(…)?` is E0801, help "remove the `?`". `?` inside arguments is fine.

## 6. Milestones

Order `A0 → A1 → A2 → A3 → A4`, one commit each on a new branch from `i0-c4` (commit or agree on the pending changes first). Goldens first, by hand.

### A0 Approval and syntax record
User answers §9. Write S31; add `recur` to reserved words. No code.

### A1 `recur` without accumulators
- `token.rs`: `Keyword::Recur`. `ast.rs`: `ExprKind::Recur { kw: Span, args: Vec<Arg> }`, Display. `parser.rs`: next to `SelfValue` in the
  prefix position (`parser.rs:2916`); `call_args` is reusable.
- `desugar.rs`: visit args (4 places list `MethodCall`); reject a pipe into it and `_`.
- `resolve.rs`: `FnScope` knows its parameters; tail context (5.3); plan with a new `Slot::Keep`; E0205/E0421/E0424 reuse `plan_call` wording.
- `codegen.rs`: `expr_at` arm: window of all slots on top, `Keep` = `MOVE` from its own register, checks (5.2), `RECUR`, `JMP` back.
- `vm`: `RECUR` in `opcode.rs`, `vm.rs`, `disasm.rs`. `chunk.rs`: `loop_start`; `debug.rs` (5.5).
- Exit: 10^6 steps in flat memory; no existing golden or snapshot changes.

### A2 `acc(...)`
- `ast.rs`: `FnDef.accs: Vec<Param>` (start value in `default`). `parser.rs` `fn_def`, between `params()` and the `->` test
  (`parser.rs:1100`); a parser of its own, since `params()` demands types (E0410) and E0423.
- The error for an unexpected `acc(a)` without a value is E0803. Header fns: E0803.
- `resolve.rs`: accumulators are locals declared after the parameters; NOT in `Sig` (`Sig::new(&d.params)` stays). E0424 on a call that names one gets
  the help "`a` is an accumulator of `fib`; only `recur` inside `fib` sets it". E0802.
- `codegen.rs`: `compile_function` gets the list (called at `codegen.rs:304`, `1112`, `1290`, `1352`; lambdas pass none).
- Exit: §2 examples and `fib` in all three body forms.

### A3 Taken values (5.4)
- `TAKE`, the read count per `recur`. Measure first, then after, release build. Exit: 4k → 32k appends scale about linearly (≤ 12×, was 60×).
- Independent of A4; may be skipped without changing any program's result.

### A4 Tooling and docs
LSP hover/completion (accumulators inside only; keyword completion in `recur(`), VS Code grammar, `docs/lang/syntax.md` (section
"Recursion…", replace the `acc: int = 0` example), `grammar.md`, chapters 4, 6, 7, README, help text of R0301 (`vm/src/error.rs:717`: mention `acc` and `recur`).

## 7. Errors

| Code | Meaning |
|---|---|
| E0801 (new) | `recur` not in tail position, in a lambda/comprehension, or outside a fn |
| E0802 (new) | tail call of the own name in a fn with accumulators |
| E0803 (new) | malformed accumulator: no start value, empty group, `_`, fn without a body |
| E0205, E0207, E0401, E0421, E0424, E0206 | reused for arguments and names |
| R0204 | new value of the wrong type ("accumulator `out` of `digits`", "parameter `n` of `fib`") |

`E0801` is free; `R0801` is the debugger's. `compiler/tests/codes.rs` needs a golden per new code.

## 8. Tests (goldens `a1/`–`a3/`)

- a1: countdown 10^6; clauses; `match`; block; method; local fn with captures; overload member; keeps a defaulted parameter; no-positional
  form; parallel evaluation order (prints in arguments); `?` in an argument; error trace after 5 steps ("5 tail calls elided").
- a1 errors: operand, `and`/`or`, call argument, `let`, guard, `recur()?`, lambda, comprehension, top level, wrong count, unknown keyword, pipe, `_`.
- a2: `fib` (0, 1, 10, 91) in three body forms; swap `a=b, b=a`; two results as a tuple; start value using a parameter; typed and untyped;
  an accumulator that changes type (untyped) and one that may not (R0204); escaping lambdas `[3, 2, 1]`; fresh calls inside (`fib(3) + …`); `pub` across modules.
- a2 privacy: `fib(10, a=1)` E0424; `fib(10, 1)` E0205; through `any`: R0207; `map(xs, fib)`; fn type `int -> int`; partial `fib(_)`.
- a2 compatibility: `acc` as parameter, local, type and fn name still works.
- a3: list loop of 10^5 steps in the default debug run; a kept list is not changed (`let before = xs`); lambda capture prevents taking; snapshot of `TAKE`.
- Unit: disasm of `fib`; DAP breakpoint on a one-liner with `acc` stops every step; LSP hover of `fib` shows `fib(n: int) -> int`.
- As always: `cargo test --workspace`, `clippy --all-targets`, `fmt --check`.

## 9. Questions for the user (defaults apply)

| Q | Question | Options | Default |
|---|---|---|---|
| 1 | Declaration | `acc(a = 0)` in the header / `acc` on parameters | header group |
| 2 | Continue word | `recur` / `again` / `next` | `recur` |
| 3 | Omitted in `recur` | keeps its value / must be written out | keeps |
| 4 | Own name in tail position with `acc` | error E0802 / allowed (starts over) | error |
| 5 | Accumulator types | optional / required as for parameters (S13) | optional |
| 6 | `recur` without `acc` | allowed / only with `acc` | allowed |
| 7 | Positional parameters in `recur` | all or none / any by name too | all or none |
| 8 | A3 | part of this plan / later | part |
