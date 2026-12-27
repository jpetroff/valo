# Golden tests

End-to-end programs run by `compiler/tests/golden.rs` with the real `valo FILE`; stdout, stderr and exit code are compared with files next to the program.
Layout: `golden/<area>/<topic>/<name>.vl`. The harness recurses, so a deeper level is fine when a topic grows (e.g. `types/function-types/*`).
Steps (`1.3`, `2.4`, …) refer to `notes/` (`notes/README.md`); old milestone folder names (`m4`, `c3`, …) map to these folders in `notes/golden-map.tsv`.

## Files of one test

| file | meaning |
|---|---|
| `<name>.vl` | the program |
| `<name>.stdout` | expected stdout (required, may be empty) |
| `<name>.stderr` | expected stderr (absent = must be empty) |
| `<name>.exit` | expected exit code (absent = 0) |
| `<name>.args` | extra `run` flags, e.g. `--echo` (before the file) |
| `<name>.argv` | arguments for the program, after the file (`env::args()`) |
| `<name>.stdin` | stdin to feed |
| `<name>.env` | environment, one `KEY=VALUE` per line; `KEY` alone removes it |
| `<name>.files/` | fixtures copied next to the program (other modules, input files); not collected as tests |

Each program runs alone in a fresh directory (`name.vl:1:1` in messages), with `NO_COLOR`, no terminal, and `VALO_PATH` = the repository's `libs/` (shown as `<libs>`).

## Adding a test

1. Pick the folder below by what the program exercises (not by when it was written). No folder fits: add `<area>/<new-topic>/` and a row here.
2. Write `<name>.vl` and the expectation files **by hand**; names are `snake_case`, unique within the folder.
3. `make test-golden FILTER=<area>/<topic>` (= `VALO_GOLDEN=… cargo test -p valo-compiler --test golden`).
4. `VALO_BLESS=1` (`make bless FILTER=…`) rewrites expectations from the actual output: review the diff before keeping it.
5. A new error code needs at least one golden whose `.stderr` contains `error[CODE]` (`tests/codes.rs`).
6. Every golden `.vl` must survive `valo fmt` (`tests/fmt.rs`) and, if it has a stderr, give the same errors as the second file of a program (`diagnostic.rs` test).

## Folders

| folder | covers | notes step |
|---|---|---|
| `basics/run` | empty program, comments, no output without `--echo` | 1.1 |
| `basics/arithmetic` | int literals, `+ - * // % **`, precedence, overflow, line layout, lexer/parser errors | 1.1 |
| `basics/bindings` | `let`, shadowing, blocks, undefined / use before definition, `_` | 1.2 |
| `basics/conditionals` | bool, float, comparisons and chains, `and/or/not`, `if/elif/else`, `assert`, tab indentation | 1.2 |
| `functions/calls` | `fn`, calls, arity, natives, `print`, pipes, annotations required, conversions | 1.3 |
| `functions/keywords-defaults` | keyword arguments, defaults, E0421–E0425 | 1.3 |
| `functions/closures-partials` | lambdas, captures, local fns, `_` partials, pipe into `_` | 1.4 |
| `functions/overloads` | `overload fn` families, dispatch, R0209, E0601–E0603 | 2.2 |
| `recursion/tail-calls` | proper tail calls, stack limits, truncated traces | 1.3 |
| `recursion/tail-decorator` | `@tail`, decorators, E0801, E0803 | 3.1 |
| `recursion/accumulators` | `@acc`, own calls, E0802, E0804, privacy across modules | 3.1 |
| `recursion/own-loops` | own tail calls kept in the frame (`TAKE`, `LOOP`) | 3.2 |
| `text/strings` | string literals, escapes, interpolation, raw strings, `print(end=)` | 1.5 |
| `text/operators` | `\ \* \? \?? \- \/`, repeat `*`, text methods, R0105 | 5.1 |
| `text/regex` | `re'…'` literals and values, E0011 | 5.1 |
| `text/slices` | `s[i]`, `x[a:b]` on str and list | 5.2 |
| `text/patterns` | text and regex patterns in `match`, E0606 | 5.2 |
| `text/formats` | format specs `'{x:>8.2}'`, E0012 | 5.2 |
| `text/codecs` | `to_base64`/`from_base64` (both alphabets, padding optional, whitespace), `to_hex`/`from_hex`, `url_encode`/`url_decode`; errs: bad characters, cut short, bytes that are not UTF-8 | 11.7 |
| `results/core` | `none`, `ok/err`, `?`, `context`, `unwrap`, `or_else`, R0601 trails | 1.5 |
| `results/lowercase-names` | `ok`/`err` names, help for old `Ok`/`Err`/`error` | 2.1 |
| `collections/lists` | lists, indexing, `range`, `map/filter/reduce/…`, comprehensions, `in`, re-entry limits | 1.6 |
| `collections/tuples-dicts` | tuples, dicts, `.key`, dict comprehensions, `dict<…>`/`tuple<…>` annotations | 2.3 |
| `collections/helpers` | prelude helpers (`zip … compact`, `sum`, `uniq`, `group_by`), `get_in`/`set_in`/`update_in`, `range(step=)`, the 11.3 dict and list methods, their R0206/R0401 errors | 11.3 |
| `match/expressions` | core `match`: literals, type tests `n: T`, `ok(p)/err(p)`, guards, E0604 | 2.2 |
| `match/clauses` | `\| pat ~> expr` clauses under a fn header, E0605 | 2.2 |
| `types/annotations` | runtime checks of annotations, R0204, E0401 (also constant list, tuple and dict literals); E0404 for `let`s, results and defaults (`never_*`) | 1.7 |
| `types/function-types/runtime` | strict function signatures checked on entry (F1) | 4.1 |
| `types/function-types/lambdas` | lambdas taking expected types (F2) | 4.1 |
| `types/function-types/compile-time` | calls through function types checked at compile time (F3) | 4.1 |
| `types/records` | `def` aliases and records, calls of aliases (forwarding, checked casts), spread copy, E0701, E0704 | 2.4 |
| `types/classes` | methods, implicit `self`, `->`, delegation, E0404, E0702, E0703, R0211 | 2.4 |
| `types/builtin-methods` | methods of built-in types (`s->trim()`), removed flat helpers | 2.4 |
| `types/operators` | operator methods `fn +` … `fn <=`, their lookup and errors | 2.4 |
| `types/special-methods` | hooks called by built-ins: `str`, `len` (2.4), `iter contains [] slice get int float head last json`, `fn -()`, E0705, `head last sort min max` (7.1) | 2.4, 7.1 |
| `types/generics` | generic `def name<T> as`, `module::type<…>`, generic calls checked with the expected type (E0404) | 7.2 |
| `modules/paths` | `::` paths, `int::parse`, E0507 | 2.1 |
| `modules/imports` | `import`, `from … import`, short form, privacy, cycles, E0501–E0506 | 2.1 |
| `modules/std-headers` | std headers, `int::is` …, literal arguments (E0401), body-less `fn` | 2.1 |
| `modules/library-path` | library search: `--lib`, `VALO_PATH`, `libs/` in parents, std wins | 6.1 |
| `std/fs-io` | `fs::read/write`, `io::read_line`, `io::eprint`, stdin, fixtures | 1.5 |
| `std/env-tty` | `env::get`, `tty::*` without a terminal | 6.1 |
| `std/fs` | `fs::exists/stat/list/append/mkdir/remove/rename/copy/chmod/touch`, open files (`fs::open`, `file->read_line/write/close`, in a task), paths, err messages | 11.2 |
| `std/env` | `env::args/script/pid/cwd/vars/set/platform/exit`, exit codes, the overlay reaching commands | 11.1 |
| `std/http` | `http::listen` on port 0 / a taken port / closed, wrong server and request numbers, `route`, responses, `req->data()`, a request as JSON (real sockets: `tests/net.rs`); on the scripted network (`.events`): `http::incoming` as a `with` source (one field per event, pulses, nothing in frame 0), errors of answers, with ticks, keys and ticks in turns with waiting requests, in a child loop opened and closed by keys, `srv->next()` until the script ends | 11.4, 11.5 |
| `std/js` | `js` and `dom` outside a browser: `available()` false, every other function an err; a wrong `args` is E0401 (in a browser: `tooling/web/test.mjs`) | 11.6 |
| `std/random` | `random::seed` repeats the numbers; ranges of `int` (both ends, one value, the whole int range), `float` in [0, 1), `choice` (empty: `none`), `shuffle`; R0206 `b < a` | 11.7 |
| `std/time` | `time::iso` and `parse_iso`: dates, times, fractions, `Z` and offsets, before 1970, leap days; errs for days and times that do not exist and other text; R0206 for a time that is not finite | 11.7 |
| `std/json` | std `json`: parse, encode, class `json`, `prune` (2.5); encode options, `json` hook, minify/indent/escape, paths (7.3) | 2.5, 7.3 |
| `std/tree` | std `tree` rose tree: walks, transforms, edits, deep trees | 7.3 |
| `concurrency/tasks` | `task::spawn/wait/all/first/next/map`, context copied in, effects, nested spawns, faults re-raised at `wait` and at the end, unwaited `err` (R0601), input in a task (R0501) | 9.2 |
| `os/commands` | `$(…)`: argv splitting, `{*xs}`, quoting, escapes, pipes and pipefail, failures, `proc::run` options, in a task, E0001 backtick, E0013–E0015 | 9.3 |
| `os/background` | `$&(…)`: `status` snapshots, partial output, `kill`, missing program (127), gathering, commands left running at the end, in a task | 9.4 |
| `state/host` | `tty::wait_key` on a virtual clock (`.events` scripts): keys, time limits, end of input, tasks and resizes during a wait, `time::sleep`/`now` virtual, R0501 outside raw mode | 10.1 |
| `state/values` | `@state(keep=N)` types: `state<T>` with `current`/`previous`/`stack`, `set` making new states, whole-value `set(**v)`, transitions, `commit` (R1001), E0901–E0905 | 10.2 |
| `state/with` | `with … as … while …:` loops: frames, queued `set` applied at the end of the frame (arguments at apply), quiescence, several states, `commit` once per frame, plain states in a loop | 10.4 |
| `state/defer` | `defer` order and frame-start reads, `key=` replacement, `after=` timers on the virtual clock | 10.4 |
| `state/on` | `on` lines: comma = AND in one frame, stacked = OR once per frame, guards only for changed lines, frame 0, `on s:` and nested paths, several states; E0909–E0911 | 10.5 |
| `state/immediate` | `immediate_set` in body, `on` and deferred work: what it drops (sets of every state, ready work, the rest of the stack) and keeps (timers not due), several in call order | 10.6 |
| `state/sources` | `tty::keys()` and `time::every(s)` as sources (`.events` scripts): pulses (equal keys change), one key or tick per frame (bursts, late ticks), Ctrl+C (exit code 130, or a key with `ctrl_c=true`), keys and ticks together, end of input, `defer(when=task)` with `key=` and `immediate_set`, no terminal; R0206, R1003 `set` on a source, E0908 `after=` with `when=`, work that is no function | 10.7 |
| `state/nested` | child loops: mount once (header evaluated at mount), shared frames, `while` false keeps it ended, unreached closes (timers dropped) and remounts fresh, `key=` remount and keyed lists, order of bodies and deferred work, a source in a child, errors in a child end the root, R1003 `with` in deferred work | 10.8 |
| `state/errors` | an `err` from body, deferred work, change or `commit` ends the `with`; R1002 settle, R1003 ended loop; E0906–E0908 | 10.4 |
| `libs/term` | `libs/term.vl`: colour support rules, styles, `ask` | 6.2 |
| `libs/layout` | `libs/layout.vl`: boxes, tables, columns, wrap/cut | 6.2 |
| `libs/prompt` | `libs/prompt.vl`: `step`/`view` with key lists, non-interactive fallback | 6.2 |
| `libs/examples` | examples of the language docs; `rich.stdout` = expected output of `examples/rich.vl`, `chat.stdout` of `examples/chat.vl` with `examples/chat.events` (`tests/guide.rs`) | 6.3, 11.5 |
| `diagnostics/codes` | error codes no feature folder covers, recovery (several errors), did-you-mean | 1.7 |
