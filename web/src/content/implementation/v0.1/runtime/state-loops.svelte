<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "State loops",
    nav: "15 · State loops",
    order: 2,
    description:
      "@state and state<T>, frames over a Driver, the VM's driver, on, sources and tasks, child loops, tooling",
  } satisfies DocMeta
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>vm/src/state_loop.rs</code>, <code>vm/src/state.rs</code>, <code>compiler/src/codegen.rs</code> (<code>with_loop</code>)</p>

<p>Phase 10 (decision S38) added states and loops: <code>@state</code> types whose values
remember older values, and <code>with</code> loops that run code over states in <strong>frames</strong>,
with <code>on</code> lines, <code>defer</code>, <code>immediate_set</code>, sources (keys, clocks), tasks and child
loops. The language side is <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/11-states-and-loops.md" target="_blank" rel="noreferrer">chapter 11 of the manual</a>;
this chapter covers how it is built. Like tasks (§14), none of it adds an opcode or a
<code>Value</code> variant: a loop is a call of the native <code>state::run</code> with closures, and a
program without <code>with</code> runs no new code (S38 §3.10, invariant 8).</p>

<table>
<thead>
<tr>
<th>Part</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td>syntax: <code>with … key=… while</code>, <code>defer(…)</code>, <code>on</code>, <code>@state</code></td>
<td><code>compiler/src/parser.rs</code> (<code>with_expr</code>, <code>defer_expr</code>, <code>on_expr</code>), <code>ast.rs</code></td>
</tr>
<tr>
<td>loop lambdas, <code>on</code> → <code>if</code>, queued <code>set</code></td>
<td><code>compiler/src/desugar.rs</code> (<code>with</code>, <code>defer</code>, <code>on</code>, <code>loop_body</code>, <code>change</code>)</td>
</tr>
<tr>
<td>open states, E0901–E0911</td>
<td><code>compiler/src/resolve.rs</code> (<code>with</code>, <code>defer</code>, <code>state_set</code>, <code>changed</code>)</td>
</tr>
<tr>
<td><code>state::mount</code>/<code>run</code>/<code>queue</code>/<code>later</code>/<code>changed</code> calls</td>
<td><code>compiler/src/codegen.rs</code> (<code>with_loop</code>, <code>NArg</code>)</td>
</tr>
<tr>
<td>scheduling: frames, stack, apply, wake, settle</td>
<td><code>vm/src/state_loop.rs</code> (<code>Loop</code>, <code>Driver</code>, <code>run</code>)</td>
</tr>
<tr>
<td>the VM&#39;s driver, sources, child loops</td>
<td><code>vm/src/state.rs</code> (<code>Running</code>, <code>VmLoop</code>)</td>
</tr>
<tr>
<td>sources in valo</td>
<td><code>compiler/src/std/tty.vl</code> (<code>keyboard</code>, <code>keys</code>), <code>time.vl</code> (<code>ticks</code>, <code>every</code>)</td>
</tr>
<tr>
<td>host events, virtual clock</td>
<td><code>vm/src/event.rs</code>, <code>vm/src/host.rs</code> (<code>next_event</code>, <code>ScriptHost</code>)</td>
</tr>
<tr>
<td>tooling</td>
<td><code>tooling/lsp/src/analysis.rs</code> (hover), <code>vm/src/debug.rs</code> (<code>running_loop</code>), <code>tooling/dap/</code> (Loop scope), TextMate <code>with-header</code></td>
</tr>
</tbody></table>

<h2 id="151-states">15.1 States</h2>

<p><code>@state(keep=N)</code> above a <code>def</code> makes the compiler build a second record type
<code>state&lt;T&gt;</code> (<code>current</code>, <code>previous</code>, <code>stack</code>) and link the two
(<code>chunk::StateType::&#123;Value, States&#125;</code>): record type arguments are erased, so there is
one record type per <code>@state</code> type rather than a generic one. The constructor of <code>T</code>
calls <code>state::new</code>; <code>s-&gt;set(…)</code> outside a loop calls <code>state::set</code>/<code>put</code>, which build a
new state through the <code>commit</code> hook (R1001 on an <code>err</code>). Inside the methods of <code>T</code>
its constructor makes a plain <code>T</code> (a hidden second constructor), so <code>commit</code> can
build values without recursing.</p>

<h2 id="152-frames">15.2 Frames</h2>

<p>A <code>with</code> block (S38) runs as a <strong>loop</strong> of frames (<code>state_loop.rs</code>, 10.3).
The scheduling is plain Rust behind the <code>Driver</code> trait: the loop calls the
driver to run the body, a deferred item, a queued change and the <code>commit</code>
hook, and to wait for the host. The VM&#39;s driver runs closures (10.4); the
unit and property tests drive it with Rust values.</p>

<table>
<thead>
<tr>
<th>step</th>
<th>what happens</th>
</tr>
</thead>
<tbody><tr>
<td>STATE</td>
<td>the <code>while</code> condition; false → end. Open states stay fixed for the frame</td>
</tr>
<tr>
<td>BODY</td>
<td><code>set</code>/<code>immediate_set</code> queue a <code>Change</code>, <code>defer</code> pushes an <code>Item</code> (<code>Ready::Now</code>, <code>At(t)</code>, <code>Task(id)</code>; a <code>key</code> replaces a pending item with an equal key)</td>
</tr>
<tr>
<td>STACK</td>
<td>the items ready at its start run in <code>defer</code> order; what they defer waits for the next frame. <code>immediate_set</code> stops it and drops what is ready (not task results)</td>
</tr>
<tr>
<td>APPLY</td>
<td>the immediate changes if any, else all the others, in order, each on the value built so far; then <code>commit</code> once per changed state; all or nothing. Then one input event. A changed state pushes its old value into its history (≤ <code>keep</code>); per field, a flag says whether it changed (<code>diff</code>, by <code>value::same</code>: total equality, pointers first, floats by bits)</td>
</tr>
<tr>
<td>WAKE</td>
<td>a change or ready work → next frame (looking at the host with a zero time limit when sources or tasks are open); otherwise <code>Driver::wait</code> until the next timer; nothing that could come → end</td>
</tr>
<tr>
<td>SETTLE</td>
<td>more than <code>SETTLE</code> (100) frames in a row with no input, due timer or finished task → R1002</td>
</tr>
</tbody></table>

<p>Frame 0 counts every field as changed. An input event is a pulse: all its
state&#39;s fields count as changed, even when equal. Errors leave the states as
they were at the start of the frame; the states close in reverse order on
every end (<code>Driver::close</code>). <code>set</code>, <code>immediate_set</code> and <code>defer</code> while
changes are applied (from <code>commit</code>) are R1003.</p>

<p><strong>In the VM</strong> (10.4, <code>state.rs</code>). <code>desugar.rs</code> turns the body and <code>while</code>
condition of a <code>with</code>, every <code>defer</code>, and the values of a <code>set</code> on a state
of the loop into lambdas (<code>LambdaOrigin::Loop</code>, <code>Change</code>); code generation
calls <code>state::run([a, b], cond, body)</code>, <code>state::later(x, work, after, key)</code>
and <code>state::queue(x, names, values, immediate)</code>. <code>state::run</code> pushes a
<code>Running</code> loop on <code>vm.loops</code> and drives it with <code>VmLoop</code>, which calls the
lambdas through <code>call_value</code> with one <code>state&lt;T&gt;</code> record per open state,
made for the call: <code>current</code>, <code>previous</code>, <code>stack</code>, and a hidden fourth value,
the handle <code>(loop number, index)</code> that <code>queue</code> and <code>later</code> look up (R1003
when the loop has ended). An <code>err</code> returned by any of them (or a <code>commit</code>
that rejects) is kept and ends the loop; <code>state::run</code> returns it.</p>

<p><code>on s.a.b</code> (10.5) becomes, in <code>desugar.rs</code>, an <code>if</code> of <code>Changed</code> tests
joined by <code>and</code> (comma, guard) and <code>or</code> (stacked lines); the resolver turns
the path into field indexes, code generation into <code>state::changed(s, [i, j])</code>, which asks <code>Loop::changed_path</code>: the flag of the outermost field, and
for a deeper path a comparison with the value before the last change
(<code>Open::before</code>).</p>

<p><strong>Sources and tasks</strong> (10.7). <code>tty::keys()</code> and <code>time::every(s)</code> are valo
code in <code>std/tty.vl</code> and <code>std/time.vl</code> (now modules with code): each makes a
plain state of a std <code>@state</code> type (<code>keyboard</code>, <code>ticks</code>) and lets a native
(<code>tty::keys_of</code>, <code>time::every_of</code>) add a hidden fourth value that marks it:
<code>(&quot;keys&quot;,)</code> or <code>(&quot;every&quot;, s)</code>. <code>state::run</code> opens a marked state as a source
(<code>Loop::make_source</code>), records a <code>Source</code> per state in <code>Running</code>, and
switches raw mode on for keys (off in <code>Driver::close</code>, or as soon as the
input ends). <code>VmLoop::wait</code> looks, in this order, at tasks that items wait
for (<code>Loop::pending_tasks</code>, <code>task::finished</code>, <code>task::wait</code>), at ticks that
are due (one per call: none is merged), then asks <code>Host::next_event</code> with
the time limit cut at the next tick. A key or tick becomes a <code>Pulse</code>, which
<code>Driver::input</code> turns into the source&#39;s next value (<code>count + 1</code>, <code>key</code>).
<code>defer(when=t)</code> passes <code>t</code> as the fifth argument of <code>state::later</code>
(<code>Ready::Task(t.id)</code>); when the task has ended, <code>Driver::work</code> calls the
work with the states and then the function it returns with the result.</p>

<p><em>Servers</em> (11.5). <code>http::incoming(port)</code> marks a <code>listener</code> with
<code>(&quot;net&quot;, server, convert)</code>; <code>Source::Net</code> is polled through <code>Host::net</code>
(<code>NetOp::Next</code>): <code>VmLoop::wait</code> takes an event that is there before ticks,
blocks in <code>Next</code> when one server is all there is to wait for, and waits in
20 ms slices otherwise. <code>Driver::input</code> returns a field mask with the new
value, so a server&#39;s event changes <code>count</code> and its own field only
(<code>request</code>, <code>message</code> or <code>closed</code>, made by the valo <code>convert</code>), and
<code>Loop::not_changed</code> keeps those three unchanged in frame 0. Closing the
state closes the server. Under <code>--events</code> the network is <code>net::Fake</code>,
playing the script&#39;s client lines (see <code>docs/impl/07-virtual-machine.md</code>).</p>

<p><strong>Child loops</strong> (10.8). Code generation evaluates the heads of a <code>with</code>
only if <code>state::mount(body, key)</code> says so (<code>with_loop</code>: a <code>TEST</code> and two
jumps), then calls <code>state::run(heads | none, cond, body, key)</code>. With no loop
running, that is a root loop as before. Called while a body runs (<code>Running:: bodies</code>), it is one frame of a child loop: <code>Running</code> holds one <code>Loop</code> for the
root and all its children, with a <code>Slot</code> per state (type, keep, source, and
the <code>Group</code> it belongs to) and a <code>Group</code> per loop (identity: the body&#39;s
function as the site, the occurrence in the parent&#39;s body, <code>key</code>). <code>mount</code>
finds the group or leaves a <code>Pending::New</code>; <code>run</code> opens its states
(<code>open_states</code>) and runs <code>child_frame</code> inline. After the root&#39;s body,
<code>VmLoop::sweep</code> closes the groups not reached (<code>close_group</code>: children
first, then states in reverse via <code>Loop::close_state</code>, whose places are
reused; <code>Loop::drop_items</code> takes their deferred items). Handles are <code>(group, index)</code>, so a stale handle to a reused place is R1003. Deferred items carry
their group (<code>Deferred</code>) and its depth as rank: <code>take_ready</code> runs lower
ranks first. An <code>err</code> deep in a child unwinds as an internal error to the
root, which keeps the <code>err</code> in <code>Running::failed</code> and resets the VM&#39;s frames
(<code>Vm::depth</code>, <code>Vm::back_to</code>).</p>

<h2 id="153-tooling">15.3 Tooling</h2>

<table>
<thead>
<tr>
<th>tool</th>
<th>what it does for loops</th>
</tr>
</thead>
<tbody><tr>
<td><code>valo fmt</code></td>
<td>nothing special: it re-indents by layout tokens, so stacked <code>on</code> lines and <code>defer</code> blocks keep their shape (<code>format.rs</code> test <code>loops_keep_their_shape</code>; every golden round-trips in <code>tests/fmt.rs</code>)</td>
</tr>
<tr>
<td>TextMate</td>
<td><code>with</code>, <code>on</code>, <code>defer</code> are keywords; the <code>with-header</code> region colours <code>while</code> and <code>key=</code> only in a <code>with</code> header, since neither is a keyword</td>
</tr>
<tr>
<td>LSP hover</td>
<td>a <code>@state</code> type shows its decorator and what its states hold (<code>Resolved::state_keep</code>); a name of a <code>with</code> header shows <code>state&lt;T&gt;</code> and says that its <code>set</code> queues (<code>Resolved::open_states</code>)</td>
</tr>
<tr>
<td>DAP</td>
<td>open states are locals (records: <code>current</code>, <code>previous</code>, <code>stack</code>; the hidden handle has no field name, so it is not shown); a <strong>Loop</strong> scope (<code>VmView::running_loop</code>, <code>state::summary</code>) shows the frame, every open state of the loop and its children, and the counts of queued changes, deferred items and child loops</td>
</tr>
</tbody></table>

<h2 id="154-tests">15.4 Tests</h2>

<table>
<thead>
<tr>
<th>what</th>
<th>where</th>
</tr>
</thead>
<tbody><tr>
<td>scheduling invariants 1–5 over random schedules (proptest), ranks, closing</td>
<td><code>vm/src/state_loop/tests.rs</code></td>
</tr>
<tr>
<td>programs, by step</td>
<td><code>compiler/tests/golden/state/&#123;values,with,defer,on,immediate,sources,nested,errors,host&#125;</code></td>
</tr>
<tr>
<td>timed input</td>
<td><code>&lt;name&gt;.events</code> next to a golden: <code>ScriptHost</code> plays keys and resizes on a virtual clock, so a golden that waits takes no time</td>
</tr>
<tr>
<td>hovers, Loop scope</td>
<td><code>tooling/lsp/tests/smoke.rs</code> (<code>states</code>), <code>tooling/dap/tests/smoke.rs</code> (<code>loops_show_their_states</code>)</td>
</tr>
</tbody></table>

<h2 id="155-change-points">15.5 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>what a frame does, when a loop wakes or ends</td>
<td><code>state_loop::run</code>, <code>frames</code>, <code>wake</code>, <code>apply</code></td>
</tr>
<tr>
<td>a new source</td>
<td>a std <code>@state</code> type + a marking native; <code>Source</code>, <code>source_of</code>, <code>VmLoop::wait</code>, <code>Driver::input</code></td>
</tr>
<tr>
<td>how a child loop is found</td>
<td><code>state::mount</code> (identity), <code>Group</code></td>
</tr>
<tr>
<td>what the debugger shows</td>
<td><code>state::summary</code></td>
</tr>
<tr>
<td>a new option of <code>defer</code></td>
<td><code>parser.rs</code> <code>defer_expr</code>, <code>ast::Defer</code>, <code>state::later</code> (and its header in <code>std/state.vl</code>)</td>
</tr>
</tbody></table>
