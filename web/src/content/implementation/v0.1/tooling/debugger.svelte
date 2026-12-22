<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Debugger",
    nav: "13 · Debugger",
    order: 2,
    description:
      "In-process DAP adapter, VM debug hook and view, line starts, stepping, variables from register live ranges, stop on error",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram, DocLink } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>tooling/dap/</code>, <code>vm/src/debug.rs</code></p>

<p><strong>Abstract.</strong> <code>valo-dap</code> implements the Debug Adapter Protocol by linking
the compiler and the VM and running the debuggee on a thread inside the
adapter process. The VM exposes a minimal debugging interface: a line
hook called at statement boundaries, a read-only view of frames,
registers and globals, and an error hook invoked before unwinding.
Breakpoints, stepping and pausing are policies of the hook; variable names
come from compiler-emitted register live ranges. No instruction patching
and no second wire protocol are needed.</p>

<p>Files: <a href="https://github.com/jpetroff/valo/blob/main/vm/src/debug.rs" target="_blank" rel="noreferrer"><code>vm/src/debug.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/tooling/dap/README.md" target="_blank" rel="noreferrer"><code>tooling/dap/src/</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/tooling/vscode/extension.js" target="_blank" rel="noreferrer"><code>tooling/vscode/extension.js</code></a>. Step
plan and design notes: <a href="https://github.com/jpetroff/valo/blob/main/tooling/dap/README.md" target="_blank" rel="noreferrer"><code>tooling/dap/README.md</code></a>.</p>

<h2 id="131-architecture">13.1 Architecture</h2>

<Code lang="text"
  code={`
     ┌──────────────────┐   DAP (JSON,          ┌──────────────────────────────────────────┐
     │ VS Code debug UI │   Content-Length      │ valo-dap process                         │
     │ (generic)        │◀── framing, stdio) ──▶│  session thread ◀─channel─▶ program thread│
     └──────────────────┘                       │  (protocol state)          (Vm + DapHook)│
                                                └──────────────────────────────────────────┘
  `}
/>

<p>Debugger runtimes control debuggees via OS APIs (<code>ptrace</code> + DWARF), VM
wire protocols (JDWP, CDP) or interpreter trace hooks (<code>sys.settrace</code>,
<code>lua_sethook</code>). valo uses the last, in-process: the adapter calls the VM
directly, all effects already go through <code>Host</code> (<code>DapHost</code>), and
<code>program::run_program</code> is the CLI&#39;s <code>run</code> with a different host, so the
debugger executes exactly what <code>valo FILE</code> executes.</p>

<h2 id="132-protocol">13.2 Protocol</h2>

<p>Framing as LSP (<code>protocol.rs</code>: <code>read_message</code>, <code>write_message</code>); messages
are not JSON-RPC but typed <code>request</code> / <code>response</code> (<code>request_seq</code>,
<code>success</code>) / <code>event</code>. Two principles: capability negotiation (the UI hides
unsupported features) and <em>stop, then pull</em>: on <code>stopped</code> the UI requests
<code>threads</code> → <code>stackTrace</code> → <code>scopes</code> → <code>variables</code> lazily; frame ids and
<code>variablesReference</code>s need only remain valid until the program resumes.</p>

<Diagram
  code={`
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
        S->>P: Command::{StackTrace, Variables, Evaluate} {reply}
        P-->>S: JSON
        S-->>UI: responses
        UI->>S: continue | next | stepIn | stepOut | pause | terminate
        S->>P: Command::{Continue, Step(kind)} / AtomicBool flags
        P-->>S: Input::ProgramEnded
        S-->>UI: exited {exitCode}, terminated
  `}
/>

<p><code>initialized</code> is sent after a successful <code>launch</code>, so breakpoints are
always validated against the compiled line table. Only <code>launch</code> is
supported (no <code>attach</code>). <code>threads</code> returns the single thread
<code>&#123;id: 1, name: &quot;main&quot;&#125;</code>.</p>

<table>
<thead>
<tr>
<th>Request</th>
<th>Handling</th>
</tr>
</thead>
<tbody><tr>
<td><code>initialize</code></td>
<td><code>capabilities()</code>: <code>supportsConfigurationDoneRequest</code>, <code>supportsTerminateRequest</code>, <code>supportsEvaluateForHovers</code>, <code>supportsExceptionInfoRequest</code>, <code>exceptionBreakpointFilters</code> (<code>runtime</code> &quot;Runtime errors&quot;, <code>assert</code> &quot;Failed assertions&quot;)</td>
</tr>
<tr>
<td><code>launch</code></td>
<td>compile once for errors and line starts; <code>noDebug</code> (Run, Ctrl+F5) ignores breakpoints</td>
</tr>
<tr>
<td><code>setBreakpoints</code></td>
<td>verify; move to the next line start</td>
</tr>
<tr>
<td><code>setExceptionBreakpoints</code>, <code>exceptionInfo</code></td>
<td>D4 (§13.5)</td>
</tr>
<tr>
<td><code>configurationDone</code></td>
<td>start the program thread</td>
</tr>
<tr>
<td><code>threads</code>, <code>stackTrace</code> (paged: <code>startFrame</code>, <code>levels</code>)</td>
<td></td>
</tr>
<tr>
<td><code>continue</code>, <code>next</code>, <code>stepIn</code>, <code>stepOut</code>, <code>pause</code>, <code>terminate</code>, <code>disconnect</code></td>
<td></td>
</tr>
<tr>
<td><code>scopes</code>, <code>variables</code>, <code>evaluate</code> (bare names)</td>
<td>D3</td>
</tr>
</tbody></table>

<h2 id="133-vs-code-integration">13.3 VS Code integration</h2>

<p><code>package.json</code> contributes <code>breakpoints: [&#123;language: &quot;valo&quot;&#125;]</code> and a
debugger of type <code>valo</code> (<code>configurationAttributes.launch</code>: <code>program</code>
required, <code>stopOnEntry</code>; <code>initialConfigurations</code>;
<code>configurationSnippets</code>). <code>launch.json</code> fields other than <code>type</code>,
<code>request</code>, <code>name</code> are passed verbatim as <code>launch</code> arguments after variable
substitution (<code>$&#123;file&#125;</code>, <code>$&#123;workspaceFolder&#125;</code>).</p>

<table>
<thead>
<tr>
<th><code>extension.js</code> registration</th>
<th>Role</th>
</tr>
</thead>
<tbody><tr>
<td><code>registerDebugAdapterDescriptorFactory</code> (<code>ValoDebugAdapterFactory</code>)</td>
<td><code>DebugAdapterExecutable</code>: <code>valo.debugger.path</code>, else <code>target/debug/valo-dap</code> in the checkout, else <code>PATH</code> (<code>findBinary</code>)</td>
</tr>
<tr>
<td><code>registerDebugConfigurationProvider</code> (<code>ValoConfigurationProvider</code>)</td>
<td>F5 without <code>launch.json</code> → debug the active <code>.vl</code> file</td>
</tr>
<tr>
<td><code>registerDebugAdapterTrackerFactory</code> (<code>traceFactory</code>)</td>
<td>log messages to <em>Valo Debug Adapter</em> when <code>valo.trace.debugger</code> is on</td>
</tr>
</tbody></table>

<p>Commands <code>valo.runFile</code> / <code>valo.debugFile</code> add editor-title buttons;
<em>Run</em> sends <code>noDebug: true</code>.</p>

<h2 id="134-adapter-structure">13.4 Adapter structure</h2>

<Code lang="text"
  code={`
     stdin ─reader thread─▶ mpsc channel ─▶ session::run ─▶ Outbox ─▶ stdout
                                 ▲                            ▲
                                 └─ Input::ProgramEnded ── program thread: Vm::run(DapHost, DapHook)
                                                              └─ output events
  `}
/>

<table>
<thead>
<tr>
<th>File (<code>tooling/dap/src/</code>)</th>
<th>Role</th>
</tr>
</thead>
<tbody><tr>
<td><code>main.rs</code></td>
<td>reader thread; runs the session; <code>process::exit</code> ends a still-running program</td>
</tr>
<tr>
<td><code>protocol.rs</code></td>
<td>framing; <code>Outbox</code> assigns <code>seq</code> and writes whole messages under a <code>Mutex</code> (two writers)</td>
</tr>
<tr>
<td><code>session.rs</code></td>
<td>protocol state machine, one arm per request (<code>Session::handle_request</code>); <code>capabilities</code>; <code>launch</code>; <code>start</code> spawns the program thread (stack <code>VM_STACK_BYTES</code>, <code>catch_unwind</code>: a panic becomes an exit code)</td>
</tr>
<tr>
<td><code>program.rs</code></td>
<td>program thread: <code>run_program</code>; <code>DapHook</code> (<code>on_line</code>, <code>on_error</code>, <code>step_done</code>, <code>stack_trace</code>, <code>variable_json</code>, <code>global_name</code>); <code>last_code_line</code>; <code>LIST_REF_BASE</code></td>
</tr>
<tr>
<td><code>host.rs</code></td>
<td><code>DapHost</code>: <code>print</code> → <code>output</code> event; stdin at EOF; no terminal</td>
</tr>
</tbody></table>

<p><code>Rc</code> values are <code>!Send</code>, so the program is compiled on the thread that runs
it, and while paused the session obtains frames and values as JSON by
sending <code>Command</code>s with a reply channel. The session thread alone emits
events and responses, so protocol state changes in one place in message
order. <code>pause</code> and Stop set <code>AtomicBool</code> flags checked at the next line
start.</p>

<h2 id="135-vm-support">13.5 VM support</h2>

<table>
<thead>
<tr>
<th>Requirement</th>
<th>Provision</th>
</tr>
</thead>
<tbody><tr>
<td>line table</td>
<td><code>Proto::spans</code> + <code>Program::files</code> (same data as stack traces); <code>LineTable</code> (<code>debug.rs</code>) marks <em>line starts</em></td>
</tr>
<tr>
<td>frame inspection</td>
<td><code>VmView::depth</code>, <code>frame(i)</code>, <code>natives_called_by</code>: read-only view of <code>Vm::frames</code></td>
</tr>
<tr>
<td>line hook</td>
<td><code>DebugHook::on_line(&amp;VmView, LinePos &#123; file, line &#125;) -&gt; Resume &#123; Continue, Abort &#125;</code>, called from <code>Vm::execute</code> via <code>debug_line</code> at line starts only</td>
</tr>
<tr>
<td>error hook</td>
<td><code>DebugHook::on_error(&amp;VmView, &amp;RuntimeError)</code>, called in <code>Vm::run</code> between <code>execute</code> returning <code>Err</code> and <code>unwind</code>; the view steps the failing frame&#39;s pc back by one</td>
</tr>
<tr>
<td>variable names</td>
<td><code>Proto::locals: [LocalInfo &#123; name, reg, start_pc, end_pc &#125;]</code> from codegen (<code>declare_local</code>, <code>close_locals</code>); read via <code>VmView::locals</code>, <code>captures</code>, <code>globals</code></td>
</tr>
</tbody></table>

<p><strong>Line starts.</strong> Instructions of one source line need not be contiguous
(<code>let y = (x +\n 4)</code> → load x (l.6), load 4 (l.7), add (l.6)). The first
instruction of each line in a function is its line start; the hook fires
only there, so a line is reported once per execution regardless of
instruction order (cf. DWARF <code>is_stmt</code>). Breakpoints on lines without a
line start move to the next one. Prologue <code>CHECKTYPE</code>s carry the header
position but are never line starts, so <em>step in</em> lands on the body&#39;s
first line. <code>LOOP</code> targets (<code>Proto::loop_start</code>) are line starts, so a
breakpoint in a one-line self-looping fn fires each iteration. Std-module
code has no line starts (<code>LineTable::new</code>): stepping passes over it and
stops in callbacks it invokes. The implicit end of <code>&lt;main&gt;</code> (next line
after the last) is skipped (<code>program::last_code_line</code>).</p>

<p><strong>Cost.</strong> Without a hook the loop pays one <code>Option</code> test per instruction
(no measurable effect on a 30-million-call benchmark). Breakpoints are
a table lookup in the hook; nothing is patched.</p>

<p><strong>Abort.</strong> Stop → <code>Resume::Abort</code> → <code>Vm::run</code> returns R0801, which
unwinds normally; the adapter prints nothing for it.</p>

<p><strong>Stepping</strong> is a hook policy (<code>DapHook::step_done</code>) over the depth
recorded when the step began:</p>

<table>
<thead>
<tr>
<th>Step</th>
<th>Stop at the next line start where depth is</th>
</tr>
</thead>
<tbody><tr>
<td>step in (F11)</td>
<td>any</td>
</tr>
<tr>
<td>step over (F10)</td>
<td>≤ start depth</td>
</tr>
<tr>
<td>step out (Shift+F11)</td>
<td>&lt; start depth</td>
</tr>
</tbody></table>

<p>Consequences: breakpoints are checked before the step condition and end
the step; step out stops at the caller&#39;s next line (the remainder of the
call line is not a line start); tail calls replace the frame without
changing depth, so stepping over one lands in the callee (the Call Stack
shows <code>… N tail calls elided …</code>); imported modules run before the main
file, <em>stop on entry</em> waits for the main file&#39;s first line, and a name in
a module frame denotes that module&#39;s global (<code>global_name</code>, displayed
<code>json::limit</code>).</p>

<p><strong>Variables.</strong> A local is visible when its range contains the frame&#39;s pc;
a <code>let</code> starts after its initialiser; with shadowing only the latest is
shown. Scopes: <em>Locals</em>, <em>Closure</em> (only if the closure captured
something: <code>Closure::captures</code> named by <code>Proto::upvals</code>; partial
temporaries <code>$a0</code> hidden), <em>Globals</em> (methods hidden). <code>evaluate</code> (hover)
resolves locals → captures → globals. Values render as inside other
values (<code>Value::repr</code>: quoted strings, <code>ok(1)</code>). Non-empty lists, tuples,
dicts, records and classes are expandable via <code>variablesReference = LIST_REF_BASE + k</code> (valid until resume): children <code>[0]</code>, <code>[&#39;key&#39;]</code>,
fields, or <code>value</code> for a class. Accumulators show as parameters; a value
already moved by <code>TAKE</code> shows as <code>()</code>. While a callback runs, the Call
Stack shows a <code>&lt;native map&gt;</code> label frame.</p>

<p><strong>Exceptions</strong> (D4). Filters <code>runtime</code> and <code>assert</code> stop before
unwinding with all frames and registers intact; the editor shows
<code>exceptionInfo</code> (<code>R0102 division by zero: 7 // 0</code>; for R0601 also the
<code>err</code>&#39;s context and origin). Continue lets the error end the program as
<code>valo FILE</code> would.</p>

<h2 id="136-status-and-roadmap">13.6 Status and roadmap</h2>

<p>D0–D4 cover running a program, line breakpoints, the call stack, stepping, variable inspection, hover and stopping on errors.</p>

<p>The <a href="https://github.com/jpetroff/valo/blob/main/notes/phase-8-backlog.md" target="_blank" rel="noreferrer">debugger backlog</a> includes expression evaluation, conditional and function breakpoints, hit counts and logpoints (D5). D6 covers terminal input, launch settings, loaded sources and debugging embedded artifacts with source identity checks when available. D7 covers stepping back and reverse-continue when the target supplies execution history.</p>

<p>Tasks (S37, <DocLink to="runtime/tasks-and-processes">§14</DocLink>) run under the debugger with output in the
Debug Console (<code>DapHost::share</code>), but only the main VM is debugged: a breakpoint in
code that a task runs does not stop, and tasks are not listed as threads.</p>

<p>Build and install:</p>

<Code lang="bash"
  code={`
    cargo build -p valo-dap                  # found automatically inside the checkout
    cargo install --path tooling/dap         # or: valo-dap on PATH
    cd tooling/vscode && npm install && npm run package
    code --install-extension tooling/vscode/valo-0.1.0.vsix
  `}
/>

<p>Troubleshooting: <a href="https://github.com/jpetroff/valo/blob/main/tooling/README.md#debugger" target="_blank" rel="noreferrer"><code>tooling/README.md</code></a>.</p>

<h2 id="137-change-points">13.7 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>capability</td>
<td><code>tooling/dap/src/session.rs</code> → <code>capabilities</code></td>
</tr>
<tr>
<td>new request</td>
<td><code>session.rs</code> → <code>Session::handle_request</code></td>
</tr>
<tr>
<td>launch option</td>
<td><code>Session::launch</code> + <code>tooling/vscode/package.json</code> → <code>debuggers[0].configurationAttributes</code></td>
</tr>
<tr>
<td>adapter discovery</td>
<td><code>extension.js</code> → <code>findBinary</code>, <code>ValoDebugAdapterFactory</code></td>
</tr>
<tr>
<td>F5 without launch.json</td>
<td><code>extension.js</code> → <code>ValoConfigurationProvider</code></td>
</tr>
<tr>
<td>program output</td>
<td><code>tooling/dap/src/host.rs</code> → <code>DapHost</code></td>
</tr>
<tr>
<td>new stop reason</td>
<td><code>program.rs</code> → <code>DapHook::on_line</code>; VM: <code>vm/src/debug.rs</code> → <code>DebugHook</code></td>
</tr>
<tr>
<td>breakpoint placement</td>
<td><code>vm/src/debug.rs</code> → <code>LineTable</code></td>
</tr>
<tr>
<td>visible variables</td>
<td><code>debug.rs</code> → <code>VmView::locals</code>, <code>globals</code>; codegen → <code>declare_local</code>, <code>close_locals</code></td>
</tr>
<tr>
<td>value rendering</td>
<td><code>program.rs</code> → <code>variable_json</code></td>
</tr>
<tr>
<td>exception filter</td>
<td><code>session.rs</code> → <code>capabilities</code>, <code>setExceptionBreakpoints</code>; <code>program.rs</code> → <code>DapHook::on_error</code></td>
</tr>
<tr>
<td>session tests</td>
<td><code>tooling/dap/tests/smoke.rs</code></td>
</tr>
</tbody></table>
