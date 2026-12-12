<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Tasks and processes",
    nav: "14 · Tasks and processes",
    order: 1,
    description:
      "Worker VMs on OS threads, portable copies of values and of the program, structured end, shared host, $(…)/$&(…) from lexer to process.rs",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>vm/src/task.rs</code>, <code>portable.rs</code>, <code>process.rs</code></p>

<p>Phase 9 (decision S37) added three things to a VM that is single-threaded by design
(<code>Value</code> holds <code>Rc</code>, so it is <code>!Send</code>): <strong>tasks</strong> (<code>import task</code>), which run valo
functions in parallel; <strong>commands</strong> <code>$(…)</code>, which run a program and wait; and
<strong>background commands</strong> <code>$&amp;(…)</code>. The language side is in
<a href="https://github.com/jpetroff/valo/blob/main/docs/lang/01-core-syntax.md#113-commands" target="_blank" rel="noreferrer">§1.13</a> and
<a href="https://github.com/jpetroff/valo/blob/main/docs/lang/09-standard-library.md#99-task-time-and-proc" target="_blank" rel="noreferrer">§9.9</a>; this chapter covers how
they are built. None of it adds an opcode or a <code>Value</code> variant: the main VM&#39;s dispatch
loop is unchanged, and a program that spawns nothing pays nothing.</p>

<table>
<thead>
<tr>
<th>Part</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td>copies of values and of the program</td>
<td><code>vm/src/portable.rs</code></td>
</tr>
<tr>
<td>task runtime, worker threads</td>
<td><code>vm/src/task.rs</code></td>
</tr>
<tr>
<td>processes</td>
<td><code>vm/src/process.rs</code></td>
</tr>
<tr>
<td>host: shared output, time, commands</td>
<td><code>vm/src/host.rs</code></td>
</tr>
<tr>
<td>natives <code>task::*</code>, <code>time::*</code>, <code>proc::*</code></td>
<td><code>vm/src/builtins.rs</code> (end of <code>NATIVES</code>)</td>
</tr>
<tr>
<td>the valo side</td>
<td><code>compiler/src/std/task.vl</code>, <code>time.vl</code>, <code>proc.vl</code></td>
</tr>
<tr>
<td><code>$(…)</code> lexing, parsing, desugaring</td>
<td><code>compiler/src/lexer.rs</code> (<code>command*</code>), <code>parser.rs</code> (<code>command</code>), <code>desugar.rs</code> (<code>command</code>, <code>argv</code>)</td>
</tr>
</tbody></table>

<h2 id="141-worker-vms">14.1 Worker VMs</h2>

<p>A task is a VM of its own on a worker thread (Erlang&#39;s model, not green threads:
waiting is a plain blocking call on an OS thread, so <code>task::wait</code> works anywhere,
also in a callback of <code>map</code> or in a hook, and the VM needs no way to suspend a
frame).</p>

<Code lang="text"
  code={`
      main VM ──spawn──► Runtime (Arc, one per run) ──Job──► worker thread
         ▲                 tasks: id → running | value | fault      │ own Program (from bytes)
         └────wait─────────  globals: write-once slots  ◄──────────┘ own Vm per job
  `}
/>

<ul>
<li><strong>Program.</strong> At the first <code>spawn</code>, the main VM serializes its <code>Program</code> with
<code>postcard</code> (serde derives on every type in <code>chunk.rs</code>, <code>opcode.rs</code> and the text
patterns; a <code>Re</code> is written as its source and compiled again). Each worker thread
reads the bytes once and keeps its <code>Program</code> for every job it runs. This is half of
the bytecode-file work of backlog 8.1.</li>
<li><strong>Values</strong> cross as a <code>Portable</code>: a tree without <code>Rc</code> (strings as <code>String</code>, lists,
dicts, tuples, records with their <code>TypeId</code>, <code>err</code> values with their sites). Values
are immutable and acyclic, so a copy behaves like the original; a part shared twice
(<code>[xs, xs]</code>) is copied twice.</li>
<li><strong>Functions</strong> cross as a number plus their captured values. <code>Protos::new</code> numbers
every <code>Proto</code> of the program (inits, then main, pre-order); both sides compute the
same numbering from the same bytes, so the number is all a closure needs.</li>
<li><strong>Globals</strong> are write-once (top-level <code>let</code> and <code>fn</code>), so the runtime keeps an
append-only table of their copies. A worker copies a slot the first time a job
needs it, so each global crosses once per worker, not once per task.</li>
<li><strong>Pool.</strong> A finished worker waits <code>IDLE</code> (5 s) for another job, then ends. A spawn
reuses a waiting worker or starts a thread (<code>WORKER_STACK_BYTES</code>, 16 MiB, enough
for <code>MAX_REENTRY</code> nested callbacks). There is no upper bound: a task that waits for
another can never block the pool. <code>task::map(xs, f, limit=n)</code> bounds the work in
valo, with <code>n</code> tasks each taking every <code>n</code>-th item.</li>
</ul>

<p>The natives are small: <code>task::start(f)</code> copies <code>f</code> and returns a number,
<code>task::result(id)</code> waits on the runtime&#39;s <code>Condvar</code> and turns the copy back into a
<code>Value</code>, <code>task::finished(id)</code> looks, and <code>task::ready(ids)</code> waits until one of them
has ended. <code>wait</code>, <code>all</code>, <code>first</code>, <code>next</code> and <code>map</code> are written in valo on top of
them (<code>task.vl</code>), and <code>task&lt;T&gt;</code> is a record with one field <code>id</code>.</p>

<h2 id="142-faults-and-the-end-of-a-run">14.2 Faults and the end of a run</h2>

<p><code>Vm::run</code> is now <code>prepare</code> + <code>run_program</code> + <code>task::join</code>: the program ends only when
every task has ended (no orphans). A runtime error in a task is stored as a
<code>PortableError</code> (code, message, spans, trace) and raised again at the <code>wait</code> for it:
the task&#39;s frames stay innermost, then a <code>&lt;task&gt;</code> entry, then the frames that led to
the <code>wait</code> (<code>Vm::unwind</code> extends the trace instead of replacing it). At the end,
<code>join</code> reports the first fault nobody waited for, or an <code>err</code> result nobody looked at
(R0601), as the program&#39;s error.</p>

<p>Starting a thread that fails, and reading input in a task, are R0501; an unknown task
number and <code>ready([])</code> are R0401.</p>

<h2 id="143-the-shared-host">14.3 The shared host</h2>

<p><code>Host</code> stays a trait object of the main VM. <code>StdHost</code> keeps its output in an
<code>Arc&lt;Mutex&lt;BufWriter&lt;Stdout&gt;&gt;&gt;</code> and <code>share()</code> gives a worker a handle with the same
output and the same process table; each <code>print</code> locks once, so lines of different
tasks never tear. A worker&#39;s handle cannot read input (<code>read_line</code>, <code>read_key</code>
return R0501). <code>DapHost</code> (the debugger, <code>tooling/dap/src/host.rs</code>) shares its
console the same way. <code>TestHost</code> returns <code>None</code> from <code>share()</code>, so a spawn there is
R0501; the goldens run the <code>valo</code> binary and so use <code>StdHost</code>. New <code>Host</code> methods: <code>now</code>,
<code>sleep</code> (flushes first), and the five command methods below.</p>

<h2 id="144-commands">14.4 Commands</h2>

<p>The lexer has a command mode, entered at <code>$(</code> or <code>$&amp;(</code> (<code>Lexer::command</code>), on the
same mode stack as string interpolation: <code>&#123;</code> inside a command lexes an expression and
its <code>&#125;</code> returns to <code>command_body</code>. It emits <code>CMD_START(background)</code>, <code>CMD_TEXT</code>
(decoded text), <code>CMD_SEP</code> (unquoted blanks), <code>CMD_PIPE</code> and <code>CMD_END</code>, with
interpolations as <code>INTERP_START [*] expr INTERP_END</code>. Balanced <code>( )</code> are text; a shell
character outside quotes is E0014 with a hint per character (<code>shell_syntax</code>); the end
of the line is E0013. The parser turns the tokens into
<code>ExprKind::Command &#123; background, commands: Vec&lt;Vec&lt;CmdArg&gt;&gt; &#125;</code> (E0015 for an empty
command or side of <code>|</code>, or <code>&#123;*xs&#125;</code> glued to text), and the desugarer rewrites it:</p>

<Code lang="text"
  code={`
    $(ls -l {d}x {*more} | wc)   →   proc$::pipe([['ls', '-l', '{d}x'] + more, ['wc']])
    $&(sleep 9)                 →   proc$::start_pipe([['sleep', '9']])
  `}
/>

<p><code>proc$</code> is an implicit <code>import proc as proc$</code>, added when a file has a command, so the
user&#39;s name <code>proc</code> stays free. Resolution and code generation never see a
<code>Command</code>.</p>

<p><code>process.rs</code> runs a pipeline with <code>std::process::Command</code>, no shell. Each program&#39;s
stderr, and the last one&#39;s stdout, are read by threads of their own into buffers, so
a full pipe never blocks a program. The code is that of the last program that failed
(pipefail); a signal <code>n</code> gives <code>128 + n</code>. <code>run</code> waits with a backoff from 200 µs to
10 ms and kills the pipeline at its timeout. <code>$&amp;(…)</code> goes into the process <code>Table</code>
(<code>Arc&lt;Mutex&lt;…&gt;&gt;</code>, shared with workers): <code>poll</code> takes a snapshot of the buffers and the
exit state, <code>wait</code> waits, <code>terminate</code> sends SIGTERM (<code>rustix</code>), then SIGKILL a second
later. A background program that cannot start has code 127, as in a shell. When the
main <code>StdHost</code> is dropped, <code>shutdown</code> ends every command still running the same way.</p>

<p>The valo side (<code>proc.vl</code>) turns the natives&#39; tuples into the records <code>out</code>, <code>state</code>
and <code>proc</code>, and an exit code other than 0 into an <code>err</code> naming the command and the
last line of its stderr.</p>

<h2 id="145-debugger-and-limits">14.5 Debugger and limits</h2>

<p>The debugger (§13) sees only the main VM: breakpoints in code that runs in a task do
not stop. Commands run on Unix only. Not built yet (phase 9 <em>Later</em>): tasks fed by
events (S33 <code>on</code>), <code>task::cancel</code>, <code>detach=true</code> for background commands, the effect
handler over tasks and commands, Windows.</p>

<h2 id="146-measurements">14.6 Measurements</h2>

<p>Release build, 24 cores (<code>notes/phase-9-concurrency.md</code>):</p>

<table>
<thead>
<tr>
<th>What</th>
<th>Result</th>
</tr>
</thead>
<tbody><tr>
<td>hot loop on the main VM</td>
<td>−1.7 % (noise; no change on the hot path)</td>
</tr>
<tr>
<td>print-heavy loop</td>
<td>+2.1 % (one lock per <code>print</code>)</td>
</tr>
<tr>
<td>hello world start-up</td>
<td>1.7 ms, unchanged</td>
</tr>
<tr>
<td><code>spawn</code> + <code>wait</code> of a trivial function, warm pool</td>
<td>12.9 µs</td>
</tr>
<tr>
<td>8 × <code>fib(25)</code>: sequential vs tasks</td>
<td>0.18 s vs 0.03 s (6.6×)</td>
</tr>
<tr>
<td>copy of a captured 10 000-element list</td>
<td>0.43 ms</td>
</tr>
</tbody></table>
