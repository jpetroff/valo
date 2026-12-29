# 13 Debugger

`valo-dap` links the compiler and the VM and runs the program on a thread of its own process. The VM offers a hook per line, a read-only view and an error hook; breakpoints and steps are decisions of the hook. Code: `vm/src/debug.rs`, `tooling/dap/src/`. Use and plan: [tooling/dap/README](../../tooling/dap/README.md).

## 13.1 Architecture

Session thread (protocol state, the only writer of events) ⇄ channel ⇄ program thread (`Vm` + `DapHook` + `DapHost`). `program::run_program` is what `valo FILE` does, with another host.

## 13.2 Protocol

DAP over stdio: capabilities, then *stop, then pull*: after `stopped` the editor asks `stackTrace`, `scopes`, `variables`. Numbers of frames and variables are valid until the program goes on. Order: `initialize` → `launch` (compiles; errors fail it) → `initialized` → breakpoints (checked against the line table) → `configurationDone` starts the program. No `attach`. One thread, `main`.

## 13.3 VS Code integration

`extension.js`: `ValoDebugAdapterFactory` finds the binary, `ValoConfigurationProvider` allows F5 without `launch.json`, `ValoExpressionProvider` asks `valo-lsp` what the mouse is over, `traceFactory` logs. *Run* sends `noDebug`.

## 13.4 Adapter structure

| File | |
|---|---|
| `main.rs` | reader thread; `process::exit` ends a program still running |
| `protocol.rs` | framing, `Outbox` |
| `session.rs` | `capabilities`, one arm per request |
| `program.rs` | `run_program`, `DapHook` (`on_line`, `on_error`, `step_done`, `variable_json`) |
| `breakpoints.rs` | hit counts, log messages |
| `inspect.rs`, `names.rs` | values and their rows; paths `rows[0].id` and whose variable a name is |
| `host.rs` | `DapHost`: output as events, no input |

`Rc` is not `Send`: the program is compiled on the thread that runs it, and the session gets values as JSON through `Command`s with a reply channel. Pause and Stop are `AtomicBool`s read at the next line.

## 13.5 VM support

**Line starts** (`LineTable`): the first instruction of each line of a function. The hook runs only there, so each line counts once however its instructions are ordered. A breakpoint elsewhere moves to the next one. The checks of a header are no line starts; `Proto::loop_start` is one, so a one-line loop stops each time. Standard modules have none: stepping passes over them. The implicit end of `<main>` is skipped (`last_code_line`).

**Hooks**: `DebugHook::on_line(&VmView, LinePos) -> Resume`; `on_error` runs before unwinding, with all frames intact. Stop is `Resume::Abort` → R0801.

**Steps** compare depth with that at the start: in: any; over: ≤; out: <. Tail calls keep the depth, so stepping over one lands in the callee.

**Variables**: `Proto::locals` (register + pc range; the latest of a name counts), captures by `Proto::upvals`, globals; a module's frames have their own globals (`globals_ref`). Names starting with `$` are hidden. A value that `TAKE` moved shows as `()`. Values are cut after 1000 characters (`inspect::shown`), collections come in pages of 100. A loop adds a *Loop* scope (§15.3).

**Hover and Watch**: a path is read, no code runs. `Names` gives names lexical scope by the function around the hovered place. `Evaluated::Value`, `NoValue` (a variable without a value here: the reason), `Unknown` (the hover of `valo-lsp` shows instead). Failed requests do not open notifications (`Outbox::fail`; only `launch` uses `fail_shown`).

**Breakpoints**: hit counts `5`, `>= 5`, `> 5`, `% 5`; log messages `n = {n}`. A condition leaves the breakpoint unverified with the reason. Breakpoints that did not change keep their count when the editor sends the list again.

**Exceptions**: filters `runtime` and `assert`; `exceptionInfo` holds the text and trace that `valo FILE` prints.

## 13.6 Status and roadmap

Done: breakpoints with hit counts and log messages, stepping, variables, hover, stop on errors. Not: conditions, evaluating expressions, terminal input, tasks (breakpoints in tasks do not stop): §11.2.

## 13.7 Change points

| Change | Place |
|---|---|
| capability, request | `capabilities`, `Session::handle_request` |
| launch option | `Session::launch`, `debuggers` in `tooling/vscode/package.json` |
| reason to stop | `DapHook::on_line`, `DebugHook` |
| where breakpoints may stand | `LineTable` |
| visible variables | `VmView::locals`, `declare_local`, `close_locals` |
| look of values | `variable_json`, `inspect.rs` |
| tests | `tooling/dap/tests/smoke.rs` |
