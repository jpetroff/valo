<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Virtual machine",
    nav: "7 · Virtual machine",
    order: 6,
    description:
      "Frame/stack layout, values, dispatch loop, arithmetic and comparison semantics, type checks, calls and callbacks, special-method hooks, built-ins, std modules, Host, terminal",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram, DocLink } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>vm/src/vm.rs</code>, <code>value.rs</code>, <code>builtins.rs</code>, <code>host.rs</code>, <code>tty.rs</code></p>

<p><strong>Abstract.</strong> The VM is a fetch–decode–execute loop over a single growable
value stack partitioned into per-frame register windows. Calls between
valo functions push frames without Rust recursion; tail calls and own
loops reuse frames. Values are immutable and reference-counted. All
arithmetic is checked; every failure is a <code>RuntimeError</code> with a trace,
never a panic. Built-ins may call back into valo through a bounded nested
dispatch loop. All effects go through the <code>Host</code> trait.</p>

<p>Files (<code>vm/src/</code>): <a href="https://github.com/jpetroff/valo/blob/main/vm/src/vm.rs" target="_blank" rel="noreferrer"><code>vm.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/value.rs" target="_blank" rel="noreferrer"><code>value.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/builtins.rs" target="_blank" rel="noreferrer"><code>builtins.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/collect.rs" target="_blank" rel="noreferrer"><code>collect.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/codec.rs" target="_blank" rel="noreferrer"><code>codec.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/signature.rs" target="_blank" rel="noreferrer"><code>signature.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/text.rs" target="_blank" rel="noreferrer"><code>text.rs</code></a>, <a href="https://github.com/jpetroff/valo/blob/main/vm/src/format.rs" target="_blank" rel="noreferrer"><code>format.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/json.rs" target="_blank" rel="noreferrer"><code>json.rs</code></a>, <a href="https://github.com/jpetroff/valo/blob/main/vm/src/host.rs" target="_blank" rel="noreferrer"><code>host.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/net.rs" target="_blank" rel="noreferrer"><code>net.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/tty.rs" target="_blank" rel="noreferrer"><code>tty.rs</code></a>, <a href="https://github.com/jpetroff/valo/blob/main/vm/src/state.rs" target="_blank" rel="noreferrer"><code>state.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/state_loop.rs" target="_blank" rel="noreferrer"><code>state_loop.rs</code></a>.</p>

<h2 id="71-state-and-frame-layout">7.1 State and frame layout</h2>

<Code lang="rust"
  code={`
    pub struct Vm<'h> {
        stack: Vec<Value>,                     // all registers of all frames
        frames: Vec<Frame>,                    // call stack; last = running
        globals: Vec<Option<Value>>,           // None = not yet set (internal state, not \`none\`)
        global_names: Vec<Rc<str>>, global_builtin: Vec<bool>,
        host: &'h mut dyn Host,
        options: Options,                      // { trace_exec }
        hook: Option<&'h mut dyn DebugHook>,   // debugger (§13)
        types: Vec<TypeDesc>, natives: Vec<FnSig>,
        lines: Option<LineTable>,              // built only when a hook is set
        native_marks: Vec<(NativeId, usize)>,  // running built-ins and their frame depth (traces)
        reentry_depth: usize,                  // nested dispatch loops (≤ MAX_REENTRY)
    }

    struct Frame {
        closure: Rc<Closure>,  base: usize,  pc: usize,
        tail_calls: u32,                       // frames replaced by tail calls / LOOP (traces)
        reentry: bool,                         // entered via call_value: RETURN ends the nested loop
        ret_checks: Vec<Rc<Proto>>,            // return types still owed after tail calls (§7.5)
    }
  `}
/>

<Code lang="text"
  code={`
    value stack
     ┌────────┬─────┬─────┬───┬──────┬───────────┬──────┬──────┬───┐
     │ <main> │ R0  │ R1  │ … │ R[A] │ R[A+1]    │ …    │      │   │
     │ closure│     │     │   │ = g  │ = arg 0   │      │      │   │
     └────────┴─────┴─────┴───┴──────┴───────────┴──────┴──────┴───┘
       base−1   base=1          │      ▲ base' = base + A + 1
                                │      └─ callee window: R0' = arg 0, R1' = arg 1, …
                                └─ callee's function slot (base' − 1); RETURN writes the result here
  `}
/>

<p>Slot <code>base − 1</code> holds the running function (Lua convention), so
arguments are passed in place without copying. <code>Vm::run(&amp;Program)</code>:</p>

<ol>
<li>fill global slots of natives with <code>Value::Native(id)</code> (<code>GlobalKind</code>);
user slots stay <code>None</code>;</li>
<li>if a hook is attached, build the <code>LineTable</code>;</li>
<li>for each of <code>inits</code>, then <code>main</code> (<code>run_top_level</code>): clear the stack,
size it to <code>1 + num_regs</code>, push the only frame (<code>base = 1</code>), <code>execute</code>.
On error: <code>debug_error</code> (hook), then <code>unwind</code> (trace) — §8.4.</li>
</ol>

<p>Modules are not called from <code>&lt;main&gt;</code>; each runs as the sole frame, which
is how <code>TRY</code> detects top level (R0601). Globals persist across them.</p>

<h2 id="72-values">7.2 Values</h2>

<table>
<thead>
<tr>
<th><code>Value</code> variant</th>
<th>Payload</th>
<th>Printed</th>
<th>Notes</th>
</tr>
</thead>
<tbody><tr>
<td><code>Unit</code></td>
<td>—</td>
<td><code>()</code></td>
<td>initial register content</td>
</tr>
<tr>
<td><code>Bool</code>, <code>Int(i64)</code>, <code>Float(f64)</code></td>
<td>inline</td>
<td><code>true</code>, <code>42</code>, <code>1.0</code></td>
<td>floats via <code>&#123;:?&#125;</code>: always show a fraction/exponent, <code>inf</code>, <code>NaN</code></td>
</tr>
<tr>
<td><code>None</code></td>
<td>—</td>
<td><code>none</code></td>
<td>optionals are plain values or <code>none</code> (S9)</td>
</tr>
<tr>
<td><code>Missing</code></td>
<td>—</td>
<td>—</td>
<td>internal: omitted argument; never reaches user code</td>
</tr>
<tr>
<td><code>Native(NativeId)</code></td>
<td>index into <code>NATIVES</code></td>
<td><code>&lt;native print/1&gt;</code></td>
<td>type <code>function</code></td>
</tr>
<tr>
<td><code>Closure(Rc&lt;Closure&gt;)</code></td>
<td><code>&#123; proto, captures: Box&lt;[Value]&gt; &#125;</code></td>
<td><code>&lt;fn fact/1&gt;</code></td>
<td>type <code>function</code></td>
</tr>
<tr>
<td><code>Str(Rc&lt;str&gt;)</code></td>
<td>UTF-8</td>
<td>text; <code>repr</code> quotes/escapes</td>
<td></td>
</tr>
<tr>
<td><code>Regex(Rc&lt;Re&gt;)</code></td>
<td>compiled regex</td>
<td><code>re&#39;…&#39;</code></td>
<td>S24</td>
</tr>
<tr>
<td><code>List(Rc&lt;Vec&lt;Value&gt;&gt;)</code></td>
<td></td>
<td><code>[1, &#39;a&#39;]</code></td>
<td>in-place growth when unshared (<code>Rc::make_mut</code>)</td>
</tr>
<tr>
<td><code>Tuple(Rc&lt;[Value]&gt;)</code></td>
<td></td>
<td><code>(1, &#39;a&#39;)</code>, <code>(1,)</code></td>
<td></td>
</tr>
<tr>
<td><code>Dict(Rc&lt;Dict&gt;)</code></td>
<td><code>IndexMap&lt;Key, Value&gt;</code></td>
<td><code>&#123;&#39;k&#39;: 1&#125;</code></td>
<td>insertion-ordered; <code>Key</code> only from str, int, bool or tuples of these (R0206)</td>
</tr>
<tr>
<td><code>Obj(Rc&lt;Obj&gt;)</code></td>
<td>record type + fields; a class has one field</td>
<td><code>disk(host=&#39;nas&#39;)</code>, <code>json(&#123;…&#125;)</code></td>
<td><code>Value::unwrapped</code> exposes a class&#39;s wrapped value</td>
</tr>
<tr>
<td><code>Ok(Rc&lt;Value&gt;)</code>, <code>Err(Rc&lt;ErrVal&gt;)</code></td>
<td>result</td>
<td><code>ok(1)</code>, <code>err(&#39;x&#39;)</code></td>
<td><code>ErrVal &#123; payload, context, origin: Site, propagated: Vec&lt;Site&gt; &#125;</code></td>
</tr>
</tbody></table>

<p>Memory management is <code>Rc</code> only: immutable values in a strict language
cannot form cycles (D3); a closure never captures itself (<code>GETSELF</code>), and
a <code>Current</code> capture points outward only. <code>Value::clone</code> and <code>Value::store</code>
(register write) are hand-written so scalar cases avoid a call.
<code>type_name</code> gives message names; derived <code>PartialEq</code> is for tests — the
language&#39;s <code>==</code> is <code>values_equal</code>.</p>

<h2 id="73-dispatch-loop">7.3 Dispatch loop</h2>

<Code lang="text"
  code={`
    loop:
        if hook: debug_line()?                     # may block (paused) or abort (R0801)
        frame = frames.last_mut()
        instr = proto.code[frame.pc]; frame.pc += 1    # pc advanced before execution
        op = instr.op()?                           # invalid byte → R0901
        ra = base + A
        match op { … }                             # one arm per opcode
        if trace_exec: trace_instr()               # "[<main>] 0002 ADD 0 0 1 | R[0]=3" to stderr
  `}
/>

<ul>
<li><code>pc</code> is incremented before execution: jumps are relative to the next
instruction; the failing instruction is <code>pc − 1</code>.</li>
<li>The running <code>Rc&lt;Proto&gt;</code> is cloned per instruction (a counter increment)
so the prototype can be read while <code>self</code> is borrowed mutably.</li>
<li>Every fallible operation returns <code>Result</code>; <code>?</code> leaves the loop.
<code>expect</code> guards only internal invariants. Jump targets outside the code
and register indices out of range are R0901.</li>
<li><code>match</code> over a dense <code>#[repr(u8)]</code> enum compiles to a jump table
(cf. <code>switch</code> in Lua&#39;s <code>lvm.c</code>).</li>
</ul>

<h2 id="74-arithmetic-and-comparison-semantics">7.4 Arithmetic and comparison semantics</h2>

<p>Defined once in <code>arith</code> (type dispatch), <code>int_arith</code>, <code>float_arith</code>,
<code>values_equal</code>, <code>less</code> (D8–D10):</p>

<table>
<thead>
<tr>
<th>Operation</th>
<th>Rule</th>
</tr>
</thead>
<tbody><tr>
<td><code>+ - *</code> on ints</td>
<td><code>checked_*</code>; overflow → R0101</td>
</tr>
<tr>
<td><code>//</code>, <code>%</code> on ints</td>
<td>floor division / floor modulo (result has the divisor&#39;s sign): <code>-7 // 2 = -4</code>, <code>-7 % 3 = 2</code>, <code>7 % -3 = -2</code>; divisor 0 → R0102; <code>i64::MIN // -1</code> → R0101; <code>i64::MIN % -1 = 0</code></td>
</tr>
<tr>
<td><code>**</code> on ints</td>
<td>checked; negative exponent → R0104; <code>(±1) ** huge</code> handled beyond <code>u32</code></td>
</tr>
<tr>
<td><code>-x</code></td>
<td>checked (<code>-i64::MIN</code> → R0101)</td>
</tr>
<tr>
<td>floats</td>
<td>IEEE (<code>inf</code>, <code>NaN</code>), but <code>//</code>/<code>%</code> floor like ints and a zero divisor is R0102</td>
</tr>
<tr>
<td><code>/</code></td>
<td>the only mixed operator: ints converted, result always float (<code>7 / 2 = 3.5</code>)</td>
</tr>
<tr>
<td>other int/float mix</td>
<td>R0201 with a hint (no implicit conversion)</td>
</tr>
<tr>
<td><code>+</code> on str, list</td>
<td>concatenation; <code>*</code> str/list by int: repetition, size-checked (R0105)</td>
</tr>
<tr>
<td><code>==</code>/<code>!=</code></td>
<td>same type required (R0201), except any value vs <code>none</code>; lists/tuples elementwise; dicts ignore order; records of one type by fields; results by content; functions → R0205</td>
</tr>
<tr>
<td><code>&lt;</code>/<code>&lt;=</code></td>
<td>int, float, str (code point order); same type without order → R0205; different types → R0201</td>
</tr>
<tr>
<td><code>TEST</code>, <code>ASSERT</code>, <code>NOT</code>, <code>and</code>/<code>or</code></td>
<td>bool required (R0203 / R0201); no truthiness</td>
</tr>
<tr>
<td>operands of a record/class</td>
<td><code>Vm::operator</code> calls the method named like the operator (<code>fn +</code>, <code>fn &lt;</code>)</td>
</tr>
</tbody></table>

<p>Floor adjustment from Rust&#39;s truncating division:</p>

<Code lang="rust"
  code={`
    OpCode::IDIV => { let q = x.checked_div(y)?; if x % y != 0 && ((x < 0) != (y < 0)) { q - 1 } else { q } }
  `}
/>

<p>Property tests: <code>add_sub_mul_match_checked</code>; <code>floor_div_mod_identity</code>
(<code>(x // y) * y + x % y == x</code> in 128-bit, remainder sign and magnitude).</p>

<p><strong>Text.</strong> Text operators are natives in <code>text.rs</code> (<code>Pat</code> = str or regex);
a wrong operand type is R0201 with the operator&#39;s spelling.
<code>TextPattern::values</code> fills pattern holes by cutting the fixed prefix and
suffix and then matching the remaining fixed texts left to right — linear,
and complete (no other hole assignment succeeds where it fails). Format
specs: <code>vm/src/format.rs</code>.</p>

<h2 id="75-type-checks">7.5 Type checks</h2>

<p><code>find_mismatch(v, ty, env, path) -&gt; Option&lt;&amp;Value&gt;</code> (used by <code>CHECKTYPE</code>,
<code>ISTYPE</code>, <code>RETURN</code>, and by the compiler for literals):</p>

<ul>
<li>scalars by tag, strictly (<code>int</code> is not <code>float</code>); <code>Any</code> and <code>Var</code> accept
all;</li>
<li><code>list&lt;T&gt;</code>, tuples, <code>dict&lt;K, V&gt;</code> element by element, recording the path
(<code>element [2][2]</code>); <code>T | none</code>; <code>T ! E</code> (any <code>err</code>; <code>ok(v)</code> needs <code>v: T</code>);</li>
<li><code>Named</code> aliases are checked as their target; records/classes by
<code>TypeId</code>; on a union mismatch where one member fits from the outside, the
message names the inner part;</li>
<li>function types (S32, <code>signature.rs</code>): <code>fn_fits</code> compares the declared
signatures (<code>Proto::sigs</code>, <code>Program::natives</code>) — parameters
contravariantly, result covariantly, type variables by matching
(<code>Fit::vars</code>). Types, not values, are compared, and only at the check;
<code>CALL</code>/<code>GETUPVAL</code> do not re-check. A dispatcher has one signature per
member.</li>
</ul>

<p><strong>Return types and tail calls.</strong> <code>do_return</code> checks the running
function&#39;s <code>ret_type</code> and every prototype in <code>Frame::ret_checks</code> — the
annotated functions this frame replaced by <code>TAILCALL</code> to a <em>different</em>
function. Entries are deduplicated by prototype, so self and mutual tail
recursion keep the list bounded (golden <code>types/annotations/ret_tail</code>: 100 000 tail
calls). Plain calls leave it empty (no allocation). The R0204 trace still
shows the returning function.</p>

<h2 id="76-calls-tail-calls-and-loops">7.6 Calls, tail calls and loops</h2>

<Diagram
  code={`
    sequenceDiagram
        participant C as caller frame
        participant VM as Vm::execute
        participant G as callee frame
        C->>VM: CALL A B (R[A] = g, args R[A+1..=A+B])
        alt g is Closure
            VM->>VM: check required ≤ B ≤ arity (else R0207), pad with Missing to arity+accs
            VM->>G: push Frame { base: base+A+1, pc: 0 }, grow stack to base'+num_regs
            G->>VM: RETURN X
            VM->>C: stack[base'−1] = R'[X], check ret types, pop, truncate stack
        else g is Native
            VM->>VM: move args into Vec (D12), pad Missing, call fn(&mut Vm, Vec#lt;Value#gt;)
            VM->>C: R[A] = result (no frame, errors reported at the call)
        else
            VM->>C: R0202 not callable
        end
  `}
/>

<table>
<thead>
<tr>
<th>Mechanism</th>
<th>Behaviour</th>
</tr>
</thead>
<tbody><tr>
<td>limits</td>
<td><code>MAX_FRAMES = 200 000</code> frames, <code>MAX_STACK = 2²⁰</code> slots → R0301</td>
</tr>
<tr>
<td><code>TAILCALL A B</code></td>
<td>move callee + args down to <code>base−1…</code>, reuse the frame (<code>pc = 0</code>, new closure, <code>tail_calls += 1</code>), truncate the stack to the new window: constant memory. A native in tail position is called normally, then the frame returns its result (<code>do_return</code>)</td>
</tr>
<tr>
<td><code>CALLOWN</code>/<code>TAILOWN</code></td>
<td>pass parameters and accumulators; skip the argument-count check (A2). Every other call pads accumulators with <code>Missing</code>, so the prologue initialises them</td>
</tr>
<tr>
<td><code>LOOP A B</code></td>
<td><code>R[0..B] = R[A..A+B]</code>, all other registers set to <code>()</code> (no stale second reference to a list); <code>tail_calls += 1</code>; a following <code>JMP</code> returns to the body</td>
</tr>
<tr>
<td><code>TAKE A B</code></td>
<td><code>MOVE</code> that leaves <code>()</code> behind</td>
</tr>
<tr>
<td><code>RETURN</code></td>
<td>truncates the stack to the caller&#39;s window, freeing temporaries immediately</td>
</tr>
</tbody></table>

<h2 id="77-closures-results-collections-objects-hooks">7.7 Closures, results, collections, objects, hooks</h2>

<table>
<thead>
<tr>
<th>Opcode</th>
<th>Runtime behaviour</th>
</tr>
</thead>
<tbody><tr>
<td><code>CLOSURE A Bx</code></td>
<td>build <code>Closure &#123; proto: protos[Bx], captures &#125;</code> copying one value per <code>upvals</code> entry from <code>Reg(r)</code> / own <code>Upval(i)</code> / <code>Current</code></td>
</tr>
<tr>
<td><code>GETUPVAL A B</code>, <code>GETSELF A</code></td>
<td>read <code>captures[B]</code> / the running closure</td>
</tr>
<tr>
<td><code>TRY A B C</code></td>
<td><code>ok(v)</code> → <code>R[A] = v</code> (unwrapped without copy if unshared); <code>err</code> → push <code>Site</code> (fn, span) to <code>propagated</code> via <code>Rc::make_mut</code>, then <code>do_return(err)</code>; at top level → R0601 with the history (<code>RuntimeError::trail</code>); other → R0208 unless <code>C = 1</code></td>
</tr>
<tr>
<td><code>NEWLIST</code>/<code>NEWTUPLE</code>/<code>NEWDICT</code></td>
<td>move registers into the collection; bad key → R0206</td>
</tr>
<tr>
<td><code>INDEX A B C</code></td>
<td>list/tuple/str by int in <code>0..len</code> (no negative indices), dict by key; failure → R0401 with <code>RuntimeError::access</code> (index, len)</td>
</tr>
<tr>
<td><code>GETFIELD A Bx</code></td>
<td><code>vm::field</code>: dict keys or record fields (R0401 with did-you-mean)</td>
</tr>
<tr>
<td><code>NEWOBJ A Bx</code></td>
<td>record of type <code>Bx</code> from <code>R[0..]</code>, or class around <code>R[0]</code></td>
</tr>
<tr>
<td><code>METHOD A Bx</code></td>
<td>look up <code>K[Bx]</code> in the type of <code>R[A+1]</code>; built-in types use natives named <code>TYPE-&gt;name</code> (<code>builtins::native_method</code>); a class may delegate to its wrapped value, which then replaces <code>R[A+1]</code>; none → R0211</td>
</tr>
<tr>
<td><code>ISTYPE</code>/<code>UNPACK</code>/<code>MATCHTEXT</code></td>
<td>test and skip the following <code>JMP</code> on success; <code>MATCHTEXT</code> writes the holes to <code>R[A], R[A+1], …</code></td>
</tr>
</tbody></table>

<p><strong>Special methods (C3, S36).</strong> <code>Display</code> cannot run valo code, so <code>print</code>,
<code>str</code>, <code>CONCAT</code> and <code>ECHO</code> use <code>Vm::display</code>, which calls <code>Value::show</code>
and asks <code>Vm::hook</code> for the <code>str</code> method of every record/class it meets.
Messages and the debugger use plain <code>Display</code>. <code>Vm::hook_with</code> returns
<code>None</code> immediately for non-objects, so built-in values pay nothing.</p>

<table>
<thead>
<tr>
<th>Hook</th>
<th>Caller</th>
</tr>
</thead>
<tbody><tr>
<td>operator methods (<code>+</code>, <code>&lt;</code>, …)</td>
<td><code>arith</code>/<code>less</code> via <code>Vm::operator</code>; <code>sort</code>, <code>min</code>, <code>max</code> via <code>Vm::less_than</code></td>
</tr>
<tr>
<td><code>fn []</code> (<code>INDEX_METHOD</code>)</td>
<td><code>INDEX</code></td>
</tr>
<tr>
<td><code>fn -()</code> (<code>NEG_METHOD</code>)</td>
<td><code>NEG</code></td>
</tr>
<tr>
<td><code>len contains get int float slice head last</code></td>
<td>the corresponding natives</td>
</tr>
<tr>
<td><code>iter</code></td>
<td><code>list_arg</code>, hence every list built-in and comprehension</td>
</tr>
<tr>
<td><code>json</code></td>
<td><code>json::encode</code> via <code>json_ready</code></td>
</tr>
</tbody></table>

<p>All hooks run through <code>call_value</code> and therefore nest at most
<code>MAX_REENTRY</code> deep.</p>

<h2 id="78-built-ins-callbacks-and-standard-modules">7.8 Built-ins, callbacks and standard modules</h2>

<p><code>builtins::NATIVES: &amp;[NativeDef &#123; name, params, effect, f &#125;]</code> (205 entries after 11.7;
global slots <code>0..205</code>). Names may be namespaced: <code>int::parse</code> (namespace of
a built-in type), <code>fs::read</code> (standard module), <code>str-&gt;trim</code> (method of a
built-in type). A native receives its arguments by value (moved off the
stack), so an unshared list can be mutated in place (<code>append</code>).</p>

<p><strong>Callbacks</strong> (D7). <code>Vm::call_value(f, args)</code> places <code>f</code> and its
arguments above the current stack top as a call window, pushes a frame
with <code>reentry = true</code> and runs <code>execute</code> recursively; that frame&#39;s
<code>RETURN</code> (or a tail call that kept the flag) ends the nested loop.
<code>native_marks</code> records each running native with its frame depth so that
<code>unwind</code> inserts <code>&lt;native map&gt;</code> between a callback&#39;s frames and its
caller. Nesting is capped at <code>MAX_REENTRY = 200</code> (R0301); the CLI and the
debugger run the VM on a thread with <code>VM_STACK_BYTES = 64 MiB</code> of stack.
<code>Vm::current_site</code> gives <code>err(…)</code> its origin (natives have no frame, so
the innermost frame is the caller).</p>

<p><strong>Headers.</strong> Types and documentation of natives live in the compiler as
valo headers, <code>compiler/src/std/*.vl</code> (bodiless <code>pub fn read(path: str) -&gt; str ! err</code>, permitted only in headers), embedded and parsed by
<code>headers.rs</code>; a test keeps them in step with <code>NATIVES</code>. They drive E0401
for literal arguments, LSP hover and signature help. Natives still check
their arguments at run time (R0206).</p>

<p><strong>Codecs, dates, random numbers</strong> (11.7, <code>codec.rs</code>). No crates: base64
(also the WebSocket handshake&#39;s), hex and percent encoding of a str&#39;s UTF-8
bytes (decoding back to a str is an <code>err</code> unless the bytes are UTF-8);
<code>time::iso</code>/<code>parse_iso</code> over <code>civil_from_days</code>/<code>days_from_civil</code> (Howard
Hinnant&#39;s algorithms; offsets are parsed, no zone database); <code>random</code> is
wyrand with its state in <code>Vm::rng</code>, seeded at first use by <code>Host::seed</code>
(time, pid and a per-VM counter, so tasks differ; <code>TestHost</code> and the
<code>--events</code> host give a fixed seed), ranges by multiplying (<code>below</code>: a
128-bit product, no division bias worth a loop).</p>

<p><strong>Collection helpers</strong> (11.3, <code>collect.rs</code>). The lodash-like prelude
functions (<code>zip</code>, <code>find</code>, <code>uniq</code>, <code>group_by</code>, <code>partition</code>, <code>take</code>, …, the
deep paths <code>get_in</code>/<code>set_in</code>/<code>update_in</code>) and the dict and list methods
of 11.3 (<code>merge</code>, <code>pick</code>, <code>union</code>, <code>insert</code>, …) are natives listed at the
end of <code>NATIVES</code>. Sequences come through <code>builtins::sequence</code> (list, tuple,
str, or an <code>iter</code> hook; the resolver&#39;s <code>hooks_of</code> names them so E0404 does
not fire for a record with <code>iter</code>). Every predicate goes through one loop,
<code>scan</code>, which stops at the first answer that settles the result (<code>any</code>,
<code>all</code>, <code>find</code>, <code>take_while</code>). &quot;The same value&quot; (<code>uniq</code>, <code>union</code>,
<code>intersect</code>) is <code>Seen</code>: dict keys by hash (a <code>Dict</code> used as a set, no new
map type), anything else by <code>values_equal</code> against each value seen, and
values of different types are never the same. Results are new values;
<code>set_in</code> copies only the containers along the path (<code>Rc::make_mut</code>).
Size: these 39 natives cost ~56 KB of text; shared out-of-line helpers
(<code>scan</code>, <code>distinct</code>, <code>part</code>, <code>three</code> instead of <code>try_into().expect</code>, which
pulled in the <code>Debug</code> code of <code>Value</code> and <code>Proto</code>) took the first cut from
+125 KB to +76 KB.</p>

<p><strong>Standard modules with valo code</strong> (C4, X4). <code>std/json.vl</code> defines
<code>json::value</code>, the class <code>json</code> and its methods, and declares the natives
<code>json::parse</code>, <code>encode</code>, <code>minify</code>, <code>indent</code>, <code>escape</code>, <code>unescape</code>
(<code>vm/src/json.rs</code>: a <code>serde_json</code> <code>Visitor</code> builds values directly to
preserve key order; <code>json_ready</code> replaces records/classes having a <code>json</code>
method before encoding; <code>minify</code>/<code>indent</code> only rewrite whitespace between
tokens). <code>std/tree.vl</code> is pure valo: walks are <code>@tail</code>/<code>@acc</code> loops over
linked records, not recursion through <code>map</code> (which would hit
<code>MAX_REENTRY</code> on deep trees); results grow as accumulators moved by
<code>TAKE</code>. Std modules load like imported files (<code>&lt;std&gt;/NAME.vl</code>); the
debugger shows their frames but never stops in them.</p>

<h2 id="79-host">7.9 Host</h2>

<Code lang="rust"
  code={`
    pub trait Host {
        fn write_stdout(&mut self, s: &str) -> io::Result<()>;
        fn write_stderr(&mut self, s: &str) -> io::Result<()>;
        fn read_line(&mut self) -> io::Result<Option<String>>;           // None = EOF
        fn read_file(&mut self, path: &str) -> io::Result<String>;
        fn write_file(&mut self, path: &str, content: &str) -> io::Result<()>;
        // defaults: no variables, no terminal
        fn env(&self, name: &str) -> Option<String>;
        fn is_terminal(&self, stream: Stream) -> bool;
        fn size(&self) -> Option<(u16, u16)>;                            // columns, rows
        fn is_raw(&self) -> bool;
        fn enter_raw(&mut self) -> io::Result<()>;
        fn leave_raw(&mut self) -> io::Result<()>;
        fn read_key(&mut self) -> io::Result<Option<String>>;
        fn flush(&mut self) -> io::Result<()>;
        // 10.1: wait for a key (raw mode), a resize, a task's end, or time
        fn next_event(&mut self, timeout: Option<f64>) -> io::Result<Event>;
        fn notifier(&mut self) -> Option<Notifier>;                     // tasks report here
        // 11.1: the program and its environment (\`env\`)
        fn vars(&self) -> Vec<(String, String)>;                        // any order; env::vars sorts
        fn set_env(&mut self, name: &str, value: Option<&str>) -> io::Result<()>;
        fn main_file(&self) -> Option<String>;
        fn args(&self) -> Vec<String>;
        fn pid(&self) -> i64;
        fn cwd(&self) -> io::Result<String>;
        fn platform(&self) -> &'static str;
        // 11.2: every other file operation, one enum (\`vm/src/files.rs\`)
        fn fs(&mut self, op: FsOp<'_>) -> io::Result<FsOut>;
        // 11.4: HTTP servers and WebSockets, one enum (\`vm/src/net.rs\`)
        fn net(&mut self, op: NetOp<'_>) -> io::Result<NetOut>;
        // … time, commands, share (S37)
    }
  `}
/>

<p>New effects get a default that says <code>Unsupported</code>, so a host without them
(the debugger, a browser, WASI) makes the native return an <code>err</code>, not a
crash. <code>fs</code> is one method over <code>FsOp</code> (exists, stat, list, append, mkdir,
remove, rename, copy, chmod, touch, absolute, temp_dir, open, read_line,
write, close) instead of sixteen trait methods; <code>files::run</code> is the real
version that <code>StdHost</code> and <code>DapHost</code> share. Open files are numbers into a
<code>files::Handles</code> table (<code>Arc&lt;Mutex&lt;…&gt;&gt;</code>), which <code>share</code> hands to tasks, so a
<code>fs::file</code> record works in a task too; <code>std/fs.vl</code> wraps the numbers in the
record and its methods, like <code>task</code> and <code>proc</code>. <code>env::set</code> changes a list
of overrides in <code>StdHost</code> (not the process: <code>set_var</code> is <code>unsafe</code>), which
<code>env::get</code>/<code>vars</code> read and every command gets.</p>

<p><strong>Network</strong> (11.4, <code>net.rs</code>, cargo feature <code>net</code>, on by default). <code>net</code> is
one method over <code>NetOp</code> (listen, next, reply, upgrade, send, close a
socket, close a server); <code>net::run</code> is shared by <code>StdHost</code> and <code>DapHost</code>,
and every other host says &quot;no network&quot;. A server is a listener thread and
a thread per connection; they never touch the VM. A connection reads a
request (<code>httparse</code>; head ≤ 64 KiB, <code>Content-Length</code> body ≤ 8 MiB,
chunked → 411, <code>Expect: 100-continue</code> answered), puts it in the server&#39;s
inbox (a <code>Mutex&lt;VecDeque&gt;</code> + <code>Condvar</code>) with a channel for its answer, and
waits on that channel; the VM thread takes events with <code>Next</code> (blocking up
to a time limit) and answers with <code>Reply</code> or <code>Upgrade</code>. After <code>Upgrade</code>
the same channel carries what the program sends on the WebSocket: the
connection thread writes the <code>101</code> handshake (<code>Sec-WebSocket-Accept</code> by
<code>sha1_smol</code> + base64 here; <code>tungstenite</code>&#39;s handshake feature would pull in
the <code>http</code> crate), then reads frames with <code>tungstenite</code> (default features
off) with a 20 ms read limit, sending queued messages between reads.
Request and socket numbers are the same (a socket keeps its request&#39;s
number); servers live in a <code>net::Servers</code> table shared with tasks. Without
the feature, <code>net::run</code> says &quot;this build has no network&quot; and no network
crate is linked. <code>std/http.vl</code> wraps the numbers in the records <code>server</code>,
<code>request</code>, <code>socket</code>, <code>event</code>, <code>response</code>, and writes <code>serve</code>, <code>route</code>,
<code>reply</code> in valo.</p>

<p><em>As a source</em> (11.5): <code>http::incoming</code> marks a <code>listener</code> state with
<code>(&quot;net&quot;, server, convert)</code> (<code>state::listener_of</code>, like <code>tty::keys_of</code>), and
<code>state::run</code> opens it as <code>Source::Net</code>. <code>VmLoop::wait</code> looks at every open
server with <code>Next</code> and time limit 0 before ticks, keys and tasks; with one
server and nothing else to wait for it blocks in <code>Next</code> until the next
tick or the <code>while</code> deadline; with more, the wait goes in slices of 20 ms
(<code>NET_SLICE</code>). An event becomes a <code>Pulse</code> with <code>What::Net</code>; <code>input</code> calls
<code>convert</code> (valo: the <code>request</code>, <code>message</code> or <code>socket</code> record) and sets
that field and <code>count</code>. <code>Driver::input</code> returns a mask of the fields the
event changes, so a message is not a change of <code>request</code>; the loop clears
those flags of a new server&#39;s state in frame 0 (<code>Loop::not_changed</code>).
Closing the state (<code>close_group</code>, <code>VmLoop::close</code>) closes the server.
<code>NetOut::Ended</code> (from <code>net::Fake</code> only) ends the source.</p>

<p><em>Scripted</em> (<code>net::Fake</code>): the network of <code>ScriptHost</code> (<code>valo --events</code>) and of a <code>TestHost</code> whose <code>net</code> is set. <code>Script::parse</code> puts
<code>request</code>/<code>socket</code>/<code>message</code>/<code>close</code> lines into <code>Script::net</code>; <code>Fake</code>
hands them out on the virtual clock (<code>Script::next_net</code>), numbers requests
from 1 in order, checks replies like the engine (same messages), and
returns a line <code>[http] …</code> for each answer, which the host prints.</p>

<table>
<thead>
<tr>
<th>Implementation</th>
<th>Behaviour</th>
</tr>
</thead>
<tbody><tr>
<td><code>StdHost</code></td>
<td>process streams; servers (<code>net</code>); stdout buffered, flushed before any stderr write, before reading a line or key, on leaving raw mode, and by the CLI at exit; <code>Drop</code> restores the terminal</td>
</tr>
<tr>
<td><code>TestHost</code></td>
<td>in-memory stdout/stderr, scripted stdin lines and keys, variables, window size, in-memory file system; with <code>net</code> set, the script&#39;s network (<code>net::Fake</code>)</td>
</tr>
<tr>
<td><code>DapHost</code> (<code>tooling/dap/src/host.rs</code>)</td>
<td>output → DAP <code>output</code> events; stdin at EOF; no terminal; adapter&#39;s environment; <code>next_event</code> sees tasks and time, no keys</td>
</tr>
<tr>
<td><code>BrowserHost</code> (<code>tooling/web/src/lib.rs</code>, wasm32-unknown-unknown)</td>
<td>a <code>TestHost</code> inside for files, variables, arguments and stdin (seeded from and returned to JavaScript); output also to JS callbacks; <code>now</code> = <code>Date.now()</code>; <code>sleep</code>/<code>next_event</code> spin (no keys, no tasks); <code>platform</code> = <code>browser</code>; <code>js</code> via <code>Reflect</code>/<code>JSON</code>/<code>eval</code>. Its <code>MemLoader</code> reads imports from the <code>files</code> option, and libraries from <code>libs/</code> there or built in (<code>term</code>, <code>layout</code>, <code>prompt</code> by <code>include_str!</code>)</td>
</tr>
<tr>
<td><code>ScriptHost</code> (<code>valo --events FILE</code>)</td>
<td><code>StdHost</code> output with <code>TestHost</code> keys, size, virtual clock and scripted network: golden tests of programs that wait</td>
</tr>
</tbody></table>

<p><strong>JavaScript</strong> (11.6). <code>Host::js(JsOp) -&gt; io::Result&lt;String&gt;</code>: <code>Get</code>,
<code>Set</code>, <code>Call</code> (the function&#39;s object is <code>this</code>) and <code>Eval</code>, with values as
JSON text both ways (<code>json::encode</code> / <code>json::parse</code> on the VM side,
<code>JSON.parse</code> / <code>JSON.stringify</code> on the JavaScript side; <code>undefined</code> and what
has no JSON form become <code>null</code>). Only <code>BrowserHost</code> has it; elsewhere it is
<code>Unsupported</code> and <code>js::available()</code> (which tries <code>Eval(&quot;0&quot;)</code>) is false. The
std module <code>dom</code> is valo code that builds JavaScript for <code>js::eval</code>, with
selectors and values quoted by <code>json::encode</code>.</p>

<p><strong>Events</strong> (10.1, <code>event.rs</code>). <code>next_event(timeout)</code> returns <code>Key</code>,
<code>Resize</code>, <code>TaskDone(id)</code>, <code>Timeout</code>, <code>InputEnd</code> (raw mode, input ended) or
<code>End</code> (no limit and nothing can happen). <code>StdHost</code> polls stdin (in raw mode)
and a wake pipe that the task runtime writes when a task ends
(<code>Notifier</code>), in slices of 0.1 s so that it notices a new window size
(no SIGWINCH handler). <code>TestHost</code> plays a <code>Script</code> of timed events on a
<strong>virtual clock</strong>: waits, <code>time::sleep</code> and <code>time::now</code> move or read the
clock, so goldens with <code>&lt;name&gt;.events</code> are fast and exact; a running task
stops the clock until it ends (tasks take no virtual time).</p>

<p><strong>Terminal</strong> (S35, <code>tty.rs</code>). Raw mode via <code>tcsetattr</code> (<code>rustix</code>):
<code>enter_raw</code> saves the settings, <code>leave_raw</code> restores them; the native
<code>tty::raw(f)</code> brackets <code>f</code> even if it fails. <code>OPOST</code> stays on, so <code>\n</code>
still becomes <code>\r\n</code>. <code>decode</code> (pure) maps byte sequences to key names
(<code>ESC [ A</code> → <code>up</code>); after a lone <code>ESC</code> the reader waits 0.1 s
(<code>VMIN=0</code>, <code>VTIME=1</code>) to distinguish the Esc key. <code>Input</code> is the single
reader of stdin shared by <code>read_line</code> and <code>read_key</code>, reading keys byte by
byte so unread input stays for the next program. <code>width</code> counts display
columns (<code>unicode-width</code>) excluding escape sequences. Non-Unix: no raw
mode yet.</p>

<p>Host failures (closed stdout, <code>read_key</code> outside raw mode) are R0501. The
single effect interface is the basis for planned hosts that trace,
simulate (<code>--dry-run</code>), record (<code>--record</code>) or replay (<code>--replay</code>)
effects (§13.6).</p>

<h2 id="710-loops">7.10 Loops</h2>

<p><code>with</code> loops over states (S38, phase 10) run in <code>vm/src/state_loop.rs</code> (the
scheduling) and <code>vm/src/state.rs</code> (the natives and the VM&#39;s driver). They have
their own chapter: <DocLink to="runtime/state-loops">§15 State loops</DocLink>.</p>

<h2 id="711-change-points">7.11 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>execute a new opcode</td>
<td><code>Vm::execute</code></td>
</tr>
<tr>
<td>int/float arithmetic</td>
<td><code>int_arith</code>, <code>float_arith</code>; dispatch <code>arith</code></td>
</tr>
<tr>
<td><code>==</code>, <code>&lt;</code></td>
<td><code>values_equal</code>, <code>less</code></td>
</tr>
<tr>
<td>calls</td>
<td><code>Vm::call</code>, <code>Vm::tail_call</code>, <code>LOOP</code> arm, <code>Vm::do_return</code>, <code>Frame</code></td>
</tr>
<tr>
<td>what an annotation accepts</td>
<td><code>find_mismatch</code>, <code>chunk::Type</code>; function types: <code>signature.rs</code></td>
</tr>
<tr>
<td>new built-in</td>
<td>function + entry appended to <code>NATIVES</code> (<code>builtins.rs</code>); declare type/docs in <code>compiler/src/std/</code></td>
</tr>
<tr>
<td>limits</td>
<td><code>MAX_FRAMES</code>, <code>MAX_STACK</code>, <code>MAX_REENTRY</code>, <code>VM_STACK_BYTES</code></td>
</tr>
<tr>
<td>new effect</td>
<td><code>Host</code> method + <code>StdHost</code>, <code>TestHost</code>, <code>DapHost</code></td>
</tr>
<tr>
<td>keys, raw mode, text width</td>
<td><code>tty.rs</code></td>
</tr>
<tr>
<td>loops over states (S38)</td>
<td><DocLink to="runtime/state-loops#155-change-points">§15.5</DocLink></td>
</tr>
<tr>
<td>number formatting</td>
<td><code>impl Display for Value</code></td>
</tr>
</tbody></table>
