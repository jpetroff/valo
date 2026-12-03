# valo syntax decisions

Source of truth for concrete syntax. Consumed by AI agents; plan-mvp.md stays syntax-agnostic and defers here.
Status: `DECIDED` (user picked) · `PROVISIONAL` (assumed, not yet asked) · `OPEN` (next rounds).
Global style: Python-like, indentation blocks (INDENT/DEDENT/NEWLINE), no `;`, standard operators, expression-oriented (last expression of a block is its value), Pydantic-strict annotations.

## Round 1 — 2026-11-26

### S1 Calls and partial application — DECIDED
- Call: `f(a, b)`. Parens mandatory, comma-separated. No juxtaposition application. No auto-currying.
- Arity mismatch = error. Compile time when callee resolves to a known fn (E-code), else runtime. Hint: `use add(1, _) for a partial`.
- Partial application is explicit with `_` placeholder (Gleam/Scala): `add(1, _)`.
  - Desugar at compile time: `f(a, _, c)` → `(x) => f(a, x, c)` (a and c evaluated once, before the closure is built; bind to temps). Multiple `_` → params in left-to-right order.
  - `_` valid only as a direct call argument. Elsewhere `_` = wildcard pattern / discard.
- Pipe: `x |> f(a)` ≡ `f(x, a)`; `x |> f` ≡ `f(x)`. Value goes into the FIRST argument. If the call contains `_`, the piped value goes there instead (`x |> f(a, _)` ≡ `f(a, x)`).
- Pipe continuation lines: a line starting with `|>` continues the previous expression (lexer: suppress NEWLINE before a line whose first token is `|>`; also inside open brackets).
- Consequence for stdlib: data-FIRST argument order: `map(xs, f)`, `filter(xs, p)`, `reduce(xs, init, f)` with `f(acc, x)`.
- Consequence for VM: no PAP object, no over-application, nullary functions allowed (`read_line()`).

### S2 Named function definition — DECIDED
- Keyword `fn`. Inline Python-style param annotations, `->` return type.
- One-liner: `fn add(x: int, y: int) -> int = x + y` (PROVISIONAL: a single expression may continue on the next indented line after `=`).
- Block: the header line ends (no `:`), indented body below, value = last expression. (Changed 2026-11-28, user decision: the `:` after a fn header was removed entirely, not made optional — `fn f() -> int:` is E0101 "`fn` bodies do not use `:`", and the old inline form `fn f() -> int: expr` is gone, use `= expr`. The `:` after a fn header is RESERVED for a future meaning, e.g. a short form for declarations/overloads. A header with no `=` and no indented body is E0101 "expected `=` or an indented body"; that shape is reserved for declarations. `if:`/`elif:`/`else:` keep their `:`.)
  ```
  fn fact(n: int) -> int
      if n <= 1: 1
      else: n * fact(n - 1)
  ```
- Annotations optional or required: OPEN (plan Q8).
- No multi-clause / separate Haskell signature lines. Case analysis via `match`.

### S3 Lambdas — DECIDED (user override: `=>` not `->`)
- `x => x + 1`, `(a, b) => sum(a, b)`, `() => read_line()`.
- Optional param annotations inside parens: `(x: int) => x * 2` (PROVISIONAL).
- Block body: `=>` at end of line, then indented block (PROVISIONAL):
  ```
  handler = req =>
      body = req.body
      json.parse(body)
  ```
- Parsing: at expression start, `IDENT =>` (2-token lookahead) or `(` … matching `)` followed by `=>` (scan tokens to matching paren, no AST backtracking) → lambda; otherwise grouping/tuple.
- `->` is therefore NOT used for lambdas. `->` remaining uses: return type and function types only (match arms use `~>`, S7).

### S4 Type names — DECIDED (Python / Pydantic spelling)
- Scalars: `int`, `float`, `bool`, `str`, `bytes` (later); unit `()` (S9).
- (S27) Types are also namespaces before `::`; (S28) result names are lowercase.
- Generics with angle brackets: `list<int>`, `dict<str, int>`, `tuple<int, str>` (later). (Changed 2026-12-02, user decision; was Python-style `list[int]`. See S20.)
- Optional: `T | none` (spelling per S9). `none` is the empty value, does not inhabit every type; `let x: int = none` is a type error.
- Function types: `str -> int`, `(int, int) -> int`, `() -> str`. `->` is right-associative.
- Result type: `T ! error` (S10).
- Records: `def Name as` (S8).
- Namespace: types are lowercase and live in a separate type namespace (annotation positions only). Same name may also be a value (conversion fn `int('42')`, Python-like) → PROVISIONAL.
- Parser consequence: case does not distinguish types from values. Constructors (`Ok`, `Err`, user records/variants) capitalised by convention → OPEN whether enforced.

## Round 2 — 2026-11-26

### S5 Bindings — DECIDED (user: `let` + Rust-style shadowing)
- `let x = 1`, `let port: int = 8080`. Keyword mandatory for every value binding (top level and blocks).
- Shadowing allowed in the SAME scope and nested scopes: `let text = trim(text)` creates a new binding; RHS sees the previous one. Values stay immutable; closures keep the value they captured.
- No bare `x = 1` assignment form exists. `=` after `let` pattern / in `fn ... = expr` / in named args / field defaults only.
- Plan Q7 resolved → (b).
- PROVISIONAL: `let` with destructuring patterns (`let [a, b] = xs`, `let Disk(host=h) = d`) post-MVP; `let` is not recursive — recursion via `fn`.

### S6 Conditionals — DECIDED
- Block form, Python: `if c:` / `elif c:` / `else:`; each branch either inline after `:` or an indented block. It is an expression.
- Inline form, Haskell/ML: `if c then a else b`. Parser: after the condition, `then` → inline form, `:` → block form.
- PROVISIONAL: inline form has no `elif`; nest instead (`if a then x else if b then y else z`). `else` required whenever the value is used (plan D22).

### S7 Pattern matching — DECIDED (user: `~>` arm arrow)
- ```
  match parse_int(s):
      Ok(n) if n > 0 ~> n
      Ok(_) ~> 0
      Err(e) ~>
          log(e)
          -1
  ```
- `~>` is one lexer token (maximal munch). Guard: `pat if cond ~> expr`. Wildcard `_`. Block body: `~>` at end of line + indented block.
- Arrow summary (no overloading): `->` types only (return type, function types) · `=>` lambdas · `~>` match arms. SUPERSEDED in part by S30: `->` is also the method call in expressions.
- Patterns (PROVISIONAL): literals, `_`, names, constructors `Ok(x)`, list `[a, b, *rest]`, record `Disk(host=h)` / `{host, mount}`. Exhaustiveness checking post-MVP (plan M12). Extended by S29 (type tests, binding rule).

### S8 Type and record definitions — DECIDED (user: `def ... as`); aliases and records IMPLEMENTED (C1)
- PROVISIONAL (C1): `def` only at the top level; fields with and without default in any order; a default may use earlier fields; a constructor is not a value; `**` comes first in a constructor call, once; an alias and a fn may share a name, a record and a fn may not.
- `def` defines TYPES (structure/alias); `fn` defines functions. `as` introduces the body (replaces `:` to avoid colon stacking inside structure definitions).
- Record (Pydantic-style model): `def Name as` + NEWLINE + INDENT + field lines `name: type` or `name: type = default`.
  ```
  def Disk as
      host: str
      mount: str = '/'
      used_pct: int
  ```
- Alias / union on one line: `def MaybeInt as int | none`. Parser: after `as`, NEWLINE+INDENT → record body, else a type expression.
- Construction / update / validation: see S17. Access `d.used_pct`. Records immutable, no inheritance. ("No methods" is SUPERSEDED by S30.) Type names capitalised by convention (user's examples: `Disk`, `MaybeInt`) while builtin types stay lowercase.
- Tagged unions: see S18.
- Empty value spelling resolved in S9: `none` (user's `null` here is superseded).

## Round 3 — 2026-11-26

### S9 Literals and the empty value — DECIDED (user: lowercase `none`)
- `true`, `false`, `none`. All keywords lowercase, matching lowercase builtin types.
- Supersedes `None` (S4) and `null` (S8): optional type is `T | none`; `def MaybeInt as int | none`.
- Option has NO visible wrapper (Python/TypeScript style): a value of `int | none` is either an int or `none`. `none` does not inhabit `int`. No `Some(x)` constructor. `T | none | none` = `T | none`.
- PROVISIONAL: unit value and type `()` — what `print(...)` returns, displayed `()`.

### S10 Errors — DECIDED (Rust-style)
- (Names SUPERSEDED by S28: `ok`, `err`, type `err`.) Result constructors `Ok(v)`, `Err(e)`. Result type `T ! error` (`!` binds looser than `|`: `int | none ! error` = result of optional int). PROVISIONAL: `error` is a builtin record (message, context chain, span); user error types later (`T ! MyErr`).
- Postfix `expr?`: Ok(v) → v; Err(e) → return Err(e) from the enclosing `fn`. At top level, an unhandled Err exits 1 printing the context chain + trace.
- `context(r, 'msg')` (pipe form `r |> context('msg')`) adds a message to an Err chain; Ok passes through.
- PROVISIONAL: `?` binds to the whole pipe stage it ends: `x |> f(a)?` ≡ `f(x, a)?` (the pipe is rewritten to a call before `?` applies); outside pipes `?` is the tightest postfix like `.field` and calls.
- PROVISIONAL: `?` on `T | none` not allowed in MVP (use `match` or an `or_else`-style helper); revisit.

### S11 Operators — DECIDED (Python exactly)
- Logic: `and`, `or`, `not` (short-circuit, bool operands only).
- Comparison: `== != < <= > >=`, chaining `0 < x <= 100` (middle evaluated once).
- Arithmetic: `+ - *`, `/` true division ALWAYS float (`7 / 2 == 3.5`, the one implicit int→float conversion), `//` floor division (int,int → int), `%` floor modulo, `**` power, unary `-`.
- Other int/float mixing stays an error (`1 + 2.0` → error with conversion hint); plan D10.
- `+` also concatenates str+str and list+list (same types only).
- Pipe `|>` (S1) has the LOWEST binary precedence. Full precedence table (PROVISIONAL, Python order): `|>` < `or` < `and` < `not` < comparisons < `+ -` < `* / // %` < unary `-` < `**` (right-assoc) < postfix (call, `.field`, `[index]`, `?`).

### S12 Strings — DECIDED (`'{x}'` always on)
- Quotes: single only, `'…'` (changed 2026-11-29, user decision; was `"…"`). Same for raw, regex and (PROVISIONAL) triple-quoted strings and quoted words in command literals (S23). `"…"` is E0001 with a hint; `"` inside a string is an ordinary character and `\"` is not an escape.
- Every normal string literal interpolates: `'Disk {d.mount} on {d.host}'`. Any expression inside `{}`.
- Literal braces escaped: `\{` `\}`. Usual escapes `\n \t \' \\ \u{1F600}`.
- PROVISIONAL: raw strings `r'...'` — no escapes, no interpolation (use them for JSON templates and regexes to avoid escaping braces).
- PROVISIONAL: triple-quoted `'''...'''` multi-line, auto-dedented to the closing quote's indentation, interpolating; `r'''...'''` raw variant.
- PROVISIONAL: future command literals use the same `{}` interpolation, each `{}` = exactly one argv element.
- Lexer: string token with embedded expression segments; track brace depth; nested strings inside `{}` allowed.

## Round 4 — 2026-11-26

### S13 Required annotations — DECIDED (plan Q8 → b)
- Every `fn` parameter AND return type must be annotated. Missing → E0410 `parameter p of fn grade needs a type annotation, e.g. p: int` (return: `... needs a return type, e.g. -> int`).
- `let` annotations optional; lambda param annotations optional.
- Annotated values checked at runtime at fn entry/return (plan D13/M10).
- Generics: S20. PROVISIONAL: escape-hatch type `any`.

### S14 Collections — DECIDED (Python literals + `.key` on dicts); IMPLEMENTED (M8, C0)
- PROVISIONAL (C0): `.name` accepts keywords (`d.match`); dict keys are str, int, bool or tuples of these; `1` and `true` are different keys; `x in d` tests a key; a tuple type before `->` is written `tuple<A, B>`.
- List `[1, 2, 3]`, dict `{'host': 'nas', 'port': 22}` (keys are expressions), empty dict `{}`, tuple `(a, b)` / `(a,)`.
- Index: `xs[0]`, `d['k']` — missing key / out-of-range index = runtime error naming the path (`d.items[3]: index out of range (len 2)`). Safe lookup `get(d, 'k')` / `get(xs, i)` → `T | none`.
- `.key` sugar: on a dict, `d.key` ≡ `d['key']` (identifier-shaped keys only; others use `d['content-type']`). On a `def` record, `.field` is the field. SUPERSEDED by S26/S30: modules are not records (`json::parse`), methods use `->`; `.name` is data only, so it stays unambiguous.
- Parsed JSON: SUPERSEDED by S30 and `plan-post-mvp.md` C4: no builtin `json` type; std module `json` defines `json::value` and `json`. Was: objects → `dict<str, json>`, arrays → `list<json>`.
- PROVISIONAL: `range(a, b)` end-exclusive, `range(n)` = `range(0, n)`; `x in xs` membership operator (Python); no set literal in v1.
- Lambda vs tuple: `(a, b) =>` is a lambda, `(a, b)` without `=>` is a tuple (S3 lookahead).

### S15 Comprehensions — DECIDED (Python, alongside pipelines)
- List: `[expr for x in xs if cond]`, nested `for` clauses allowed: `[(h, p) for h in hosts for p in ports]`.
- Dict: `{k: v for x in xs if cond}`.
- Pure sugar, desugared in the compiler: single `for` → `map`(+`filter`), multiple `for` → `flat_map`. No VM support. Loop variables are fresh immutable bindings per element.
- `for` appears ONLY inside comprehensions; there are no `for`/`while` statements (iteration = recursion, pipelines, comprehensions).
- PROVISIONAL: destructuring in the loop target `for (h, p) in pairs`.

### S16 Modules and comments — DECIDED (Python import); qualification, visibility and module values SUPERSEDED by S26
- `import json`, `import std.proc as p`, `from text import lines, trim`, local file `import ./lib/disks` (path relative to the importing file, extension omitted; binds the last segment, `as` to rename).
- Calls on imports are qualified (`json.parse`) unless imported by name with `from`.
- A module evaluates to a record of its top-level `fn`/`def`/`let` bindings (Lua-style module = value). PROVISIONAL: everything top level is exported; `_name` = private.
- Prelude (no import needed, flat names): `print`, `len`, `map`, `filter`, `reduce`, `flat_map`, `range`, `get`, `int`, `float`, `str`, `Ok`, `Err`, `context`… (final list with stdlib design). Everything else via `import`. Plan Q14 → hybrid.
- Comments: `#` to end of line. First line `#!...` shebang allowed. PROVISIONAL: `##` doc comments attach to the next `fn`/`def`.
- MVP: only the prelude; `import` is post-MVP except as reserved keywords.

## Round 5 — 2026-11-26

### S17 Records: construct, copy-update, validate — DECIDED (Python `**` spread); names lowercase per S28, no statics per S30 (`Disk.validate` spelling reopened)
- Construct with keyword args: `Disk(host='nas', used_pct=91)`; fields with defaults may be omitted. PROVISIONAL: positional construction `Disk('nas', 91)` → E0420 (keyword-only, matches S19 spirit).
- Copy-update by spread: `Disk(**d, used_pct=95)`. DEVIATION from Python (which raises on duplicate kwargs): explicit keywords AFTER a spread override the spread's fields; explicit duplicate keywords (`a=1, a=2`) → error.
- Build from a dict: `Disk(**raw)` — strict checks, runtime error on mismatch (missing field, wrong type, PROVISIONAL: unknown extra key = error, Pydantic `extra="forbid"`).
- Non-crashing validation: `Disk.validate(raw)` → `Disk ! error` with field path in the message (`used_pct: expected int, got str ('91%')`). PROVISIONAL: a type name in value position is its constructor; `.validate` is a builtin pseudo-field on every `def` type.
- PROVISIONAL: `**` spread also in fn calls for keyword params: `run(cmd, **opts)`. Spreading a record into a dict: `dict(**d)`.
- No `with` keyword (rejected option).

### S18 Tagged unions — DECIDED (leading `|`); names lowercase per S28, patterns per S29
- Block form: `def Name as` + INDENT + lines starting with `|`:
  ```
  def Event as
      | Up(host: str)
      | Down(host: str, reason: str)
      | Maintenance
  ```
- One-line form: `def Shape as Circle(r: float) | Rect(w: float, h: float)`.
- Parser: after `def Name as` NEWLINE INDENT, first token `|` → union body, IDENT `:` → record body. On one line, a `|`-separated list where any member is `Name(fields)` or an undefined capitalised name → union of new variants; otherwise a type alias (`int | none`). PROVISIONAL rule: one-line form defines variants only if ALL members are new constructor names; mixing aliases and new variants → error.
- Variant fields use record field syntax (`name: type = default`). Fieldless variants are values (`Maintenance`).
- Construction: same rules as records (S17): `Down(host='nas', reason='ping')`. PROVISIONAL: patterns may be positional in declared field order (`Down(h, r)`) or keyword (`Down(host=h)`).
- Variant names live in the module namespace (Haskell style). PROVISIONAL: also reachable qualified as `Event.Up`.
- Closed set → `match` exhaustiveness checks (post-MVP).
- Generic unions with S20: `def Tree<T> as | Leaf | Node(left: Tree<T>, value: T, right: Tree<T>)`.

### S19 Arguments — DECIDED (defaults are keyword-only)
- Parameters without default = required, passed positionally. Parameters with default MUST be passed by name: `run('df -h', timeout=5)`; `run('df -h', 5)` → E0421 `timeout has a default and must be passed by name: timeout=5`.
- Required params after a defaulted one → E0423 (declaration order: required first).
- PROVISIONAL: required params may also be passed by name (`run(cmd='df')`), Python-like.
- Pipe and `_` placeholder act on positional (required) params only: `cmd |> run(retries=2)` ≡ `run(cmd, retries=2)`.
- Default expressions evaluated at each call (callee side), may reference earlier params. No Python shared-mutable-default footgun (values are immutable).
- PROVISIONAL (implementation constraint, visible to user): keyword args require a statically known callee (top-level/local named fn, native, record/variant constructor, immutable binding of those). Keyword args to an unknown function value → E0422. Lambdas have no defaults.

### S20 Generics — DECIDED (angle brackets; was PEP 695 `[T]` until 2026-12-02)
- `fn first<T>(xs: list<T>) -> T | none`, `fn swap<A, B>(p: (A, B)) -> (B, A)`.
- (Changed 2026-12-02, user decision: `<…>` replaces `[…]` for type arguments and type variables everywhere.) Unambiguous because types are parsed only in type positions (after `:`/`->`/`def … as`, and right after `fn NAME`); no expression takes type arguments, so `a < b > c` stays a comparison chain. No `>>` token exists, so `dict<str, list<int>>` needs no splitting; a `>=` that closes a type (`let xs: list<int>= []`) is split into `>` `=` by the parser (`close_angle`). The old `[…]` spelling is E0101 with a hint. `<`/`>` do not join lines the way brackets do, so type arguments stay on one line.
- Generic types: `def Page<T> as` + fields; use `Page<int>`.
- Type vars must be declared; undeclared names in types → E0402. Tuple types `(A, B)`.
- MVP: type vars accepted, checked only for outer shape (S13); full checking with HM inference later.

### S21 Nested functions — PROVISIONAL (assumed, not asked)
- `fn` allowed inside `fn` bodies; may be self-recursive; closures capture by value (plan D5). Local mutual recursion unsupported in MVP (plan Q16).

## Round 6 — 2026-11-26

### S22 Effects — DECIDED (inferred, no marker)
- No `io`/`pure` keyword. The compiler infers an effect bit per fn: io if it (transitively) calls an io native (files, processes, network, clock, env, randomness, stdin/stdout). Fixpoint over the call graph; calls through unknown fn values count as "maybe io".
- Not a restriction: pure code may call io code. Guarantees for `--dry-run`, `--trace`, `--record`, `--replay` come from the RUNTIME: every io native goes through the host effect handler, regardless of inference.
- Tooling: `valo check --effects` lists each fn as `pure` / `io (via run, read_file)`. Diagnostics may mention it (e.g. "this test calls io fn disk; mock it").
- PROVISIONAL: inference results stored in bytecode debug info for traces; possible later opt-in `pure fn` assertion if wanted (not planned).

### S23 Command literals — DECIDED (backticks)
- `` `ssh {host} df -P {mount}` `` builds a `cmd` VALUE; nothing runs until `run(c)`.
- Split into argv at COMPILE time on unquoted whitespace. Each `{expr}` is exactly one argv element (no word-splitting, no globbing). `{*xs}` spreads a `list<str>` into separate elements. Text glued to an interpolation stays one element: `--name={n}` → one arg.
- PROVISIONAL: inside backticks, `'...'` groups words into one literal arg (`` `grep 'two words' f` ``); no other shell metacharacters (`> < & ; * $`) have meaning — they are literal text. Escapes `\`` `\{` `\}`.
- PROVISIONAL: interpolated non-str values converted with `str()` (int, float, bool); lists only via `{*xs}`; other types → error.
- `run(c, timeout: int = 30, allow_fail: bool = false, stdin: str | none = none, env: dict<str, str> = {}, cwd: str | none = none) -> out ! error` (defaults keyword-only, S19). `out` record: `status`, `stdout`, `stderr`, `duration`.
- Non-zero exit → `Err` (message has command, status, stderr tail) unless `allow_fail=true`.
- Process pipe: `c1 | c2` combines cmd values into a pipeline cmd; `|` in EXPRESSIONS is defined only for `cmd` (type syntax `|` unaffected). Pipeline fails if any stage fails (pipefail by default).
- Lexer: backtick literal token with argv segments + interpolation segments (reuses S12 interpolation machinery).

### S24 Regex — DECIDED (`re'...'`); IMPLEMENTED (T2, T4; see S34)
- `re'...'`: raw (no escape processing, like `r''`), validated and compiled at compile time; invalid regex = compile error with span. Flags inline: `re'(?i)error'`. PROVISIONAL engine: `regex` crate syntax (no backreferences/lookaround; `fancy-regex` later if needed).
- (SUPERSEDED by S34: `s \? r`.) `s =~ r` → bool (unanchored search, Perl semantics; anchor with `^ $`). PROVISIONAL `!~` negation.
- In `match`, a regex is a pattern: matches if found; named groups bind as variables of type `str` (optional groups → `str | none`). Arm order matters as usual.
- Functions (prelude or `text` module, provisional names): `find(s, r) -> match_ | none`, `find_all(s, r) -> list<str>`, `captures(s, r) -> dict<str, str> | none`, `replace(s, r, repl)`, `split(s, r)`.
- PROVISIONAL: no interpolation inside `re'...'` in v1 (avoid regex injection); build dynamic regexes with `regex(str) -> regex ! error`.

### S25 Tests — DECIDED (separate test files)
- Tests live only in `*_test.vl` files, which import the module under test. `valo test [path]` discovers them.
- Inside test files: `test 'name':` + indented block; `assert expr` (on failure prints both sides of a top-level comparison + span); PROVISIONAL `mock name = fn_value` inside a test block replaces an io native or io fn for that test only (implemented via the effect handler / global rebinding in the test runner).
- `test` blocks in non-test files → compile error. Test files are never run by `valo run`.
- Depends on imports (S16) → post-MVP. PROVISIONAL: `assert` is also usable in normal code (runtime error on failure) — candidate for the MVP since golden tests benefit.

## Round 7 — 2026-11-28 (not implemented; milestones in `plan-post-mvp.md`)

Lines marked PROVISIONAL are agent defaults, approved with the plan but not chosen one by one by the user.

### S26 Modules — DECIDED (supersedes parts of S16); IMPLEMENTED (I3) except types and std headers
- Private by default; `pub fn` / `pub def` / `pub let` export. No `_name` rule, no `extern`.
- `::` qualifies: `json::new(x)`, type `json::value`. Resolved at compile time; a module is not a value.
- Short form: a `pub` item named like its module may drop the repetition: `json::json` → `json`.
- PROVISIONAL: the short form covers types, fns and lets; it matches the module's own name and follows `as` (`import ./lib/json as j` → `j`, `j::new`).
- PROVISIONAL: `import ./a/b`, `import name`, `as`, `from … import a, b as c`; imports first in the file; no glob; no re-export of imports; by-name collisions are errors; imported files hold only imports, `fn`, `def`, `let`; cycles are errors.
- PROVISIONAL: a body-less `pub fn` is legal only in embedded std headers (declares a Rust native).

### S27 Namespaces — PROVISIONAL
- Names before `::` (modules, built-in types) are separate from values: `let str = 5` does not break `str::…`. Built-in type names are reserved as module and type names.
- (IMPLEMENTED: I2, I3.) `int::parse`, `float::parse`, `fs::read`, `fs::write`, `io::read_line` replace `parse_int`, `parse_float`, `read_file`, `write_file`, `read_line`.
- Known cost: a future slice `xs[a::b]` would lex as a path.

### S28 Lowercase names — DECIDED
- Types, classes and result constructors are lowercase: `ok`, `err`, type `err` (replaces `Ok`, `Err`, `error`; also ends the "capitalised by convention" notes in S4 and S8). IMPLEMENTED (I0).
- Consequence: no separate `error('msg')` constructor (S10); `err('msg')` builds the result. Record payloads: decide with C1.

### S29 Overloads, match arms, clauses — DECIDED
- (IMPLEMENTED: O1.) `overload fn` adds a member to a closed, same-module family (rules: plan O1). No body-less family declarations.
- (IMPLEMENTED: O2.) Type-test pattern `n: int ~> …` (chosen over `int?(n)`); same type syntax as annotations.
- (IMPLEMENTED: O3.) Clauses: indented `| pat, pat ~> expr` under a fn header.
- PROVISIONAL: `_: int`; nesting `ok(n: int)`; guard after the type; after `:` a `|` belongs to the type; a bare name always binds; fieldless variants need `up()`.

### S30 Classes — DECIDED (supersedes parts of S7, S8, S14); IMPLEMENTED (C2, C3)
- PROVISIONAL (C2): no `pub`/`overload` before a method; a class is not accepted where its base type is; its constructor is an ordinary function; a field and a method may share a name; unknown receivers take no keyword arguments.
- `fn` lines in a `def` block are methods. `self` is implicit: not declared, not an argument, always available.
- `x->m(a)` calls the method found through the type of `x`. `.` is data only. No static methods: use module fns.
- `def name as T` with a method block = distinct type over T, delegating to T; `name(x)` wraps. Without a block = alias.
- Operators as methods: `fn +(other: vec) -> vec` (PROVISIONAL spelling; left operand only). (IMPLEMENTED: C3, `+ - * / // % ** < <=`; `>`/`>=` are the swapped `<`/`<=`; `==` and unary `-` are not overridable.)
- (IMPLEMENTED: C3.) Built-in types have methods (`s->trim()`, `xs->append(x)`, `d->keys()`), which replace the flat `trim split lines join append reverse contains str_len keys values`. Hooks: `str` (print, `str(x)`, interpolation, nested too), `len`.
- (IMPLEMENTED: C4.) Std module `json`: `json::value`, class `json`, `json::new`, `json::parse`, `json::encode`.
- PROVISIONAL (C3): flat `flat_map`, `dict` stay; `str`/`len` with required parameters are no hooks; `int(x)`/`float(x)` read a wrapped number.
- PROVISIONAL: `_` and pipes see declared arguments only: `data->get(_)`, `k |> data->get()`; `_->m()` unsupported.

## Round 8 — 2026-11-29 (milestones in `plan-stage-3.md`)

### S31 Accumulators (`@acc`) and checked tail recursion (`@tail`) — DECIDED; IMPLEMENTED (A1–A4)
Marks: **U** = chosen by the user, **D** = agent default, approved with the plan (2026-11-29) but not chosen one by one.
Decorators are compile-time declarations, not functions that wrap functions; the set is closed. A declaration line in the body and `recur` are rejected.

```
decorated := (decorator NEWLINE)+ ('pub')? 'fn' …            # same indentation as the fn
decorator := '@' 'tail' | '@' 'acc' '(' acc (',' acc)* ','? ')'
acc       := NAME (':' type)? '=' expr
```
#### Declaration
1. **D** One decorator per line, any order, each at most once, directly above the fn (no blank line rule; comments and `##` may stand between).
   Line breaks are free inside `( )`. `acc` and `tail` are ordinary names elsewhere (goldens use `acc` as a parameter and a type). No new keyword; new token `@`.
2. **U** Declared with `@acc(…)` above the fn. An accumulator is not a parameter: not in the signature, fn type, hover, arity, `_` or overload choice. It works with all bodies:
   `= expr`, block, `|` clauses.
3. **D** The start value is required. It runs on **each outside call**, left to right, after parameter defaults and checks, in the scope
   of the fn: it may use parameters, `self` and earlier accumulators. The type is optional, as for `let`; if given, checked on every call (D13).
4. **D** Allowed on top-level, local and `pub` fns and methods. Not on `overload` families (the dispatcher passes public arguments only; E0803,
   help: "put the loop in a helper fn"), std headers, `def`, `let`, lambdas. Clashes with parameters or each other: E0207. `_`: E0804.

#### Own calls
5. **U/D** An **own call** is a direct call that resolves to the enclosing fn: `fib(…)`, piped `x |> fib(…)`, also from lambdas, comprehensions and
   local fns written inside it. In a method `m` of type `t`: `x->m(…)` if `x` is known to be a `t` (C2).
   Everything else is an **outside call** and starts fresh: other functions, other modules, values (`let g = fib`, `map(xs, fib)`), unknown receivers.
6. **U** Own calls may set accumulators by keyword. From outside that is E0424 with the help "`a` is an accumulator of `fib`; only `fib` sets it".
7. **D** **Tail own call:** an omitted accumulator keeps its current value. `fib(n - 1)` continues.
8. **D** **Any other own call** must name **every** accumulator, else E0802. Both readings are plausible there (start over, or carry on), so
   the author writes which. Moving a call in or out of tail position can thus give an error, but never changes the result silently.
   To start over: pass start values (`fib(3, a=0, b=1)`) or call through a value (`let g = fib`).
9. **D** Arguments are evaluated as in any call, with the OLD values, then the callee gets its own: `a=b, b=a + b` is correct in any order.
   Ordinary defaulted parameters are unchanged: omitted = default again (S19).
10. Own calls in lambdas are never tail calls of the fn, so they name everything. Useful for passing state **down** a tree:
    `map(kids, k => walk(k, depth=depth + 1))`. A partial `fib(_, a=a, b=b)` is an own call too.
11. Tail positions are those of M5 (`FuncState::expr_at`): body, `if` branches, `match`/clause arms, last line of a block. Not: operands (also right of
    `and`/`or`), call arguments, literals, conditions, guards, `let`, `f(…)?`, defaults, start values.

#### `@tail`
12. **D** Every own call in the fn must be a tail call, else E0801. Works without `@acc`. No run-time meaning: tail calls are already guaranteed.
    ```
    error[E0801]: `fact` is `@tail`, but this call is not the last thing it does
     3 │     else: n * fact(n - 1)
       │           ─── ────┬─────
       │            │      ╰─ its result is still needed
       │            ╰─ by this operation
     Help: carry the rest in an accumulator: `@acc(r = 1)`, then `fact(n - 1, r=…)`
    ```
    The help must not invent the new expression: moving `n * …` is only valid for associative operations.
13. `@acc` does not imply `@tail` (tree functions need non-tail calls; plan Q3).

#### Reading and returning
14. **U** Only the fn reads accumulators, by plain name. Lambdas and local fns inside capture the current value (D5); an escaping lambda keeps it.
15. **U** Nothing is returned automatically. Several: `-> (int, int)` and `(a, b)`, or a record. `let (x, y) = …` does not exist (S5), so callers
    write `r[0]`. Destructuring `let` is the natural companion, separate work.
16. Immutable within one call (S5). `let a = …` may shadow one; the keyword `a=` still names the accumulator.

#### More examples
```
@tail
@acc(r = 1)
fn fact(n: int) -> int = if n <= 1 then r else fact(n - 1, r=r * n)

@acc(i = 0, total = 0, top: int | none = none)
fn stats(xs: list<int>) -> (int, int | none)
    if i == len(xs): (total, top)
    else: stats(xs, i=i + 1, total=total + xs[i], top=larger(top, xs[i]))

@acc(out = [])
fn read_all() -> list<str>                     # `import io`
    match io::read_line():
        none ~> out
        s ~> read_all(out=out->append(s))

def tree as
    v: int
    left: tree | none = none
    right: tree | none = none
    @acc(total = 0)
    fn sum() -> int
        let t = total + self.v
        let l = match self.left:
            x: tree ~> x->sum(total=t)         # not a tail call: names every accumulator
            _ ~> t
        match self.right:
            x: tree ~> x->sum(total=l)         # tail call
            _ ~> l
```

## Round 9 — 2026-11-29 (milestones in `plan-stage-4.md`)

### S32 Strict function signatures — DECIDED; IMPLEMENTED (F0–F4)
Marks: **U** = chosen by the user, **D** = agent default, approved with the plan (2026-11-29) but not chosen one by one.
Supersedes "function types by arity only" (D13/M10). No new syntax.

1. **D** `(P1, …, Pn) -> R` accepts a function that takes `n` arguments, if each `Pi` fits its parameter `i` (contravariant) and its result fits `R`
   (covariant). Function types inside are compared the same way. Checked when the value is checked (parameter, `let`, field, result), not per call.
2. **U** A function whose types are not fully declared is rejected (R0204), with a help to annotate it. An unannotated lambda parameter counts as
   `any`, an unknown result too.
3. **U** `any` is the top type: `f: any -> R` may be called with any value, so `fn sq(x: int) -> …` does not fit. "Some type" is a type variable.
   **D** A type variable of the *expected* type accepts anything (S20 MVP); those of the *passed* function are instantiated (first use binds).
4. **D** The error type of `T ! E` stays unchecked. Records and classes compare by identity, aliases are followed.
5. **D** A lambda takes its types from where it is written: argument of a known callee (not a built-in, not a family), record field, `let` annotation,
   default, `fn` result, function type around it. Through blocks, `if`, `match`, list, tuple, dict and `ok(…)`. Its own annotations win.
   In a union: only if exactly one member is a function type of that arity. Inherited types are checked when the lambda runs.
6. **D** A `_` partial of a known callee has the callee's types.
7. **D** Overload dispatch stays by arity; then the member's own check is strict. A family passed as a value fits if one member fits.
8. **D** Calls through a value with a declared function type are checked at compile time, also in nested fns that capture it (E0205, E0401, E0404),
   and their result type is known, unless it may hold a record or class (a generic body may not keep its promise, S20). Keywords stay E0422.
9. **D** The pattern `f: int -> int` matches by the same rules, so an undeclared lambda does not match it.

## Round 10 — 2026-11-30 (research and open decisions in `considerations-reactive-state.md`)

### S33 `with` blocks and stateful context objects — DIRECTION DECIDED (user); details PROVISIONAL; not implemented
Every line is **U** (chosen by the user). Everything not listed here, including `@needs`, `@cached`, `later`, `from old` and `changed(…)`, is a proposal.
1. `with EXPR as NAME, … [while COND]:` blocks. Without `on` arms a block runs once and closes its objects; with `on` arms it waits. (S17 rejected `with` for copy-update only.)
2. Stateful context objects: classes with `on name(args) = …` lines, pure transitions from state to next state. Ordinary values until a `with` opens them.
3. They stay accessible to nested called functions and objects as context.
4. They mark every field that changed on the transition from previous to new state.
5. A waiting `with` that is the last expression of an arm runs beside its parent; anywhere else the code waits. By position, no keyword.
6. There is a way to mark a function as cached. Rendering runs on every change cycle and is never cached.
7. No `@ref` (hidden references).

## Round 11 — 2026-12-01 (milestones in `plan-stage-5.md`)

### S34 Text operators, slices, text patterns, format specs — DECIDED; IMPLEMENTED (T1–T5)
Marks: **U** = chosen by the user, **D** = agent default, approved with the plan (2026-12-01) but not chosen one by one.
Supersedes `=~` / `!~` of S24. `?` stays postfix only: `x??`, `x?(1)`, `x? [0]`, `x ? - 1` are valid programs.

| Form | Meaning | Operands | Result |
|---|---|---|---|
| `s \ p` (U) | split | `str` by `str`, `regex`, or `int` = chunks of n characters, last may be shorter (D) | `list<str>` |
| `xs \* p` (U) | join; a list of separators cycles **between** elements, so `xs \* p` ≡ `xs \* [p]` | `list<str>` by `str` or non-empty `list<str>` | `str` |
| `a \? p` (U) | found anywhere? | `str` or `list<str>` by `str` or `regex` | `bool` |
| `a \?? p` (U) | all matches of a str; all **matching elements** of a list (D) | same | `list<str>` |
| `s \- p` (U) | remove all | `str` by `str` or `regex` | `str` |
| `s \/ (p, r)`, `s \/ {k: v}` (U) | replace all; a dict replaces all keys in one pass, longest key first (D) | `r`: `str`, or `str -> str` called with the match | `str` |
| `s * n`, `xs * n` (U) | repeat; `n <= 0` is empty (Raku), so `' ' * (w - len(s))` pads | `str` or `list` by `int`; `n * s` is R0201 with a help | same type |

- Precedence (U): `\ \* \?? \- \/` and `*` are 20/21, left. `\?` (D) is 8/9 like `in` and does not chain, so `not s \? p` is `not (s \? p)`.
- `\?` on a list is elementwise (substring or regex); equality stays `x in xs`. With a regex, `\??` returns whole matches, never groups (S24; avoids Python's `findall` surprise).
- With a regex `p`, a str `r` may use `$1`, `${name}`, `$$`. An unknown group is R0206 (the crate silently inserts nothing). With a str `p`, `r` is literal.
- Empty separator is R0206, help `s \ 1` for characters. The operands may be classes over `str`/`list` (`Value::unwrapped`). Not overridable by methods in v1.
- S24 changes (D): `=~` and `!~` are dropped for `\?`; E0101 with the help "write `s \? p`" / "`not s \? p`".
- Methods (D): every operator has one: `split`, `join`, `matches`, `find_all`, `remove`, `rewrite`. Also `s->replace(p, r)`, `s->captures(r) -> list<str | none> | none` (index 0 = whole match), `words`, `starts_with`, `ends_with`, `upper`, `lower`.

```
line \ ',' \* ';'                          # (line \ ',') \* ';'
'[' + xs \* ', ' + ']'
text \?? re'\d+' |> map(int::parse)
log->lines() \?? 'error'                   # grep
['one', 'two', '2'] \* ['~', ' ']          # 'one~two 2'
path \- '.vl' + '.txt'
text \/ (re'(\w+)=(\w+)', '$2=$1')
'| ' + '-' * 20
```

- **U** `s[i]`, `x[a:b]`, `x[a:]`, `x[:b]`, `x[:]` on str and list (**D**: by character, upper bounds clamped, negative R0401, no step).
- **U** Text patterns: `'GET {path} HTTP/{v}' ~>` matches the whole string; `re'(?<pct>\d+)%' ~>` matches if found, named groups bind (**D**: `{n: int}`, `float`, `str`; adjacent holes E0606).
- **U** Format specs `'{x:>8.2}'` (**D**: `[[fill] < > ^] [+] [0] [width] [,] [.digits] [x X b o e %]`; no space after `:`).

## Round 12 — 2026-12-01 (milestones in `plan-stage-6.md`)

### S35 Extension libraries and terminal support — IMPLEMENTED (L1–L4, L6); live output is research only (L5)
Marks: **U** = the user asked for it or picked it from options, **D** = agent default in the plan, not chosen one by one.

1. **U** `libs/` holds extension libraries written in valo, separate from the std modules. `print` and `io::read_line` stay plain.
2. **U** A bare `import name` also searches a library path. **D** Order: std module, `--lib DIR`, `VALO_PATH`, `libs/` beside the main file and in its parents. First hit wins, std always wins.
3. **U** Rust part: std modules `env` and `tty`, with `rustix`. **D** `env::get`, `tty::input`, `tty::output`, `tty::size`, `tty::width`, `tty::raw(f)`, `tty::read_key`.
4. **D** Raw mode is a callback, `tty::raw(f)`, that always restores the terminal; `with` (S33) may replace it. `ISIG` is off in it, `OPOST` stays on.
5. **D** Libraries: `term` (colour, support, `ask`), `layout` (boxes, tables, columns), `prompt` (selectors). Without support all text is plain.
6. **U** `prompt::select` / `multiselect`: Esc gives `ok(none)`, Ctrl+C gives `err('interrupted')`. In a multiselect Space selects, Enter confirms, arrows move.
7. **U** Live output is research only: `considerations-live-output.md`.

## Round 13 — 2026-12-03 (milestones X0–X5 in `plan-stage-7.md`)

### S36 Hook protocol, generic `def`, std `tree`, fuller std `json` — DECIDED; IMPLEMENTED (X1–X5: hook protocol, generic `def`, `json`, `tree`, docs and tooling)
Marks: **U** = the user asked for it or picked it from options, **D** = agent default in the plan, not chosen one by one.

1. **U** Built-ins and operators call methods of user types implicitly (Python's dunder idea). **D** Spelling: the bare name of the built-in served (`len`, `iter`, `contains`, `get`, `slice`, `int`, `float`, `head`, `last`, `json`), symbols for operators (`fn +`, new `fn [](k)` for `v[k]`, new `fn -()` for unary minus). No `__len__`. Supersedes the S30/C3 note "`str`/`len` with required parameters are no hooks": a method named like a hook with the wrong shape is **E0705**.
2. **D** `iter() -> list<T>` is the shared fallback for comprehensions, `map filter reduce flat_map each head last sort min max` and `in`. Results of list built-ins stay plain lists. Own methods win over the wrapped value. Hook results are checked (R0206).
3. **D** New prelude natives `head`, `last`, `sort(xs, key=…)`, `min`, `max`.
4. **D** Open, not in this stage: overridable `==` (S30 stays), reflected operators (`2 * v`), user dict keys / hashing, lazy iterators, a format-spec hook.
5. **U** Generic `def name<T, …> as` for aliases, records and classes (S20). **D** Arguments required at use (`tree<int>`, else E0403); erased at run time; methods may have their own type variables.
6. **U** Std module `tree`: an immutable rose tree only (`value: T`, `kids: list<tree<T>>`). Binary and search trees wait for tagged unions (S18).
7. **U** `json::encode` keeps its name; no `stringify`. **D** `json::value` is the JSON value type; additions: `encode(…, sort_keys, ascii)`, `minify`, `indent`, `escape`, `unescape`, class methods `at`, `pointer`, `set`, `remove`, `merge`, `paths`; the `json` hook for records and classes.

## Implementation notes from M1 (PROVISIONAL, chosen while building the lexer; not yet confirmed by the user)
- Indentation: any consistent width; dedent must return to an earlier level (E0003).
- Tabs or spaces (changed 2026-12-02, requested by the user: "2 spaces default, support tabs and 4 spaces"): a file indents its blocks with spaces **or** tabs, never both. The first indented code line decides; a block indentation containing the other character (alone or mixed in) = E0006 ("tab in indentation; this file indents with spaces", secondary label on the deciding line). A tab counts one column (`lexer::indent_width`), sound because the file never mixes. Only lines that start a logical line are checked: lines in brackets, `|>` lines, comment and blank lines may mix (the formatter writes tabs for levels + spaces for alignment there). Before: spaces only, any tab in indentation = E0006. Formatter: `valo fmt --indent 2|4|tab` (default 2); no other widths (LSP falls back to 2, Prettier refuses).
- Integer literals: decimal, `0x`/`0o`/`0b` (Python); `_` separators only between digits (`1_000`, not `1__0`/`_1`/`1_`); decimal leading zeros rejected (`007` = E0010, hint `0o`), `0`/`00` allowed (Python).
- Float literals (lexed now, used in M3): `1.5`, `2e3`, `1e-2`; `1.` followed by a non-digit is int `1` then `.`.
- No unary `+`. `-2 ** 2` = `-(2 ** 2)`, `2 ** -1` allowed (Python).
- `int` range is i64; the literal `9223372036854775808` is out of range (E0002) even after `-`, so `i64::MIN` is written `-9223372036854775807 - 1`.

## Implementation notes from M2–M3 (PROVISIONAL, chosen while building; not yet confirmed by the user)
- Block form of `if` (S6): after an inline branch, `elif`/`else` on the next line at the same indentation continue the `if` (`if c: 1` NEWLINE `else: 2`). Branches can mix inline and indented forms.
- Block form of `if`, readability indent (added 2026-12-02, requested by the user): the `elif`/`else` lines may instead all stand at one deeper indentation (`let top = if a: x` / `    elif b: y` / `    else: z`); same meaning, the chain ends where the indentation does. With block arms the deeper level lies between the `if` line and the arm bodies. Lexer: an `elif`/`else` line between two open levels pushes its width + INDENT instead of E0003. Parser: `[NEWLINE] INDENT` before the first `elif`/`else` opens the chain, its DEDENT closes it. Mixed indentation within one chain is E0101 ("not lined up"); another line at the chain's indentation is E0101; an indented `else` binds to the innermost `if`. The inline `then`/`else` form does not continue across lines. An expression that ended with a DEDENT (block or indented chain) takes no more infix operands (before, `if…:` block + next line `-1` was parsed as a subtraction).
- A block's last line must be an expression (E0104) — user-confirmed for M2; the top level of a file may end with `let`.
- `let _ = expr` evaluates and discards; `_` used as a value is an error (E0206).
- `assert expr` is an expression of type `()` usable anywhere an expression is (plan D29).

## Implementation notes from M4–M5 (PROVISIONAL unless marked user-confirmed)
- USER-CONFIRMED: a top-level `fn` is visible in the whole file (hoisted); a later top-level `let` of the same name shadows it from that line on; two top-level `fn`s with the same name are an error (E0207).
- USER-CONFIRMED: a fn body sees the top-level binding in effect where the `fn` is written; if there is none yet, the first later `let` of that name (forward reference; reading it before it runs is a runtime error).
- USER-CONFIRMED (for now): required params cannot be passed by name (S19 provisional item deferred); a keyword naming a required param is an error with the hint "pass `x` by position". (Record constructors are the exception: keyword-only, `plan-post-mvp.md` C1.)
- Trailing commas allowed in parameter lists, argument lists and type-variable lists (Python).
- `()` is the unit expression as well as the unit type.
- One-liner `fn f(…) -> T =` may put its single expression on the next, indented line (S2 provisional, as in the composite example's `sum_sq_even`).
- `int(x)` / `float(x)` return a value of their own type unchanged; `int` truncates toward zero.
- A positional argument after a keyword argument is a syntax error (Python).
- `x |> (y |> f)` calls the computed function `(y |> f)` with `x`; only a plain call on the right of `|>` receives the value as its first argument.

## Implementation notes from M6 (PROVISIONAL, chosen while building; not yet confirmed by the user)
- A lambda body after `=>` extends as far as possible (lowest precedence, like JS arrows): `x => x + 1 |> f` is `x => ((x + 1) |> f)`. Parenthesise the lambda to stop it earlier.
- `=>` at the end of a line opens an indented block body (S3). Inside brackets line breaks are ignored, so a block-bodied lambda cannot be written directly as a call argument; bind it with `let` first.
- Lambda parameters may be `_` (value ignored). Lambda parameters cannot have defaults (E0101).
- A local `fn` is visible from its own line to the end of its block (not hoisted like top-level fns); using it earlier is E0201, and a local fn using a later local fn is E0204.
- In a pipe, the value fills the FIRST `_` of the right-hand call; further `_` keep it a partial: `x |> f(_, _)` ≡ `f(x, _)`.
- A lambda bound by `let` is named after the binding in traces (`<fn sq/1>`); other lambdas `<lambda@line:col>`, partials `<partial f@line:col>`.

## Implementation notes from M7 (PROVISIONAL, chosen while building; not yet confirmed by the user)
- A string ends on its line (no multi-line `'…'`; triple quotes stay provisional, S12). An interpolation `{…}` must also close on its line.
- Escapes: `\n \t \r \0 \' \\ \{ \} \u{…}` (1–6 hex digits); any other `\x` is an error. A lone `}` in string text is a literal `}` (only `{` must be escaped).
- Raw strings `r'…'` have no escapes at all, so they cannot contain `'`.
- `print(x, end='\n')`: keyword `end` (Python); strings print without quotes, but show quoted inside other values and in error messages (`left: 'a'`).
- `?` binds like a call (`1 + f(x)?` = `1 + (f(x)?)`); after a pipe stage it applies to the whole stage (S10).
- A top-level line whose value is an `Err` stops the program (unhandled Err), as if it ended with `?`; other values of top-level lines are discarded.
- `or_else(x, default)`: `default` when `x` is `none` or an `Err`, the inner value of an `Ok`, else `x`. `unwrap(x)`: inner value of `Ok`, error for `Err`/`none`, else `x`.
- `parse_int(s)` / `parse_float(s)` ignore surrounding whitespace and return `none` when `s` is not a number. `read_file`/`write_file` errors are `Err('cannot read \'path\': file not found')`-style messages (str payload until the `error` record exists).

## Implementation notes from M8 (PROVISIONAL unless marked user-confirmed)
- Lists: `[1, 2,]` trailing comma allowed; literals and comprehensions may span lines (brackets). `xs[i]` only with `0 <= i < len` (no negative indexing; Q-S22 still open); out of range = runtime error naming the path (`rows[r][3]: index out of range (len 2)`).
- `+` on lists makes a new list; `==` compares element by element (elements of different types are an error, as outside lists); lists cannot be ordered with `<`.
- USER-CONFIRMED: `x not in xs` (Python); `in` on strings is a substring test (`'err' in line`); `len(s)` counts characters like `str_len`.
- `in` / `not in` do not chain with comparisons or each other (`a < b in c`, `a in b == c` are errors asking for parentheses); Python's chaining could be added later.
- Comprehension loop target is a single name (or `_`); `for (a, b) in …` waits for tuples/patterns.
- USER-CONFIRMED: `?` directly inside a comprehension (element, `if`, or a later `for`'s list) is a compile error (E0208): it would only leave the comprehension's hidden function. The first `for`'s list is evaluated outside and may use `?`.
- Comprehensions and `in` call the built-ins `map`/`filter`/`flat_map`/`contains` even if the program rebinds those names.
- Built-ins (provisional names, data first): `len get range map filter reduce flat_map each contains append reverse lines split join`. `range(n)` / `range(a, b)` (end-exclusive). `get(xs, i)` → element or `none`. `split(s, sep)` like Python's `s.split(sep)` (empty sep = error); `join(xs, sep)` needs a list of str; `lines(s)` drops `\n` / `\r\n` endings.

## Composite example (rounds 1–6; builtin names provisional)

```
#!/usr/bin/env valo
import json

def Disk as
    host: str
    mount: str = '/'
    used_pct: int

fn grade(p: int) -> str
    if p > 90: 'crit'
    elif p > 80: 'warn'
    else: 'ok'

fn read_pct(path: str) -> int ! error
    let text = read_file(path) |> context('reading {path}')?
    match parse_int(trim(text)):
        none ~> Err(error('not a number: {text}'))
        p ~> Ok(p)

fn sum_sq_even(xs: list<int>) -> int =
    xs |> filter(x => x % 2 == 0) |> map(x => x ** 2) |> reduce(0, (acc, x) => acc + x)

def Event as
    | Up(host: str)
    | Full(disk: Disk)

fn parse_line(host: str, line: str) -> Disk | none
    match line:
        re'(?<pct>\d+)% (?<mnt>\S+)$' ~> Disk(host=host, mount=mnt, used_pct=int(pct))
        _ ~> none

fn df(host: str, mount: str = '/') -> list<Disk> ! error   # io inferred (S22)
    let out = run(`ssh {host} df -P {mount}`, timeout=10)?   # argv-safe (S23)
    let rows = out.stdout |> lines |> drop(1)
    rows |> filter_map(parse_line(host, _)) |> Ok          # filter_map provisional (Q-S26)
let disks = [Disk(host='nas', used_pct=91), Disk(host='pi', used_pct=40)]
let bumped = Disk(**disks[0], used_pct=95)             # copy-update via spread
let full = disks |> filter(d => d.used_pct > 85)
let status = if len(full) > 0 then 'alert' else 'ok'
let ratio = len(full) / len(disks)          # 0.5, float
full |> each(d => print('Disk {d.mount} on {d.host}: {grade(d.used_pct)}'))
let usage = {d.host: d.used_pct for d in disks}        # dict comprehension
let cfg = json.parse(read_file('cfg.json')?)?          # needs `import json` (post-MVP)
let port = cfg.server.port                             # .key sugar on dicts
let limit = read_pct('/etc/valo/limit')?    # unhandled Err → exit 1 with chain
```

## Open questions for next rounds
- Q-S21 `match` pattern details: list rest `[a, *rest]`, dict patterns, literal/range patterns, `as` bindings, or-patterns (`A | B ~>`; note `|` meaning in patterns).
- Q-S22 slicing `s[1:3]`, `xs[-1]` (Python negative indices?), string methods vs functions.
- Q-S23 streams / lazy sequences for big files and logs (`lines(file)` lazy?), `each` vs comprehension for side effects.
- Q-S24 concurrency syntax for many hosts (`par_map(xs, f, limit=4)` only, or more).
- Q-S26 filtering `T | none` results: `filter_map(xs, f)` vs walrus in comprehensions vs `[d for d in map(...) if d != none]`; and whether a `T ! error` fn body auto-wraps its final value in `Ok` (currently: explicit `Ok(...)` required, Rust-style).
- Q-S25 one-liner mode flags (`valo -n 'expr'`, `-p`, `-j`) and implicit `line` binding.
- Q-S27 overloading, multi-clause fns, imports and Rust native modules: see .memory/design-dispatch-imports.md.
