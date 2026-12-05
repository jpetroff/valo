# Considerations: overloads, clauses, imports, Rust native modules

Source: `.memory/considerations-functions-modules.md` (alias `design-dispatch-imports.md`), 2026-11-28. Background only.
Status: imports, overloads, clauses, classes **DECIDED and implemented** (phase 2; `decisions.md` S26–S30 win where this differs). Native modules: **CONSIDERATION** → `phase-8-backlog.md` 8.9.
Differences from the final design: backend A (not B) · no body-less family declarations · `::` not `.` · private by default + `pub` · methods via `->`, implicit `self` · lowercase `ok`/`err`.

## Decided 2026-11-28
- `:` no longer opens a `fn` body; block = header, NEWLINE INDENT; one-liner `= expr`. `:` after a fn header = error, RESERVED (e.g. declarations). `if/elif/else` keep `:` (OPEN: drop it, use `then`).
- Header without body (NEWLINE, no INDENT) = error; shape RESERVED for body-less declarations.
- Header continuation table: `=` → one-liner · NEWLINE INDENT `|` → clauses · NEWLINE INDENT other → block · no INDENT → (reserved) declaration · `:` → reserved.

## Constraints from the code at M10 (still mostly true)
- One fn = one `Proto`; callees `Value::Closure`/`Value::Native`, dispatched in `Vm::call`, `Vm::tail_call`, `Vm::call_value`.
- `find_mismatch` = runtime type test; `CHECKTYPE` raises; non-raising `ISTYPE` added (opcode 41).
- Resolver: one name → one `Sig`; keyword args normalised to slots at compile time (`plan_call`). → **Rule: all members of an overload family share one parameter list (names, defaults); only types differ.**
- Natives: fixed `static NATIVES`, `NativeId` = index (append-only), `ParamSpec` untyped; arity overloads only for natives (`range`).
- `unsafe_code = forbid`; VM never depends on the compiler (WASM, `.vlc`).

## Case 1 — multi-clause fns (implemented as S29 clauses, 2.2)
Precedents: Haskell equations, Erlang/Elixir clauses + guards, Raku `multi`.
- 1a clauses at the header's indentation `fib(1) = 1` — rejected: needs adjacency rule, lines look like calls, a lost indent silently changes meaning.
- **1b chosen**: indented `| pat, pat ~> expr` (guards `| n if n < 0 ~> …`), mirrors S18/S7; desugar to one fn whose body is `match` over params; first match wins; closed (all clauses in one place).

## Case 2 — same name, different argument types (implemented as `overload fn`, 2.2)
Precedents: Rust traits, Haskell classes (dictionaries), Elixir protocols (consolidated), Julia/CLOS/Clojure multimethods, Raku `proto`+`multi`, TS/Python `@overload` (static only), Swift/C++/Java (static types).
- `overload fn` keeps E0207 for accidental duplicates. No return-type-only overloads; dispatch on outer tag only; most specific wins (concrete > `list<T>` > union > var/`any`), ties = ambiguity error (first-match fallback); top-level only.
- Body-less family declaration (`fn area(s: shape) -> float`) — DROPPED.
- Backend **A (DECIDED, U 2026-11-28)**: compiler-built dispatcher; candidates renamed `add#0..n`, synthesized `add` = `ISTYPE` chain tail-calling the winner; VM needs only `ISTYPE` + no-match error (NOMATCH); closed world; cross-module extension via class methods.
- Backend B (rejected; was the first proposal): runtime `Value::Multi(Rc<MultiFn>)` + `Proto.param_types` + select helper at 3 call sites; open world (other modules, natives as candidates).

## Imports (implemented 2.1)
Static compile-time resolution to the other module's slot (no module values); `import x`, `from x import a, b`, `import ./path`, `as`; same syntax for `.vl` and future Rust modules. Final qualifier `::` (S26).

## Rust native modules (open → 8.9)
- `.rlib` cannot be loaded at runtime. **Preferred: compile-in** — Cargo-built valo binary depends on the crate; glue by proc-macro `#[valo::export]` or registration builder (rhai `register_fn`, mlua, PyO3, UniFFI); third-party crates via thin wrapper crate (or rustdoc-JSON bindings, unstable).
- Later/maybe: cdylib + C ABI / `abi_stable` + `libloading` (needs `unsafe`).
- Needs: (1) open registry `NativeModule{name, fns}` bound by `module::fn` name at load (portable `.vlc`); (2) typed `ParamSpec`; (3) type mapping i64/f64/bool/String/Vec ↔ scalars/str/list, `Option<T>` ↔ `T | none`, `Result<T,E>` ↔ `T ! err`, `Fn` via `call_value`, structs ↔ records, enums ↔ unions (8.3), else opaque `Value::Foreign(Rc<dyn Any>)` (Lua userdata); (4) Rust io bypasses `Host` (breaks `--dry-run`/`--replay`, S22) → exports io unless declared pure; (5) monomorphised generics → several natives per name; glue picks by tag within one module; across modules would need backend B.

## Superseded proposed order (kept for history)
1 remove `:` from fn bodies (done) · 2 `.vl` imports (done 2.1) · 3 native modules v1 · 4 Case 2 backend B (→ A, done 2.2) · 5 `match` then Case 1 (done 2.2) · 6 records/unions then native modules v2. Actual order: `phase-2-modules-classes.md`.
