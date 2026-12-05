# Considerations: feasibility report (summary)

Source: `.memory/Feasibility Report A Functional Scripting Language in Rust.md`, 2026-11-24. The project's starting point; predates every phase. Working name there `yl`/`.ylc`; now valo `.vl`/`.vlc`.
Use: background for why valo exists and for unscheduled ideas (`phase-8-backlog.md`). Where valo later decided differently, the deviation is noted (→).

## Verdict
Feasible for one student in 2–3 semesters part-time **if scope is cut hard**; combining Perl + Haskell + Prolog + PHP is not. Strongest original angle: immutable design → **every OS effect can be recorded, mocked, replayed, printed as a plan** (`--dry-run`, `--trace`, `--replay`) — build around it (→ 8.4).
Five corrections:
1. strict by default, not lazy (laziness hurts predictability/debugging); lazy only for streams + explicit `lazy` (→ strict; lazy streams Q-S23 open).
2. Datalog rules, not full Prolog (terminates, explainable; no backtracking/cut) (→ not scheduled).
3. errors-as-values and effects-as-data buy robustness, not "functional" itself (bug-rate studies: small effects); the fixes are typed results, no word splitting, argv-safe commands, dry-run.
4. PHP opcache is the wrong model for bytecode files; copy `.pyc`/Lua chunks: versioned, cached, optional file (→ 8.1).
5. WASM runs the core, not OS features; OS access as pluggable host modules (→ `Host` trait, D9).

## Fact-check of the original assumptions
| assumption | verdict | correction |
|---|---|---|
| Perl designed around language processing | mostly true | text extraction/reports; copy text ergonomics, not context sensitivity |
| Haskell: monads, "partially calculated functions", immutability | true, term fix | partial *application*; a partial function = undefined for some inputs (avoid) |
| Scala gives rules and laziness | partly wrong | gives `lazy val`, `LazyList`, `match`, case classes, `for`; rules come from Prolog |
| Prolog rules fit scripting | re-frame | Datalog (Flix embeds it) |
| lazy evaluation desirable | re-frame | strict + lazy streams |
| PHP bytecode-compiled but interpreted | true | Zend opcodes per request, OPcache (always built in since 8.5); poor model for shipping |
| bytecode on the fly or static | true | version the format; never load untrusted bytecode |
| Rust is a fine basis | true | pains: cyclic GC, slow builds, borrow checker while learning; use arenas/indices (Roc rewrite to Zig as counterexample) |
| crates mean less to write | true | check maintenance |
| Rust VM runs anywhere incl. WASM | half true | no processes in WASI/browser; OS features optional |
| functional scripts less error-prone | weakly supported | Ray et al. 2014 effects mostly vanish in Berger et al. 2019; argue by mechanisms (typed errors, no splitting, idempotence, dry-run) |
Notes: Perl — borrow regex operators, interpolation, here-docs, named captures, one-liner flags `-n -p -i -e`; avoid scalar/list context, `$_`, TMTOWTDI; Raku grammars for real parsing. Haskell — keep immutability, ADTs, matching, partial application, purity, `do`-like sequencing of fallible work; purity > laziness (Peyton Jones 2003); defer general monads (needs type classes). Scala — syntax of FP in a practical language; `os-lib`, Ammonite/scala-cli. WASI 0.3 (June 2026) async; WASI 1.0 late 2026/early 2027; `std::process` errors on WASI.

## Prior art
Nushell (structured pipelines, spans, crate list) · Oils/YSH (bash pitfall catalogue) · Babashka (functional bash replacement, 25 ms startup, `process`/`fs` APIs) · Nickel (contracts) · Flix (first-class Datalog, effects) · Koka (effect handlers, Perceus RC) · Starlark-rust (determinism, sandboxing) · jq/jaq (path filters) · Koto, Rune, Rhai (embeddable VMs) · Steel (Scheme VM, tail calls) · Raku (grammars) · Scala os-lib/scala-cli · Dhall, CUE, Pkl. Also Elvish, Murex, Amber, zx, Unison, Gleam. None combines functional core + Datalog + recordable effects for ops. Honest alternative: Nushell/Babashka cover day-to-day needs; the case for valo is the course, learning, effects-as-data.

## Pros / cons
| | pros | cons |
|---|---|---|
| learning | every compiler topic end to end | Rust + design + compilers at once |
| fit | immutable + pure → testable, replayable; results stop silent failures | heavier than shell for 3-line jobs |
| text/AI | regex literals, PEG, JSON/Markdown values beat bash+jq+sed | Python's AI libraries |
| robustness | argv-safe commands, typed errors, dry-run, replay | depends on stdlib design (`proc` API) |
| implementation | crates; static binary by `scp` | tracing GC hard; slow builds; own every VM bug |
| portability | Linux, macOS, Windows, WASM core | OS features differ; WASM cannot spawn |
| bytecode | skip parsing, caching | versioning, stale caches, untrusted bytecode |
| longevity | daily use drives design | no ecosystem; keep a bash fallback for repairing the machine |

## Recommended design (→ valo outcome)
- Strict; lazy `Stream` + explicit `lazy` (→ strict; streams open).
- Immutable values only (numbers, str, bytes, lists, maps, records, tagged unions `Ok Err Some None`), persistent structures (→ immutable; lowercase `ok`/`err`, no `some` (S9, S28); persistent collections 8.10; unions 8.3).
- Everything an expression; no statements, no `null` (→ yes; `none` is a value of `T | none`).
- **Curried functions**, partial application, `|>`, `.field` shorthand lambda (→ **not curried** (S1); `_` partials; `|>` to first arg; no `.field` lambda).
- Proper tail calls (→ TAILCALL, M5; `@tail`, phase 3).
- Exhaustive matching with destructuring of records/lists/regex captures (→ partial: 2.2, 5.2; rest 8.2).
- Types: dynamic + runtime shapes/contracts first (`let cfg: {…} = json.parse(text)` with error path), then HM + row polymorphism, keep a `Json` type, skip type classes (→ runtime-checked annotations (1.7), required fn annotations (S13), strict fn types (S32); `json::value`; HM later 8.10).
- Errors as values, `?`, `try { … }` blocks, `.context("…")`, unhandled `Err` → non-zero exit with context chain (→ `?`, `context`, exit 1 with chain; no `try` blocks).
- Effects through one door: real / `--dry-run` / `--record` / `--replay` handler (→ `Host` trait exists; handler modes 8.4).
- Purity annotation `pure`/`io`, compiler forbids io from pure (→ **rejected**: S22 infers an io bit, no restriction, no keyword).
- Text: regex literals `/…/` with named captures as patterns; `"${x}"`, raw strings, here-docs, `dedent`; PEG grammars as values; JSON/YAML/TOML/CSV/Markdown parsers; one-liner mode `-n -p -j` (→ `re'…'` (S24), `'{x}'` (S12), raw `r'…'`, regex patterns in `match` (5.2), JSON (2.5, 7.3); triple-quoted strings, PEG, other formats, one-liners (Q-S25) open).
- Processes: argv command literals `` cmd`ssh ${host} df -h /` ``, result records `{status, stdout, stderr, duration}`, non-zero = `Err` unless `.allow_fail()`, pipes, timeouts, retries, `par_map(…, limit:)` across hosts, Ansible-style `ensure.*` reporting changed/unchanged (→ S23 backticks + `run(…, allow_fail=)` (8.5); many hosts via `proc::all` / L3).
- Network: HTTP client, DNS, TCP checks, SSH exec/copy, tiny HTTP server, all through the effect door (→ open).
- Rules: `rules { alert(h, m) :- disk(h, m, p), p > 85, not silenced(h). }`, stratified Datalog with negation, naive → semi-naive, explain by derivation (→ open).
- Sample script used `use std/{proc, json, md, http}`, `type Disk = {…}`, `fn disk(host) io = cmd`…` |> proc.run? |> .stdout |> lines |> drop(1) |> map(…)`, `rules`, `par_map(disk, limit: 4)`, `query(alert)`; run with `--dry-run` / `--replay last.rec`.

## Architecture recommended (→ outcome)
- Stages: lexer (`logos` or hand-written; regex/command literals need modes) → parser (hand-written recursive descent + Pratt; alternatives chumsky, lalrpop, pest, rowan) → resolve + desugar (HIR, spans on every node) → checks (purity, exhaustiveness, later types) → ANF IR → codegen (chunks, constants, line table, upvalue descriptors) → serialization (`.ylc` magic + version + source hash; recompile if stale) (→ hand-written lexer and Pratt parser, desugar, resolve, codegen; **no ANF IR yet** (D1); serialization 8.1).
- Workspace crates `syntax compiler vm stdlib cli wasm`; arenas/indices (`la-arena`, `id-arena`, `slotmap`) (→ crates `compiler`, `vm`, tooling).
- VM: register-based like Lua 5 (stack VM acceptable for v1); plain `enum Value` with `Rc`; NaN-boxing later if ever; closures with upvalues, `TAILCALL`, `CALL_HOST` through the effect handler; error values carry traces (→ register VM, 32-bit instrs, copied captures (D5), natives via Host, traces).
- Memory: **reference counting, no tracing GC** — strict + immutable → no cycles (Koka Perceus, Lean 4); cycles only via recursive closures/lazy thunks → top-level fn tables, `letrec` by index; `gc-arena`/`dumpster` if ever needed; `imbl`/`rpds` for persistence (→ `Rc`, acyclic by construction).
- Bytecode: on the fly, `build -o`, self-contained (append to VM binary like Deno/Bun); refuse other format versions; verify jumps/registers or load only own bytecode (Lua 5.2 verifier removal → sandbox escape); `postcard`/`rkyv`, **not `bincode`** (RUSTSEC-2025-0141) (→ 8.1).
- WASM: `vm` + pure stdlib to `wasm32-unknown-unknown` (playground, `wasm-bindgen`) and `wasm32-wasip2` (Wasmtime); OS modules behind cargo features → `Err(Unsupported)` (→ open).
- Crates: lexing/parsing (logos, chumsky, lalrpop, pest, winnow, rowan) · diagnostics ariadne/miette/codespan-reporting (→ **ariadne** used) · salsa (only with LSP) · REPL reedline/rustyline · CLI clap (→ used) · persistent imbl/rpds (`im` unmaintained) · regex/fancy-regex (→ `regex`, `regex-syntax`) · serde_json, toml, csv · YAML saphyr/serde-saphyr/yaml-rust2 (`serde_yaml` deprecated, `serde_yml` unsound) · Markdown comrak/pulldown-cmark/markdown · jaq-core · std::process/duct/nix · sysinfo · HTTP ureq first, reqwest · SSH russh/ssh2 or shell out · notify · postcard/rkyv · tracing · LSP tower-lsp-server · tests insta, proptest, criterion (→ insta, proptest used) · wasm-bindgen, wasmtime · cranelift (probably never).

## Debuggability features (remote machines)
| feature | status |
|---|---|
| `--dry-run` (log effects, return planned values) | 8.4 |
| `--trace` JSON-lines (entry, effect, args, result, duration, span) | 8.4 |
| `--record` / `--replay` | 8.4 |
| context chains with spans | done (1.5) |
| non-zero exit on unhandled err; `--error-format json` | exit done; JSON format 8.4 |
| deterministic mode (clock, random, env from handler) | 8.4 |
| `assert` and contracts with field paths | `assert` done (D29); `validate` 8.3 |
| built-in `test` blocks with effect mocks | 8.6 (S25) |
| static musl/aarch64 binaries | open |
| `Secret` redaction | 8.4 |
| default timeouts and retries | 8.5 |
Also: plan/apply with idempotent `ensure.*` (Terraform style); lint for footguns (unused Result, unchecked `allow_fail`, command from unvalidated string; ShellCheck catalogue).

## Learning path (as recommended)
Weeks 1–3 Rust Book 1–10, 13 + Rustlings · weeks 4–7 Lox tree-walker in Rust, then read `loxido` and write a bytecode VM · week 8+ own language. Habits: own data + index refs; `Rc` for runtime values only; clone freely early; one big enum per tree level; `Result<T, Diagnostic>` collecting several; snapshot tests (insta); avoid `unsafe`, `async`, macros early (→ `unsafe_code = forbid`).

## Roadmap risks and scope
Plan ~1 year at 10 h/week, seven phases each runnable; phases 1–2 = course deliverable; phase 4 (recordable effects) must not be delayed by phase 5 (types); keep real homelab scripts in `examples/` as regression suite.
| risk | likelihood | mitigation |
|---|---|---|
| scope creep from five paradigms | high | minimal core; every feature serves a real script |
| learning Rust stalls | high | Lox warm-up, indices, clone freely |
| type system takes over | medium | dynamic + contracts first; HM separate |
| GC/memory bugs | medium | RC on immutable data; no `unsafe` |
| syntax bikeshedding | medium | copy Gleam/F#/Elixir pipes; change only what hurts |
| slow startup | low–medium | measure; hello world < 20 ms; cache bytecode |
| language breaks the server it should fix | medium | bash fallback; `--dry-run` first |
| course deadline vs ambition | high | agree on the graded milestone |
**Skip in v1:** laziness by default, type classes · full Prolog · macros/user syntax · own regex engine, async runtime, HTTP stack, YAML parser · JIT, NaN-boxing · threads inside the VM (parallel host calls on a pool; VM single-threaded) · Windows process semantics · package manager.
**Keep:** Result errors, argv-safe commands, effect handler with dry-run/replay, text and JSON built-ins, good error messages.

## Further reading (kept short)
Crafting Interpreters; Ball's Go interpreter/compiler books; Siek *Essentials of Compilation*; Cooper/Torczon; Appel ML; Peyton Jones functional implementation books; Pierce TAPL; Diehl *Write You a Haskell*; Dunfield/Krishnaswami bidirectional typing; Perceus (PLDI 2021); Counting Immutable Beans; Lua 5.0 implementation paper; Flix Datalog papers (OOPSLA 2020, 2025); *Foundations of Databases* (Datalog); Leijen algebraic effects, Effekt; Peyton Jones "hair shirt"; Wall "Natural Language Principles in Perl". Codebases: loxido, Koto/Rune/Rhai, Nickel, Nushell + reedline, Gleam, Piccolo/gc-arena, jaq, Starlark-rust. Source URLs in the original file.
