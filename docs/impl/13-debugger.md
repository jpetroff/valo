# 13 Debugger

**Abstract.** `valo-dap` implements the Debug Adapter Protocol by linking
the compiler and the VM and running the debuggee on a thread inside the
adapter process. The VM exposes a minimal debugging interface: a line
hook called at statement boundaries, a read-only view of frames,
registers and globals, and an error hook invoked before unwinding.
Breakpoints, stepping and pausing are policies of the hook; variable names
come from compiler-emitted register live ranges. No instruction patching
and no second wire protocol are needed.

Files: [`vm/src/debug.rs`](../../vm/src/debug.rs),
[`tooling/dap/src/`](../../tooling/dap/README.md),
[`tooling/vscode/extension.js`](../../tooling/vscode/extension.js). Step
plan and design notes: [`tooling/dap/README.md`](../../tooling/dap/README.md).

## 13.1 Architecture

```text
 ┌──────────────────┐   DAP (JSON,          ┌──────────────────────────────────────────┐
 │ VS Code debug UI │   Content-Length      │ valo-dap process                         │
 │ (generic)        │◀── framing, stdio) ──▶│  session thread ◀─channel─▶ program thread│
 └──────────────────┘                       │  (protocol state)          (Vm + DapHook)│
                                            └──────────────────────────────────────────┘
```

Debugger runtimes control debuggees via OS APIs (`ptrace` + DWARF), VM
wire protocols (JDWP, CDP) or interpreter trace hooks (`sys.settrace`,
`lua_sethook`). valo uses the last, in-process: the adapter calls the VM
directly, all effects already go through `Host` (`DapHost`), and
`program::run_program` is the CLI's `run` with a different host, so the
debugger executes exactly what `valo FILE` executes.

## 13.2 Protocol

Framing as LSP (`protocol.rs`: `read_message`, `write_message`); messages
are not JSON-RPC but typed `request` / `response` (`request_seq`,
`success`) / `event`. Two principles: capability negotiation (the UI hides
unsupported features) and *stop, then pull*: on `stopped` the UI requests
`threads` → `stackTrace` → `scopes` → `variables` lazily; frame ids and
`variablesReference`s need only remain valid until the program resumes.

```mermaid
sequenceDiagram
    participant UI as VS Code
    participant S as valo-dap session
    participant P as program thread
    UI->>S: initialize
    S-->>UI: capabilities
    UI->>S: launch {program, stopOnEntry, noDebug}
    S->>S: read + compile (errors → failed launch), learn line starts
    S-->>UI: initialized
    UI->>S: setBreakpoints (per file), setExceptionBreakpoints
    S-->>UI: verified / moved breakpoints
    UI->>S: configurationDone
    S->>P: spawn: compile, Vm::run(DapHost) with DapHook
    P-->>S: Input::Stopped {reason}
    S-->>UI: stopped
    UI->>S: stackTrace / scopes / variables / evaluate
    S->>P: Command::{StackTrace, Scopes, Variables, Evaluate} {reply}
    P-->>S: JSON
    S-->>UI: responses
    UI->>S: continue | next | stepIn | stepOut | pause | terminate
    S->>P: Command::{Continue, Step(kind)} / AtomicBool flags
    P-->>S: Input::ProgramEnded
    S-->>UI: exited {exitCode}, terminated
```

`initialized` is sent after a successful `launch`, so breakpoints are
always validated against the compiled line table. Only `launch` is
supported (no `attach`). `threads` returns the single thread
`{id: 1, name: "main"}`.

| Request | Handling |
|---------|----------|
| `initialize` | `capabilities()`: `supportsConfigurationDoneRequest`, `supportsTerminateRequest`, `supportsEvaluateForHovers`, `supportsExceptionInfoRequest`, `supportsHitConditionalBreakpoints`, `supportsLogPoints`, `supportsClipboardContext`, `exceptionBreakpointFilters` (`runtime` "Runtime errors", `assert` "Failed assertions") |
| `launch` | compile once for errors and line starts; `noDebug` (Run, Ctrl+F5) ignores breakpoints |
| `setBreakpoints` | verify; move to the next line start; hit counts and log messages (§13.5) |
| `setExceptionBreakpoints`, `exceptionInfo` | D4 (§13.5) |
| `configurationDone` | start the program thread |
| `threads`, `stackTrace` (paged: `startFrame`, `levels`) | |
| `continue`, `next`, `stepIn`, `stepOut`, `pause`, `terminate`, `disconnect` | |
| `scopes`, `variables` (paged: `start`, `count`) | D3 |
| `source` | the text of a standard module |
| `locations` | the definition of a function value |
| `evaluate` (names, fields, indexes) | a path is read, no code runs (§13.5) |

## 13.3 VS Code integration

`package.json` contributes `breakpoints: [{language: "valo"}]` and a
debugger of type `valo` (`configurationAttributes.launch`: `program`
required, `stopOnEntry`; `initialConfigurations`;
`configurationSnippets`). `launch.json` fields other than `type`,
`request`, `name` are passed verbatim as `launch` arguments after variable
substitution (`${file}`, `${workspaceFolder}`).

| `extension.js` registration | Role |
|-----------------------------|------|
| `registerDebugAdapterDescriptorFactory` (`ValoDebugAdapterFactory`) | `DebugAdapterExecutable`: `valo.debugger.path`, else `target/debug/valo-dap` in the checkout, else `PATH` (`findBinary`) |
| `registerDebugConfigurationProvider` (`ValoConfigurationProvider`) | F5 without `launch.json` → debug the active `.vl` file |
| `registerEvaluatableExpressionProvider` (`ValoExpressionProvider`) | asks `valo-lsp` (`valo/expressionAt`) what the mouse is over; only variables and paths are evaluated |
| `registerDebugAdapterTrackerFactory` (`traceFactory`) | log messages to *Valo Debug Adapter* when `valo.trace.debugger` is on |

Commands `valo.runFile` / `valo.debugFile` add editor-title buttons;
*Run* sends `noDebug: true`.

## 13.4 Adapter structure

```text
 stdin ─reader thread─▶ mpsc channel ─▶ session::run ─▶ Outbox ─▶ stdout
                             ▲                            ▲
                             └─ Input::ProgramEnded ── program thread: Vm::run(DapHost, DapHook)
                                                          └─ output events
```

| File (`tooling/dap/src/`) | Role |
|---------------------------|------|
| `main.rs` | reader thread; runs the session; `process::exit` ends a still-running program |
| `protocol.rs` | framing; `Outbox` assigns `seq` and writes whole messages under a `Mutex` (two writers) |
| `breakpoints.rs` | `Breakpoint` (hit count, log message) and what it does when reached |
| `inspect.rs` | the text of a value (`shown`) and the rows under an expanded one |
| `names.rs` | `Path` (`rows[0].id`), `Names` (whose variable a name is) |
| `session.rs` | protocol state machine, one arm per request (`Session::handle_request`); `capabilities`; `launch`; `start` spawns the program thread (stack `VM_STACK_BYTES`, `catch_unwind`: a panic becomes an exit code) |
| `program.rs` | program thread: `run_program`; `DapHook` (`on_line`, `on_error`, `step_done`, `stack_trace`, `variable_json`, `global_name`); `last_code_line`; `LIST_REF_BASE` |
| `host.rs` | `DapHost`: `print` → `output` event; stdin at EOF; no terminal |

`Rc` values are `!Send`, so the program is compiled on the thread that runs
it, and while paused the session obtains frames and values as JSON by
sending `Command`s with a reply channel. The session thread alone emits
events and responses, so protocol state changes in one place in message
order. `pause` and Stop set `AtomicBool` flags checked at the next line
start.

## 13.5 VM support

| Requirement | Provision |
|-------------|-----------|
| line table | `Proto::spans` + `Program::files` (same data as stack traces); `LineTable` (`debug.rs`) marks *line starts* |
| frame inspection | `VmView::depth`, `frame(i)`, `natives_called_by`: read-only view of `Vm::frames` |
| line hook | `DebugHook::on_line(&VmView, LinePos { file, line }) -> Resume { Continue, Abort }`, called from `Vm::execute` via `debug_line` at line starts only |
| error hook | `DebugHook::on_error(&VmView, &RuntimeError)`, called in `Vm::run` between `execute` returning `Err` and `unwind`; the view steps the failing frame's pc back by one |
| variable names | `Proto::locals: [LocalInfo { name, reg, start_pc, end_pc }]` from codegen (`declare_local`, `close_locals`); read via `VmView::locals`, `captures`, `globals` |

**Line starts.** Instructions of one source line need not be contiguous
(`let y = (x +\n 4)` → load x (l.6), load 4 (l.7), add (l.6)). The first
instruction of each line in a function is its line start; the hook fires
only there, so a line is reported once per execution regardless of
instruction order (cf. DWARF `is_stmt`). Breakpoints on lines without a
line start move to the next one. Prologue `CHECKTYPE`s carry the header
position but are never line starts, so *step in* lands on the body's
first line. `LOOP` targets (`Proto::loop_start`) are line starts, so a
breakpoint in a one-line self-looping fn fires each iteration. Std-module
code has no line starts (`LineTable::new`): stepping passes over it and
stops in callbacks it invokes. The implicit end of `<main>` (next line
after the last) is skipped (`program::last_code_line`).

**Cost.** Without a hook the loop pays one `Option` test per instruction
(no measurable effect on a 30-million-call benchmark). Breakpoints are
a table lookup in the hook; nothing is patched.

**Hit counts and logpoints** (`breakpoints.rs`). `Shared::breakpoints` maps
a `LinePos` to a `Breakpoint`; `Breakpoint::reach` counts the visit and
answers `Stop`, `Log` or `Nothing`.

| Field | Text | Effect |
|-------|------|--------|
| hit count | `5`, `>= 5`, `> 5`, `% 5` | stop (or log) the 5th time only, from then on, every 5th time |
| log message | `n = {n}, {xs[0]}`; `\{` is a brace | an `output` event with a link to the line; never stops, never ends a step |

Inside `{…}` stands a path, as in Watch. One without a value prints the
reason: `` {`x` has no value yet} ``. Text that does not parse, and
any condition (L01), leaves the breakpoint unverified, with the reason on it.
The client sends all breakpoints of a file again when one changes; those that
stayed the same keep their count.

**Abort.** Stop → `Resume::Abort` → `Vm::run` returns R0801, which
unwinds normally; the adapter prints nothing for it.

**Stepping** is a hook policy (`DapHook::step_done`) over the depth
recorded when the step began:

| Step | Stop at the next line start where depth is |
|------|---------------------------------------------|
| step in (F11) | any |
| step over (F10) | ≤ start depth |
| step out (Shift+F11) | < start depth |

Consequences: breakpoints are checked before the step condition and end
the step; step out stops at the caller's next line (the remainder of the
call line is not a line start); tail calls replace the frame without
changing depth, so stepping over one lands in the callee (the Call Stack
shows `… N tail calls elided …`); imported modules run before the main
file, *stop on entry* waits for the main file's first line, and a name in
a module frame denotes that module's global (`global_name`, displayed
`json::limit`).

**Variables.** A local is visible when its range contains the frame's pc;
a `let` starts after its initialiser; with shadowing only the latest is
shown. Scopes: *Locals*, *Closure* (only if the closure captured
something: `Closure::captures` named by `Proto::upvals`; partial
temporaries `$a0` hidden), *Globals* (methods hidden; a module's frames have
their own, `globals_ref(file)`, with its globals under their short names and
without those of the main file). Values render as inside other
values (`Value::repr`: quoted strings, `ok(1)`). Values with parts expand
(`inspect.rs`) via `variablesReference = LIST_REF_BASE + k` (valid until
resume):

| Value | Rows |
|-------|------|
| list, tuple, dict, record | `[0]`, `['key']`, fields |
| class, `ok(v)` | `value` |
| `err(e)` | `error`, `context`, `origin`, `propagated by ?` |
| function | `signature` (or each `overload`), `defined at`, then every captured value; for a `_` partial its `fixed argument n` |

A function also carries a `valueLocationReference` (`location_ref`); the
request `locations` turns it into a place, which VS Code shows as a link.
A standard module is no file: its `Source` has a `sourceReference`, and the
client asks for the text (`source`), which it shows read-only.

A shown value is cut after 1,000 characters (`inspect::shown`, which does not
build the rest); *Copy Value* evaluates `evaluateName` with context
`clipboard` and gets all of it. A list, tuple or dict of more than 100 parts
sends `indexedVariables`, and the client asks for pages. Accumulators show as parameters; a value
already moved by `TAKE` shows as `()`. While a callback runs, the Call
Stack shows a `<native map>` label frame.

**Hover and Watch** (`names.rs`, `DapHook::evaluate`). `evaluate` takes a
*path*: a name, then `.field`, `[0]`, `['key']` or `[i]`. Names have lexical
scope: `Names` maps each function to its text and its variables, and the
function around the hovered place (`source`, `line`, `column`) decides whose
variable a name is. Locals → captures → globals; a variable of another
function is never shown as if it were the frame's.

| Result | Hover | Watch, Debug Console |
|--------|-------|----------------------|
| `Evaluated::Value` | the value | the value |
| `Evaluated::NoValue`: a variable without a value here | the reason, as the text of the popover | the reason, in that row |
| `Evaluated::Unknown`: anything else | none; the hover of `valo-lsp` appears | the reason, in that row |

A failed request never opens a notification: `Outbox::fail` sends
`showUser: false`. Only `launch` uses `fail_shown`.

**Call Stack.** A function without a name of its own says where it is:
`<lambda@10:20> in outer` (`Names::home`).

**Exceptions** (D4). Filters `runtime` and `assert` stop before
unwinding with all frames and registers intact; the editor shows
`exceptionInfo` (`R0102 division by zero: 7 // 0`; for R0601 also the
`err`'s context). `details.stackTrace` holds what `valo FILE` would print
below it: the origin and the `?`s of an `err`, and the stack trace, with the
frames of a failed task first (`VmView::trace`, `runner::render_history`). Continue lets the error end the program as
`valo FILE` would.

## 13.6 Status and roadmap

D0–D4 cover running a program, line breakpoints, the call stack, stepping, variable inspection, hover and stopping on errors. Of D5, hit counts and logpoints are done.

The [debugger backlog](../../notes/phase-8-backlog.md) includes expression evaluation, conditional and function breakpoints (D5). D6 covers terminal input, launch settings, loaded sources and debugging embedded artifacts with source identity checks when available. D7 covers stepping back and reverse-continue when the target supplies execution history.

Tasks (S37, [§14](14-concurrency.md)) run under the debugger with output in the
Debug Console (`DapHost::share`), but only the main VM is debugged: a breakpoint in
code that a task runs does not stop, and tasks are not listed as threads.

Build and install:

```bash
cargo build -p valo-dap                  # found automatically inside the checkout
cargo install --path tooling/dap         # or: valo-dap on PATH
cd tooling/vscode && npm install && npm run package
code --install-extension tooling/vscode/valo-0.1.0.vsix
```

Troubleshooting: [`tooling/README.md`](../../tooling/README.md#debugger).

## 13.7 Change points

| Change | Location |
|--------|----------|
| capability | `tooling/dap/src/session.rs` → `capabilities` |
| new request | `session.rs` → `Session::handle_request` |
| launch option | `Session::launch` + `tooling/vscode/package.json` → `debuggers[0].configurationAttributes` |
| adapter discovery | `extension.js` → `findBinary`, `ValoDebugAdapterFactory` |
| F5 without launch.json | `extension.js` → `ValoConfigurationProvider` |
| program output | `tooling/dap/src/host.rs` → `DapHost` |
| new stop reason | `program.rs` → `DapHook::on_line`; VM: `vm/src/debug.rs` → `DebugHook` |
| breakpoint placement | `vm/src/debug.rs` → `LineTable` |
| visible variables | `debug.rs` → `VmView::locals`, `globals`; codegen → `declare_local`, `close_locals` |
| value rendering | `program.rs` → `variable_json`; expanded values: `inspect.rs` |
| exception filter | `session.rs` → `capabilities`, `setExceptionBreakpoints`; `program.rs` → `DapHook::on_error` |
| session tests | `tooling/dap/tests/smoke.rs` |
