# Phase 7 — Standard type extensions: hook protocol, generic `def`, std `json`, std `tree`

Status: **done** 2026-12-03 (commits `a71c800` X1 … `189902f` X5, merged `19298bb`). Source: `plan-stage-7.md`. Rules: `decisions.md` S36 (Round 13). Code comments cite `(S36)`.
Marks: **U** user, **D** agent default. Each step: goldens first, then code, `make ci`, a docs section, a report; one subagent per step in order.

## Goal and decisions
Make user container types work with built-ins: (1) one checked **hook protocol**, (2) **generic `def`**, (3) std **`tree`** in valo, (4) fuller std **`json`**. Bodies are `.vl` in `compiler/src/std/`; natives only for speed or exact text handling.
- **U** built-ins/operators call methods of user types implicitly (Python dunder idea); spelling left to agent. **U** generic `def` first; rose tree only; keep `json::encode` (no `stringify`).
- **D** hook spelling = bare name of the built-in served (`len(t)` → `t->len()`), symbols for operators (`fn +`, new `fn [](k)`, new `fn -()`). Rejected `__len__`: no other underscore conventions, operators already symbols, renaming breaks C3/`libs/`/docs. Risk (method accidentally named like a hook) removed by **E0705** shape check (`method len of tree is called by len(x); it must take no arguments and return int`, help: rename). Supersedes the C3 note "`str`/`len` with required params are no hooks".

| method | called by | without it |
|---|---|---|
| `str() -> str` | `print`, `str(x)`, `'{x}'`, nested | default display |
| `len() -> int` | `len(x)` | wrapped value, else via `iter` |
| `iter() -> list<T>` | comprehensions, `map filter reduce flat_map each head last sort min max`, `in` without `contains` | wrapped value, else R0206 |
| `contains(x) -> bool` | `x in v`, `x not in v` | wrapped value, else via `iter` |
| `fn [](k) -> V` | `v[k]` | wrapped value |
| `slice(a, b)` | `v[a:b]` | wrapped value |
| `get(k) -> V \| none` | `get(v, k)` | wrapped value |
| `int()`, `float()` | `int(v)`, `float(v)` | wrapped number |
| `head()`, `last()` | `head(v)`, `last(v)` | first/last of `iter` |
| `fn -()` | unary `-v` | R0201 |
| `json() -> json::value` | `json::encode(v)` (nested too) | R0206 |
| `+ - * / // % ** < <=` | operators (2.4) | — |
- **D** a prelude fn calls only the hook of its own name; `iter` is the shared fallback; results stay plain lists (`map(t, f)` is a list; `t->map(f)` keeps a tree). Own methods win over the wrapped value. Hook results checked (R0206 `hook_result`); depth limit R0301 shared. `fn -()` and `fn -(other)` may coexist (unary under its own key).
- **D** new prelude natives `head`, `last` (`T | none`), `sort(xs, key=…)`, `min`, `max` (use `<` and its hook; list/str/tuple/`iter`).
- **U** generic `def name<T, …> as` for aliases, records, classes; **D** args required at use (bare `tree` E0403); erased at runtime; methods may have own type vars.
- **U** std `tree` = immutable rose tree only (binary/search trees wait for tagged unions, 8.3).
- **U** `json::encode` keeps its name. **D** `json::value` is the JSON value type; additions below.
- Open, not in this phase: overridable `==` (S30 stays field comparison), reflected operators (`2 * v` stays R0201 + help), user dict keys/hashing, lazy iterators, format-spec hook.

## 7.1 hook-protocol (X0, X1) — done
Goldens: `types/special-methods` (X1 part: hooks, iter_fallback, prelude, hook_shape E0705, hook_result/contains_result R0206, sort_mixed, neg_twice).
- Unary minus key `-()` (`NEG_METHOD`), index key `[]` (`INDEX_METHOD`) in `vm/src/builtins.rs`; `FnDef::method_key`. Parser `operator_name` gains `[]` and zero-param `-`.
- E0705 checks named special methods and results of `<`/`<=`; operator arity stays parser E0101. Declared result `any`, a type var or a union with a fitting member passes (runtime R0206 stays).
- `hooks_of` lets a known type with the special method pass E0404 for the first arg of a built-in. `Vm::hook` generalised (`hook_with`, `checked_hook`, `less_than`); INDEX/slice try `[]`/`slice` on objects; `list_arg` calls `iter`; `contains len get int float` check hooks first.
- Golden changes (old c3, now `types/special-methods` / `types/operators`): wrong-shape methods (`len_hook`, `op_bool`, `str_hook_type`) return `any` to keep R0206; `str_hook` money case uses a default param; `no_len` is E0404; `op_syntax` accepts `fn -()`.
- Example used in tests/docs: `vec` class over `list<float>` with `+ - *`, `fn -()`, `[]`, `iter`, `len`, `str`.

## 7.2 generic-def (X2) — done
Goldens: `types/generics` (generic, alias_check, errors, module with `lib::box<int>`).
- Parser copies the def's type vars in front of each method's and makes `self` a `name<T…>` (`generic_method`); redeclaring E0207. `TypeDesc.params`; `Types::instance` substitutes into aliases (`pair<int, str>` checks `(int, str)`); records/classes stay `Named` (erased: `tree<int>` check = identity; fields `T` check as `any`). `TypeKind::PathGeneric` for `module::type<…>`.
- Deviation: field reads of a known `box<int>` are not inferred as `int` (compiler `Type::Named` carries no args).
- LSP hover `tree<T>`; formatter and Prettier print the header. Old labels "missing `[…]`" for built-in generics left as they are.

## 7.3 std-json-tree (X3, X4, X5) — done
Goldens: `std/json` (X3 part: encode_options, hook, hook_bad, hook_self, text, class), `std/tree`.
- **json** (kept: `json::value`, `parse`, `encode`, `new`, class `json` with `str len get prune`; nested objects stay plain dicts): `encode(x, indent=0, sort_keys=false, ascii=false)` calls `json` hooks (`json_ready`; no JSON form → R0206; > 200 nested → R0301 own help); natives `json::minify(text) -> str ! err`, `json::indent(text, width=2) -> str ! err` (validate with `parse`, then only move whitespace; `indent(width=0)` = minify), `json::escape(s)` (body, no quotes), `json::unescape(s) -> str ! err`. Class methods in valo: `at(path: list<str | int>) -> any` (`none` if absent), `pointer('/a/0')` (RFC 6901), `set(path, v) -> json ! err` (err names the pointer: `no value at /disks/x`), `remove(path) -> json`, `merge(other) -> json` (RFC 7386: `none` deletes), `paths() -> list<list<str | int>>` (leaves, document order; empty object → `[]`; nested empty containers are leaves). `json({'p': point(…)})` stays R0204 (field is `dict<str, json::value>`). Proptests `reformat_keeps_the_value`, `escape_round_trip`.
- **tree** (`compiler/src/std/tree.vl`, registered in `headers.rs` `FILES` + `MODULES`): `pub def tree<T> as value: T; kids: list<tree<T>> = []`. Hooks `len` (nodes), `iter` (values, pre-order), `contains`, `[](i)` (i-th kid), `str` (`├──`/`└──`; Unicode unless `->str(ascii=true)`; std cannot import `term`), `json` (`{'value': …, 'kids': […]}`). Shape `is_leaf height leaves levels`; traversal (nodes) `dfs dfs_post bfs`, `paths -> list<list<int>>`; search `find find_all path_of at`; transform `map<U> fold<A>(f: (T, list<A>) -> A) prune(drop) sort(key)`; edit by path `set update(path, f) add remove` (all `tree<T> ! err` on missing path; `remove([])` err); module fns `tree::leaf`, `tree::unfold(seed, f: S -> (T, list<S>))`, `tree::from_edges(root, edges) -> tree<T> ! err` (cycle, second parent, unreachable node, repeated edge; "the root 1 has a parent, 2"). `leaves`/`levels` give values, walks give nodes; `prune`'s `drop` is called on every non-root node, also inside a dropped subtree.
- Implementation: valo only. Comprehensions/`map` recurse through native `map` (R0301 at 200), so every walk is a `@tail @acc` loop over linked records; bottom-up builds fold over the post-order list with a linked result stack; `unfold` grows a pre-order `(value, kid count)` list then builds from the end. A list grows O(1) only as an accumulator (param passed on is copied by `->append`: 29 s vs 0.1 s for 100 000-node BFS). Parser: `def name<T> as` in std headers (`def_as_follows`).
- Speed (release; 10 000 nodes / 5 000-deep chain): `len dfs bfs dfs_post height map json::encode` ≤ 0.03 s; `str(deep)` 0.1 s (50 MB text); `deep->paths()` 0.29 s (12.5 M entries). Debug golden `deep` ~1.3 s.
- **X5 docs/tooling**: VS Code grammar `fn [](k)` as method name (`\[\](?=\s*\()`); showcase sample (`import tree`, generic `def stack<T>` with `fn []`, `fn -()`, `fn -(other)`, `len iter contains json`, `def pair<A, B> as (A, B)`); Prettier test pins the new headers at 2/4 spaces; LSP hover on hook calls (`Resolved::hooks` via `hook_called`: `len str int float get head last`, `in` keyed by the text between operands, `map filter reduce flat_map each sort min max` → `iter`; comprehensions not recorded; only resolver-known types). Grammar §4.3a `method_def`/`method_name`.

## Verification
`make ci` per step; `make test-golden FILTER=<folder>`; `make test-prettier`; goldens for E0705, R0206 hook results, E0403 bare `tree`, json minify/indent round-trips (`parse(minify(t)) == parse(t)`), `from_edges` cycle; `guide.rs` runs doc examples; end to end: tree from `json::parse` via `tree::unfold`, print, `bfs`, edit by path, `json::encode(t, indent=2)`, 10 000-node timing.
