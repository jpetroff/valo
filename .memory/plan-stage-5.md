# Text operators and string syntax (S34, milestones T0–T6)

For implementing agents. Status: APPROVED by the user 2026-12-01; T0–T6 done 2026-12-01.

## Notes from the implementation
- Deviations: `s->rewrite(rules)` is the method of `\/`; `with` is planned as a keyword (S33), so `replace(p, to)`. `0` with an alignment is a fill, as in Python.
  A `:` followed by `< > ^ + . ,` up to the `}` is a malformed format (E0012), as no expression starts so.
- `${name}` in a replacement needs a raw string: `'${name}'` interpolates `{name}`.
- `list->slice` is behind every slice, so `infer` (`resolve.rs` `is_slice`) gives a slice the type of its base.
- The frame of `Parser::expr_inner` grew past what 200 levels fit in a 2 MB stack (`deep_nesting_compiles`); postfix forms moved to `Parser::postfix`
  (now about 1.4 MB). Keep it small.
- Which groups of a regex pattern are optional comes from the `regex-syntax` tree (`named_groups`).
- Adding natives shifts the global slots in the codegen/resolve snapshots; only the numbers may change.
- Speed (release, min of 15–21, interleaved): `\` = `->split` (0.288 / 0.289 s for 10^6), 10^6 `\?` with a constant regex 0.186 s.
  One more `Rc` variant in `Value` had cost 5–8 % in tight loops (T1 plus a dummy variant: the same): the compiler stopped inlining the derived `clone` of
  `MOVE`, and every register write called the drop glue. Now `Clone` is written by hand (plain values inline, `clone_shared` out of line; +-1 % of 091b20f)
  and the dispatch loop writes scalars with `Value::store`, which skips the drop of a plain old value. Against 091b20f: `*` loop 0.636 → 0.525 s, `+ -` 0.634 → 0.520 s,
  `fib(30)` 0.273 → 0.252 s, `->split` 0.270 → 0.259 s, list pipeline 0.235 → 0.230 s. A new plain variant belongs before `Str` and into `is_plain`.
- Limits: hover does not work on a group name inside `re'…'` (only where it is used); `s[i]` on non-ASCII text is O(i).

## Context

Text work in valo needs method chains (`s->split(' ')->join('-')`), and much is missing: strings cannot be indexed (R0201) or repeated, there is no replace, and regex (S24) is decided but not built (`re'…'`, `=~`, `!~` are E0009).
Goal: short, unambiguous syntax for text. Marks: **U** = chosen by the user (2026-12-01), **D** = agent default, approved with this plan.

## Ambiguity check of the suggestions

Run on `target/release/valo`:

| Suggestion | Today | Verdict |
|---|---|---|
| `s \ ' '` | E0001: `\` is used nowhere outside strings | free |
| `s ? p`, `s ?? p` | `?` is postfix (S10). These all **run** today: `x??` (nested results), `x?(1)` (call), `x? [0]` (index), `x ? - 1` (minus) | collides → `\?`, `\??` (U) |
| `' ' * 2` | R0201 at run time, parses | free, VM only |
| `xs \* ' '`, `xs \* ['~', ' ']` | E0001 | free |
| `s[1:4]`, `s[0]` | E0101 / R0201 | free; `xs[a::b]` stays a path (S27), so no step |
| `'GET {p}' ~>` | E0101 "cannot interpolate" | free |
| `'{x:>8}'` | E0101, but `'{if c: 1 else: 2}'` **runs** | needs the rule in T5 |

Why the `\` family is safe: an operator is `\` plus `* ? ?? / -` by maximal munch. `*`, `?`, `/` start no expression, so `\*` can never mean `\` then `*…`. Only `-` can, and `s \ -n` is always an error (a chunk size must be positive).
In `'{s \ ','}'` the lexer is already in normal mode (`Lexer::interps`), so nested operators and `re'…'` lex as usual.

Traps, and what we do:
- `s \ ',' [0]` is `s \ (','[0])`. Legal once strings have indices, so **E0101** when the right side of a text operator is an index of a bare string literal; help: `(s \ ',')[0]`.
- `\` at the end of a line (Python habit): E0101 with a help (brackets or `|>`).
- `x |> f \ ' '` is `x |> (f \ ' ')`, like `x |> f + 1` today. Documented. Lines starting with `\` do not continue the previous one: after a `|>` line they would bind to its right side.

## Rules (S34)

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

## Prior art

| Language | Idea | Here |
|---|---|---|
| Pike | `"a-b"/"-"` split, `arr*"-"` join, `"foo"*3`, `s - t` remove, `s/2` chunks (drops the rest) | `\ \* * \-`; the rest is kept |
| jq | `"a,b" / ","`, `"x" * n` | same |
| Raku | `x`, `xx` empty for `n <= 0`; `x` tighter than `~` | repeat rule, precedence |
| Ruby | `array * ', '` joins | `\*` instead: `*` on a list repeats |
| K | split / join as `\` / `/` adverbs (string forms not verified) | `\` |
| SITBOL, Icon, Unicon | infix `?` match / scanning | `\?`: plain `?` is taken |
| PowerShell | `-match` on a collection filters; `-split` by regex | `\??` on lists, `\ re'…'` |
| Scala, Elixir, Python `parse` | string patterns; `parse` takes the shortest text | T4 |
| Perl `s///`, `tr`; PHP `strtr` | replacement | `\/` with a pair / dict |
| Python, Rust | format mini-language | T5 |

Rejected: printf `%` (T5 covers it), AWK `$1` (implicit state), Raku hyper operators (`map`, comprehensions), Icon scanning and Rebol PARSE (a moving position), infix starts/ends-with (methods), splitting by whitespace as a unary operator (`->words()`). Later: patterns as values / PEG, `'''…'''` (S12), negative indices (Q-S22).

Sources: [Pike](https://pike.lysator.liu.se/docs/man/chapter_5.html), [Raku](https://docs.raku.org/language/operators), [jq](https://jqlang.org/manual/v1.5), [Ruby](https://docs.ruby-lang.org/en/master/Array.html), [K](https://wiki.k-language.dev/wiki/Adverbs), [Icon](https://smsf.cs.arizona.edu/icon/ftp/doc/tr80_25.pdf), [PowerShell split](https://learn.microsoft.com/powershell/module/microsoft.powershell.core/about/about_split) and [match](https://learn.microsoft.com/powershell/module/microsoft.powershell.core/about/about_comparison_operators), [Scala](https://docs.scala-lang.org/scala3/book/string-interpolation.html), [Elixir](https://elixir.hexdocs.pm/Kernel.html), [parse](https://pypi.org/project/parse/), [regex crate](https://docs.rs/regex/latest/regex/).

## Implementation

Principle: the operators are desugared to calls of natives by id, exactly like `in` (`desugar.rs` `membership` → `builtin_call`). **No opcode per operator**; `NATIVES` is append-only. One new opcode in total (T4).

### T0 Record
Rules → `.memory/decisions-syntax.md` Round 11 / S34 (note the S24 and S12 changes); this plan → `.memory/plan-stage-5.md`.

### T1 Operators on str and list
- `token.rs`, `lexer.rs` (`Lexer::token`): `\`, `\*`, `\?`, `\??`, `\-`, `\/`, longest first.
- `ast.rs`: `TextOp`, `ExprKind::Text { op, op_span, lhs, rhs }` (walker, `Display`).
- `parser.rs`: rows in `expr_inner`; `\?` shares `no_chain_after_in`; the index trap; `=~`/`!~` help; text operators in `not_a_method_operator`.
- `desugar.rs`: `Text` → `builtin_call`, left operand first. Result types come from the headers through the existing `Builtin` arm of `infer` (`resolve.rs`).
- `builtins.rs` + `std/str.vl`, `std/list.vl`: extend `native_split`, `native_join`; add the methods. As with `list->contains`, the native behind an operator checks its operands itself: wrong ones are `RuntimeError::operand_types` with the operator's spelling.
- Repeat: `vm.rs` `arith`, MUL arms for `(Str, Int)`, `(List, Int)`; `types.rs` `binary_type`. Check the size before allocating (`checked_mul`, limit 1 GiB of text or 2^26 elements) → new **R0105**.
- `vm/src/error.rs` `mismatch_hint`: `int * str`.

### T2 Regex (S24, was M15)
- Add `regex` 1.x to `vm` (MSRV 1.65; ours is 1.85; linear-time search) and `regex-syntax` to `compiler` for the error span. Compare release binary size before and after; record it.
  Result: the release binary of `valo` grew from 2.21 to 3.66 MB (stripped, thin LTO).
- `value.rs`: `Value::Regex(Rc<Re>)`; `Re` wraps `regex::Regex`, equal by source, shown as `re'…'`, not a dict key, not JSON. `chunk.rs`: `Const::Regex` (compiled once, shared by `LOADK`), `Type::Regex`.
- Lexer: one token `REGEX(text)` instead of `quoted(…)`. Invalid → new **E0011** at the exact place. No `'` inside: help `\x27`.
- Every match on `Value`/`Const`/`Type` gets an arm: `vm.rs` (`find_mismatch`, `values_equal`), `signature.rs`, `json.rs`, `disasm.rs`, `codegen.rs` (`ConstKey`, `constant`), `types.rs`, `overload.rs` (ranks), `resolve.rs` (`SCALAR_TYPES`), `tooling/dap/src/program.rs`. `headers.rs`: `std/regex.vl` with `regex::is`, `regex::new(s) -> regex ! err`.
- `regex` becomes a reserved type name (S27): a user `def regex` breaks; say so in the docs.
- Regex arms in all natives of T1, plus `\/`, `replace`, `captures`. Replacement functions run through `vm.call_value`.

### T3 Index and slice
- `s[i]`: `Str` arm in `vm.rs` `index` (by character, O(n); fast path when `s.is_ascii()`), `types.rs` `index_type`. R0401 as for lists.
- `x[a:b]`, `x[a:]`, `x[:b]`, `x[:]` on str and list: parser `Infix::Index`, `ExprKind::Slice`, desugared to the native `list->slice` (headers: `slice(from, to)`; `none` = open end). Bounds above the length are clamped, `a >= b` is empty (Python); negative is R0401, so Q-S22 stays open. `xs[if c: a else: b]` keeps working: that `if` takes its own colons.

### T4 Text patterns in `match`, clauses
- `'GET {path} HTTP/{v}'`: matches the **whole** string. Hole: `{name}`, `{_}`, `{n: int}` / `float` / `str`. A hole always binds a new name (S29).
- Algorithm: strip the fixed prefix and suffix, then find each middle text leftmost. Linear, no backtracking, always finds a match if untyped holes allow one. Types are tested afterwards. Two adjacent holes, or a format in a hole → new **E0606**.
- `re'(?<pct>\d+)%'`: matches if found (S24); named groups bind as `str`, optional groups as `str | none`. A group named like a keyword → E0606.
- `ast.rs` `PatternKind::Text { pattern, holes }`, each hole with its own `NodeId`. `parser.rs` `pattern_inner` (replaces the E0101 in `pattern_literal`). `resolve.rs` `pattern`: the declaring part becomes a helper, called per hole (keeps E0207). `pattern.rs`: `_: str` and an equal text pattern cover it; `'{x}'` covers every str pattern.
- VM: `Proto.patterns`, and opcode **`MATCHTEXT = 50, ABx`**: if `R[A]` (a copy of the subject) is a str that fits `patterns[Bx]`, `R[A], R[A+1], …` = the holes, and skip the next instruction; else nothing. A jump to the next arm follows, as with `UNPACK`. Any other value is simply no match. `codegen.rs` `pattern` allocates the registers; `disasm.rs` shows it.

### T5 Format specs
- `'{x:spec}'`, `spec = [[fill] align] ["+"] ["0"] [width] [","] ["." digits] [kind]`, align `< > ^`, kind `x X b o e %`. No space after `:` except as fill.
- **Lexer rule:** at the interpolation's own depth, `:` starts a spec if a complete spec and then `}` follow, and the previous token is not `else`. This is exact: a block `if`/`elif` colon directly followed by `…}` has no `else` (E0102 anyway), and `else:` is excluded. So `'{if c: 1 else: 2}'` is unchanged and `'{if c: 1 else: 2:>5}'` formats the whole. In patterns `{n: int}` has a space and stays a type. Anything else after `:` → new **E0012** (in patterns: a type).
- Token `FORMAT(spec)`; `StrPart::Expr(e, Option<spec>)`; with a spec, desugar the part to `str::format(e, 'spec')` (new native, also public). `CONCAT` is unchanged. Numbers align right, the rest left; width counts characters; text through `vm.display`, so `str` hooks apply. `.2` on a str truncates; a kind that does not fit the value is R0206.

### T6 Docs and tooling
`docs/lang/grammar.md` (§2.4, 2.5, 4.4, 5, 6, 8, appendix), `syntax.md`, chapters 3–7, module guides in the touched files. `tooling/vscode/syntaxes/valo.tmLanguage.json`: text operators before `\?`, spec in interpolations, drop `=~`; check that `\'` inside `{…}` is not coloured as an escape. LSP: hover and go-to-definition for pattern holes. `samples/showcase.vl`.

Order: T1 → T2 → T3 → T4 → T5; T3 and T5 depend on T1 only. One commit per milestone.

## Compatibility
No valid program changes meaning. Known test changes: `lexer.rs:1024` (`re'y'`, `=~`, `!~` were E0009), goldens for the interpolating string pattern, golden error lists that name the native signatures. `regex` is newly reserved.

## Verification
1. Goldens first, in `compiler/tests/golden/t1`–`t5`: every row of the rules and every example above, with str/list/class operands; each wrong operand; empty, non-ASCII (`'é'`, emoji) and zero-length regex matches; `int * str`; R0105.
2. Ambiguity goldens: `x??`, `x?(1)`, `x? [0]`, `x ? - 1` unchanged; `f()? \? p`; `f()?\??p`; `s \ ',' [0]` (E0101); `s \-n`; `'{s \ ','}'`, `'{s \?? re'\d+'}'`; `'{if c: 1 else: 2}'` with and without a spec; `xs[if c: 0 else: 1]`; `{n: int}` against `{n:x}`; `a < s \? p` (E0101).
3. One golden per new code (E0011, E0012, E0606, R0105), enforced by `tests/codes.rs`.
4. Unit and property tests: `split` then `\*` with the same str is the identity; the wildcard matcher against an equivalent regex; slices against a `Vec<char>`.
5. `make ci`; the LSP and DAP tests; run `examples/test.vl`. Speed (release): `\` against `->split`, 10^6 `\?` with a constant regex, and an arithmetic loop to show `MUL` did not slow down.
