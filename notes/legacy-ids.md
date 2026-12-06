# Legacy IDs → notes

Every ID used in `.memory/`, commit messages and code comments (`(S36)`, `(M8)`, `(C2)`, `(O1)`, `(D5)`, `(Q17)`, `(A3)`, `(L1)`, `(X4)` …) and where it lives now. Code comments are **not** renamed; use this table to resolve them.
**Collisions** (same letter, different families) are marked ⚠. Resolve by context: a `.rs` comment next to syntax usually means S/M/C/O/I; `(D5)` in compiler/VM code = stage-1 decision D5 (captures by value), in `tooling/dap` = DAP step D5.

## Files
| old file (alias) | now |
|---|---|
| `plan-stage-1.md` (`plan-mvp.md`) | `phase-1-core.md`, `architecture.md`; post-MVP list → `phase-8-backlog.md` |
| `plan-stage-2.md` (`plan-post-mvp.md`) | `phase-2-modules-classes.md` |
| `plan-stage-3.md` | `phase-3-accumulators.md` |
| `plan-stage-4.md` | `phase-4-function-types.md` |
| `plan-stage-5.md` | `phase-5-text.md` |
| `plan-stage-6.md` | `phase-6-terminal.md` |
| `plan-stage-7.md` | `phase-7-type-extensions.md` |
| `decisions-syntax.md` (`syntax.md`) | `decisions.md` |
| `considerations-functions-modules.md` (`design-dispatch-imports.md`) | `considerations/functions-modules.md` |
| `considerations-reactive-state.md` (RS) + `research-reactive-state/` | `considerations/reactive-state.md` (research folder stays in `.memory/` as raw material) |
| `considerations-live-output.md` (LO) | `considerations/live-output.md` |
| `research-rust-concurrency.md` | `considerations/concurrency.md` |
| `Feasibility Report A Functional Scripting Language in Rust.md` | `considerations/feasibility.md` |
| old golden folders `tests/golden/m0 … x4` | `golden-map.tsv`, `compiler/tests/golden/README.md` |

## Stages → phases
Stage N = phase N for N = 1…7. Post-MVP milestones that were never started (M11, M14, M16, rest of M12/M13) and all research → phase 8.

## Milestone codes
| code | meaning | step | golden folder(s) |
|---|---|---|---|
| M0 | skeleton, `print(1 + 2)` | 1.1 | `basics/run` |
| M1 | lexer, arithmetic, Pratt parser | 1.1 | `basics/arithmetic` |
| M2 | `let`, names, scopes, shadowing | 1.2 | `basics/bindings` |
| M3 | bool/float, comparisons, `and/or/not`, `if`, `assert` | 1.2 | `basics/conditionals` |
| M4 | named fns, calls | 1.3 | `functions/calls` |
| M4b | keyword args, defaults (S19) | 1.3 | `functions/keywords-defaults` |
| M5 | tail calls, recursion | 1.3 | `recursion/tail-calls` |
| M6 | lambdas, closures, partials, pipes | 1.4 | `functions/closures-partials` |
| M7 (M7a, M7b) | strings, interpolation, io; `none`, results, `?` | 1.5 | `text/strings`, `std/fs-io`, `results/core` |
| M8 | lists, comprehensions, natives with callbacks | 1.6 | `collections/lists` |
| M8b | tuples, dicts (= C0) | 2.3 | `collections/tuples-dicts` |
| M9 (M9a–c) | error codes, diagnostics | 1.7 | `diagnostics/codes` |
| M10 (M10a, M10b) | runtime type checks of annotations | 1.7 | `types/annotations` |
| M11 | bytecode files `.vlc` | 8.1 | – |
| M12 | `match` | core 2.2 (O2, O3); rest 8.2 | `match/*` |
| M13 | records, unions, `validate` | records 2.4 (C1); rest 8.3 | `types/records` |
| M14 | OS commands | 8.5 | – |
| M15 | regex | 5.1 (T2) | `text/regex` |
| M16 | test files | 8.6 | – |
| I0 | lowercase `ok/err` | 2.1 | `results/lowercase-names` |
| I1 | multi-file positions | 2.1 | (guard test in `diagnostic.rs`) |
| I2 | `::` paths | 2.1 | `modules/paths` |
| I3 | `.vl` imports | 2.1 | `modules/imports` |
| I4 | std headers | 2.1 | `modules/std-headers` |
| O1 | `overload fn` | 2.2 | `functions/overloads` |
| O2 | core `match` | 2.2 | `match/expressions` |
| O3 | `\|` clauses | 2.2 | `match/clauses` |
| C0 | tuples, dicts (= M8b) | 2.3 | `collections/tuples-dicts` |
| C1 | `def` aliases, records | 2.4 | `types/records` |
| C2 | methods, classes | 2.4 | `types/classes` |
| C3 | built-in methods, operators, hooks | 2.4 | `types/builtin-methods`, `types/operators`, `types/special-methods` |
| C4 | std `json` | 2.5 | `std/json` |
| A0 | S31 recorded | 3.1 | – |
| A1 | `@tail` | 3.1 | `recursion/tail-decorator` |
| A2 | `@acc` | 3.1 | `recursion/accumulators` |
| A3 | own loops (CALLOWN, TAILOWN) | 3.2 | `recursion/own-loops` |
| A4 | docs, tooling | 3.1 | – |
| F0–F4 ⚠ | strict fn signatures (S32) | 4.1 | `types/function-types/{runtime,lambdas,compile-time}` (old f1, f2, f3) |
| T0–T2 | text operators, regex | 5.1 | `text/operators`, `text/regex` |
| T3–T6 | slices, patterns, formats, docs | 5.2 | `text/slices`, `text/patterns`, `text/formats` |
| L0–L1 ⚠ | S35, library path, `env`, `tty` | 6.1 | `modules/library-path`, `std/env-tty` |
| L2–L4 ⚠ | `term`, `layout`, `prompt` | 6.2 | `libs/term`, `libs/layout`, `libs/prompt` |
| L5 ⚠ | live output research | `considerations/live-output.md`, 8.7 | – |
| L6 ⚠ | guide, tooling | 6.3 | `libs/examples` |
| X0–X1 | hook protocol | 7.1 | `types/special-methods` |
| X2 | generic `def` | 7.2 | `types/generics` |
| X3–X5 | json, tree, docs/tooling | 7.3 | `std/json`, `std/tree` |

## Decisions and questions
| ID | family | where now |
|---|---|---|
| S1–S36 | syntax decisions (Rounds 1–13) | `decisions.md` (table maps each to its step) |
| D1–D29 ⚠ | stage-1 architecture decisions | `architecture.md` §3 |
| Q1–Q30 ⚠ | stage-1 questions | `architecture.md` §4 |
| stage-2 Q1–Q8 ⚠ | modules/classes open questions | `phase-2-modules-classes.md` Decisions |
| stage-3 Q1–Q6 ⚠ | accumulator questions | `phase-3-accumulators.md` Decisions |
| Q-S21 … Q-S27 | open syntax questions | `decisions.md` end, `phase-8-backlog.md` 8.12 |
| U / D marks | user decision / agent default | every phase file |
| PROV, DECIDED, OPEN | decision status words | `decisions.md` |

## Research IDs
| ID | family | where now |
|---|---|---|
| RS L1–L7 ⚠ | locked points of reactive state (= S33 1–7) | `considerations/reactive-state.md` |
| RS decisions 1–20 | open reactive-state decisions | same file, Decisions |
| RS order 0–7 | reactive-state implementation order | same file; `phase-8-backlog.md` 8.8; replaced by phase 10 (`phase-10-state.md` §5) |
| RS marks M1/M2 ⚠ | per cycle / per arm | same file (not milestones M1/M2) |
| RS rules 1–8 (§3.4) | `@needs` rules | same file |
| R6 D1–D9 ⚠, rules 1–41 | adversarial review (`.memory/research-reactive-state/reports/06-review.md`) | cited in `reactive-state.md`, `concurrency.md` |
| LO decisions 1–14 | live-output decisions | `considerations/live-output.md` |
| V1–V5 | live-output minimal path | `live-output.md`; `phase-8-backlog.md` 8.7 |
| LO F0–F7 ⚠ | live-output full path (≠ phase-4 F0–F4) | `live-output.md`; 8.8 |
| concurrency L0–L3 ⚠ | integration levels | `considerations/concurrency.md`; L3 → 8.11 |

## Tooling-local IDs (not migrated; stay in the tooling READMEs)
| ID | family | where |
|---|---|---|
| LSP L0–L3 ⚠ | editor features (L0 grammar, L1 diagnostics, L2 navigation, L3 signature help) | `tooling/lsp/README.md` |
| DAP D0–D6 ⚠ | debugger steps (D5 conditional breakpoints, D6 `runInTerminal` open) | `tooling/dap/README.md` |

## Error codes
E/R codes are stable and unchanged (`compiler/src/diagnostic.rs` `E_CODES`, `vm` `ErrorKind`); each is introduced in the step that lists it in its "Errors" line. `compiler/tests/codes.rs` checks every code appears in some golden `.stderr`.
