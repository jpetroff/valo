# Phase 1 — Core language (MVP)

Status: **done** (2026-11-26 … 11-27; commits `a0c5f31` … `e207803`). Source: `plan-stage-1.md` §6. Architecture, D1–D29, Q1–Q30: `architecture.md`. Syntax: `decisions.md` S1–S25.
Out of MVP (moved on): tuples/dicts (M8b → 2.3), bytecode files M11, patterns M12, records/unions M13, OS M14, regex M15 (→ 5.1), tests M16 → `phase-8-backlog.md`.

## 1.1 pipeline-arithmetic (M0, M1) — done
Goldens: `basics/run`, `basics/arithmetic`.
- M0: every stage stubbed; `valo run empty.vl` exit 0; golden runner + insta; `Host` trait (`StdHost`, `TestHost`); unreadable file → exit 64 `error: cannot read`. Opcodes LOADUNIT, RETURN.
- M1: int literals (`_` separators, `0x/0o/0b`), `+ - * // % **`, unary `-`, grouping; full INDENT/DEDENT engine (E0003), `#` comments, shebang, reserved keywords; Pratt parser (pow right-assoc, `-2 ** 2` = `-(2 ** 2)`); recovery to NEWLINE; LOADI (i16) / LOADK (dedup); checked ops; floor `//`/`%`; disasm, `--dump`, `--trace-exec`, `--echo`.
- Notes: later constructs lexed and rejected E0009; E0010 malformed number; `-<literal>` folded; R0901 internal VM error; `vm/src/disasm.rs`; `cli.rs` tests.
- Errors: E0001, E0002, E0003, E0010, E0101, E0103, R0101, R0102, R0104.

## 1.2 bindings-conditionals (M2, M3) — done
Goldens: `basics/bindings`, `basics/conditionals`.
- `let` (optional annotation parsed, checked from 1.7), names, globals (GETGLOBAL/SETGLOBAL/MOVE), scope stack, same-scope shadowing (new slot; RHS sees old binding).
- **U** no block syntax of its own: blocks are opened by `if` branches, fn bodies, lambdas. **U** block ending in `let` = E0104 (top level may end with `let`). `let _ = e` discards; `_` as value E0206. `let` lines not echoed.
- Did-you-mean: edit distance with transpositions, threshold `max(1, len/3)` (`suggest`, reused for E0424/E0503). Parser depth limit E0105 (`MAX_DEPTH` 200 ≈ 100 parens).
- M3: bool/float literals, `/` (DIV), comparisons incl. chains (middle once; one `Compare` node), `and/or/not` (short-circuit; right operand TEST-checked unless syntactically bool), `if` inline `if c then a else b` and block `if c:`/`elif`/`else:`; missing else E0102; `assert` (D29).
- Error choices: int/float mixing and cross-type `==` → R0201 + help; `<` on bool/unit → R0205; non-bool TEST/ASSERT → R0203; `not` non-bool → R0201; float `**` is IEEE `powf`.
- Later layout additions: indented `elif/else` chain (readability indent), tabs-or-spaces per file (E0006) — `decisions.md` impl notes.

## 1.3 functions-calls (M4, M4b, M5) — done
Goldens: `functions/calls`, `functions/keywords-defaults`, `recursion/tail-calls`.
- **M4** fns (params+return annotations required, E0410; type params `<T>`, E0402/E0403), calls (static E0205 with partial hint, dynamic R0207), natives `print int float`, pipe (`desugar.rs`), unit `()`, CLOSURE/CALL/RETURN, traces.
  - **U** top-level fn/let = Rust item rule: fn hoisted file-wide; later `let` shadows from its line; two fns one name E0207 (also dup params/type vars). Fn body sees the binding in effect where written, else the first later `let` (read too early → R0302).
  - Global slots: natives `0..N`, then top-level fns and lets in source order. Call window reserved before evaluation (piped arg first, Q17). `StdHost` buffers stdout, flushed before stderr and reads. Functions `==` → R0205.
  - Type namespace: `int float bool str none any err`, `list<1>`, `dict<2>`, `tuple<1+>`.
- **M4b** keyword args/defaults (D28): `CallPlan{slots: Arg(i)|Missing}`; args evaluated in source order into declaration slots; defaults callee-side `JMPIFSET`; `Proto.required`. **U** required param passed by name → E0424 "pass `x` by position" (records are the exception). Natives use the same `Sig` path (`print(end=)` in 1.5).
- **M5** tail calls: tail positions = fn body, `if`/`match` branches, last block line (not `and/or` operands). TAILCALL moves callee+args down, pads Missing, `tail_calls += 1`. R0301 with help (names `@acc` since 3.1). Trace truncation. Memory flat: countdown 10^3 → 9.9 MB, 10^7 → 9.6 MB.
- Errors: E0205, E0207, E0402, E0403, E0410, E0421–E0425, R0103, R0202, R0206, R0207, R0301, R0302.

## 1.4 closures-partials (M6) — done
Goldens: `functions/closures-partials`.
- Lambdas `x => e`, `(a, b) => e`, block body (`=>` at line end); no defaults (E0101); param `_` binds nothing. Local `fn` in blocks (visible from its line; self-recursive via GETSELF; later sibling used from inside → E0204). `_` partials desugared to block of temps + lambda; pipe fills the first `_`.
- Resolver `FnScope` stack, `Res::{Upvalue, SelfRef}`, Lua `singlevar` capture chain; `UpvalDesc{src: Reg|Upval|Current}` (Current: lambda in local fn captures that fn; no cycle). `let g = <lambda>` gets a signature (E0205 on `g(1, 2)`).
- R0207 for a partial is raised at the caller's CALL. >255 captures E0301. DAP Closure scope.
- Memory: `partial_loop` 10^7 → 10.0 MB.

## 1.5 strings-io-results (M7a, M7b) — done
Goldens: `text/strings`, `std/fs-io`, `results/core`.
- **M7a** strings: lexer mode stack for `{…}` interpolation; escapes `\n \t \r \0 \' \\ \{ \} \u{…}`; E0004 (unterminated), E0005, E0007 (only inside unclosed `{`), E0008; lone `}` literal; raw `r'…'`. `Const::Str` dedup, CONCAT. `+` str×str; str+other → R0201 + interpolation hint. Host `read_line/read_file/write_file`. Natives `str`, `str_len`, `trim`, `print(end='\n')`.
- **M7b** `none`, results, `?`: TRY (Err → push site, return; in `<main>` → R0601 with trail); every top-level line ends in lenient TRY (Q23). `ErrVal{payload, context, origin, propagated}`. Natives `ok err context is_ok is_err unwrap or_else parse_int parse_float read_line read_file write_file` (renamed in 2.1: `int::parse`, `fs::read`, `io::read_line` …). File errors are values (`err('cannot read …: file not found')`); failing stdin read R0501.
- R0601 rendering: `context (outermost first):`, `origin: f at file:l:c`, `propagated by \`?\` in:`, trace.
- Errors: E0004, E0005, E0007, E0008, R0208, R0402, R0403, R0601.

## 1.6 lists (M8) — done
Goldens: `collections/lists`.
- `Value::List`; NEWLIST; INDEX `0..len` else R0401 (`<base>[i]: index out of range (len N)`, base = source text); `+` makes a new list; lists unordered (R0205).
- Re-entry (D7): `call_value`, `native_marks` → `<native map>` trace lines; MAX_REENTRY 200 → R0301; VM on a 64 MiB thread.
- Natives: `len get range map filter reduce flat_map each contains append reverse lines split join` (most became methods in 2.4). `filter` predicate must return bool, `flat_map` callback a list (R0206).
- Syntax: list literal/comprehension (`for` after first element), postfix `[`, `in`/`not in` (do not chain: E0101). **U** `not in`, `in` on str (substring), `len` on str. **U** `?` directly inside a comprehension = E0208 (first `for` list may use it). Comprehensions/`in` call natives by id (shadowing `map` is harmless). Target = single name.
- Perf: `big` golden 0.13 s / 47 MB release.

## 1.7 diagnostics-runtime-types (M9, M10) — done
Goldens: `diagnostics/codes`, `types/annotations`.
- **M9 U** one rustc-style layout for compile and runtime errors (`error[CODE]: msg` + ariadne box; runtime box at innermost instruction, label `ErrorKind::label()`). `--color`. **U** `ErrorKind` stays a plain enum; all wording in constructors in `vm/src/error.rs`; values previewed to 40 chars. Recovery per line; renderer cap 20 (LSP gets all). Catalogue `E_CODES`/`E_RETIRED`, `ErrorKind::ALL`, coverage test `codes.rs`. W0201 (unused shadowed binding) not done (post-MVP lint).
- **M10** CHECKTYPE for `let`, params (prologue, after defaults), returns (`ret_checks`, deduped through tail calls; R0204 `return value of f: expected int, got float (1.0)`); deep `list<T>` with path (`element [2][2]`); `T | none`, `T ! err` (ok payload checked, err payload not); `any`/type vars accept all; E0401 for literal initialisers/defaults at compile time. Helps: "wrap the value in ok(...)" (Q29), "annotations never convert".
- **U** `dict<…>`/`tuple<…>` annotations were E0009 until 2.3. Debugger LineTable skips CHECKTYPE.
- Perf: annotated tail loop 10^7 → 10.6 MB.
