# Design notes: overloading, multi-clause fns, imports, Rust native modules

Status: DECIDED 2026-11-28 for imports, overloads and classes → see `plan-post-mvp.md` (milestones) and `syntax.md` S26–S30. This file stays as background; where it differs, those two win.
Main differences: backend A, not B · no body-less family declarations · `::` not `.` · private by default with `pub` · methods via `->` with implicit `self` · lowercase `ok`/`err`. Native modules (Rust crates) are still CONSIDERATION, after C4.
Consumed by AI agents. Syntax decisions live in `syntax.md`; this file records options, constraints and the proposed order.

## Decided 2026-11-28
- `:` no longer opens a `fn` body. Block body = header line, then NEWLINE INDENT block; one-liner = `= expr`.
  `:` after a fn header is a syntax error and is RESERVED for a future meaning (e.g. a short form for
  declarations/overloads). `if`/`elif`/`else` keep `:` for now (open: drop it there too, use `then`).
- A fn header with no body (NEWLINE without INDENT) is an error for now; the shape is reserved for
  body-less declarations (a family/signature declaration, see Case 2).

## Current implementation facts that constrain the design (as of M10)
- One fn = one `Proto`; callees are only `Value::Closure` or `Value::Native`, dispatched in 3 VM places:
  `Vm::call`, `Vm::tail_call`, `Vm::call_value` (vm/src/vm.rs). A dispatch step fits as one helper in front of them.
- `find_mismatch` (vm/src/vm.rs) is the runtime type test a dispatcher needs; `CHECKTYPE` raises, a
  non-raising `ISTYPE` would be ~20 lines.
- `Proto` has no per-param types (only prologue `CHECKTYPE` + `checks` table).
- Resolver: one name → one `Sig`; keyword args are normalised to positional slots at compile time
  (`plan_call`, `CallPlan`). Overloads with different param names/defaults would break this.
  → Rule: all members of an overload family share ONE parameter list (names, defaults); only types differ.
- E0207 rejects a second top-level `fn` of the same name.
- Natives: `NATIVES` is a fixed `static` slice, `NativeId` = index, resolver seeds globals 0..N,
  `ParamSpec` has no types (vm/src/builtins.rs). Arity overloads exist only for natives (`range`, Q26).
- Workspace has `unsafe_code = forbid`; the VM must never depend on the compiler (WASM, `.vlc` M11).

## Case 1 — multi-clause fns (declarative rules)
Precedents: Haskell equations (desugar to `case`), Erlang/Elixir clauses + guards, Raku `multi fib(1)`.
Options:
- 1a clauses at the header's indentation, `fib(1) = 1` lines after `fn fib(n: int) -> int`
  (needs adjacency rule; clause lines look like calls; forgetting the indent silently changes meaning).
- 1b (PREFERRED) clauses indented under the header with leading `|` and `~>` (mirrors S18 unions and S7 match):
  ```
  fn fib(n: int) -> int
      | 1 ~> 1
      | 2 ~> 1
      | n ~> fib(n - 1) + fib(n - 2)
  ```
  Multi-param `| 0, acc ~> acc`, guards `| n if n < 0 ~> …`.
Implementation: parser + desugar into one fn whose body is `match (params)`; first match wins;
exhaustiveness from M12. Resolver/codegen/VM unchanged (one Proto, one Sig). Depends on M12 `match`.
Keep it CLOSED (all clauses in one place). Open, cross-module "rules" would be Case 2 with value keys.

## Case 2 — same name, different argument types
Precedents: Rust traits (no overloading), Haskell type classes (dictionary passing = vtable),
Elixir protocols (open, consolidated into one dispatcher at build time), Julia/CLOS/Clojure multimethods
(runtime method table), Raku `proto` + `multi`, TS/Python `@overload` (static-only, one impl — no value
without a static checker), Swift/C++/Java static overloading (needs static types; valo has none yet).
Proposed surface:
```
fn add(a: int, b: int) -> int = a + b
overload fn add(a: float, b: float) -> float = a + b
fn area(s: Shape) -> float            # DROPPED: body-less header = family declaration (Raku proto / CLOS defgeneric)
```
- `overload` keeps E0207 protection for accidental duplicates.
- Rules: no return-type-only overloads (dynamic dispatch cannot see the expected type); dispatch on
  OUTER tag only (`list[int]` vs `list[str]` not distinguishable — deep check stays in the candidate's
  prologue); most specific wins (concrete > `list[T]` > union > type var/`any`), equal match = ambiguity
  error (first-match-in-source-order is the simpler fallback); top-level fns only.
Two backends, same syntax/semantics, swappable:
- A: compiler-built dispatcher — rename candidates to hidden `add#0..n`, synthesize `fn add` = chain of
  `ISTYPE` tests that TAILCALLs the winner. VM: only `ISTYPE` + a no-match error. Closed world.
- B: runtime table `Value::Multi(Rc<MultiFn>)` + `Proto.param_types` + a select helper before the 3 call
  sites + a build opcode. Open world (other modules, natives as candidates).
DECIDED: A (user, 2026-11-28). Families are closed; cross-module extension goes through class methods. (Was: B, because families would span modules and natives.)

## Imports (S16) — next milestone
- Resolve `mod.name` statically at compile time to the other module's slot (no module values/records,
  no GETFIELD needed first). `import x`, `from x import a, b`, `import ./path`, `as`. `.` is already reserved.
- Same `import` syntax must serve `.vl` modules and Rust native modules.

## Rust native modules
- An `.rlib` cannot be loaded directly (rustc-internal, version-locked, not loadable at runtime).
- PREFERRED: compile-in. A Cargo-built valo binary depends on the crate; glue generated by a proc-macro
  (`#[valo::export]`) or a registration builder (precedents: rhai `register_fn`, mlua, PyO3, UniFFI).
  Third-party crates need a thin wrapper crate or bindings generated from rustdoc JSON (unstable).
- Later/maybe: cdylib + C ABI / `abi_stable` + `libloading` (needs `unsafe`, conflicts with the lint).
Needs:
1. Open native registry: `NativeModule { name, fns }`, bound by `module.fn` name at load time (portable `.vlc`).
2. Typed `ParamSpec` (types from Rust signatures) for arity/keyword checks and dispatch.
3. Type mapping: i64/f64/bool/String/Vec ↔ scalars/str/list; `Option<T>` ↔ `T | none`;
   `Result<T, E>` ↔ `T ! error`; `Fn` callbacks via `call_value`; structs ↔ records, enums ↔ unions (M13);
   everything else ↔ new opaque `Value::Foreign(Rc<dyn Any>)` (Lua userdata).
4. Effects: Rust I/O bypasses `Host`, breaking `--dry-run`/`--replay` (S22) → exports are io unless declared pure.
5. Generics are monomorphised (`add::<i64>`, `add::<f64>`) → several natives under one name. Within one
   Rust module the generated glue can pick by tag itself (no VM change); across modules needs Case 2 (B).

## Proposed order (SUPERSEDED by `plan-post-mvp.md` §5)
1. Remove `:` from fn bodies — DONE/in progress 2026-11-28.
2. Imports of `.vl` files (static qualified resolution).
3. Native modules v1 (registry, glue macro, custom binary; scalars, str, list, Option, Result, callbacks, Foreign).
4. Case 2 overloading, backend B (closures and natives as candidates).
5. M12 `match`, then Case 1 (1b) as desugar.
6. M13 records/unions, then native modules v2 (automatic struct/enum mapping).

## Syntax that would coexist (earlier target picture; SUPERSEDED by `syntax.md` S26–S30)
```
import ./lib/disks
from text import lines, trim
import rs.regex as re                    # Rust module (prefix naming open)

def Disk as
    host: str
    used_pct: int

fn sq(x: int) -> int = x * x             # one-liner
fn fact(n: int) -> int                   # block body, no `:`
    if n <= 1: 1
    else: n * fact(n - 1)

fn fib(n: int) -> int                    # Case 1 clauses → match n
    | 1 ~> 1
    | n ~> fib(n - 1) + fib(n - 2)

fn add(a: int, b: int) -> int = a + b    # Case 2 family
overload fn add(a: float, b: float) -> float = a + b

fn area(s: Shape) -> float               # body-less header = family declaration
```
After a fn header: `=` → one-liner; NEWLINE INDENT + `|` → clauses; NEWLINE INDENT + other → block;
no INDENT → declaration; `:` → reserved. Arrows: `->` types, `=>` lambdas, `~>` match arms and clauses.
Open: drop `:` from `if`/`elif`/`else` too (then `if c then a else b` inline, `if c` NEWLINE INDENT block).
