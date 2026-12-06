# Syntax decisions (S1–S38)

Source of truth for concrete syntax (was `.memory/decisions-syntax.md`; earlier names `syntax.md`). IDs `S<n>` are stable and cited in code.
Status: **DECIDED** (user picked) · **PROV** (agent default, approved with a plan or chosen while building, not asked one by one) · **OPEN**. **U**/**D** = user / agent default.
Global style: Python-like indentation blocks (INDENT/DEDENT/NEWLINE), no `;`, expression-oriented (last expr of a block is its value), Pydantic-strict annotations, lowercase everything.
Arrows: `->` return/function types and method calls (S30) · `=>` lambdas · `~>` match arms and clauses.

| S | topic | round / date | status | implemented in |
|---|---|---|---|---|
| S1–S4 | calls, fns, lambdas, type names | R1 2026-11-26 | DECIDED | 1.3, 1.4 |
| S5–S8 | let, if, match, def | R2 11-26 | DECIDED | 1.2, 2.2, 2.4 |
| S9–S12 | literals, errors, operators, strings | R3 11-26 | DECIDED | 1.2, 1.5 |
| S13–S16 | annotations, collections, comprehensions, modules | R4 11-26 | DECIDED (S16 superseded by S26) | 1.3, 1.6, 2.3 |
| S17–S21 | records, unions, arguments, generics, nested fns | R5 11-26 | DECIDED (S21 PROV) | 1.3, 2.4, 7.2; unions 8.3 |
| S22–S25 | effects, commands, regex, tests | R6 11-26 | DECIDED | regex 5.x; rest 8.4–8.6 |
| S26–S30 | modules, namespaces, lowercase, overloads/match, classes | R7 11-28 | DECIDED | phase 2 |
| S31 | `@acc`, `@tail` | R8 11-29 | DECIDED | phase 3 |
| S32 | strict function signatures | R9 11-29 | DECIDED | phase 4 |
| S33 | `with` blocks, stateful context objects | R10 11-30 | DIRECTION DECIDED; L2, L3 superseded by S38 | phase 10 |
| S34 | text operators, slices, text patterns, formats | R11 12-01 | DECIDED | phase 5 |
| S35 | extension libraries, terminal | R12 12-01 | DECIDED | phase 6 |
| S36 | hook protocol, generic def, tree, json | R13 12-03 | DECIDED | phase 7 |
| S37 | `$(…)` / `$&(…)` commands, tasks | R14 12-05 | DECIDED | phase 9 |
| S38 | `@state`, loops, frames, `defer`, `on`, `immediate_set` | R15 12-06 | DIRECTION DECIDED | phase 10 |

## S1 Calls and partial application — DECIDED
- `f(a, b)`, parens mandatory, no juxtaposition, **no auto-currying**; arity mismatch = error (compile time for known callee, else runtime), hint `use add(1, _) for a partial`.
- Partial with `_` (Gleam/Scala): `f(a, _, c)` → `x => f(a, x, c)`, fixed args evaluated once before the closure; several `_` → params left to right; `_` only as a direct call argument (else wildcard/discard).
- Pipe `x |> f(a)` ≡ `f(x, a)`, `x |> f` ≡ `f(x)`; value goes to the FIRST argument, or to the first `_` if present. Line starting with `|>` continues the expression.
- Consequences: data-first stdlib (`map(xs, f)`, `reduce(xs, init, f)` with `f(acc, x)`); no PAP object; nullary fns (`read_line()`).

## S2 Named functions — DECIDED
- `fn add(x: int, y: int) -> int = x + y`; the single expression may continue on the next indented line (PROV).
- Block body: header line ends, indented body (value = last expr). **U** 2026-11-28: `:` after a fn header removed entirely: `fn f() -> int:` is E0101 "`fn` bodies do not use `:`" (reserved for a future meaning, e.g. declarations). Header without `=` and without body: E0101 "expected `=` or an indented body" (shape reserved for declarations). `if:/elif:/else:` keep `:`.
- No separate signature lines; case analysis via `match` / clauses (S29).

## S3 Lambdas — DECIDED (U: `=>` not `->`)
- `x => x + 1`, `(a, b) => …`, `() => …`; optional param annotations `(x: int) => …` (PROV); block body: `=>` at line end + indented block (PROV).
- Parse: `IDENT =>` (2-token lookahead) or `(`…matching `)` followed by `=>` (token scan, no backtracking); else grouping/tuple.
- Impl notes (M6, PROV): body extends as far as possible (`x => x + 1 |> f` = `x => ((x + 1) |> f)`); inside brackets line breaks are ignored, so a block-bodied lambda cannot be a direct call argument (bind with `let`); params may be `_`; no defaults (E0101); `let`-bound lambda named after the binding (`<fn sq/1>`), else `<lambda@l:c>`, partials `<partial f@l:c>`.

## S4 Type names — DECIDED (Python/Pydantic spelling)
- Scalars `int float bool str` (`bytes` later); unit `()`. Generics with angle brackets `list<int>`, `dict<str, int>`, `tuple<int, str>` (**U** 2026-12-02; was `list[int]`, see S20). Optional `T | none` (none does not inhabit `int`). Function types `str -> int`, `(int, int) -> int`, `() -> str`, right-assoc. Result `T ! err` (S10/S28). Records `def name as` (S8).
- Types live in a separate namespace (annotation positions); a type name may also be a value (`int('42')`, PROV). Types are also namespaces before `::` (S27). Case does not distinguish types from values; everything lowercase (S28).

## S5 Bindings — DECIDED (U: `let` + Rust-style shadowing)
- `let x = 1`, `let port: int = 8080`; keyword mandatory; no bare assignment; `=` only after `let`, in `fn … =`, named args, field defaults.
- Shadowing in the same and nested scopes; RHS sees the previous binding; values immutable; closures keep what they captured. (Q7 → b.)
- PROV: destructuring `let` post-MVP (→ 8.2); `let` not recursive (use `fn`).

## S6 Conditionals — DECIDED
- Block: `if c:` / `elif c:` / `else:`, each branch inline after `:` or an indented block; an expression. Inline: `if c then a else b` (after the condition, `then` → inline, `:` → block).
- PROV: inline form has no `elif` (nest `else if`); `else` required when the value is used (D22, E0102).
- Impl notes (M2–M3): after an inline branch, `elif`/`else` on the next line at the same indentation continue the `if`; branches mix inline and block. **U** 2026-12-02 readability indent: all `elif`/`else` lines may stand one level deeper than the `if` line; mixed within one chain E0101 "not lined up"; another line at the chain's indentation E0101; indented `else` binds to the innermost `if`; inline `then/else` does not continue across lines; an expression ending with DEDENT takes no more infix operands.

## S7 Pattern matching — DECIDED (U: `~>`)
- `match e:` + arms `pat ~> expr`, guard `pat if cond ~> expr`, wildcard `_`, block body after `~>` at line end. `~>` is one token.
- Patterns (PROV, extended by S29): literals, `_`, names, constructors `ok(x)`, list `[a, b, *rest]`, record `disk(host=h)` / `{host, mount}`; exhaustiveness post-MVP. Implemented subset: 2.2; rest: 8.2.

## S8 Type and record definitions — DECIDED (U: `def … as`)
- `def` defines types, `fn` functions; `as` introduces the body (avoids colon stacking). Record: `def disk as` + indented `name: type [= default]` lines. Alias/union on one line `def maybe_int as int | none`. Access `d.used_pct`. Immutable, no inheritance; methods: S30.
- PROV (C1): `def` only at top level; fields with/without default in any order; a default may use earlier fields; constructor is not a value; `**` first in a constructor call, once; an alias and a fn may share a name, a record and a fn may not.

## S9 Literals and the empty value — DECIDED (U: lowercase `none`)
- `true false none`; optional has no wrapper (`T | none`), no `some(x)`; `T | none | none` = `T | none`. PROV: unit `()` value and type, displayed `()`.

## S10 Errors — DECIDED (Rust-style; names per S28)
- Results `ok(v)`, `err(e)`, type `T ! err` (`!` looser than `|`: `int | none ! err` = result of optional int).
- Postfix `expr?`: ok → value; err → return it from the enclosing fn (lambda: from the lambda); at top level unhandled → exit 1 with context chain + trace. `context(r, 'msg')` / `r |> context('msg')` adds to an err's chain.
- PROV: `?` binds to the whole pipe stage (`x |> f(a)?` ≡ `f(x, a)?`), otherwise tightest postfix (`1 + f(x)?` = `1 + (f(x)?)`). `?` on `none` not allowed (R0208). `error` record dropped (S28).
- Impl notes (M7): a top-level line whose value is an err stops the program; `or_else(x, d)`: d for `none`/err, inner of ok, else x; `unwrap(x)`: inner of ok, error for err/none, else x; `int::parse` ignores surrounding whitespace, `none` if not a number; file errors are err values with str payloads.

## S11 Operators — DECIDED (Python exactly)
- `and or not` (short-circuit, bool only); `== != < <= > >=` with chaining (middle once); `+ - *`, `/` always float (the one implicit int→float), `//` floor div, `%` floor mod, `**`, unary `-`; other int/float mixing = error with hint. `+` concatenates str+str, list+list.
- Precedence (PROV, Python order): `|>` < `or` < `and` < `not` < comparisons (`in`, `\?`) < `+ -` < `* / // %` (and text ops, S34) < unary `-` < `**` (right) < postfix (call, `.field`, `[index]`, `?`, `->m()`).
- Impl notes (M1): no unary `+`; `-2 ** 2` = `-(2 ** 2)`; `2 ** -1` parses (R0104 for ints); int literal `9223372036854775808` is E0002 even after `-`.

## S12 Strings — DECIDED (`'{x}'` always on)
- **U** 2026-11-29: single quotes only (`'…'`, also raw/regex/command words); `"…"` is E0001 with a hint; `"` inside is ordinary, `\"` not an escape.
- Every normal string interpolates `{expr}`; `\{ \}`; escapes `\n \t \r \0 \' \\ \u{1–6 hex}`, others error; lone `}` literal. Raw `r'…'` (no escapes/interpolation, cannot contain `'`). Strings and `{…}` end on their line.
- PROV/OPEN: triple-quoted `'''…'''` (auto-dedent, interpolating) and `r'''…'''`; command literals reuse `{}` (one argv element each).

## S13 Required annotations — DECIDED (Q8 → b)
- Every `fn` param and return type annotated, else E0410 (`parameter p of fn grade needs a type annotation, e.g. p: int`); `let`/lambda optional; checked at runtime (D13/1.7); `any` escape hatch (PROV); generics S20.

## S14 Collections — DECIDED (Python literals + `.key` on dicts)
- `[1, 2, 3]`, `{'host': 'nas'}` (expression keys), `{}`, `(a, b)`, `(a,)`; `xs[0]`, `d['k']` (missing/out of range = runtime error naming the path); safe `get(d, k)` → `T | none`; `d.key` ≡ `d['key']` for identifier keys; `.` is data only (S30). `range(a, b)` end-exclusive, `range(n)`; `x in xs`; no set literal in v1. `(a, b) =>` lambda vs `(a, b)` tuple.
- PROV (C0): `.name` accepts keywords; keys str/int/bool/tuples of these; `1` ≠ `true` as keys; `x in d` tests a key; tuple type before `->` written `tuple<A, B>`.
- Impl notes (M8): trailing commas; literals span lines in brackets; no negative indexing (Q-S22); `+` makes a new list; `==` elementwise; lists not orderable; **U** `not in`, `in` on str = substring, `len(s)` counts characters; `in`/`not in` do not chain; comprehension target = one name or `_`; **U** `?` directly in a comprehension = E0208; comprehensions/`in` use built-ins even if rebound.
- No builtin `json` type: std module (S30).

## S15 Comprehensions — DECIDED
- `[e for x in xs if c]`, several `for` clauses, dict `{k: v for x in xs if c}`; pure desugar (`map`/`filter`/`flat_map`); loop vars fresh per element. `for` exists only in comprehensions (no loop statements: recursion, pipelines, comprehensions). PROV: `for (h, p) in pairs` (→ 8.2).

## S16 Modules and comments — DECIDED; module parts SUPERSEDED by S26
- Superseded: `json.parse` qualification, module = record value, `_name` private, everything exported.
- Still valid: `import json`, `import ./lib/disks` (relative, extension omitted, binds last segment), `as`, `from text import lines, trim`; prelude flat (Q14 hybrid); `#` comments, `#!` shebang; PROV `##` doc comments attach to the next `fn`/`def` (used by LSP hover).

## S17 Records: construct, copy-update, validate — DECIDED (names lowercase per S28)
- Keyword construction `disk(host='nas', used_pct=91)`, defaults omittable; positional → E0420 (planned; keyword-only). Copy-update `disk(**d, used_pct=95)`: explicit keywords after a spread override (deviation from Python); duplicate explicit keywords error. `disk(**raw)` from a dict strict (extra key error, PROV) and `validate` → `T ! err` with field path: not implemented (8.3; static `disk.validate` spelling reopened by S30). PROV: `**` in fn calls for keyword params; `dict(**d)`. No `with` keyword for copy-update (S33 now uses `with` for blocks).

## S18 Tagged unions — DECIDED, not implemented (→ 8.3)
- Block form `def event as` + `| up(host: str)` / `| down(host: str, reason: str)` / `| maintenance`; one-line `def shape as circle(r: float) | rect(w: float, h: float)`. Parser: after `def x as` NEWLINE INDENT, `|` → union, IDENT `:` → record; one-line `|` list defines variants only if all members are new constructor names (PROV; mixing = error). Variant fields like records; fieldless variants are values (patterns `up()`, S29); construction like records; PROV positional or keyword patterns; variants in module namespace (PROV also `event.up`); exhaustiveness; generic unions `def tree<T> as | leaf | node(…)`.

## S19 Arguments — DECIDED (defaults keyword-only)
- Required params positional; defaulted params must be passed by name (E0421 `timeout has a default and must be passed by name: timeout=5`); required after defaulted E0423; pipe and `_` fill positional params only; defaults evaluated per call, callee side, may use earlier params.
- PROV: keyword args need a statically known callee (fn, local fn, native, constructor, immutable binding of those), else E0422; lambdas have no defaults.
- **U** (M4b, "for now"): required params cannot be passed by name (E0424 "pass `x` by position"); records are the exception. The provisional Python-like "required by name" item is deferred.
- Impl notes: trailing commas in params/args/type vars; positional after keyword = syntax error; `x |> (y |> f)` calls the computed fn with `x`.

## S20 Generics — DECIDED (angle brackets; **U** 2026-12-02, was PEP 695 `[T]`)
- `fn first<T>(xs: list<T>) -> T | none`, `fn swap<A, B>(p: (A, B)) -> (B, A)`; generic types `def page<T> as` (implemented 7.2), use `page<int>`. Unambiguous: types parsed only in type positions; no `>>` token; `>=` closing a type is split (`close_angle`); old `[…]` spelling E0101 with hint; `<…>` stays on one line.
- Type vars must be declared (E0402). MVP: type vars accepted, outer shape only; full checking with HM later (8.10).

## S21 Nested functions — PROV
- `fn` inside `fn`; self-recursive; captures by value (D5); no local mutual recursion (E0204). Impl (M6): visible from its line to block end (not hoisted); earlier use E0201.

## S22 Effects — DECIDED, not implemented (→ 8.4)
- No `io`/`pure` keyword; compiler infers an io bit per fn (transitive io natives: files, processes, network, clock, env, randomness, stdin/stdout); unknown fn values = maybe io. Not a restriction (pure code may call io); guarantees for `--dry-run/--trace/--record/--replay` come from the runtime effect handler. `valo check --effects`. PROV: results in debug info; maybe later opt-in `pure fn`.

## S23 Command literals — DECIDED, not implemented; spelling superseded by S37 (backticks → `$(…)`, `status` → `code`)
- Backticks build a `cmd` value; argv split at compile time; `{expr}` = one element; `{*xs}` spreads; glued text one element. PROV: `'…'` groups words; no other metacharacters; escapes `` \` \{ \} ``; non-str via `str()`. `run(c, timeout: int = 30, allow_fail: bool = false, stdin: str | none = none, env: dict<str, str> = {}, cwd: str | none = none) -> out ! err`; `out` = `status stdout stderr duration`; non-zero exit → err unless `allow_fail`; `c1 | c2` pipelines (pipefail); `|` in expressions only for `cmd`.

## S24 Regex — DECIDED; IMPLEMENTED (5.1, 5.2; `=~`/`!~` superseded by S34)
- `re'…'` raw, validated + compiled at compile time (error with span); inline flags `re'(?i)x'`; `regex` crate syntax (no backrefs/lookaround; `fancy-regex` later if needed). In `match`: matches if found; named groups bind `str` (optional → `str | none`). No interpolation inside `re'…'` (dynamic: `regex::new(s) -> regex ! err`). Function names became methods (S34).

## S25 Tests — DECIDED, not implemented (→ 8.6)
- Only in `*_test.vl` files that import the module; `valo test [path]`; `test 'name':` blocks; `assert` (both sides of a top-level comparison); PROV `mock name = fn_value` per test; `test` in other files = compile error; test files never run by `valo run`. PROV (done, D29): `assert` usable in normal code.

## S26 Modules — DECIDED (supersedes parts of S16); IMPLEMENTED (2.1)
- Private by default; `pub fn/def/let`; no `_name`, no `extern`. `::` qualifies (`json::new(x)`, `json::value`), compile-time; modules are not values. Short form `json::json` → `json`.
- PROV: short form for types/fns/lets, matches the module's own name, follows `as`; `import ./a/b`, `import name`, `as`, `from … import a, b as c`; imports first; no glob; no re-export; by-name collisions are errors; imported files hold only imports, `fn`, `def`, `let`; cycles are errors; body-less `pub fn` only in std headers. S35 adds the library search path.

## S27 Namespaces — PROV; IMPLEMENTED (2.1)
- Names before `::` (modules, built-in types) are separate from values (`let str = 5` does not break `str::…`); built-in type names reserved as module/type names (`regex` too, 5.1). `int::parse float::parse fs::read fs::write io::read_line` replace the flat names. Cost: slice `xs[a::b]` would lex as a path (slices have no step, 5.2).

## S28 Lowercase names — DECIDED; IMPLEMENTED (2.1)
- Types, classes, result constructors lowercase: `ok`, `err`, type `err` (replaces `Ok`, `Err`, `error`; ends "capitalised by convention"). No separate `error('msg')` constructor.

## S29 Overloads, match arms, clauses — DECIDED; IMPLEMENTED (2.2)
- `overload fn` adds a member to a closed same-module family (rules in phase 2.2); no body-less family declarations. Type-test pattern `n: int ~> …` (chosen over `int?(n)`). Clauses: indented `| pat, pat ~> expr` under a fn header.
- PROV: `_: int`; nesting `ok(n: int)`; guard after the type; after `:` a `|` belongs to the type; a bare name always binds; fieldless variants need `up()`.

## S30 Classes — DECIDED (supersedes parts of S7, S8, S14); IMPLEMENTED (2.4, 2.5)
- `fn` lines in a `def` block are methods; `self` implicit; `x->m(a)` via the type of `x`; `.` data only; no static methods (module fns). `def name as T` + methods = distinct type over T delegating to T, `name(x)` wraps; without block = alias.
- Operators as methods `fn +(other: vec) -> vec` (left operand only; `+ - * / // % ** < <=`; `>`/`>=` swapped; `==` not overridable; unary `-` added by S36).
- Built-in types have methods (`s->trim()`, `xs->append(x)`, `d->keys()`) replacing flat `trim split lines join append reverse contains str_len keys values`; hooks `str`, `len` (extended by S36). Std `json`: `json::value`, class `json`, `new`, `parse`, `encode`.
- PROV (C2/C3): no `pub`/`overload` before a method; a class is not accepted where its base type is; its constructor is an ordinary fn; a field and a method may share a name; unknown receivers take no keyword args; flat `flat_map`, `dict` stay; `int(x)`/`float(x)` read a wrapped number; `_`/pipes see declared args only (`data->get(_)`, `k |> data->get()`), `_->m()` unsupported.

## S31 Accumulators and checked tail recursion — DECIDED; IMPLEMENTED (phase 3)
```
decorated := (decorator NEWLINE)+ ('pub')? 'fn' …            # same indentation as the fn
decorator := '@' 'tail' | '@' 'acc' '(' acc (',' acc)* ','? ')'
acc       := NAME (':' type)? '=' expr
```
Decorators are compile-time declarations; closed set; body-line declaration and `recur` rejected.
1. **D** one decorator per line, any order, each once, directly above the fn (comments/`##` may stand between); line breaks free inside `( )`; `acc`/`tail` stay ordinary names; new token `@`, no keyword.
2. **U** `@acc(…)` above the fn; an accumulator is not a parameter (not in signature, fn type, hover, arity, `_`, overload choice); works with `= expr`, block, `|` clauses.
3. **D** start value required; runs on each outside call, left to right, after param defaults and checks, in fn scope (may use params, `self`, earlier accs); type optional, checked every call if given.
4. **D** allowed on top-level, local, `pub` fns and methods; not on `overload` families (E0803, help "put the loop in a helper fn"), std headers, `def`, `let`, lambdas; clashes E0207; `_` E0804.
5. **U/D** own call = direct call resolving to the enclosing fn (`fib(…)`, `x |> fib(…)`, from lambdas/comprehensions/local fns inside; in method `m` of `t`: `x->m()` with `x` known `t`); everything else (other fns/modules, values like `let g = fib`, `map(xs, fib)`, unknown receivers) is an outside call and starts fresh.
6. **U** own calls set accs by keyword; from outside E0424 "`a` is an accumulator of `fib`; only `fib` sets it".
7. **D** tail own call: an omitted acc keeps its value.
8. **D** any other own call must name every acc (E0802); never changes a result silently; to restart pass start values or call through a value.
9. **D** args evaluated with the OLD values (`a=b, b=a + b` in any order); ordinary defaults: omitted = default again.
10. own calls in lambdas are never tail calls (name everything); useful to pass state down a tree; a partial `fib(_, a=a, b=b)` is an own call.
11. tail positions = M5's: body, `if` branches, `match`/clause arms, last block line; not operands (also right of `and`/`or`), args, literals, conditions, guards, `let`, `f(…)?`, defaults, start values.
12. **D** `@tail`: every own call must be a tail call, else E0801 (label "its result is still needed" / "by this operation"; help "carry the rest in an accumulator: `@acc(r = 1)`, then `fact(n - 1, r=…)`" — never invent the new expression). Works without `@acc`; no runtime meaning.
13. `@acc` does not imply `@tail` (tree functions need non-tail calls).
14. **U** only the fn reads accs, by plain name; lambdas/local fns capture the current value; escaping lambdas keep it.
15. **U** nothing returned automatically; several via `-> (int, int)` / record; callers write `r[0]` (no destructuring `let` yet).
16. immutable within a call; `let a = …` may shadow; the keyword `a=` still names the acc.

## S32 Strict function signatures — DECIDED; IMPLEMENTED (phase 4)
1. **D** `(P1, …, Pn) -> R` accepts an n-ary fn if each `Pi` fits param i (contravariant) and its result fits `R` (covariant), recursively; checked when the value is checked (param, `let`, field, result), not per call.
2. **U** not fully declared → rejected (R0204) + help; unannotated lambda param = `any`, unknown result too.
3. **U** `any` is the top type (`f: any -> R` may get any value, so `fn sq(x: int)` does not fit); "some type" = type variable. **D** expected-type vars accept anything; passed-fn vars instantiated (first use binds).
4. **D** error type of `T ! E` unchecked; records/classes by identity; aliases followed.
5. **D** lambda types from where it is written: argument of a known callee (not a built-in, not a family), record field, `let` annotation, default, fn result, surrounding fn type; through blocks/`if`/`match`/list/tuple/dict/`ok(…)`; own annotations win; union only if exactly one fn member of that arity; inherited types checked when the lambda runs.
6. **D** a `_` partial of a known callee has the callee's types.
7. **D** overload dispatch by arity; then the member's check is strict; a family as value fits if one member fits.
8. **D** calls through a declared fn type checked at compile time (also in nested fns that capture it: E0205, E0401, E0404); result known unless it may hold a record/class; keywords E0422.
9. **D** pattern `f: int -> int` matches by the same rules (undeclared lambda does not match).

## S33 `with` blocks and stateful context objects — DIRECTION DECIDED (all lines U); 2 and 5 superseded by S38; details PROV
1. `with EXPR as NAME, … [while COND]:` blocks; without `on` arms runs once and closes its objects; with `on` arms it waits.
2. Stateful context objects: classes with `on name(args) = …` lines (pure transitions state → next); ordinary values until a `with` opens them.
3. They stay accessible to nested called functions and objects as context.
4. They mark every field that changed from previous to new state.
5. A waiting `with` that is the last expression of an arm runs beside its parent; anywhere else the code waits (by position, no keyword).
6. Functions can be marked cached; rendering runs on every change cycle and is never cached.
7. No `@ref`.
Everything else (`@needs`, `@cached`, `later`, `from old`, `changed(…)`) is a proposal: `considerations/reactive-state.md` (archived).
S38 (2026-12-06): 1, 3, 4, 6, 7 kept; 2 → `@state` + `set`/`immediate_set` + `commit` hook; 5 → nested `with` inside a running body is a child loop, outside = root that blocks; `later` → `defer`, `from old` → `s.previous`, `@history(n)` → `keep`.

## S34 Text operators, slices, text patterns, format specs — DECIDED; IMPLEMENTED (phase 5)
Operator table, precedence, regex replacement, methods: `phase-5-text.md` (rules section). `?` stays postfix only. **U** `s[i]`, `x[a:b]` family (**D** by character, clamped, negative R0401, no step). **U** text patterns `'GET {path} HTTP/{v}' ~>` (whole string) and `re'(?<pct>\d+)%' ~>` (found; named groups bind) (**D** `{n: int}`/`float`/`str`; adjacent holes E0606). **U** format specs `'{x:>8.2}'` (**D** `[[fill] < > ^] [+] [0] [width] [,] [.digits] [x X b o e %]`, no space after `:`). **D** `=~`/`!~` dropped (E0101 with help).

## S35 Extension libraries and terminal — DECIDED; IMPLEMENTED (phase 6; live output research only)
1. **U** `libs/` = extension libraries in valo, separate from std; `print`/`io::read_line` stay plain. 2. **U** bare `import name` also searches a library path; **D** order std → `--lib DIR` → `VALO_PATH` → `libs/` beside main file and parents; first hit wins, std always wins. 3. **U** Rust part = std `env`, `tty` with `rustix`; **D** `env::get`, `tty::input/output/size/width/raw/read_key`. 4. **D** raw mode as callback `tty::raw(f)` always restoring (`with` may replace it); `ISIG` off, `OPOST` on. 5. **D** libraries `term`, `layout`, `prompt`; without support all text plain. 6. **U** prompt keys: Esc → `ok(none)`, Ctrl+C → `err('interrupted')`; multiselect Space selects, Enter confirms, arrows move. 7. **U** live output is research only.

## S36 Hook protocol, generic `def`, std `tree`, fuller std `json` — DECIDED; IMPLEMENTED (phase 7)
1. **U** built-ins/operators call user-type methods implicitly. **D** spelling = bare name served (`len iter contains get slice int float head last json`), symbols for operators (`fn +`, `fn [](k)`, `fn -()`); no `__len__`; wrong shape = E0705 (supersedes the C3 note on non-hooks).
2. **D** `iter() -> list<T>` shared fallback for comprehensions, `map filter reduce flat_map each head last sort min max`, `in`; list built-ins return plain lists; own methods win over the wrapped value; hook results checked (R0206).
3. **D** prelude `head`, `last`, `sort(xs, key=…)`, `min`, `max`.
4. **D** open: overridable `==`, reflected operators, user dict keys/hashing, lazy iterators, format-spec hook.
5. **U** generic `def name<T, …> as` for aliases, records, classes; **D** args required at use (`tree<int>`, else E0403), erased at runtime, methods may add type vars.
6. **U** std `tree`: immutable rose tree (`value: T`, `kids: list<tree<T>>`); binary/search trees wait for S18.
7. **U** `json::encode` keeps its name, no `stringify`. **D** `json::value`; `encode(…, sort_keys, ascii)`, `minify`, `indent`, `escape`, `unescape`, methods `at pointer set remove merge paths`; `json` hook for records/classes.

## S37 Commands `$(…)` / `$&(…)` and tasks — DECIDED (R14, 2026-12-05); phase 9
1. **U** `$(…)` replaces S23's backticks and **runs at once** → `proc::out ! err`. S23's argv rules stay inside: argv split at compile time on unquoted whitespace, `{expr}` = one argv element, `{*xs}` spreads `list<str>`, glued text one element, `'…'` groups words, no shell. **D** `|` between commands = pipeline (pipefail); `)` ends the command; balanced `( )` inside are literal text; escapes `\(` `\)` `\{` `\}` `\|` `\'` `\\`. **D** options (`timeout cwd env stdin allow_fail`) only through the function form `proc::run(argv, …)`; `$(…)` = `proc::run(argv)` with defaults. **D** S23 `out.status` renamed `code` (matches `$&`).
2. **U** `$&(…)` = background spawn (`cmd &`) → `proc::proc` handle. **U** fields are read as snapshots: `p->status()` → `proc::state(pid, stdout, stderr, is_running, code: int | none)`, `p->wait()` → `proc::out ! err`, `p->kill()` → `() ! err`. **D** still running at program end → SIGTERM, 1 s, SIGKILL.
3. **U** threads = worker VMs on OS threads; captured values deep-copied in, result copied back (Erlang-style); effects allowed.
4. **U** task handles as std functions, no keywords, no `async fn`, no colouring: `task::spawn(f) -> task<T>`, `wait`, `all`, `first`, `next`, `done`; **D** `task::map(xs, f, limit=…)` in valo. Revises live-output decision 14 (handles yes; `future<T>`/`await`/cancel-by-drop still no). **D** the program waits for every task before it ends; a task fault re-raises at its `wait`.

## S38 `@state`, loops, frames, `defer`, `on`, `immediate_set` — DIRECTION DECIDED (R15, 2026-12-06); phase 10
Full model, invariants and plan: `phase-10-state.md` (§3 model, §8 Q1–Q13 answers, F1–F8 defaults). **U** unless marked **D**.
1. `@state(keep=N)` on a `def` (record or class), N int literal 0…1024, default 0; `keep` belongs to the type. **D** the constructor returns `state<T>` (`current` = the record); fields named `current previous stack` are errors.
2. Optional hook `fn commit(prev: T | none) -> T ! err`: `self` = proposed value; may normalise or reject; once per state per apply; may not `set`/`immediate_set`/`defer`.
3. Reading: `s.current: T` (fixed for a whole frame), `s.previous: T | none` (compile error when keep = 0), `s.stack: list<T>` (`[current, …]`, ≤ keep + 1).
4. Changing only through `s->set(field=v, …)` (named fields; whole value `s->set(**v)`). Outside a loop it **returns a new state** (old current pushed into history, hook applied); inside a loop it **queues a change** and returns `()`; `defer s->set(…)` ≡ `s->set(…)`; arguments evaluated when applied (two `n = s.current.n + 1` in one frame add 2). **D** dropping the returned state outside a loop is an error; `immediate_set` outside a loop is an error.
5. `with EXPR as NAME, … [key=K] [while COND]:` opens a **loop**; **frame = tick** (no `frame` object): state fixed → body (top to bottom, every frame: immediate mode, Q1) → stack (deferred work, snapshot) → apply (all changes or none; hooks; at most one input event) → wake/sleep/end. One history entry per frame with a change. Without `on` and without sources it runs once (S33 1).
6. `defer EXPR` / `defer(after=s, key=k, when=t) EXPR` / block: deferred function on the loop's stack (`later` renamed). `key=` replaces the pending item with that key; `when=t` runs when task `t` ends, with its result. **D** `defer` directly in a body outside `on` is an error.
7. `s->immediate_set(…)` (replaces `flush`): drops the ready stack and every `set` change of the whole loop in this frame, applies only immediate changes, starts the next frame; timers not yet due, `when=` registrations, input and tasks survive. Callable in body, `on` blocks and deferred functions.
8. `on s.a, s.b if guard:` + block: comma = **AND** in the same frame; stacked `on` lines = OR (block runs once); fires on mount (frame 0: everything changed). Only directly in a `with` body. Change = total equality against the previous frame.
9. Errors (v1): a fault, `?` failure, `err` from a deferred function or hook, or a failing child loop closes the loop (children first, states in reverse) and the root `with` evaluates to that `err`; `on ! e:` later.
10. Sources are std states opened by `with` (`tty::keys`, `time::every`, `net::listen`, `fs::watch`); **D** event fields are pulses; one input event per frame, never dropped or merged.
11. Nested `with` inside a running body = **child loop** (identity: source site + order + `key=`; not reached → closed); outside any body = root, blocks.
12. No coroutines: long work goes to tasks (S37) and comes back with `defer(when=t) r => …`.
13. Hard keywords `with`, `on`, `defer`; existing uses renamed.
Rejected: `frame` object and `flush` (→ `immediate_set`); comma = OR (Vue); `on` inside `if`; coroutines/`async`; S33 2 transition lines; S33 5 placement rule.

## Lexer implementation notes (M1, PROV unless noted)
- Indentation: any consistent width; dedent must return to an earlier level (E0003).
- **U** 2026-12-02 tabs or spaces ("2 spaces default, support tabs and 4 spaces"): a file indents with spaces **or** tabs, never both; the first indented code line decides; a block indentation containing the other character = E0006 (secondary label on the deciding line); a tab counts one column; only lines starting a logical line are checked (lines in brackets, `|>` lines, comments, blanks may mix: formatter writes tabs for levels + spaces for alignment). Formatter `valo fmt --indent 2|4|tab` (default 2; LSP falls back to 2, Prettier refuses others).
- Int literals: decimal, `0x/0o/0b`; `_` only between digits; decimal leading zeros E0010 (hint `0o`), `0`/`00` allowed. Floats `1.5`, `2e3`, `1e-2`; `1.` + non-digit = int `1` then `.`. i64 range (`i64::MIN` = `-9223372036854775807 - 1`).
- Block's last line must be an expression (E0104, **U** for M2); file top level may end with `let`. `let _ = e` discards; `_` as a value E0206. `assert expr` is a `()` expression anywhere.
- **U** (M4–M5) top-level `fn` hoisted file-wide; later top-level `let` shadows from its line; two top-level fns one name E0207; fn body sees the binding in effect where written, else the first later `let` (read before it runs = runtime error). `()` is the unit expression and type. `int(x)`/`float(x)` return own type unchanged; `int` truncates toward zero.

## Open questions
Q-S21 match pattern details · Q-S22 negative indices · Q-S23 lazy streams · Q-S24 concurrency for many hosts · Q-S25 one-liner flags · Q-S26 filtering `T | none` (`filter_map` vs walrus vs comprehension; auto-wrap in `ok`: decided no) · Q-S27 overloading/imports/native modules (resolved except native modules). Status and pointers: `phase-8-backlog.md` 8.12.
