# Standard type extensions: hook protocol, generic `def`, `tree`, `json` (S36, milestones X0–X5)

Marks: **U** = chosen by the user, **D** = agent default, open to change at approval.

## Context
Valo can already define records and classes (`def name as T` + methods), and the VM already calls a few methods implicitly (C3): `str` (print, `str(x)`, interpolation), `len` (`len(x)`), and operator methods `fn + - * / // % ** < <=`. That set is too small for real container types: a user `vector` or `tree` cannot be iterated by a comprehension, tested with `in`, indexed with `[]`, negated, converted with `int()/float()`, or written by `json::encode`. Generic types (`def tree<T>`) are reserved (E0009) but missing, so a typed tree cannot be written. `std/json.vl` exists (`json::value`, class `json`, `parse`, `encode`, `->prune`) but lacks minify/indent/escape and path tools.

Goal: (1) one documented, compiler-checked **hook protocol** so prelude functions and operators work on user types by calling their methods; (2) **generic `def`**; (3) a std **`tree`** module written in valo; (4) a fuller std **`json`**. Bodies are `.vl` modules in `compiler/src/std/`, natives only where speed or exact text handling needs Rust.

User decisions: implicit calling, spelling left to the agent (below) · generic `def` first (**U**) · rose tree only (**U**) · keep `json::encode`, no `stringify` (**U**).

## Hook spelling (D, recommended over Python dunders)
Hooks keep the **bare name of the built-in they serve**, as `str`/`len`/`fn +` already do: `len(t)` calls `t->len()`, `x in t` calls `t->contains(x)`. Calling it yourself (`t->len()`) and implicitly is the same method.
Why not `__len__`: valo has no other underscore conventions, operators are already spelled by their symbol, and renaming would break C3, `libs/` and docs. The only real risk of bare names, a method that accidentally shadows a built-in with another meaning, is removed by **checking**: a method named like a hook must have the hook's shape, else **E0705** (`method len of tree is called by len(x); it must take no arguments and return int`, help: rename it). Today such a method is silently "not a hook" (S30 C3 note); that becomes the error.

### The protocol
| Method | Called by | Without it |
|---|---|---|
| `str() -> str` (exists) | `print`, `str(x)`, `'{x}'`, nested | default display |
| `len() -> int` (exists) | `len(x)` | wrapped value, else via `iter` |
| `iter() -> list<T>` | comprehensions `for x in v`, `map filter reduce flat_map each`, `head last sort min max`, and `in` when there is no `contains` | wrapped value, else R0206 as today |
| `contains(x) -> bool` | `x in v`, `x not in v` | wrapped value, else via `iter` |
| `fn [](k) -> V` (new syntax) | `v[k]` | wrapped value |
| `slice(a, b)` | `v[a:b]` | wrapped value |
| `get(k) -> V \| none` | `get(v, k)` | wrapped value |
| `int() -> int`, `float() -> float` | `int(v)`, `float(v)` | wrapped number (as now) |
| `head()`, `last()` | `head(v)`, `last(v)` | first/last of `iter` |
| `fn -()` (no parameter, new) | unary `-v` | R0201 |
| `json() -> json::value` | `json::encode(v)` (also nested) | R0206 as today |
| `+ - * / // % ** < <=` (exist) | operators | — |

Rules (D):
- A prelude function calls the hook of its **own name** only (`len`→`len`); `iter` is the shared fallback for list-like built-ins. Results stay plain lists: `map(t, f)` is a list; a tree maps to a tree with `t->map(f)`.
- Own methods win over the wrapped value (as for `str` today); a class over `list`/`dict` needs no hooks.
- Results are checked (R0206 `hook_result`, as for `str`/`len`); depth limit R0301 shared with existing hooks.
- `fn -()` and `fn -(other)` may both exist in one type: unary is stored under its own key (parser maps `fn -()` to it).
- Not in this stage (recorded as open): `==` stays field comparison (S30), reflected operators (`2 * v` stays R0201 with its help), hashing/user dict keys, lazy iterators, format-spec hook.
- New prelude natives (D): `head(xs)`, `last(xs)` (`T | none`), `sort(xs, key=…)`, `min(xs)`, `max(xs)` (use `<` and its hook; list/str/tuple/`iter`). `plan-stage-6.md` lists their absence as a limit.

## Milestones (one subagent each, in order, as in stage 6)
Each: golden tests first (`compiler/tests/golden/x1/…`, `.vl` + `.stdout`/`.stderr`/`.exit`), then code; `make ci` clean; a section of the docs; a short report. Commits per milestone on a branch `type-extensions`, only if the user says so; no push.

### X0 Record (main session) — done 2026-12-03
`.memory/decisions-syntax.md` Round 13 / **S36** (this protocol, generic def, tree, json rules); this plan → `.memory/plan-stage-7.md`.

### X1 Hook protocol — done 2026-12-03
Notes from the implementation:
- Goldens `compiler/tests/golden/x1/` (hooks, iter_fallback, prelude, hook_shape E0705, hook_result / contains_result R0206, sort_mixed, neg_twice).
- Unary minus is found by the key `-()` (`NEG_METHOD`, `FnDef::method_key`); `fn []` by `[]` (`INDEX_METHOD`). Both constants live in `vm/src/builtins.rs`.
- E0705 checks named special methods and the results of `<`/`<=`; operator arity stays the parser's E0101. A declared result of `any`, a type variable or a union with a fitting member passes; R0206 at run time stays for those.
- Changed c3 goldens: methods with the wrong shape (`len_hook`, `op_bool`, `str_hook_type`) now return `any` to keep their R0206; `str_hook` money case uses a default parameter; `no_len` is now E0404 at compile time; `op_syntax` accepts `fn -()`.
- `hooks_of` (resolve.rs) lets a known type with the special method pass E0404 for the first argument of a built-in.
- The `json` special method is shape-checked now; `json::encode` calls it in X3.
- Not caused by X1: `l3/{align_table,align_unknown,border_table,columns_too_many,overflow_unknown}` expect line numbers of `libs/layout.vl` before commit 1b9eeb9 (off by one); they fail on main too.
- Parser `compiler/src/parser.rs`: `operator_name` (line ~207) gains `[]` (tokens `[` `]` after `fn`) and zero-parameter `-`; `not_a_method_operator` messages stay.
- Resolve `compiler/src/resolve.rs` / `types.rs`: hook table (name → arity, result type); E0705 on mismatch; `method_of` makes known-type calls through hooks checkable (E0404 for `x in t` with a wrong element type where the type is known).
- VM `vm/src/vm.rs`: generalise `Vm::hook` (line ~1187) to take arguments; `INDEX` (line ~857) and slice try `[]`/`slice` on objects with own methods; unary negation goes through `operator`.
- Natives `vm/src/builtins.rs`: `list_arg` (line ~882) becomes a VM-aware helper that calls `iter`; `native_contains` (line ~1068), `len` (line ~945), `get`, `int`, `float` check hooks first; add `head last sort min max` with headers in `compiler/src/std/prelude.vl`.
- Check `libs/*.vl` for methods that now hit E0705 (none found named `str/len/contains/get/iter/int/float` with other shapes; re-check).
- Example used by tests and docs: a `vec` class over `list<float>` with `+ - *`, `fn -()`, `[]`, `iter`, `len`, `str`.

### X2 Generic `def` — done 2026-12-03
Notes from the implementation:
- Goldens `compiler/tests/golden/x2/` (generic, alias_check, errors, module with `lib::box<int>`); parser unit test `type_definitions`; LSP test `hover_on_generic_types`.
- The parser copies the def's type variables in front of each method's own and makes `self` a `name<T…>` (`generic_method`); a method that declares one again is E0207, as for a fn.
- `TypeDesc` (VM) gained `params`; `Types::instance` substitutes them into an alias (`pair<int, str>` checks `(int, str)`), records and classes stay `Named` (erased).
- New `TypeKind::PathGeneric` for `module::type<…>`.
- Deviation: field reads of a known `box<int>` are not inferred as `int` (the compiler's `Type::Named` carries no arguments); a field typed `T` is unknown at compile time.
- `c1/syntax` no longer reports E0009 for `def f<T>`. The labels "missing `[…]`" / "remove the `[…]`" for built-in generics are older text, left as they are (goldens m8b, c1, m9).
- `def name<T, …> as` for aliases, records and classes (replaces the E0009 at `parser.rs` ~1019 for type variables; tagged unions stay E0009).
- Type variables are in scope in fields, defaults and methods; methods may have their own (`fn map<U>(f: T -> U) -> tree<U>`).
- Uses need the arguments (`tree<int>`; bare `tree` is E0403, like other arity errors). Generic aliases substitute.
- Run time erases the arguments (S20 MVP): a `tree<int>` check is a single type-identity check, fields typed `T` check as `any`. Compile time: field reads of a known `tree<int>` infer `int` where `infer` already handles records.
- LSP hover shows `tree<T>`; formatter and Prettier plugin print the header.

### X3 JSON — done 2026-12-03
Notes from the implementation:
- Goldens `compiler/tests/golden/x3/` (encode_options, hook, hook_bad, hook_self, text, class); proptests in `vm/src/json.rs` (`reformat_keeps_the_value`, `escape_round_trip`).
- Natives appended at the end of `NATIVES` (`json::minify indent escape unescape`); `json::encode` gained `opt(sort_keys)`, `opt(ascii)` in place.
- `json_ready` replaces records/classes with a `json` method before encoding; a result with no JSON form is R0206 `hook_result`; methods nested in each other's results more than 200 deep are R0301 with its own help (`RuntimeError::json_hook_overflow`).
- `minify`/`indent` validate with `parse`, then only move whitespace (strings copied verbatim, `[ ]` → `[]`). `indent(width=0)` = `minify`.
- `set`/`remove`/`merge`/`paths` are valo (`std/json.vl`); `set` err text names the JSON Pointer (`no value at /disks/x`). `->paths()` of an empty object is `[]`; nested empty containers are leaves.
- `json({'p': point(…)})` stays an R0204 (the class field is `dict<str, json::value>`); a hook object can only be encoded through `json::encode`.

### X3 JSON (`compiler/src/std/json.vl`, `vm/src/json.rs`)
Kept: `json::value` (your `json_value`), `parse`, `encode`, `new`, class `json` with `str len get prune`.
Added (D):
- `encode(x, indent=0, sort_keys=false, ascii=false)`; calls the `json` hook of records/classes (X1).
- `json::minify(text) -> str ! err` and `json::indent(text, width=2) -> str ! err`: native, validate, keep key order and number spelling exactly.
- `json::escape(s) -> str` (string body, no quotes) and `json::unescape(s) -> str ! err`.
- Class methods: `->at(path: list<str | int>) -> any` (`none` if absent), `->pointer('/a/0')` (RFC 6901), `->set(path, v) -> json ! err`, `->remove(path) -> json`, `->merge(other) -> json` (RFC 7386 merge patch: `none` deletes), `->paths() -> list<list<str | int>>` (every leaf path, document order).
- Nested objects stay plain dicts (C4 rule unchanged).

### X4 `tree` — done 2026-12-03
Notes from the implementation:
- Goldens `compiler/tests/golden/x4/` (basics, walks, transform, build, deep, bare); `deep` walks a 5 000-deep chain and a 4 001-node wide tree in the debug build (~1.3 s).
- Valo only, no Rust helper. Comprehensions and `map` recurse through the native `map` (R0301 at 200), so every walk is a `@tail @acc` loop over linked records (`place`, `row`, `cell`); bottom-up builds (`map fold prune sort json`) fold over the post-order list with a linked result stack; `unfold` grows a pre-order `(value, kid count)` list, then builds from the end.
- A list only grows in O(1) as an accumulator (moved by own tail calls); a parameter passed on is copied by `->append` (measured: 29 s vs 0.1 s for a 100 000-node BFS).
- Release timings (10 000 nodes / 5 000-deep chain): `len dfs bfs dfs_post height map json::encode` ≤ 0.03 s each; `str(deep)` 0.1 s (50 MB of text); `deep->paths()` 0.29 s (12.5 M path entries, inherent).
- Parser: in std headers `def name<T> as` now parses (`def_as_follows`); before, `<` made it a built-in type's method list.
- Deviations: `str` is Unicode unless `->str(ascii=true)` (no dependence on the environment; std cannot import the `term` library). `update(path, f)` applies `f` to the value (`set` replaces a subtree). `leaves`/`levels` give values, walks give nodes. `prune`'s `drop` is called on every non-root node, also inside a dropped subtree. `from_edges` also rejects a repeated edge (`the edge (1, 2) comes twice`) and says `the root 1 has a parent, 2`.

### X4 `tree` (`compiler/src/std/tree.vl`, register in `headers.rs` `FILES` + `MODULES`)
Immutable rose tree; values make cycles impossible, `==` is structural for free.
```valo
pub def tree<T> as
    value: T
    kids: list<tree<T>> = []
```
- Hooks: `len` (nodes), `iter` (values, depth-first pre-order), `contains(x)`, `[](i)` (i-th kid), `str` (rendered with `├──`/`└──`, ASCII when `term` would be), `json` (`{'value': …, 'kids': […]}`).
- Shape: `is_leaf`, `height`, `leaves`, `levels -> list<list<T>>`.
- Traversal (nodes): `dfs` (pre-order), `dfs_post`, `bfs`; `paths -> list<list<int>>` in pre-order.
- Search: `find(p)`, `find_all(p)`, `path_of(p) -> list<int> | none`, `at(path) -> tree<T> | none`.
- Transform: `map<U>(f)`, `fold<A>(f: (T, list<A>) -> A)` (bottom-up), `prune(drop: tree<T> -> bool)` (root kept, as `json->prune`), `sort(key)` (kids, recursively; uses X1 `sort`).
- Edit by path (new tree back): `set(path, sub)`, `update(path, f)`, `add(path, kid)`, `remove(path)`; all `tree<T> ! err` on a missing path; `remove([])` is an err.
- Module fns: `tree::leaf(v)`, `tree::unfold(seed, f: S -> (T, list<S>))`, `tree::from_edges(root, edges: list<(T, T)>) -> tree<T> ! err` (err on cycle, second parent, unreachable node).
- Speed bar: `dfs`/`bfs`/`len` on a 10 000-node tree and a 5 000-deep chain < 0.5 s in release, no R0301/stack error. Valo first (`@acc` work-lists, `@tail`); a Rust helper only if valo cannot meet it, reported as a deviation.

### X5 Docs and tooling — done 2026-12-03
Notes from the implementation:
- VS Code grammar: `fn [](k)` is a method name now (`method-header` and `fn-declaration` regexes, `\[\](?=\s*\()`); `fn -()` and generic `def name<T, U> as` (`type-parameters` after the def name) were already highlighted, checked with vscode-textmate. `samples/showcase.vl` gained `import tree`, a generic `def stack<T>` with `fn []`, `fn -()`, `fn -(other)`, `len iter contains json`, `def pair<A, B> as (A, B)` and uses of `tree`/`tree::leaf` (the added lines run as a program).
- Prettier: `valo fmt` already printed the headers unchanged; a test in `test/plugin.test.mjs` pins `fn [](i: int) -> tree<T>`, `fn -() -> box<T>`, `def tree<T> as`, `def pair<A, B> as (A, B)` at 2 and 4 spaces.
- LSP hover: the resolver records `Resolved::hooks` (callee span → method global) in `Resolver::call` via `hook_called` when the first argument's type is known at compile time: `len str int float get head last`, `x in v` (desugared `list->contains`, keyed by the text between `x` and `v`, so nested `in`s and comprehensions never overlap; other desugared built-in calls, i.e. comprehensions, are not recorded), and `map filter reduce flat_map each sort min max` → `iter`. `len head last in` fall back to `iter` only for records (a class uses its wrapped value first, as the VM does). Hover shows the built-in, then "`len` calls the method `tree->len` here:" with the method's signature and `##` doc; on the keyword `in` (`in_at`) only the method; a comprehension's `for x in` shows nothing. Test `hover_on_special_method_calls` (smoke.rs). Limit: only types the resolver knows (annotated lets/params, constructor results, method results); not in a text that differs from the analysed one.
- Docs: `grammar.md` §4.3a has `method_def` / `method_name` (operators, `[` `]`) and an example; `syntax.md` §17 points to the special methods; `docs/12-editor-tooling.md` §12.3 describes the hover; `plan-stage-6.md` limit list marks what S36 resolved; roadmap row X5.

### X5 Docs and tooling (plan)
- `docs/lang/syntax.md` §19 "Hooks and operators" table → the full protocol; §17 new prelude fns; §20 `json` and a new `tree` part; `docs/lang/grammar.md` (`fn []`, `fn -()`, `def name<T>`); `docs/11-roadmap.md` rows X1–X4; `.memory/plan-stage-6.md` limit list updated.
- `tooling/vscode/syntaxes/valo.tmLanguage.json` + `samples/showcase.vl`; `tooling/prettier-plugin-valo` (new method headers); LSP hover on `len(t)` names `tree->len`.

## Verification
- `make ci` (fmt-check, clippy, all tests) after each milestone; `make test-golden FILTER=x1` etc.; `make test-prettier` after X5.
- Golden programs per milestone, including errors: E0705 (wrong hook shape), R0206 (hook returns the wrong type), E0403 (`tree` without arguments), json `minify`/`indent` round-trips (`parse(minify(t)) == parse(t)`), `from_edges` cycle err.
- `compiler/tests/guide.rs` runs the new doc examples.
- End to end: `make release`, then `valo run` a program that builds a tree from `json::parse` output with `tree::unfold`, prints it, walks it with `bfs`, edits it by path and writes it back with `json::encode(t, indent=2)`; time the 10 000-node case.
