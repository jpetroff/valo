# Phase 5 — Text operators, regex, slices, text patterns, format specs

Status: **done** 2026-12-01 (commits `a48d153` T0–T1 … `641abe5` T6, `2c1d775`, `c56cfd0`). Source: `plan-stage-5.md`. Rules: `decisions.md` S34 (Round 11; supersedes `=~`/`!~` of S24).
Marks: **U** user (2026-12-01), **D** agent default approved with the plan.
Principle: operators desugar to native calls by id (like `in`); `NATIVES` append-only; no opcode per operator; one new opcode in total (MATCHTEXT).

## Ambiguity check (run before deciding)
| suggestion | before | verdict |
|---|---|---|
| `s \ ' '` | E0001 (`\` unused outside strings) | free |
| `s ? p`, `s ?? p` | `?` postfix: `x??`, `x?(1)`, `x? [0]`, `x ? - 1` all **run** | collides → **U** `\?`, `\??` |
| `' ' * 2` | R0201 at runtime | free (VM only) |
| `xs \* ' '` | E0001 | free |
| `s[1:4]`, `s[0]` | E0101 / R0201 | free; `xs[a::b]` stays a path (S27): no step |
| `'GET {p}' ~>` | E0101 | free |
| `'{x:>8}'` | E0101, but `'{if c: 1 else: 2}'` runs | needs the lexer rule (5.2) |
- `\` family = `\` + `* ? ?? / -` by maximal munch; `* ? /` start no expression; only `s \ -n` is ambiguous and always an error. Inside `'{…}'` the lexer is in normal mode.
- Traps: `s \ ',' [0]` = `s \ (','[0])` → **E0101** with help `(s \ ',')[0]`; `\` at line end (Python habit) → E0101 + help; `x |> f \ ' '` = `x |> (f \ ' ')` (documented); lines starting with `\` do not continue the previous line.

## Rules (S34)
| form | meaning | operands | result |
|---|---|---|---|
| `s \ p` U | split | str by str, regex, or int (chunks of n chars, last shorter, D) | `list<str>` |
| `xs \* p` U | join; list of separators cycles **between** elements (`xs \* p` ≡ `xs \* [p]`) | `list<str>` by str or non-empty `list<str>` | str |
| `a \? p` U | found anywhere | str or `list<str>` (elementwise) by str/regex | bool |
| `a \?? p` U | all matches of a str; all matching elements of a list (D) | same | `list<str>` |
| `s \- p` U | remove all | str by str/regex | str |
| `s \/ (p, r)`, `s \/ {k: v}` U | replace all; dict = one pass, longest key first (D) | `r`: str or `str -> str` | str |
| `s * n`, `xs * n` U | repeat; `n <= 0` empty (Raku); `n * s` R0201 + help | str/list by int | same |
- Precedence **U**: `\ \* \?? \- \/` and `*` at 20/21 left; **D** `\?` at 8/9 like `in`, no chaining (`not s \? p` = `not (s \? p)`).
- `\??` with regex returns whole matches, never groups (avoids Python `findall` surprise). Regex replacement may use `$1`, `${name}` (needs raw string: `'${name}'` interpolates), `$$`; unknown group R0206; with a str pattern `r` is literal.
- Empty separator R0206 (help `s \ 1`). Operands may be classes over str/list. Not overridable by methods in v1. `=~`/`!~` → E0101 with help `s \? p` / `not s \? p`.
- Methods **D** (one per operator): `split join matches find_all remove rewrite`; plus `replace(p, r)` (`with` is planned as a keyword, S33, so not `with`), `captures(r) -> list<str | none> | none` (index 0 = whole match), `words starts_with ends_with upper lower`.
- Prior art: Pike (`/` split, `*` join/repeat, `-` remove; chunks drop rest — here kept), jq, Raku (repeat, precedence), Ruby (`*` joins — here `\*`), K adverbs, SITBOL/Icon `?`, PowerShell `-match` filters, Scala/Elixir/Python `parse` (patterns), Perl `s///`, `tr`, PHP `strtr`, Python/Rust format mini-language. Rejected: printf `%`, AWK `$1`, Raku hyper ops, Icon scanning / Rebol PARSE, infix starts/ends-with, unary whitespace split. Later: patterns as values / PEG, `'''…'''` (S12), negative indices (Q-S22).

## 5.1 text-operators-regex (T0, T1, T2) — done
Goldens: `text/operators`, `text/regex`.
- T1: tokens `\ \* \? \?? \- \/` (longest first); `ExprKind::Text{op, op_span, lhs, rhs}` → `builtin_call`, left first; result types via headers. Natives behind operators check operands themselves (`RuntimeError::operand_types` with the operator spelling). Repeat in `arith` MUL `(Str, Int)`, `(List, Int)` with size check (`checked_mul`, 1 GiB text / 2^26 elements) → **R0105**. `mismatch_hint` for `int * str`.
- T2 (was M15, S24): `regex` crate in vm (linear time), `regex-syntax` in compiler for error spans. Release binary 2.21 → 3.66 MB. `Value::Regex(Rc<Re>)` (equal by source, shown `re'…'`, not a dict key, not JSON), `Const::Regex` (compiled once), `Type::Regex`. Token `REGEX`; invalid → **E0011** at the exact place; no `'` inside (help `\x27`). `regex` becomes a reserved type name (user `def regex` breaks). `std/regex.vl`: `regex::is`, `regex::new(s) -> regex ! err`. Replacement fns via `call_value`.
- Perf note (applies to all later VM work): one more `Rc` variant in `Value` cost 5–8 % in tight loops (derived `clone` of MOVE not inlined). Fixed by hand-written `Clone` + `Value::store`. vs 091b20f: `*` loop 0.636 → 0.525 s, `+ -` 0.634 → 0.520, `fib(30)` 0.273 → 0.252, `->split` 0.270 → 0.259. `\` = `->split` speed; 10^6 `\?` with const regex 0.186 s.

## 5.2 slices-patterns-formats (T3, T4, T5, T6) — done
Goldens: `text/slices`, `text/patterns`, `text/formats`.
- T3 **U** `s[i]` (by character; O(i) on non-ASCII, ASCII fast path; R0401) and `x[a:b] x[a:] x[:b] x[:]` on str/list → native `list->slice` (`none` = open end); upper bounds clamped, `a >= b` empty, negative R0401 (Q-S22 open), no step. `xs[if c: a else: b]` still works. `infer` gives a slice its base type.
- T4 **U** text patterns: `'GET {path} HTTP/{v}' ~>` matches the **whole** string; holes `{name}`, `{_}`, `{n: int}`/`float`/`str` (always bind new names). Algorithm: strip fixed prefix/suffix, find each middle text leftmost; linear, no backtracking; types tested afterwards. Adjacent holes or a format in a hole → **E0606**. `re'(?<pct>\d+)%' ~>` matches if found; named groups bind `str`, optional groups `str | none` (from `regex-syntax` tree); group named like a keyword → E0606. Coverage: `_: str` and equal text pattern cover; `'{x}'` covers every str pattern. **MATCHTEXT 50 ABx** (subject copy in R[A], holes to R[A..], skip next on match; non-str = no match). `Proto.patterns`.
- T5 **U** format specs `'{x:spec}'`, **D** `spec = [[fill] align] ["+"] ["0"] [width] [","] ["." digits] [kind]`, align `< > ^`, kind `x X b o e %`; `0` with an alignment is a fill (Python). Lexer rule: at the interpolation's depth, `:` starts a spec if a complete spec then `}` follow and the previous token is not `else` (so `'{if c: 1 else: 2}'` unchanged, `'{if c: 1 else: 2:>5}'` formats the whole); in patterns `{n: int}` has a space and stays a type; `:` followed by `< > ^ + . ,` up to `}` but malformed → **E0012**. Desugar to `str::format(e, 'spec')` (public native); numbers align right, rest left; width counts chars; text through `vm.display` (hooks apply); `.2` on str truncates; kind not fitting the value R0206. No variable width (`{x:<{w}}`).
- T6: grammar/syntax docs, TextMate (text operators before `\?`, spec in interpolations, drop `=~`), LSP hover/definition for pattern holes, `samples/showcase.vl`.
- Notes: parser frame of `expr_inner` outgrew 200 levels in 2 MB stack → postfix forms moved to `Parser::postfix` (keep it small). Hover does not work on a group name inside `re'…'`.
- Compatibility: no valid program changed meaning; `lexer.rs` test (`re'y'`, `=~`, `!~` were E0009) and some error lists naming native signatures changed.
- Verification done: every rule row with str/list/class operands, wrong operands, empty/non-ASCII/emoji/zero-length regex matches; ambiguity goldens (`x??`, `x?(1)`, `x? [0]`, `x ? - 1`, `f()? \? p`, `s \ ',' [0]`, `'{if c: 1 else: 2}'`, `xs[if c: 0 else: 1]`, `{n: int}` vs `{n:x}`, `a < s \? p` E0101); property tests (split/join identity, wildcard matcher vs regex, slices vs `Vec<char>`).
