# Overloads, clauses and imports

Source: `.memory/considerations-functions-modules.md` (alias `design-dispatch-imports.md`), 2026-11-28. Background only.
Status: imports, overloads, clauses, classes **DECIDED and implemented** (phase 2; `decisions.md` S26–S30 win where this differs).
Differences from the final design: backend A (not B) · no body-less family declarations · `::` not `.` · private by default + `pub` · methods via `->`, implicit `self` · lowercase `ok`/`err`.

## Decided 2026-11-28
- `:` no longer opens a `fn` body; block = header, NEWLINE INDENT; one-liner `= expr`. `:` after a fn header = error, RESERVED (e.g. declarations). `if/elif/else` keep `:`.
- Header without body (NEWLINE, no INDENT) = error; shape RESERVED for body-less declarations.
- Header continuation table: `=` → one-liner · NEWLINE INDENT `|` → clauses · NEWLINE INDENT other → block · no INDENT → (reserved) declaration · `:` → reserved.

## Constraints from the code at M10 (still mostly true)
- One fn = one `Proto`; callees `Value::Closure`/`Value::Native`, dispatched in `Vm::call`, `Vm::tail_call`, `Vm::call_value`.
- `find_mismatch` = runtime type test; `CHECKTYPE` raises; non-raising `ISTYPE` added (opcode 41).
- Resolver: one name → one `Sig`; keyword args normalised to slots at compile time (`plan_call`). → **Rule: all members of an overload family share one parameter list (names, defaults); only types differ.**
- Natives: fixed `static NATIVES`, `NativeId` = index (append-only), `ParamSpec` untyped; arity overloads only for natives (`range`).
- `unsafe_code = forbid`; VM never depends on the compiler.

## Case 1 — multi-clause fns (implemented as S29 clauses, 2.2)
Precedents: Haskell equations, Erlang/Elixir clauses + guards, Raku `multi`.
- 1a clauses at the header's indentation `fib(1) = 1` — rejected: needs adjacency rule, lines look like calls, a lost indent silently changes meaning.
- **1b chosen**: indented `| pat, pat ~> expr` (guards `| n if n < 0 ~> …`), mirrors S7; desugar to one fn whose body is `match` over params; first match wins; closed (all clauses in one place).

## Case 2 — same name, different argument types (implemented as `overload fn`, 2.2)
Precedents: Rust traits, Haskell classes (dictionaries), Elixir protocols (consolidated), Julia/CLOS/Clojure multimethods, Raku `proto`+`multi`, TS/Python `@overload` (static only), Swift/C++/Java (static types).
- `overload fn` keeps E0207 for accidental duplicates. No return-type-only overloads; dispatch on outer tag only; most specific wins (concrete > `list<T>` > union > var/`any`), ties = ambiguity error (first-match fallback); top-level only.
- Body-less family declaration (`fn area(s: shape) -> float`) — DROPPED.
- Backend **A (DECIDED, U 2026-11-28)**: compiler-built dispatcher; candidates renamed `add#0..n`, synthesized `add` = `ISTYPE` chain tail-calling the winner; VM needs only `ISTYPE` + no-match error (NOMATCH); closed world; cross-module extension via class methods.
- Backend B (rejected; was the first proposal): runtime `Value::Multi(Rc<MultiFn>)` + `Proto.param_types` + select helper at 3 call sites; open world (other modules, natives as candidates).

## Imports (implemented 2.1)
Static compile-time resolution to the other module's slot (no module values); `import x`, `from x import a, b`, `import ./path`, `as`. Final qualifier `::` (S26).

See [phase 2](../phase-2-modules-classes.md) for the implementation order. [Phase 12](../phase-12-embedding.md) covers typed application imports and Rust callbacks.
