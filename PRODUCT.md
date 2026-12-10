# valo — product principles (read first)

Dense guide for agents and humans. It states the rules that recur across `.memory/` (plans, decisions, research) and `docs/`, so
later work can load this instead of the whole history. Precedence when sources disagree: **code > `.memory/decisions-syntax.md`
(S1–S38) > `.memory/plan-stage-N.md` > docs**. IDs: `S#` syntax decision · `D#`/`Q#` plan decision/open question (stage 1:
D1–D29, Q1–Q30) · milestone ids `M0–M10, I0–I4, O1–O3, C0–C4, A0–A4, F0–F4, T0–T6, L0–L6, X0–X5` · `E####` compile, `R####` runtime codes.

## 1. What valo is, and is not

- A **strict, immutable, expression-oriented, indentation-based scripting language** (Python-like surface, Pydantic-strict annotations)
  for text/JSON/ops scripting. Source `.vl` → hand-written lexer → Pratt parser → desugar → resolver → **register bytecode** → VM.
  Guiding model: **Lua 5.x** (`lvm.c`, `lcode.c` FuncState/freereg, `ldo.c`); every deviation is listed as a D-decision.
- Crates: `valo-compiler` (`compiler/`, bin `valo FILE`, `valo check|fmt`), `valo-vm` (`vm/`, bin `valo-vm`; **never depends on the compiler**,
  for WASM and future `.vlc` files), `valo-lsp`, `valo-dap`, VS Code extension, `prettier-plugin-valo` (`tooling/`), libraries in `libs/`.
- The original pitch (feasibility report): typed results, argv-safe commands, and **every OS effect through one door** (dry-run, trace,
  record/replay). Keep list from it: result errors, argv-safe commands, effect handler, text+JSON built-ins, good error messages.
- **Non-goals (v1, feasibility "Skip"):** laziness by default; type classes; full Prolog (Datalog only, if ever); macros / user syntax;
  own regex engine, async runtime, HTTP stack, YAML parser (use crates); JIT, NaN-boxing; **threads inside the VM** (`Value` is `Rc`,
  not `Send`; tasks are separate worker VMs that copy values, S37); Windows process semantics first; a package manager. Also not in valo: exceptions, `null`, mutation, `for`/`while`
  statements, `return`, inheritance, auto-currying, `async fn`/futures (research recommends neither, `considerations-live-output.md` #14).
- Built in phase 9 (S37): tasks (`task::spawn/wait/all/first/next/map`, worker VMs on OS threads), commands `$(…)` / `$&(…)` + `proc`.
- Built in phase 10 (S38): `@state(keep=N)` types and `state<T>` values, `with … as … key=k while c:` loops (one frame per
  change or event, child loops), queued `s->set`, `defer(after=, key=, when=)`, `on` lines, `immediate_set`, sources `tty::keys()` /
  `time::every(s)` (`docs/lang/11-states-and-loops.md`, `docs/impl/15-state-loops.md`).
- Not built yet (decided or planned): tagged unions (E0009), effect handler and
  `--dry-run/--record/--replay`, effect inference `valo check --effects` (S22; only `NativeDef.effect` exists), bytecode files `valo build`
  (M11, `postcard`, not bincode), test files `*_test.vl` (S25, M16), exhaustiveness, HM inference, `imbl` lists, open-state parameters (S38 F1), `on ! e:` error lines.

## 2. Language design principles

**Values and expressions**
- Every value is immutable: `str` (`Rc<str>`), `list`, `tuple`, `dict` (insertion-ordered, keys str/int/bool/tuples), records, classes,
  closures. Records update by copy: `disk(**d, used=95)`. `let` binds; same-scope **shadowing** is allowed (S5), never assignment.
- Everything is an expression: blocks yield their last line (a block ending in `let` is E0104); `if` needs `else` (E0102); `match` arms `~>`.
- Iteration = recursion (proper tail calls, `@tail` checked, `@acc(...)` private accumulators, S31), pipelines, comprehensions (S15).
- `none` is a plain value; optional = `T | none`, no `Some` wrapper (S9). Results: `ok(v)` / `err(e)`, type `T ! err`, postfix `?` (S10, S28).
- Arrows never overload: `->` types and method calls (S30), `=>` lambdas, `~>` match arms/clauses. `.` is data only; `::` is compile-time
  qualification (modules, type namespaces); `->` calls a method by the receiver's type.

**Functions and calls**
- Arity-exact calls, parens mandatory, **no auto-currying**; explicit partial `f(a, _)`; pipe `x |> f(a)` = `f(x, a)` → stdlib is
  **data-first** (`map(xs, f)`, `reduce(xs, init, f)`) (S1, D6, D21).
- Defaulted params are **keyword-only** (E0421), required first (E0423), keywords only to statically known callees (E0422) (S19, D28).
- Closures capture **by value** at creation (D5): no open upvalues, no `CLOSE`, no `RefCell`, no `Rc` cycles by construction.
- Top-level `fn`s are hoisted (letrec by global index); local mutual recursion is E0204 (Q16).

**Purity and effects**
- No purity keyword (S22): effects are *inferred later*, not enforced. The guarantee comes from the **runtime**: every I/O native has
  `effect: true` and goes through `trait Host` (`vm/src/host.rs`: stdout/stderr, read_line, files, env, terminal). New I/O must go
  through `Host` too, or dry-run/replay/WASM/`TestHost` break. Pure code may call io code.

**Types** (Pydantic-strict, gradual)
- `fn` parameter and return annotations are **required** (E0410); `let`/lambda annotations optional (S13). Checked at run time by
  `CHECKTYPE` (params in the callee prologue, returns kept through tail calls), **no coercion** (`int` ∉ `float`).
- Compile-time where the compiler can know: literal vs annotation E0401, a type that can never fit E0404, strict function signatures
  (S32: contra/covariant; undeclared functions rejected R0204). `any` is the top type; type variables check outer shape only;
  generic `def name<T>` is erased at run time (S20, S36). Records/classes compare by identity, aliases are followed.
- The only implicit conversion: `/` always gives `float`. `1 + 2.0` is R0201 with a hint (D9, D10). `int` is i64, checked (R0101).

**Classes, methods, hooks**
- `def name as` + fields = record; `def name as T` + `fn` lines = class (distinct type over `T`, delegating to it). `self` implicit.
  No inheritance, no mutation, no bound-method values, **no static methods** (use module fns: `json::new`) (S30, plan-stage-2).
- Hooks = methods spelled by the **bare name of the built-in they serve** (`len`, `iter`, `contains`, `get`, `slice`, `int`, `float`,
  `head`, `last`, `json`, `str`) and operator symbols (`fn +`, `fn [](k)`, `fn -()`). A method named like a hook with the wrong shape is
  **E0705**; a hook result of the wrong type R0206. `iter() -> list<T>` is the shared fallback; list built-ins return plain lists (S36).
  `==` stays structural and is not overridable; `>`/`>=` are swapped `<`/`<=`; operators dispatch on the left operand only.

**Errors** — "errors are the product" (M9)
- Every diagnostic has a stable code, a span, a label, usually a help line; did-you-mean within `max(1, len/3)` edits (`vm/src/suggest.rs`).
  One rustc-style layout for compile and runtime errors (`error[CODE]: …` + ariadne box); colour off for non-TTY/`NO_COLOR`.
- **Compile time whenever statically knowable, else run time:** E0205 vs R0207 (arity), E0401 vs R0204, E0404 vs R0204, E0422.
  Prefer an error to a silent change of meaning (S31 rule 8: E0802 instead of guessing accumulator values). A help must not invent code
  that may be wrong (S31 #12).
- `err` values carry the context chain (`context`), the origin site and every `?` propagation site (Zig-style, D26, Q21). An unhandled
  `err` (also a top-level line whose value is an `err`) → R0601, exit 1. Faults (R-codes) are not values; they unwind with a trace
  (top 10 + bottom 5 frames, elided tail calls counted, `<native map>` marks, values previewed to 40 chars, access paths like `d.items[3]`).
- Exit codes: 0 ok · 1 runtime error · 2 compile error · 64 usage/unreadable file (D16). Parser recovers per line; renderer shows ≤ 20
  (`MAX_SHOWN`), the LSP gets all.

## 3. Compiler and VM: cost-aware implementation rules

**Bytecode/VM design**
- `Instr(u32)`, byte-aligned `op|A|B|C`, `A|Bx(u16)`, `A|sBx`, `sJ(i24)` (D2). 51 opcodes (`vm/src/opcode.rs`, `LOADUNIT=0 … MATCHTEXT=50`).
  Limits → E0301: 255 registers/proto, 65 535 consts/proto, jumps ±8M, ≤ 255 elements per literal.
- Codegen straight from the resolved AST (`FuncState`, `free_reg` stack discipline, D1); no IR until an optimiser/HM needs one.
- **Prefer desugaring to new VM support**: pipe, `_` partials, comprehensions (→ `map/filter/flat_map` by `NativeId`, so user rebinding
  cannot break them), `x in xs`, clauses (→ `match`), format specs (→ `str::format`) cost zero opcodes.
- Natives are `Value::Native` called by plain `CALL` (no CALLHOST, D14); one return value (D19); comparisons → bool + `TEST`/`JMP` (D18).
- Debug info: per-instruction span table + `line_starts` (D17); the VM computes line/col without the compiler.
- `unsafe_code = "forbid"` workspace-wide (`Cargo.toml`). Reference counting, **no tracing GC**: immutability + strictness + capture by
  value + `GETSELF` for self-recursion make cycles impossible. Do not add anything that can form an `Rc` cycle.

**Allocation and copy discipline**
- `MOVE` = `Rc` clone, never a deep copy. Natives take **owned** args so `Rc::make_mut` mutates in place when unique (D12).
- `TAKE` (last read of a local) + `LOOP` (own tail call) let an accumulator list grow in O(1) (A3). A list passed on as an ordinary
  parameter is copied by `->append` (X4: 100 000-node BFS 29 s vs 0.1 s). A *typed* `list<int>` accumulator is deep-checked every call
  → stays quadratic; leave hot accumulators untyped or `any`.
- `Value` hot path: `Clone` is hand-written (plain values inline, `clone_shared` out of line) and `Value::store` skips the drop of plain
  values. A new **plain** variant goes before `Str` and into `is_plain`; one more `Rc` variant once cost 5–8 % in tight loops (T1).
  `Value` is 24 bytes (fat `Rc<str>`/`Rc<[Value]>`); NaN-boxing is out (needs `unsafe`).
- `ret_checks` holds only annotated fns replaced by a TAILCALL to a *different* fn, deduped: self/mutual recursion O(1), plain CALL allocates nothing.
- String interpolation = one N-ary `CONCAT` (one allocation, D25). `s[i]` on non-ASCII text is O(i).

**Recursion and deep structures** (`vm/src/vm.rs`, `compiler/src/parser.rs`)
| Limit | Value | Error |
|---|---|---|
| `MAX_FRAMES` / `MAX_STACK` | 200 000 frames / 2^20 slots | R0301 (help names `@acc`) |
| `MAX_REENTRY` (natives calling back: `map`, hooks, `json` hook) | 200 nested | R0301 |
| `VM_STACK_BYTES` (CLI and DAP run the VM on its own thread) | 64 MiB | — |
| `parser::MAX_DEPTH` (keep `Parser::expr_inner`'s frame small: 200 levels must fit a 2 MiB test thread) | 200 | E0105 |
| recursive aliases in `fn_fits`/coverage (`MAX_STEPS`) | 16 | — |
| text/list repetition (`MAX_TEXT` 2^30, `MAX_ITEMS` 2^26) | | R0105 |
- Tail calls run in constant stack (10^6 tail calls ≈ 10 MB RSS). Deep walks (trees, long chains) are `@tail @acc` work-lists, not
  comprehensions or `map` (which re-enter the Rust dispatch loop; X4 walks a 5 000-deep chain this way). Re-entry also blocks future
  coroutines/waits inside callbacks (live-output §1.7).

**Std in valo vs native Rust**
- Std modules live in `compiler/src/std/*.vl` (embedded): body-less `pub fn` declares a Rust native; bodies are valo. **Write std in valo
  unless speed or exact text handling needs Rust** (stage 7): `tree` is pure valo; `json` set/remove/merge/paths are valo, `minify`,
  `indent`, `escape` native. `libs/` (`term`, `layout`, `prompt`) are valo on top of small native `env`/`tty` (S35). Std wins name lookup.
- New natives are **appended** to `NATIVES` (global slot numbers shift; only numbers may change in snapshots) with a matching header;
  a test checks header ↔ native names, params, defaults.
- Crates: hand-written lexer/parser (no logos, chumsky, pest, lalrpop); deps chosen for maintenance (`postcard` not `bincode`,
  RUSTSEC-2025-0141; `imbl` not `im`).

**Performance practice**
- Measure in **release**, best/min of N runs, interleaved, before and after; record the numbers in the plan's implementation notes.
- Budgets used so far: a new check on the call path ≤ 5 % (F, else add a fast path); own-loop scaling ~linear (A3: 4k→32k steps ≤ 12×);
  `tree` dfs/bfs/len on 10 000 nodes and a 5 000-deep chain < 0.5 s; T: show `MUL` loop did not slow; hello-world startup target < 20 ms
  (feasibility). A valo implementation that misses its bar may get a Rust helper, reported as a deviation.

## 4. Engineering workflow

- **Decisions:** syntax only in `.memory/decisions-syntax.md` (rounds, `S#`, status DECIDED / PROVISIONAL / OPEN; marks **U** = user
  chose, **D** = agent default approved with the plan, not chosen one by one). Milestones in `plan-stage-N.md`, approved by the user before
  work; open questions `Q#` carry a default and **work proceeds on the default**. After a milestone: "Notes from the implementation"
  (deviations, golden changes, measurements). **Never invent concrete syntax** in code or tests; if forced, mark `// PROVISIONAL-SYNTAX`
  and record it. Implementation-time choices are PROVISIONAL until the user confirms ("USER-CONFIRMED").
- **Goldens first:** write `compiler/tests/golden/<milestone>/<name>.vl` + hand-written `.stdout` *before* code; generate only
  `.stderr`/`.exit` with `make bless FILTER=…` (`VALO_BLESS=1`) and read the diff. Other files: `.stdin .args .env .files/`.
  Earlier goldens stay byte-identical unless a change is intended and explained in the commit. `make test-golden FILTER=x1`.
- **`make ci`** = `fmt-check` + `clippy -D warnings` + `cargo test --workspace`; a milestone is done only when green. Also
  `make test-prettier` after syntax changes, `make snap-update` (then review) for insta snapshots; run `examples/` and `showcase.vl`.
- **Error codes:** ranges by stage — E00 lexer · E01 parser · E02 resolver · E03 codegen · E04 types (E042x arguments) · E05 modules ·
  E06 overloads/match · E07 types/classes · E08 recursion; R01 arithmetic · R02 type/value · R03 resources · R04 data · R05 host ·
  R06 results · R07 assert · R08 interruption (debugger) · R09 internal. Register new codes in `diagnostic::E_CODES` / `ErrorKind::ALL`;
  **`compiler/tests/codes.rs` fails without a golden** that shows the code. Codes are stable once in a golden; retired codes are never
  reused (`E_RETIRED` = E0202). E0009 = valid syntax of a later milestone. Runtime wording lives in named constructors in `vm/src/error.rs`.
- **Docs ship with the feature:** `docs/lang/syntax.md` + `grammar.md` (user manual), `docs/impl/` chapters, `//!` file guides and
  `// EXTEND:` markers in touched files, `libs/README.md` (its programs run in `compiler/tests/guide.rs`).
- **Tooling kept in sync** (each stage ends with a "Docs and tooling" milestone): TextMate grammar `tooling/vscode/syntaxes/valo.tmLanguage.json`
  + a line in `tooling/vscode/samples/showcase.vl`; LSP hover/signature/completion/definition; DAP (new values in the Variables view, e.g. the Loop scope,
  `LineTable`); one formatter `valo fmt` (`compiler/src/format.rs`) used by CLI, LSP and Prettier; `compiler/tests/fmt.rs` reformats every
  `.vl` with 2/4/tab and checks stability.
- **Process:** one subagent per milestone, in sequence, never two at once; each ends with tests, docs part and a short report. Commit
  only when the user says so; never push.

## 5. Decisions and concerns to argue against

**Settled — do not casually reopen**
| Decision | One-line reason | Source |
|---|---|---|
| Strict evaluation, immutable values, `Rc` without GC | predictability; no cycles → no collector | feasibility, D3, D5 |
| No auto-currying; `_` partials; pipe into first arg | arity errors stay detectable; no PAP object | S1, D6 |
| Closures capture by value | no open upvalues/`RefCell`; sound because bindings are immutable | D5, Q4 |
| Required fn annotations, runtime-checked, strict | Pydantic-style precision without inference | S13, D13 |
| Effects inferred, enforced by `Host`, no `io`/`pure` keyword | guarantees come from the runtime door, not syntax | S22 |
| `ok`/`err` + `?`, no exceptions; lowercase names | failures visible in types and traces | S10, S28, D26 |
| Single quotes, every string interpolates | one string form; raw `r'…'` for braces | S12 |
| `->` methods, `.` data, `::` paths, `=>` lambdas, `~>` arms | one meaning per symbol | S3, S7, S26, S30 |
| Closed overload families, compiler-built dispatcher (backend A) | ambiguity is a compile error; cross-module extension = methods | S29, O1 |
| Hooks spelled by built-in name, shape-checked (E0705) | matches `str`/`len`/`fn +` already shipped; no underscore conventions | S36 |
| Generics `<…>` (not `[…]`), erased at run time | types parse only in type positions; `a < b > c` stays a chain | S20 |
| Modules private by default, `pub`, not values | resolved at compile time, zero run-time cost | S26 |
| Text operators `\ \* \? \?? \- \/`, each also a method | short text code; `=~`/`!~` dropped | S34 |
| `@acc`/`@tail` decorators above the fn; no `recur` | accumulators stay out of the signature; own name recursion | S31 |
| States change only by `set`, applied once per loop frame; immediate-mode bodies | no mutation; one value per frame, history by `keep` | S38 |
| Register VM, Lua-shaped, compiler-independent VM crate | WASM + `.vlc`; Lua 5.0 paper | D1–D4 |

**Rejected alternatives (with the reason they lost)**
- Python dunders `__len__` for hooks — no other underscore conventions, operators already use symbols, would break C3/`libs/`/docs (stage 7).
- Auto-currying + PAP / over-application (D6) · data-last stdlib (D21) · Lua open/closed upvalues (D5) · Lua `_ENV` globals (D4) ·
  ANF IR now (D1) · Lua bit-packed instrs or a Rust enum `Instr` (D2) · NaN-boxing (D3) · multiple returns (D19) · CALLHOST opcode (D14) ·
  call-site inlining of defaults (D28) · wrapping or bigint ints (D8) · Lua int→float promotion (D10) · exceptions (D26).
- `pure`/`io` markers with compiler enforcement and curried functions (both feasibility suggestions, superseded by S22, S1).
- `Some(x)` wrapper (S9) · `"…"` strings (E0001 + hint, S12) · `with` for copy-update (S17; `with` opens state loops, S38) ·
  `:` after a fn header (E0101, reserved, S2) · `[T]` generics (S20) · `=~`/`!~` (S34) · `recur`, `acc` in the parameter list (S31).
- Open multimethods (backend B), body-less family declarations, static methods (S29/S30, `considerations-functions-modules.md`).
- printf `%`, AWK `$1`, Raku hyper operators, infix starts/ends-with, regex `findall` returning groups (stage 5). `@ref` hidden references (S33).
- Parser generators/combinators (logos, chumsky, pest, lalrpop); `bincode`.

**Still open — do not present as settled:** overridable `==`, reflected operators (`2 * v`), user dict keys/hashing, lazy iterators,
format-spec hook (S36 #4); negative indices (Q-S22); `filter_map` / auto-wrap `ok` (Q-S26, Q29 default: explicit `ok`); event-fed tasks and
`task::cancel` (phase 9 Later, Q-S24); S38 follow-ups (`phase-10-state.md` §7–§8: open-state parameters F1, `on ! e:`, coroutines); where `imbl` would move `map`/`filter` from Rust to a valo prelude (D7).

**Checklist for any new language addition**
1. Is the syntax decided (an `S#` entry, U or D)? Does it reuse an existing form instead of adding a second way? Ambiguity goldens for
   neighbours (`x??`, `x? [0]`, `'{if c: 1 else: 2}'`-style cases); does it newly reserve a word or break a valid program?
2. Can it be a desugaring into existing calls/opcodes? If not: which opcode, which `Value` variant (plain or `Rc`), cost on the dispatch loop?
3. Does it need mutation, identity or references (cycles → GC)? Does capture-by-value stay sound? Does it keep tail positions?
4. Allocation: O(1) or O(n) per step; does it defeat `make_mut`/`TAKE` uniqueness; does it re-enter the VM from a native (200 limit, no waits)?
5. Errors: what is caught at compile time vs run time; which code range; message + label + help; a golden per new code.
6. Types: annotation, `CHECKTYPE`, E0404/inference, `any`, generics erasure; hook shape (E0705) if it calls user methods.
7. Std vs native: valo in `compiler/src/std/` or `libs/` unless speed/exact text needs Rust; I/O only through `Host`; WASM-safe core.
8. Tooling and docs: TextMate + showcase, LSP, DAP, `valo fmt`/Prettier, `syntax.md`, `grammar.md`, `docs/impl/`.
9. Measured: release numbers before/after on the affected hot path (≤ 5 % unless agreed); list of goldens that change.

## 6. Where the details live

| Need | Read |
|---|---|
| Compressed index of plans and decisions | `notes/` (being written); raw sources in `.memory/` (`decisions-syntax.md`, `plan-stage-1…7.md`, `considerations-*.md`, `research-*`) |
| How the compiler/VM are built (textbook) | `docs/impl/00-overview.md` … `13-debugger.md` (bytecode 05, VM 07, errors 08, testing 10, tooling 12) |
| The language for users | `docs/lang/syntax.md`, `docs/lang/grammar.md`; libraries `libs/README.md` |
| Golden test conventions | `compiler/tests/golden/README.md`, `docs/impl/10-testing.md`, runner `compiler/tests/golden.rs` |
| Error catalogues | `compiler/src/diagnostic.rs` (`E_CODES`), `vm/src/error.rs` (`ErrorKind`) |
| Build/test commands | `Makefile` (`make help`), `tooling/README.md` |
