# Phase 8 — Backlog (planned, not started)

Status: **planned**; nothing here is implemented unless marked. Order inside the phase is not decided; dependencies are noted. Sources: `plan-stage-1.md` "Post-MVP", `plan-stage-2.md` §6, `plan-stage-7.md` (open list), `decisions-syntax.md` open questions, `considerations-*.md`, `research-rust-concurrency.md`, Feasibility Report.
Golden folders: none yet. When a step starts, give it goldens under the matching area (`compiler/tests/golden/README.md`).

## 8.1 bytecode-files (M11, Q11)
`postcard` serialization of `Program` (magic + format version + source hash), `valo build`, `valo-vm file.vlc`, load-time verifier (jump targets, register < num_regs, const/proto indices). Never load untrusted bytecode (Lua 5.2 removed its verifier → sandbox escape). Not `bincode` (unmaintained, RUSTSEC-2025-0141). Optional: append bytecode to the VM binary (Deno/Bun `compile`). `chunk::Program` already free of compiler types; natives bound by `module::fn` name at load (portable).

## 8.2 match-rest (rest of M12; Q-S21)
List patterns `[a, b, *rest]`, record patterns (`disk(host=h)`), variant patterns, tuple/dict patterns, or-patterns `A | B ~>` (note `|` after `:` belongs to the type), `as` bindings, range patterns, exhaustiveness (union/variant), `let` destructuring (`let (x, y) = …`, `let [a, b] = xs`; companion of S31 rule 15), `for (k, v) in …`. Opcodes sketched: `TESTTAG A Bx`, `GETFIELDI A B C`. Today these are E0009.

## 8.3 unions-validate (rest of M13; S17, S18, Q28)
- Tagged unions (S18): block form `def event as` + `| up(host: str)` lines; one-line `def shape as circle(r: float) | rect(w: float, h: float)` (variants only if all members are new constructor names; mixing with aliases = error); variant fields use record syntax; fieldless variants are values (interned) but patterns need `up()` (S29); variant names in module namespace (maybe also `event.up` — reopened by S26/S30); generic unions `def tree<T> as | leaf | node(…)`; exhaustiveness. Enables binary/search trees (7.3 deferred them).
- `validate`: `T::validate(raw) -> T ! err` with field path (`used_pct: expected int, got str ('91%')`); spelling reopened (no statics, S30). **Q28** default: dicts coerced into nested record types per field annotation (Pydantic).
- `**dict` spread: `disk(**raw)` strict (missing field, wrong type, extra key = error, `extra="forbid"`); `run(cmd, **opts)` for keyword params; `dict(**d)`. Mechanism sketch: `CALLKW A B` (keyword dict R[B]; names via `param_names`; explicit keywords override spread; duplicate explicit keywords compile error).
- E0420 positional record construction (planned code; today constructor errors are E0704).

## 8.4 effects (S22) and the effect door
- Effect handler over `Host`: real (default), `--dry-run` (log, return planned values), `--record run.rec` / `--replay run.rec`, `--trace` (JSON-lines events). All io natives (`effect: true`) route through it regardless of inference. Continuation-style natives when needed.
- Effect inference: per-fn io bit = fixpoint over the call graph seeded by `NativeDef.effect`; unknown fn values = maybe-io; `valo check --effects` prints `pure` / `io (via run, read_file)`; stored in debug info for traces. **No enforcement** (S22) — but S33 needs an amendment: `on` lines, `@cached`, `while COND`, frames *are* restricted by inferred effects (`considerations/reactive-state.md` §9). Optional later `pure fn` assertion (not planned).
- Ops extras from the feasibility report: `--error-format json`, deterministic mode (clock/random/env from the handler), `Secret` values redacted, default timeouts, plan/apply with idempotent `ensure.*` helpers, lint for footguns (unused result, unchecked `allow_fail`).

## 8.5 os-commands (M14, S23) → moved to phase 9 (9.3, 9.4; spelling `$(…)`/`$&(…)`, S37)
Backtick command literals `` `ssh {host} df -P {mount}` `` → `cmd` value (nothing runs until `run(c)`); argv split at compile time on unquoted whitespace; each `{expr}` exactly one argv element, `{*xs}` spreads `list<str>`; glued text stays one element (`--name={n}`); `'…'` groups words; no other shell metacharacters; escapes `` \` `` `\{` `\}`; non-str values via `str()`, lists only via `{*xs}`. Lexer reuses the interpolation mode stack (E0009 today). `run(c, timeout=30, allow_fail=false, stdin=none, env={}, cwd=none) -> out ! err`, `out` record `status stdout stderr duration`; non-zero exit → err (command, status, stderr tail) unless `allow_fail`. Pipelines `c1 | c2` (only for `cmd` in expressions; pipefail). `std::process` behind a cargo feature (no WASM). Many hosts: `proc::all(cmds, limit=4) -> list<out ! err>` (Host runs them side by side; Q-S24), `proc::start`/`proc::pool` for live output (8.7).

## 8.6 test-files (M16, S25)
`*_test.vl` files only, discovered by `valo test [path]`; `test 'name':` + block; `assert` (exists, D29); `mock name = fn_value` per test via effect handler / global rebinding; `test` outside test files = compile error; test files never run by `valo run`. Needs imports (done) and 8.4 for mocks.

## 8.7 live-output (LO minimal path V1–V5)
See `considerations/live-output.md`. V1 flush stdout per line on terminals + `io::flush()`, `time::now()`, `time::sleep()` · V2 `Host::next_event(timeout)`, `tty::wait_key(ms) -> str | none ! err`, quiet mode · V3 Host-owned frame `tty::frame(lines)` (print above, errors end the frame first, line diff, synchronized output) · V4 `libs/live.vl` (`run show finish bar spinner`, pure `step`/`view`) · V5 jobs `proc::start`, lines/exit as events (with 8.5). V1–V4 need no language change. Recommended first.

## 8.8 reactive-state (S33 full path) → phase 10 (`phase-10-state.md`, S38)
See `considerations/reactive-state.md` (locked L1–L7 = S33) and `considerations/concurrency.md`. Order (RS §10): 0 union-member check, dropped values errors, `try_each` · 1 `with` without `on` · 2 call-graph facts + `@needs` + `@cached` (prototype first: nobody has) · 3 tasks, arms, `fs::watch`, `io::lines`, `time::every`, `tui::script` · 4 `on` in `def`, `from old`, `changed` · 5 screen, draw, net, children · 6 `@history`, path sends, `later` · 7 http, processes, replay. LO names the same path F0–F7 (F0 = order 0 … F7 bytecode loops for `map`/`each`).

## 8.9 native-modules (Rust crates)
`considerations/functions-modules.md`: compile-in (Cargo-built valo binary depends on the crate; glue by proc-macro `#[valo::export]` or a registration builder, like rhai/mlua/PyO3/UniFFI); cdylib + C ABI / `abi_stable` + `libloading` only later (needs `unsafe`). Needs: open registry `NativeModule{name, fns}` bound by name at load; typed `ParamSpec`; type mapping (i64/f64/bool/String/Vec, `Option<T>` ↔ `T | none`, `Result` ↔ `T ! err`, `Fn` via `call_value`, structs ↔ records, enums ↔ unions (8.3), rest ↔ opaque `Value::Foreign(Rc<dyn Any>)`); Rust io bypasses `Host` → exports are io unless declared pure; monomorphised generics → several natives under one name (glue picks by tag). Stage-2 Q7: after C4.

## 8.10 runtime-data-perf
- Persistent collections (`imbl` RRB/HAMT) — biggest measured cost: copy-update beside a 10 000-element list 24 µs, `q + [x]` 47 µs, `==` 18 µs (RS §13.2); then prelude in valo (revisit D7).
- Skip rechecking spread fields of a value that already has the type; pointer-first equality ("no expression can tell them apart": floats by bits, dict order counts).
- Static type inference (HM, row polymorphism; S20 full checking), delta-compressed line info (D17), fused compare-jump (D18), RK/immediate operands, ANF IR (D1).
- Lazy streams / pull iterators (Q-S23): separate functional feature; `io::lines()`/`fs::watch` cover logs.

## 8.11 parallelism (concurrency research L3) → moved to phase 9 (9.1, 9.2; `par_map` → `task::map`, S37)
`par_map(xs, f)` for S22-pure `f` on worker VMs over `Arc<Program>`, arguments deep-copied (Erlang-style); benchmark `Rc`→`Arc` vs copy first; needs bytecode `map`/`each` loops (shared with 8.8 step F7). `considerations/concurrency.md`.

## 8.12 other open items
- Syntax questions: Q-S21 match details (→ 8.2) · Q-S22 negative indices `xs[-1]` (slices done, negatives R0401) · Q-S23 lazy streams · Q-S24 concurrency for many hosts (→ `proc::all`, 8.11) · Q-S25 one-liner flags `valo -n/-p/-j` + implicit `line` · Q-S26 `filter_map` vs walrus vs `[d for d in … if d != none]` (auto-wrap in `ok` decided: no) · Q-S27 → `considerations/functions-modules.md`.
- Open from 2.x: drop `:` from `if/elif/else` (use `then` / NEWLINE INDENT)? · class over `str`/`bool` cannot read its wrapped value without the hook (R0301) · stage-2 Q1–Q8 run on defaults.
- Open from 7.x: overridable `==`, reflected operators, user dict keys/hashing, lazy iterators, format-spec hook.
- Known holes (true today, from RS research): union members not checked (`fn f(s: board | editor) -> any = s->copy('a')` compiles, R0211 at run time) — "fix now"; `each` drops errs (`try_each` needed); an unused next value of a method or an unused err inside a fn is dropped silently; `os::args`, `os::env` missing (→ 11.1 `env::args`, `env::vars`); computed defaults go stale on copy-update (use a method); distinct `def port as int` keeps a public constructor.
- Lint W0201 (shadowed binding never used). Triple-quoted strings `'''…'''` (S12 provisional). Sets. ~~`items(d)`, dict merge~~ (done in 11.3: `d->items()`, `d->merge`), tuple `<`/`+`.
- Tooling-local steps: DAP D5 (conditional breakpoints, logpoints, expressions), D6 (real stdin/terminal via `runInTerminal`) in `tooling/dap/README.md`; LSP steps in `tooling/lsp/README.md`.
- Feasibility-report ideas not yet scheduled: Datalog `rules` blocks (stratified, semi-naive), PEG grammars as values, YAML/TOML/CSV/Markdown parsers, HTTP client (`ureq` first), SSH, DNS/TCP checks, REPL (`reedline`), WASM build (core only; OS modules behind cargo features, `Err(Unsupported)`), static musl/aarch64 binaries, start-up < 20 ms target.
