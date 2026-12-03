# valo post-MVP plan: modules, overloads, classes

Continuation of `plan-mvp.md` for implementing agents. Status: APPROVED by the user 2026-11-28, I0–I4, O1–O3, C0–C4 implemented (uncommitted).

- Covers: import modules (I0–I4), function overloads and core match (O1–O3), classes and records (C0–C4).
- Assumes M0–M10 are done. M8b (tuples, dicts, `.key`) is C0 here.
- Concrete syntax is owned by `syntax.md` (Round 7, S26–S30). Background and alternatives: `design-dispatch-imports.md`.
- `plan-mvp.md` M11 (bytecode files) and M14–M16 are unchanged and unscheduled here. M12 splits into O2/O3 plus a rest;
  M13 splits into C1/C2 plus a rest (variants, `validate`, `**dict`).
- Every milestone also follows `plan-mvp.md` §4 (testing) and keeps its D-decisions unless a decision below replaces one.

## 1. Decisions

Marked **U** = user, **D** = my default, PROVISIONAL until confirmed.

### Names and modules
- **U** Private by default; `pub fn`, `pub def`, `pub let` export. No `extern`.
- **U** `::` qualifies (`json::new`). Resolved at compile time; modules are not values (replaces S16 "module = record").
- **U** Short form: if module `json` has a `pub` item also named `json`, bare `json` means `json::json`.
- **D** The short form works for any `pub` item kind: type in type position, constructor or fn in call position,
  `let` as a value. `json::x` always means "export x of the module", so the two never compete.
- **D** Matched against the module's own name (file stem); the alias carries it: `import ./lib/json as j` → `j`, `j::new`.
- **U** No static methods. Constructors and helpers are module functions (`json::new`).
- **D** `import ./a/b` (relative to the importing file), `import name` (embedded std), `as`, `from … import a, b as c`.
  Imports come first in the file. No glob. Imports are not re-exported (`pub let parse = json::parse` re-exports).
- **D** A by-name import that collides with the prelude, an own fn or another import is an error; use `as`.
  Own `let`/`fn` may still shadow the prelude (S5). Names before `::` are a separate namespace: no `let` hides them.
- **D** Built-in type names are reserved as module and type names.
- **D** An imported file may hold only imports, `fn`, `def`, `let`. Cycles are errors. Each file runs once.
- **D** Body-less `pub fn` is allowed only in embedded std headers: it declares a Rust native.

### Overloads and match
- **U** Backend A: closed family in one module, compiler-built dispatcher. Cross-module extension = class methods.
- **U** Match arms use `n: int` for type tests. Core `match` and `|` clauses are in scope.
- **D** A bare name in a pattern always binds. Fieldless variants (later) need `up()`.
- **U** Lowercase everywhere: `ok`, `err`, type `err` (replaces `Ok`, `Err`, `error`).

### Classes
- **U** `self` is implicit: not declared, not counted as an argument, always available in methods.
- **U** `->` calls a method found through the receiver's type. `.` stays data only (field, dict key).
- **U** `def name as T` + method block = a distinct type over T that delegates to T. Without a block = plain alias.
- **D** Methods live only in the type's own block. No inheritance, no mutation, no bound-method values.
- **D** Placeholders and pipes see declared arguments only: `data->get(_)` ≡ `k => data->get(k)` (receiver evaluated
  once); `k |> data->get()` ≡ `data->get(k)`. `_->trim()` is not supported (open Q4).

### Target example (user's sample, normalised: `Value` → `value`)
```
# ./lib/json.vl
pub def value as none | bool | int | float | str | list<value> | dict<str, value>
pub def json as dict<str, value>
    fn str(indent: int = 0) -> str = …
    fn len() -> int = …
    fn get(key: str) -> any = …
    fn prune(drop: (str, any) -> bool) -> json = …
pub fn new(input: str) -> json ! err = …

# main.vl
import ./lib/json
let data: json = json::new(text)?            # type json = json::json; new returns a result, hence `?`
let clean = data->prune((_, v) => int::is(v))    # int::is: Q8
print(clean)                                 # uses json's str()
```
`json(d)` wraps a dict (checked once). `json::new(text)` parses. `data.limits` delegates to the dict and returns a
plain `value`, not a `json`.

---

## 2. Step 1 — Import modules

### I0 Lowercase results — DONE 2026-11-28 (uncommitted)
- Notes: help lines live in `resolve.rs` (`renamed_value`, `unknown_type`); goldens `i0/new_names`, `i0/old_names`. Rust variants stay `Value::Ok`/`Value::Err`.
- Known trap: `let err = …` (or `ok`) hides the constructor in that scope; a later `err("x")` is R0202. Same for any `let` named like a built-in.
- The planned builtin `error(...)` record constructor (S10) would now collide with the `err(...)` result constructor; decide with records (C1).

Rename `Ok`/`Err`/`error` → `ok`/`err`/`err` in `NATIVES`, `SCALAR_TYPES`, `lower_type`, Display, messages, docs,
grammar and goldens (12 `.vl` files). Old names give E0201/E0402 with a help line. Mechanical, separate commit.

### I1 Multi-file positions (no language change) — DONE 2026-11-28 (uncommitted)
- Notes: `SourceMap` is now the multi-file map (`SourceFile`, `main()`, `add`, `file_at`, `file_index`); no separate `Sources` type.
  `FileDesc` has no `len` (a file ends where the next begins). `lex_file` lexes with plain offsets and shifts the spans.
  For I3: `parse_file(file, first_id)`, `codegen::compile(.., file, ..)`, `LinePos { file, line }` in the debug hook,
  DAP breakpoints and sources per file, LSP `Converter::diagnostic` returns the document URI.
  File names must be unique in a program (ariadne uses them as ids). A `Proto` is in the file of its `def_span`.
- Guard: `positions_do_not_depend_on_the_other_files` runs every golden with a stderr as file 0 and as file 1.
Today `Span`/`SrcSpan` are byte offsets into one file; `Program` has one `source_name` + `line_starts`.
- `span.rs`: `Sources { files }`; each file has a `base` offset, with a 1-byte gap (Go `FileSet`). Spans stay 8 bytes.
- `lexer.rs`: lex with a base. `parser.rs`: start `NodeId`s at a given number, so one `Resolved` serves all files.
- `chunk.rs`: `Program.files: Vec<FileDesc { name, base, len, line_starts }>`; `line_col` also returns the file.
- `diagnostic.rs` (`render`, `render_runtime`, `clamp`, `access_base`), `debug.rs` `LineTable`, `disasm.rs`,
  `main.rs`, DAP `program.rs`/`session.rs`, LSP `server.rs`: look the file up from the offset.
- Exit: every golden and snapshot byte-identical.

### I2 `::` paths — DONE 2026-11-28 (uncommitted)
- Notes: `NativeDef.name` holds the whole path (`"int::parse"`, `NativeDef::path()` splits it); no separate `module` field, so messages,
  traces and `<native int::parse/1>` need no extra code. `resolve.rs`: `Namespace`, `builtin_namespaces`, `Resolver::path`/`namespace`
  (I3 adds modules to `namespaces`). Paths have exactly two parts (E0101). `pub` is parsed and stored (`FnDef.public`, `Binding.public`),
  not used yet; `pub def` is E0009. New code E0507 (unknown module or type before `::`), next to E0503.
- `any` and `none` are not namespaces. A path in a type is always an error until C1.
- `token.rs`/`lexer.rs`: `ColonColon`, `pub`. `parser.rs`: `ExprKind::Path`, paths in `TypeExpr`.
- `resolve.rs`: namespace table (modules + built-in type names), separate from values.
- `builtins.rs`: `NativeDef.module`. Move only plain functions: `parse_int` → `int::parse`, `parse_float` →
  `float::parse`, `read_file`/`write_file` → `fs::read`/`fs::write`, `read_line` → `io::read_line` (`fs`, `io` need
  `import`; usable from I3, so the move lands with I3). Text/list helpers stay flat until C3.
- Cost to note: a future slice `xs[a::b]` would lex as a path.

### I3 `.vl` imports — DONE 2026-11-28 (uncommitted)
- Notes: `modules::load` → `Vec<Module>` in dependency order, main last (`Module { file, name, program, targets }`, desugared);
  `resolve(&[Module])`, `codegen::compile(&[Module], ..)`, `compile_modules`, `compile_program(sm, main_key, loader, opts)`.
  `Loader { resolve, load }`: `DiskLoader`, `NoLoader`, LSP `EditorLoader`. Embedded std is NOT behind the trait: `fs`/`io` are
  `Target::Native` (namespaces of `NATIVES` that are not built-in types, `native_modules`). I4 adds embedded `.vl` there.
- `Resolver`: `exports` per module, `imported` (by-name + short form; looked up after own lets/fns, before the prelude), `exports_of`.
  The short form counts as a by-name import for E0504, except that `import json` + `from json import json` (same item) is fine.
  Two `pub` definitions of one name: the last `let`, else the `fn`. Own `let` may shadow an imported name.
- Module fns and globals are named `json::new` (`Module::qualified`: `GlobalInfo.name`, `Proto.name`); `Sig.name` stays bare and
  call errors use the callee as written. Two modules with one stem print alike; their globals share a name in the debugger view.
- A bare module name in a type is E0402 until C1 (short form for types: `unknown_type`). `import` after an item, or in a block: E0101.
- `import` path segments are identifiers or keywords (no `-`); a file called like a keyword needs `as`.
- Fixed on the way: `do_return` left the stack too short after a tail call into a smaller frame (golden `m5/small_tail_callee`).
- New `compiler/src/modules.rs`: `trait Loader { resolve, load }` (disk / embedded / LSP buffers), dependency order,
  cycle check, canonical path = identity. New `compile_program(loader, entry, opts)`; `compile_source` wraps it.
- `resolve.rs`: run modules in dependency order over shared globals/locals; export table per module; short-form rule
  in `name`, `call` and `check_type`; privacy; collisions. `sig_of` already carries signatures through `let`.
- `codegen.rs`: `compile` per module. `Program.inits: Vec<Rc<Proto>>` (named `<module json>`) before `main`.
- `vm.rs` `run`: execute each init as the **only frame**. `TRY` treats `frames.len() == 1` as "unhandled"; calling
  inits from `<main>` would make a failing top-level `?` return silently.
- Qualified calls stay `GETGLOBAL` + `CALL`: no run-time cost. Traces print `json::new`.
- LSP: publish errors to the file they belong to; re-check open files when one changes.

### I4 Headers and editor types — DONE 2026-11-28 (uncommitted)
- Notes: `compiler/src/headers.rs` embeds `std/{prelude,int,float,bool,str,list,fs,io}.vl`, parsed once per process by
  `parser::parse_header` (body-less `pub fn`; elsewhere still E0101). Headers are NOT modules: not in the `SourceMap`, spans index
  the header's own text. Std modules with valo code (C4 `json`) and `def` in headers (C3) still need a route through `modules.rs`.
- `Sig` is public: `type_params`, `params: Vec<SigParam { name, has_default, span, ann }>`, `ret: Option<Span>`, `native`;
  `Sig::label` prints it from source. `Resolved` gained `sigs`, `known`, `sig(res)`, `scopes`; `DefInfo`/`GlobalInfo` gained `ann`.
- E0401 for arguments is in `resolve.rs` (`check_args`), also through `_` partials (`Resolver::literals`) and known `let g = f`;
  `literal_value`/`literal_mismatch` stay in codegen.rs. E0401 for `let` and defaults is still reported by codegen, one stage later.
- Natives appended: `int::is float::is bool::is str::is list::is` (global slots shift by 5). `dict::is`/`tuple::is` come with C0;
  no `err::is` (`is_err` exists, type `err` is unchecked).
- LSP: `analysis.rs`, `check_program`, `resolve_all`. No go-to-definition for built-ins (no file). Hover on a keyword argument: no.
- `compiler/src/std/*.vl` embedded with `include_str!`; prelude, `int`, `float`, `fs`, `io`. Test: each body-less fn
  matches a native's name, parameters and defaults (`range` exempt, Q26).
- `Sig` gains parameter and return types. LSP: hover, signature help, go-to-definition.
- E0401 also checks literal arguments (reuse `check_literal` / `find_mismatch`).

**Errors:** E0501 module not found · E0502 import cycle · E0503 name missing or private (did-you-mean / "add `pub`") ·
E0504 import collision · E0505 module used as a value · E0506 statement not allowed in an imported file · E0507 unknown module or type before `::`.
**Goldens** `i3/`: qualified, short form (type / fn / let), alias, `from … as`, diamond runs once, cycle, private,
collision, top-level `?` failing inside a module, error trace across two files, `let str = 5` with `int::parse`.

---

## 3. Step 2 — Overloads and match

### O1 `overload fn` — DONE 2026-11-28 (uncommitted)
- Notes: candidates have NO global slots: the dispatcher captures them as upvalues (`$add`, hidden in the debugger); one slot per family.
  `Proto.overloads: Vec<Rc<str>>` (candidate labels for R0209) replaces the planned `dispatcher` flag: non-empty = dispatcher.
- `compiler/src/overload.rs`: `Kinds` (set of value kinds per outer type), `relation`, `dispatch_order`. All function types are one kind,
  but the run-time test (`Type::outer`) still checks arity. Crossing members are E0602 even if a third member covers the overlap.
- `overload` is a reserved word. First member must be ABOVE its overloads (E0603). `pub` with `overload` is E0101.
- `Resolved.families` (by first member's node), `Sig.overloads` (member sigs); the family `Sig` has the union of the members' types, so
  E0401 fires only if a literal fits no member. New natives kinds (dict, tuple, records) must extend `Kinds`.
- `NOMATCH` ignores C for now; O2 uses C = 1 for R0210. R0209 is located at the first member's name (dispatcher frame), then the call.
- LSP: hover/signature help/definition list all members. DAP: the dispatcher has no line starts.
```
pub fn add(a: int, b: int) -> int = a + b
overload fn add(a: float, b: float) -> float = a + b
```
- Rules: top level, same module, same parameter names and same defaulted parameters; `pub` comes from the first
  member; dispatch on required parameters by outer type only; no return-type overloads.
- Most specific wins (concrete < union < `any`/type variable). The family is closed, so equal or crossing members
  are a **compile error**, never a run-time ambiguity.
- `resolve.rs`: candidates get hidden slots; one `Sig` for the family. `codegen.rs`: dispatcher proto = `ISTYPE`
  chain, then `TAILCALL`. Omitted defaults pass through as `Missing`, so the candidate's own prologue fills them.
- `vm`: `ISTYPE A Bx` = skip next if R[A] matches `checks[Bx]` (reuse `find_mismatch`; element types lowered to `any`
  for dispatch). `NOMATCH A B C` raises R0209/R0210 over R[A..A+B]. Opcodes 41, 42.
- `Proto.dispatcher` flag: do not count its tail call, or every overloaded call prints "1 tail call elided".
- Family declarations (body-less header) from the notes are dropped: a closed family does not need them.

### O2 Core `match` (subset of M12) — DONE 2026-11-28 (uncommitted)
- Notes: `ExprKind::Match(Match { subjects, arms: Vec<Arm { patterns, guard, body }> })`; `Parser::arms(count)` / `arm` parse N
  comma-separated patterns and report E0605, so O3 can reuse them (with `|` before each arm). `match` itself takes one subject.
- `FuncState::match_expr` handles N subjects; a subject that is a plain local is matched in its own register.
  `NOMATCH A B 1` is R0210 ("no arm matches …"); O3 may want "no clause of f …".
- Pattern names: `resolved.lets[pattern.id]`. `pattern.rs`: `covered_by` (E0604, one to one), `always_taken`, `is_irrefutable`.
- `n: T` tests the full type (`list<int>` checks elements), unlike overload dispatch. Type variables and `err` accept everything.
- `match` needs its own lines: not possible inside brackets (E0101). Or-patterns, list and dict patterns are E0009.
- A new literal kind must extend `literal_test` (codegen) and `literal_value`.
- Patterns: literals, `none`, `_`, name, `n: type`, `_: type`, `ok(p)`, `err(p)`, nested; `if` guards.
  After `:` a `|` belongs to the type. AST takes N scrutinees, so clauses need no tuple.
- Literal patterns emit `ISTYPE` **before** `EQ`: `values_equal` raises R0201 on different types.
- `UNPACK A B C` (opcode 43): if R[B] is ok/err, R[A] = payload, skip next. Arm bodies keep tail position.
- `err(e)` binds the payload; re-wrapping it starts a new trail. Use `?` to propagate unchanged.
- Later (rest of M12): list/record/variant patterns, or-patterns, exhaustiveness.

### O3 Clauses — DONE 2026-11-28 (uncommitted)
- Notes: built in the parser (`Parser::clauses`, `ArmShape`), not in desugar: the body is a `Match { clauses: true }` over the required
  parameters as `Name`s. `NOMATCH … 2` = "no clause of f accepts (…)" (R0210, located at the parameters). A required parameter
  called `_` is E0101 in such a fn. Every body line starts with `|`; mixing clauses and block lines is E0101.
Header + indented `| pat, pat ~> expr`, desugared to `match` over the required parameters. Overload members may use clauses.

**Errors:** E0601 parameter lists differ · E0602 ambiguous or duplicate members · E0603 `overload` without a first
member, or not top level · E0604 unreachable arm · E0605 wrong number of patterns · R0209 no overload matches (lists
candidates) · R0210 no arm matches.
**Goldens** `o1/`–`o3/`: int/float, union and `any` fallback, partial `add(1, _)`, keyword default, pipe, trace shape,
10^6 tail calls through a dispatcher and through clauses, literal arm against another type, guards, nested `ok(n: int)`.

---

## 4. Step 3 — Classes and records

### C0 = M8b (dicts, tuples, `.key`), as written in plan-mvp.md — DONE 2026-11-28 (uncommitted)
Including its M10 follow-up (`dict<…>`, `tuple<…>`, `(A, B)` annotations). Goldens `m8b/`.
- Notes: `Value::Tuple(Rc<[Value]>)`, `Value::Dict(Rc<Dict>)`, `Dict = IndexMap<Key, Value>`; `Key` is a checked newtype over `Value`
  (`Key::new`, `vm::dict_key` → R0206), so keys are values without conversion. `indexmap` 2.14.2.
- `GETFIELD A Bx` (in place, 16-bit name) instead of `A B C`: `<main>` of a script easily has more than 256 constants.
  `vm::field` is the single dispatch point for C1. The instruction's span has no outer parentheses (it is the path in R0401).
- `find_mismatch` fills `Vec<Step>` (`Index`, `Entry(&Key)`, `Key`). `Type::Tuple(vec![])` = `tuple` of any length: headers only
  (bare `tuple` is E0403 in programs). Single tuple parameter: `tuple<A, B> -> C`, since `(A, B) -> C` has two.
- `Kinds`: all tuples are one kind (so two tuple members of one family are E0602), but `Type::outer` checks the length.
- `RuntimeError.label` overrides `ErrorKind::label`; `Access { index: Option, problem }`; `access_base` lexes the source.
  `suggest` moved to `valo_vm::suggest`.
- Codegen: `FuncState::sequence` for list/tuple/dict literals (dict: at most 127 entries, E0301; help: `dict([…] + […])`).
- AST: `Comprehension.key` (dict comprehension), `Field.name` may be a keyword (`d.match`).
- Natives appended: `dict keys values dict::is tuple::is` (slots shift by 5). Extended: `len get contains` (`in` on a dict = key).
  `get(xs, i)` takes `int | str | bool | tuple`, so `get([1], "0")` is R0206 at run time now, not E0401.
- Not done (agent defaults): `for (k, v) in …`, tuple/list/dict patterns (E0009), tuple `<`/`+`, dict merge, sets, `items(d)`.
  `map`/`for` over a dict is R0206 with a hint at `keys(d)` (`d->keys()` since C3).

### C1 `def`: aliases and records (part of M13) — DONE 2026-11-28 (uncommitted)
- Notes: `compiler/src/types.rs` (`Types::lower` replaces `lower_type`; literals, E0701). Every annotation names a `def` by position:
  `Resolved::type_names: HashMap<Span, TypeId>`; headers use `Types::BUILTIN` (their spans collide). C2 can extend `types.rs`.
- `chunk`: `TypeId`, `TypeDesc { name, body: Alias(Type) | Record(Rc<RecordType>) }`, `Type::Named(id, name)`, `Type::alias`,
  `Type::outer(types)`. `Obj { ty: Rc<RecordType>, fields }`; C2 adds the methods (and the wrapped base) to the type.
- Resolver order per module: `declare_globals` (slots, types, constructors) → imports → `define_types` (aliases, signatures) →
  `declare_families` → items. Types: `own_types`, `imported_types`, `Namespace.types`, `Exports.types`.
- A constructor is a `GlobalSlot::Fn` with `Sig.record`; `plan_record` (E0704, E0425) instead of `plan_call`. It is not a value
  (E0704): nothing could pass its arguments by name. Its frame is in traces and can be stepped into.
- `CallPlan.spread`, `Slot::Spread`; `**` must come first; `**` elsewhere is E0009. A copy checks all fields again.
- `Kinds` is a set of `Kind::{Builtin, Record(TypeId)}`: overloads tell records apart.
- `find_mismatch(v, ty, types, path)`; for a union with one member that fits from the outside it reports the inner path.
- E0701: only direct or union membership counts; list, dict, tuple, result, function types and records guard.
- Type names in messages are `shape::rect` (short form: `json`); values print the bare name `rect(w=…)`.
- E0009 until later: `def f<T>` (generic types), `|` variants, `fn` lines and a block below an alias (C2).
- `Program.types: Vec<TypeDesc>` + `Type::Named(TypeId)`. Needed because `chunk::Type` is an inline tree, so a
  recursive alias (`value`) would be infinite. The VM keeps the table; `find_mismatch` takes it as a parameter.
- Recursion must pass through list, dict, tuple, record or class; `def a as a | int` is an error.
- `Value::Obj(Rc<Obj { ty, data }>)`, data = fields or one wrapped base value.
- Records: `disk(host="nas")`, keyword-only (S17). `plan_call` must accept required keyword-only parameters (the M4
  rule "required params cannot be passed by name" stays for fns). Generated constructor: checks, then `NEWOBJ`.
- `disk(**d, used=95)`: same-type spread, compiled to field reads. `**dict` and `validate` stay in M13.
- Checks on records and classes compare the type id (constant time); deep checks happen once, at construction.
- Fields through `GETFIELD`. Display `disk(host="nas")`. `==` is structural and not overridable.

### C2 Methods, implicit `self`, `->` — DONE 2026-11-29 (uncommitted)
- Notes: `self` is `Keyword::SelfValue`; the parser adds a hidden first `Param` (`ast::SELF`, annotated with the def's own name) to
  each method, so registers, captures and known types need no special case. `FnDef::is_method`, `Sig::of_method` (without `self`),
  `Proto.is_method` (counts). `DefBody::Class(Param)`: constructor with one positional parameter `value`, usable as a value.
- Methods are global slots `disk->full` (hidden in the debugger); `RecordType.methods: (name, slot)`, `RecordType.wraps`,
  `TypeBody::Class { ty, base }`, `TypeBody::own()`, `Obj::base`, `Value::unwrapped`. `Sig.makes` = constructor of any type
  (`Sig.record` only for records), `Sig.ret_ann`.
- Known types: `Resolver::expr` → `infer` → `expr_types` (+ `local_types`, `global_types`, `fields`); helpers in `types.rs` (`head`, `member`,
  `unwrapped`, `binary_type`, `index_type`). Also fields, indices, equal `if`/`match` branches, `ok(n)`. Not: lambda parameters, unions.
- `Resolved.methods` lists only methods found on the type itself; a delegated one is emitted as `METHOD` (with the plan, so keywords work).
- E0404 = disjoint `Kinds`; literals stay E0401; for natives a class counts as what it wraps. `**d` too. Not for calls of `ExprKind::Builtin`.
- E0703 also for builtin types (`"a".trim`, `s->trim()`): C3 must give them methods in `Resolver::method_of`.
- All natives unwrap their list/dict/str arguments, text ones too. `append`, `map`, … return plain values.
- E0701 now covers classes (their base counts like an alias).
- Opcode 45 `METHOD`. LSP: `Word` of a method call is `->name`. A record may have only methods (`empty()`).
- E0404/E0703 turned some run-time goldens into compile errors; those use an `any` value now.
- `fn` lines in a `def` block. `self` becomes a keyword, valid only in methods and lambdas inside them.
- Hidden first register holds `self`; `Sig`, messages, `_` and pipes exclude it (`Proto.is_method` fixes the counts).
- `x->m(…)`: postfix, call parentheses required.
- **Known receiver type:** direct `GETGLOBAL` + `CALL`; keywords allowed; unknown method is E0703. Types come from
  annotations, literals, constructors, `self`, declared returns, `?` and `n: T` arms (new `compiler/src/types.rs`:
  forward only, `unknown` by default, no inference). Also drives E0404: an argument that can never match.
- **Unknown:** `METHOD A Bx` (Lua `SELF`): R[A] = method `K[Bx]` for the type of R[A+1]; then normal `CALL`/`TAILCALL`.
  Keyword arguments are E0422 here.
- Delegation: method missing on the class → look in the base type and replace R[A+1] with the wrapped value. Also
  applies to index, `.key`, `in`, `len`, `get` and list/dict natives. Arithmetic and ordering do **not** delegate.

### C3 Built-in types as classes, hooks — DONE 2026-11-29 (uncommitted)
- Notes: a method of a built-in type is a native named `str->trim` (`NativeDef::method`, `native_method`, `native_methods`), with `self` as first
  parameter (`NativeDef::hidden`; `arity`, `required` do not count it). Flat natives were renamed in place, so old slots did not move;
  9 were appended. `in` calls the native `list->contains`, which takes every collection.
- Headers: `pub def str` / `pub def list<T>` + indented `fn` lines, no `as` (`Parser::builtin_type`, only with `header`; `parse_header` returns
  `Vec<Item>`). Type variables of the header are not bound to the receiver: `xs->reverse()` is `list<T>`, so its elements are unknown.
- `types::builtin_name`, `Resolver::method_of`; the VM's `method` returns `Method::{Global, Native}`. `->len ->get ->contains` exist on all collections.
- `Value::show(out, hook)` is the one formatter; `Display` = `show` without a hook. `Vm::hook` (a `def`'s method callable without arguments),
  `Vm::display`, `Vm::operator`. Hooks also apply inside lists, records, …; `str`/`len` with required parameters are no hooks.
- Operators: `operator_name` (parser) is the list; methods are called `+`, … in `RecordType.methods` (`method_names` leaves them out of help).
  `symbol(op)` is the name at run time. Known result types via `infer`; operands are checked by the method's prologue (R0204), not at compile time.
  `a > b` is `b < a`, so it is looked up on `b`. Result of `<`/`<=`: bool (R0206). No unary `-`.
- `int(x)`, `float(x)` unwrap classes now: otherwise an operator of `def meters as int` could not reach the number. A class over `str` has no way
  to read the wrapped str as it is (`"{self}"` calls the hook again, R0301); same gap for `bool`. Open.
- **U** (2026-11-29) flat `keys`, `values` are removed too. Kept flat (in neither list of the plan): `flat_map dict`.
- Std headers may write `pub def str` + methods. `s->trim()`, `xs->append(x)`, `d->keys()`…; flat `trim`, `split`,
  `lines`, `join`, `append`, `reverse`, `contains`, `str_len` are removed (about 20 `.vl` files change). Values stay
  unboxed. `map filter reduce each range len str get print` and the result helpers stay in the prelude.
- Hooks: `str(x)`, `print`, interpolation → method `str`; `len(x)` → `len`. `Display` cannot call valo code, so add
  `Vm::display`, used by print, `str`, `CONCAT`, `ECHO`; error previews and the debugger keep raw `Display`.
- Operators: `fn +(other: vec) -> vec`, also `- * / // % ** < <=`. Looked up only where `arith`/`less` fail today, so
  built-ins cost nothing. Left operand only; `2 * v` is an error with help "write `v * 2`".
- v1 uses `call_value` (200 nested levels, `MAX_REENTRY`); real frames later.

### C4 std `json` (exit demo) — DONE 2026-11-29 (uncommitted)
- Notes: `compiler/src/std/json.vl` is both: what has no body (`FnDef::native`) is a header (`parse`, `encode`), the rest a module of
  the program. `headers::MODULES`/`module_text`, `Walk::std_module` (key `<std>/json`), `Module.std`, `SourceFile.std`, `FileDesc.std`.
  Natives of the module's namespace are names inside it (`Resolver::module`) and exports of it. `parse_std` replaces `parse_header`.
  Native signatures use built-in types only (`Types::BUILTIN`): `parse -> any ! err`, not `value`.
- `Loader::std_name`: `<std>/json.vl`; the LSP uses `valo-std:/json.vl` (a URI) and gives no definition there. `LineTable` has no line
  starts in std files, so the debugger passes over them.
- `vm/src/json.rs`: serde `Visitor`, no `serde_json::Value` (its map loses the order; `preserve_order` would reach the editor tools).
  `float_roundtrip`. Duplicate key: last wins. Integer beyond i64: float. Depth 127 (serde_json's limit).
- **U** (2026-11-29) `prune` also goes into nested objects and lists.
- **Agent defaults:** `new` on a non-object is an `err`; compact text without spaces;
  records are not encodable; `json->get`/`->len` as in the sample.
- The origin of an err from `json::new` is in `<std>/json.vl`; the trail names the program's lines.
The section 1 example as an embedded module; parse/encode natives via `serde_json` (listed in README).

**Errors:** E0404 argument type can never match · E0701 unguarded recursive type · E0702 `self` declared or used
outside a method · E0703 unknown method or field on a known type · E0704 constructor arguments · R0211 no such method.
**Goldens** `c1/`–`c4/`: recursive `value`, record copy-update, distinct `json` vs `dict` in `match`, delegation,
overriding `len`/`get`, partial and pipe on methods, tail call through `->`, operators, `print` of nested objects, C4 end to end.

---

## 5. Order and size

`I0 → I1 → I2 → I3 → I4 → O1 → O2 → O3 → C0 → C1 → C2 → C3 → C4`, one branch per step, small commits as in M9/M10.
C0 needs nothing above it and may move earlier. I1 and C2 are the largest; I1 ships alone so regressions show.

## 6. Open questions (defaults apply)

| Q | Question | Default |
|---|---|---|
| 1 | Method and field privacy in a `pub def` | all public |
| 2 | `pub` on a type-leaking signature (private type in `pub fn`) | allowed |
| 3 | `value`'s nested objects as `json` | plain `value`; wrap with `json(x)` |
| 4 | `_->trim()` as a partial over the receiver | no; use `s => s->trim()` |
| 5 | Overloaded methods inside a class | no |
| 6 | Right-operand operators | no |
| 7 | Rust third-party modules | after C4, unchanged from the design notes |
| 8 | Type test in a plain expression (outside `match`) | `int::is(x) -> bool` in each built-in type module, I4 |

## 7. Verification (every milestone)

- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`.
- Goldens are written by hand first; multi-file cases use the existing `<name>.files/` fixtures.
- `compiler/tests/codes.rs` requires a golden per new code.
- DAP and LSP smoke tests for I1, I3, I4 and C2.
- Docs chapters, `docs/lang/` and the VS Code grammar are updated with the feature.
