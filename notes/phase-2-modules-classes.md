# Phase 2 — Modules, overloads and match, classes

Status: **done** (2026-11-28 … 11-29; commit `f87f4f3`). Source: `plan-stage-2.md` (was `plan-post-mvp.md`). Syntax: `decisions.md` S26–S30. Background/alternatives: `considerations/functions-modules.md`.
Takes core `match` from M12 (rest → 8.2) and records from M13 (rest: variants, `validate`, `**dict` → 8.3). Order was `I0→I4 → O1→O3 → C0→C4`.
Marks: **U** user, **D** agent default (approved with the plan).

## Decisions
Names and modules:
- **U** private by default; `pub fn/def/let` export; no `extern`, no `_name` rule.
- **U** `::` qualifies, resolved at compile time; modules are not values (replaces S16 "module = record").
- **U** short form: `pub` item named like its module → bare `json` = `json::json`. **D** works for any item kind (type/ctor/fn/let); matches the file stem; the alias carries it (`import ./lib/json as j` → `j`, `j::new`).
- **U** no static methods: constructors/helpers are module fns (`json::new`).
- **D** `import ./a/b` (relative), `import name` (std or library, 6.1), `as`, `from … import a, b as c`; imports first; no glob; no re-export (re-export by `pub let x = m::x`).
- **D** by-name import colliding with prelude/own fn/other import = error (use `as`); own `let`/`fn` may shadow prelude. Names before `::` are a separate namespace (no `let` hides them). Built-in type names reserved as module/type names.
- **D** imported file holds only imports, `fn`, `def`, `let`; cycles are errors; each file runs once. Body-less `pub fn` only in embedded std headers (declares a native).
Overloads/match:
- **U** backend A: closed family in one module, compiler-built dispatcher; cross-module extension = class methods (rejected backend B: runtime multimethod table).
- **U** type test in arms `n: int`; core `match` and `|` clauses in scope. **D** bare name in a pattern always binds; fieldless variants (later) need `up()`.
- **U** lowercase everywhere: `ok`, `err`, type `err` (replaces `Ok`, `Err`, `error`).
Classes:
- **U** `self` implicit (not declared, not counted). **U** `->` calls a method via the receiver's type; `.` stays data only.
- **U** `def name as T` + method block = distinct type over T that delegates to T; without block = alias.
- **D** methods only in the type's own block; no inheritance, no mutation, no bound-method values.
- **D** `_`/pipes see declared args only: `data->get(_)` ≡ `k => data->get(k)` (receiver once); `k |> data->get()` ≡ `data->get(k)`; `_->trim()` unsupported.

Open questions (defaults apply): Q1 method/field privacy in `pub def` → all public · Q2 private type in `pub fn` signature → allowed · Q3 nested objects of `value` as `json` → plain `value`, wrap with `json(x)` · Q4 `_->trim()` → no, `s => s->trim()` · Q5 overloaded methods → no · Q6 right-operand operators → no · Q7 Rust third-party modules → after C4 (`considerations/functions-modules.md`, 8.9) · Q8 type test outside `match` → `int::is(x) -> bool` (2.1).

## 2.1 modules (I0–I4) — done
Goldens: `results/lowercase-names`, `modules/paths`, `modules/imports`, `modules/std-headers`.
- **I0** rename `Ok/Err/error` → `ok/err/err` (natives, types, display, messages, goldens); old names E0201/E0402 + help. Trap: `let err = …` hides the constructor (later `err(x)` R0202). Planned builtin `error(...)` record dropped (collides).
- **I1** multi-file positions, no language change: `SourceMap` multi-file (`SourceFile{base}`, 1-byte gaps, Go FileSet), `lex_file` shifts spans, `parse_file(file, first_id)`, `LinePos{file, line}`, DAP/LSP per file. File names unique per program. Guard test: every golden with stderr same as file 0 and file 1. Exit: every golden/snapshot byte-identical.
- **I2** `::` paths: `NativeDef.name` holds the path (`int::parse`); `Namespace` table; paths exactly two parts (E0101); `pub` parsed. Moves: `parse_int → int::parse`, `parse_float → float::parse`, `read_file/write_file → fs::read/fs::write`, `read_line → io::read_line` (`fs`, `io` need `import`). `any`/`none` not namespaces. Cost: slice `xs[a::b]` would lex as a path (slices use `:` only, 5.2).
- **I3** `.vl` imports: `modules::load` → modules in dependency order (main last); `Loader{resolve, load}` (`DiskLoader`, `NoLoader`, LSP `EditorLoader`); std natives `fs`/`io` are `Target::Native`. Exports per module, `imported` looked up after own lets/fns, before prelude. Two `pub` defs of one name: last `let`, else the `fn`. Module globals named `json::new`; `Program.inits` (`<module m>`) each run as the **only frame** (so a failing top-level `?` in a module is unhandled). Qualified calls = GETGLOBAL+CALL (no cost). `import` after an item or in a block: E0101; path segments are identifiers/keywords. Fixed: `do_return` stack after tail call into smaller frame (`recursion/tail-calls/small_tail_callee`).
- **I4** headers: `compiler/src/headers.rs` embeds `std/{prelude,int,float,bool,str,list,fs,io}.vl` (body-less `pub fn` = native); headers are not modules (own spans). `Sig` public with param/return types (LSP hover, signature help, definition). E0401 for literal arguments (also through `_` partials). Natives `int::is float::is bool::is str::is list::is` (`dict::is tuple::is` in 2.3; no `err::is`). Test: each header fn matches its native (`range` exempt).
- Errors: E0501 module not found · E0502 cycle · E0503 missing or private (did-you-mean / "add `pub`") · E0504 collision · E0505 module used as value · E0506 statement in imported file · E0507 unknown module/type before `::`.

## 2.2 overloads-match (O1–O3) — done
Goldens: `functions/overloads`, `match/expressions`, `match/clauses`.
- **O1** `overload fn add(a: float, b: float) -> float` adds to the family of the first `fn add` (must be above, top level, same module; same param names and defaulted params; `pub` from first member; `pub overload` E0101). Dispatch on **required** params by **outer** type only; most specific wins (concrete < union < `any`/type var); equal or crossing members = compile error E0602 (even if a third covers the overlap); no return-type overloads. Candidates have no global slots (dispatcher captures them as upvalues `$add`); `Proto.overloads` non-empty = dispatcher (its tail call not counted as elided). ISTYPE chain + TAILCALL; omitted defaults pass as Missing. `Kinds` = set of value kinds per outer type (all fns one kind, but `Type::outer` checks arity; new value kinds must extend `Kinds`). R0209 at the first member's name. Body-less family declarations dropped.
- **O2** core `match` (one subject; AST takes N for clauses): patterns literal, `none`, `_`, name, `n: T` (full type, `list<int>` checks elements; type vars/`err` accept all), `_: T`, `ok(p)`, `err(p)`, nested, `if` guards. After `:` a `|` belongs to the type. Literal patterns emit ISTYPE before EQ. UNPACK (43). Arm bodies keep tail position. `err(e)` binds payload; re-wrapping starts a new trail (use `?` to propagate). `match` needs own lines (not inside brackets, E0101). Or-, list-, dict-patterns E0009. New literal kind → extend `literal_test`/`literal_value`. R0210 no arm.
- **O3** clauses: fn header + indented `| pat, pat ~> expr`, parsed (`Parser::clauses`) into `Match{clauses: true}` over required params; every body line starts with `|` (mixing E0101); required param `_` E0101; R0210 "no clause of f accepts (…)". Overload members may use clauses.
- Errors: E0601 param lists differ · E0602 ambiguous/duplicate members · E0603 `overload` without first member / not top level · E0604 unreachable arm · E0605 wrong number of patterns · R0209 no overload (lists candidates) · R0210 no arm/clause.

## 2.3 tuples-dicts (C0 = M8b) — done
Goldens: `collections/tuples-dicts`.
- Tuple `(a, b)`, `(a,)`; dict `{k: v}`, `{}`; dict comprehension; `d.key` (identifier keys, also keywords `d.match`); index on dict/tuple; `x in d` tests a key. **Q24** insertion order (`indexmap`), keys str/int/bool/tuple (`Key` checked newtype; else R0206); `1` and `true` different keys.
- GETFIELD `A Bx` (16-bit name: `<main>` easily has > 256 consts); `vm::field` single dispatch point (records in 2.4). `find_mismatch` path `Vec<Step>`; `Type::Tuple(vec![])` = any-length tuple (headers only). Single tuple param type: `tuple<A, B> -> C`. Dict literal ≤ 127 entries (E0301, help `dict([…] + […])`).
- Natives `dict keys values dict::is tuple::is`; `len get contains` extended; `get(xs, i)` takes `int | str | bool | tuple`.
- Not done (defaults): `for (k, v) in`, tuple/list/dict patterns (E0009), tuple `<`/`+`, dict merge, sets, `items(d)`; `map`/`for` over a dict → R0206 with hint `d->keys()`.

## 2.4 records-classes (C1–C3) — done
Goldens: `types/records`, `types/classes`, `types/builtin-methods`, `types/operators`, `types/special-methods` (str/len hooks).
- **C1** `def`: aliases and records (part of M13). `compiler/src/types.rs` (`Types::lower`); `Program.types: Vec<TypeDesc>` + `Type::Named(TypeId)` (needed for recursive aliases like `value`); recursion must pass through list/dict/tuple/record/class (`def a as a | int` → E0701). Records keyword-only construction (S17; required keyword-only params allowed for records only), generated constructor (checks, NEWOBJ); constructor is not a value (E0704). `disk(**d, used=95)`: same-type spread first, compiled to field reads, all fields rechecked. Record/class checks compare type id (deep check once at construction). Display `disk(host='nas')`; `==` structural, not overridable. Type names in messages `shape::rect`. Resolver order per module: declare globals → imports → define types → families → items. E0009 until later: generic `def` (7.2), `|` variants (8.3).
- **C2** methods: `fn` lines in `def` block; hidden first param `self` (annotated with the def); `x->m(…)` postfix, parens required. **Known receiver type** (types from annotations, literals, constructors, `self`, declared returns, `?`, `n: T` arms; forward only, no inference; not lambda params/unions): direct GETGLOBAL+CALL, keywords allowed, unknown method E0703, E0404 for args that can never match. **Unknown**: METHOD A Bx then CALL (keywords E0422). Delegation: missing method → base type, receiver replaced by wrapped value; also index, `.key`, `in`, `len`, `get`, list/dict natives; arithmetic/ordering do not delegate. Class constructor = one positional `value`, usable as a value. Natives unwrap classes. E0404/E0703 turned some runtime goldens into compile errors (those use `any` now).
- **C3** built-in types as classes: methods are natives named `str->trim` (hidden `self`); flat `trim split lines join append reverse contains str_len keys values` removed (**U** 2026-11-29: `keys`/`values` too); kept flat: `map filter reduce each range len str get print flat_map dict` + result helpers. Hooks: `str` (print, `str(x)`, interpolation, nested) and `len` via `Vm::display`/`Vm::hook` (`Value::show(out, hook)` = one formatter; error previews/debugger keep raw display). Operators as methods `fn + - * / // % ** < <=` (left operand only; `a > b` = `b < a`; `<` must return bool; `2 * v` error with help "write `v * 2`"); looked up only where built-in arith fails. `int(x)`/`float(x)` unwrap classes. v1 hooks via `call_value` (200 levels). Open gap: a class over `str`/`bool` cannot read its wrapped value without calling the hook again (R0301).
- Errors: E0404 argument type can never match · E0701 unguarded recursive type · E0702 `self` declared/outside method · E0703 unknown method/field on known type · E0704 constructor arguments · R0211 no such method.

## 2.5 std-json (C4) — done
Goldens: `std/json` (base part).
- `compiler/src/std/json.vl` = header (body-less natives `parse`, `encode`) + valo module: `pub def value as none | bool | int | float | str | list<value> | dict<str, value>`, class `json` over `dict<str, value>` with `str len get prune`, `json::new(text) -> json ! err`. Std module routing `headers::MODULES`, key `<std>/json`; LSP URI `valo-std:/json.vl` (no definition there); debugger skips std files.
- `vm/src/json.rs`: serde Visitor (not `serde_json::Value`: loses order); `float_roundtrip`; duplicate key last wins; int beyond i64 → float; depth 127.
- **U** `prune` recurses into nested objects and lists. **D** `new` on non-object → err; compact encoding; records not encodable (until 7.3 `json` hook); err origin is in `<std>/json.vl`, trail names program lines.

## Verification (every step)
`cargo test --workspace`, clippy, fmt; goldens by hand (multi-file via `<name>.files/`); `codes.rs`; DAP/LSP smoke tests for I1, I3, I4, C2; docs + VS Code grammar updated with the feature.
