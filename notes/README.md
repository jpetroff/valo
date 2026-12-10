# notes/ — plans, decisions and research for valo

For LLM agents first. Replaces the old `.memory/` plans (stage files, syntax decisions, considerations, research); `.memory/` is kept as raw source material only. Old IDs (`S36`, `M8`, `C2`, `L1` …) → `legacy-ids.md`.
Language and tooling docs for users live in `docs/`; this folder is the *why* and the *plan*.

## Files
| file | content |
|---|---|
| `README.md` | this index; how to add a step or golden test |
| `architecture.md` | pipeline, modules, instruction encoding, opcodes, data shapes, D1–D29, Q1–Q30, testing strategy |
| `decisions.md` | syntax decisions S1–S38 (status, U/D, supersessions), lexer notes, open questions Q-S21…Q-S27 |
| `phase-1-core.md` … `phase-7-type-extensions.md` | done phases: steps, decisions, error codes, perf numbers, golden folders |
| `phase-8-backlog.md` | planned work 8.1–8.12 (nothing implemented) |
| `phase-9-concurrency.md` | tasks on worker VMs, `$(…)` commands, `$&(…)` background processes (S37) |
| `phase-10-state.md` | `@state`, loops, frames, `defer`, `on`, `immediate_set` (S38): model, invariants, plan 10.0–10.9, step log |
| `phase-11-system.md` | system std: env, fs, collections, http/ws, browser bridge: audit, decisions, plan 11.0–11.8, step log |
| `considerations/functions-modules.md` | overloads, clauses, imports, Rust native modules (options, rejected alternatives) |
| `considerations/live-output.md` | spinners/progress/frames: minimal path V1–V5, full path F0–F7, 14 decisions |
| `considerations/reactive-state.md` | S33 `with` blocks: locked L1–L7, model, 20 decisions, VM mechanism (archived on branch `isolate-consideration-docs`; superseded in part by S38) |
| `considerations/concurrency.md` | Rust concurrency survey, integration levels L0–L3, verdicts on RS/LO decisions |
| `considerations/feasibility.md` | founding feasibility report and where valo deviated |
| `releasing.md` | releases: checklist for the next one, `release.yml` workflow, `valo --version` build info, decisions R1–R8, release log |
| `legacy-ids.md` | every old ID and file name → new place; ID collision warnings |
| `golden-map.tsv` | old golden path → new golden path (restructure of 2026-12-05) |

## Phases and steps
Status: **done** = implemented and tested on `main`; **planned** = not started. Golden folders are under `compiler/tests/golden/` (index: its `README.md`).

| step | name | old IDs | status | golden folders | source (.memory) |
|---|---|---|---|---|---|
| 1.1 | pipeline-arithmetic | M0, M1 | done | `basics/run`, `basics/arithmetic` | plan-stage-1 |
| 1.2 | bindings-conditionals | M2, M3 | done | `basics/bindings`, `basics/conditionals` | plan-stage-1 |
| 1.3 | functions-calls | M4, M4b, M5 | done | `functions/calls`, `functions/keywords-defaults`, `recursion/tail-calls` | plan-stage-1 |
| 1.4 | closures-partials | M6 | done | `functions/closures-partials` | plan-stage-1 |
| 1.5 | strings-io-results | M7a, M7b | done | `text/strings`, `std/fs-io`, `results/core` | plan-stage-1 |
| 1.6 | lists | M8 | done | `collections/lists` | plan-stage-1 |
| 1.7 | diagnostics-runtime-types | M9, M10 | done | `diagnostics/codes`, `types/annotations` | plan-stage-1 |
| 2.1 | modules | I0–I4 | done | `results/lowercase-names`, `modules/paths`, `modules/imports`, `modules/std-headers` | plan-stage-2 |
| 2.2 | overloads-match | O1–O3 | done | `functions/overloads`, `match/expressions`, `match/clauses` | plan-stage-2 |
| 2.3 | tuples-dicts | C0 (= M8b) | done | `collections/tuples-dicts` | plan-stage-2 |
| 2.4 | records-classes | C1–C3 | done | `types/records`, `types/classes`, `types/builtin-methods`, `types/operators`, `types/special-methods` | plan-stage-2 |
| 2.5 | std-json | C4 | done | `std/json` | plan-stage-2 |
| 3.1 | acc-tail | A0, A1, A2, A4 | done | `recursion/tail-decorator`, `recursion/accumulators` | plan-stage-3 |
| 3.2 | own-loops | A3 | done | `recursion/own-loops` | plan-stage-3 |
| 4.1 | strict-signatures | F0–F4 | done | `types/function-types/runtime`, `…/lambdas`, `…/compile-time` | plan-stage-4 |
| 5.1 | text-operators-regex | T0–T2 (M15) | done | `text/operators`, `text/regex` | plan-stage-5 |
| 5.2 | slices-patterns-formats | T3–T6 | done | `text/slices`, `text/patterns`, `text/formats` | plan-stage-5 |
| 6.1 | runtime-env-tty | L0, L1 | done | `modules/library-path`, `std/env-tty` | plan-stage-6 |
| 6.2 | terminal-libraries | L2–L4 | done | `libs/term`, `libs/layout`, `libs/prompt` | plan-stage-6 |
| 6.3 | guide-tooling | L6 | done | `libs/examples` | plan-stage-6 |
| 7.1 | hook-protocol | X0, X1 | done | `types/special-methods`, `types/operators` | plan-stage-7 |
| 7.2 | generic-def | X2 | done | `types/generics` | plan-stage-7 |
| 7.3 | std-json-tree | X3–X5 | done | `std/json`, `std/tree` | plan-stage-7 |
| 8.1 | bytecode-files | M11 | planned | – | plan-stage-1 |
| 8.2 | match-rest | M12 rest | planned | – | plan-stage-1, decisions-syntax |
| 8.3 | unions-validate | M13 rest | planned | – | plan-stage-1/2, decisions-syntax S17/S18 |
| 8.4 | effects | S22 | planned | – | decisions-syntax, Feasibility Report |
| 8.5 | os-commands | M14, S23 | planned | – | plan-stage-1, decisions-syntax |
| 8.6 | test-files | M16, S25 | planned | – | plan-stage-1, decisions-syntax |
| 8.7 | live-output | V1–V5 (L5) | planned | – | considerations-live-output |
| 8.8 | reactive-state | S33, RS order 0–7, LO F0–F7 | → phase 10 (S38) | – | considerations-reactive-state, research-reactive-state/ |
| 8.9 | native-modules | stage-2 Q7 | planned | – | considerations-functions-modules |
| 8.10 | runtime-data-perf | D1, D17, D18, Q-S23 | planned | – | several |
| 8.11 | parallelism | concurrency L3 | planned | – | research-rust-concurrency |
| 8.12 | other open items | Q-S21…Q-S27, lints | planned | – | several |
| 9.0 | decisions-notes | S37 | done | – | phase-9-concurrency |
| 9.1 | portable-values | concurrency L3 | done | – | phase-9-concurrency |
| 9.2 | tasks | concurrency L3, 8.11 | done | `concurrency/tasks` | phase-9-concurrency |
| 9.3 | commands | M14, S23, S37 | done | `os/commands` | phase-9-concurrency |
| 9.4 | background | S37, live-output V5 | done | `os/background` | phase-9-concurrency |
| 9.5 | docs-tooling | S37 | done | – | phase-9-concurrency |
| 10.0 | decisions | S38 | done | – | phase-10-state |
| 10.1 | host-events | live-output V2 | done | `state/host` | phase-10-state |
| 10.2 | state-values | S38 1–4, 13 | done | `state/values` | phase-10-state |
| 10.3 | loop-runtime | S38 5 | done | Rust tests | phase-10-state |
| 10.4 | with-defer | S38 5, 6, 9 | done | `state/with`, `state/defer`, `state/errors` | phase-10-state |
| 10.5 | on | S38 8 | done | `state/on` | phase-10-state |
| 10.6 | immediate | S38 7 | done | `state/immediate` | phase-10-state |
| 10.7 | sources-tasks | S38 10, 12 | done | `state/sources` | phase-10-state |
| 10.8 | nested | S38 11 | done | `state/nested` | phase-10-state |
| 10.9 | docs-tooling | S38 | done | fmt stability, `examples/` | phase-10-state |
| 11.0 | decisions | 8.12 | done | – | phase-11-system |
| 11.1 | env | 8.12 `os::args` | done | `std/env` | phase-11-system |
| 11.2 | fs | – | done | `std/fs` | phase-11-system |
| 11.3 | collections | 8.12 `items(d)`, dict merge | done | `collections/helpers` | phase-11-system |
| 11.4 | http-core | S38 10 `net::listen` | done | `std/http`, `tests/net.rs` | phase-11-system |
| 11.5 | http-source | S38 10 | done | `std/http` (`listener*`, `scripted_next`), `tests/guide.rs` chat | phase-11-system |
| 11.6 | browser | modular-linking §3.4 | done | `tooling/web/test.mjs`, `std/js` | phase-11-system |
| 11.7 | small | – | done | `text/codecs`, `std/random`, `std/time`, `codec.rs` unit tests | phase-11-system |
| 11.8 | docs-tooling | – | done | `tooling/lsp/tests/smoke.rs` `system_modules`, `examples/`, showcase | phase-11-system |
Order of phase 8 is not decided. Suggested by the research: 8.7 V1–V4 first (no language change), union-member check and `try_each` (8.12 holes) any time.

## Conventions
- Step ID `<phase>.<n>` + kebab name; stable. Never renumber a done step; add new steps at the end of a phase or as a new phase.
- Marks: **U** = user decision, **D** = agent default (approved with a plan or chosen while building). Status words in `decisions.md`: DECIDED, PROV, OPEN. Rejected alternatives are kept with their reason (they stop re-litigation).
- Keep prose short: tables and bullets; numbers with units and the commit/state they were measured on.
- Code comments keep citing syntax decisions as `(S<n>)`; for new work cite the step (`(8.5)`) or `S<n>` if a new syntax decision is recorded.
- Error codes: E = compile time, R = runtime; never reuse a retired code (E0202 retired). Each step's "Errors" line lists codes it introduced.

## How to add a step
1. Pick the phase (new phase file `phase-<n>-<name>.md` if the work is a new theme; move items out of `phase-8-backlog.md` when they start).
2. Write the step section first: goal, decisions (U/D, options and rejected alternatives), golden folders, errors, verification. Record new syntax in `decisions.md` as `S<next>` with round/date.
3. Add the row to the table above and, if old IDs are involved, to `legacy-ids.md`.
4. Goldens first (below), then code, `make ci`, docs in `docs/`, then mark the step **done** with date and commits.

## How to add a golden test
Full rules: `compiler/tests/golden/README.md`. Short form:
1. Choose `compiler/tests/golden/<area>/<topic>/` by what the program tests (not by step); new topic folder if none fits, and add it to the golden README table with its notes step.
2. Write `<name>.vl` and the expected `<name>.stdout` by hand (plus `.stderr`, `.exit`, `.args`, `.stdin`, `.env`, `<name>.files/` as needed); avoid stem clashes inside a folder.
3. `make test-golden FILTER=<area>/<topic>`; `VALO_BLESS=1` only to accept reviewed output. Every new error code needs a golden `.stderr` (`tests/codes.rs`).
