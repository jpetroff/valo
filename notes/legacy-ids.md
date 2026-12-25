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
| Historical state research (RS) | [Phase 10](phase-10-state.md) records the supersessions. |
| Historical terminal research (LO) | [Terminal notes](considerations/live-output.md) |
| Rust concurrency study | [Research](../.memory/research-rust-concurrency.md) and [phase 9](phase-9-concurrency.md) |
| old golden folders `tests/golden/m0 … x4` | `golden-map.tsv`, `compiler/tests/golden/README.md` |

## Stages → phases
Stages 1–7 correspond to phases 1–7. Keep original IDs in code and history. Use the [active backlog](phase-8-backlog.md) for current review IDs and [dropped ideas](dropped.md) for retired proposals.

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
| M11 | Retired standalone milestone | B01 · embedded artifacts are 12.5 | – |
| M12 | `match` | 2.2 (O2, O3) · retired [C01–C06](dropped.md) | `match/*` |
| M13 | Records | 2.4 (C1) · retired [C07–C11](dropped.md) | `types/records` |
| M14 | OS commands | 8.5 → 9.3–9.4 | `os/commands`, `os/background` |
| M15 | regex | 5.1 (T2) | `text/regex` |
| M16 | Retired milestone | E07–E08 | – |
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
| L5 ⚠ | Terminal research | `considerations/live-output.md` | – |
| L6 ⚠ | guide, tooling | 6.3 | `libs/examples` |
| X0–X1 | hook protocol | 7.1 | `types/special-methods` |
| X2 | generic `def` | 7.2 | `types/generics` |
| X3–X5 | json, tree, docs/tooling | 7.3 | `std/json`, `std/tree` |

## Decisions and questions
| ID | family | where now |
|---|---|---|
| S1–S38 | syntax decisions (Rounds 1–15) | `decisions.md` (table maps each to its step) |
| D1–D29 ⚠ | stage-1 architecture decisions | `architecture.md` §3 |
| Q1–Q30 ⚠ | stage-1 questions | `architecture.md` §4 |
| stage-2 Q1–Q8 ⚠ | Module and class decisions | `phase-2-modules-classes.md` |
| stage-3 Q1–Q6 ⚠ | accumulator questions | `phase-3-accumulators.md` Decisions |
| Q-S21 … Q-S27 | Historical syntax questions | See the review record and implemented S26–S30. |
| U / D marks | user decision / agent default | every phase file |
| PROV, DECIDED, OPEN | decision status words | `decisions.md` |

## Research IDs
| ID | family | where now |
|---|---|---|
| RS, R6 | Historical state research, formerly 8.8 | [Phase 10 §4](phase-10-state.md) and S38 |
| LO V1–V5, F0–F7 ⚠ | Historical terminal research, formerly 8.7 | [Terminal notes](considerations/live-output.md) |
| Concurrency L0–L3 ⚠ | Worker VMs, formerly 8.11 | [Phase 9](phase-9-concurrency.md) |

## Tooling-local IDs (not migrated; stay in the tooling READMEs)
| ID | family | where |
|---|---|---|
| LSP L0–L6 ⚠ | Editor features | [Language server](../tooling/lsp/README.md) · backlog K |
| DAP D0–D7 ⚠ | Debugger features | [Debug adapter](../tooling/dap/README.md) · backlog L |

## Error codes
E/R codes are stable and unchanged (`compiler/src/diagnostic.rs` `E_CODES`, `vm` `ErrorKind`); each is introduced in the step that lists it in its "Errors" line. `compiler/tests/codes.rs` checks every code appears in some golden `.stderr`.
