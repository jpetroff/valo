# 8 Errors and diagnostics

Code: `compiler/src/diagnostic.rs`, `vm/src/error.rs`, `vm/src/runner.rs` (traces). All codes with causes: [lang appendix](../lang/appendix-a-error-codes.md).

## 8.1 Error flow

Compile time: stages push `Diagnostic`s → `render` → stderr, exit 2. Run time: `execute` returns `Err(RuntimeError)` → debugger hook `on_error` with frames intact → `Vm::unwind` adds the trace → `render_runtime` → exit 1. Expected failures are no errors but `err` values (§8.5).

## 8.2 Error codes

Ranges: E00 lexer, E01 parser, E02 names, E03 limits, E04 types and arguments, E05 modules, E06 overloads and match, E07 types and methods, E08 recursion, E09 state; R01 arithmetic, R02 types, R03 resources, R04 data, R05 host, R06 results, R07 `assert`, R08 interruption, R09 internal, R10 state. Catalogues: `E_CODES`, `ErrorKind::ALL`; retired: `E_RETIRED`. A code never changes its meaning; `tests/codes.rs` wants a golden for each.

`R0802` (`ErrorKind::Exit`) is `env::exit`: it unwinds like an error and is never printed.

## 8.3 Compile-time diagnostics

`Diagnostic::new(code, message, span).label(..).with(span2, "…").help(..)`: one line of message, a label under the place, more places, `Help:` lines. A stage never stops at its first error; the pipeline stops after the first stage with errors, as later ones would report consequences. `render` writes the header itself and lets `ariadne` draw the box (byte offsets, spans clamped to the text); at most `MAX_SHOWN` (20) errors. Colour: `ColorChoice`, `NO_COLOR`.

## 8.4 Runtime errors

All wording is in named constructors in `error.rs` (`RuntimeError::division_by_zero`, `operand_types`, …); the VM only says what failed. Messages show values (`Value::describe`, cut at 40 characters). `notes`, `trail` (R0601), `access` (R0401: index and length).

Trace: innermost first, position of `pc − 1`, `<native map>` for built-ins, `(... N tail calls elided ...)`; over 15 entries the middle is left out (`TRACE_HEAD`, `TRACE_TAIL`).

## 8.5 Errors as values

`ErrVal` remembers the `Site` where it was made, every `?` that passed it on and its `context`. At the top level it becomes R0601 and shows them: the stack trace alone would say nothing, since the frames have returned (Q21).

## 8.6 Exit codes

0 fine · 1 runtime error, `fmt --check` would change · 2 compile error · 64 usage, unreadable file · 70 formatter bug · 130 Ctrl+C in a loop over keys. Constants: `main.rs`, `vm/src/runner.rs`.

## 8.7 Change points

| Change | Place |
|---|---|
| compile error | `Diagnostic::new("E0…")` in the stage, `E_CODES`, golden, lang appendix |
| runtime error | `ErrorKind` (`code`, `label`, `ALL`), constructor, golden, lang appendix |
| wording | runtime: constructor; compile: grep the code. Then `VALO_BLESS=1` and review |
| layout | `render`, `render_runtime`, `render_history` |
