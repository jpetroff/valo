<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Errors and diagnostics",
    nav: "8 · Errors and diagnostics",
    order: 7,
    description:
      "Error flow, the full E/R code catalogue, rendering, stack traces, errors as values with origin and ? trail, exit codes",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>compiler/src/diagnostic.rs</code>, <code>vm/src/error.rs</code></p>

<p><strong>Abstract.</strong> Compile-time errors are <code>Diagnostic</code> values collected by
every stage without stopping; the pipeline halts after the first stage
that produced any. Runtime failures are <code>RuntimeError</code>s raised at the
failing instruction and enriched with a stack trace during unwinding.
Recoverable failures are not errors at all but <code>err</code> values carrying
their own origin and propagation history. Both kinds of errors share one
rendered format with a stable code.</p>

<p>Files: <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/diagnostic.rs" target="_blank" rel="noreferrer"><code>compiler/src/diagnostic.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/error.rs" target="_blank" rel="noreferrer"><code>vm/src/error.rs</code></a>.</p>

<h2 id="81-error-flow">8.1 Error flow</h2>

<Diagram
  code={`
    flowchart TD
        subgraph compile["compile time"]
            L[lexer] --> P[parser] --> M[modules] --> R[resolver] --> C[codegen]
        end
        L & P & M & R & C -->|"Vec#lt;Diagnostic#gt;<br/>(stage stops pipeline)"| RD["render()"]
        RD --> E2["stderr, exit 2"]
        C --> VM["Vm::execute"]
        VM -->|"Err(RuntimeError)<br/>at pc−1"| H{"debug hook?"}
        H -->|"on_error (frames intact)"| U
        H -->|no| U["Vm::unwind: trace"]
        U --> RR["render_runtime()"] --> E1["stderr, exit 1"]
        VM -->|"err value"| T["TRY: propagate,<br/>append Site"]
        T -->|"reaches top level"| R601["R0601 with trail"] --> U
  `}
/>

<h2 id="82-error-codes">8.2 Error codes</h2>

<p>Codes are stable once used by a golden test. Catalogues: <code>E_CODES</code>
(<code>diagnostic.rs</code>; retired: <code>E_RETIRED = [&quot;E0202&quot;]</code>) and <code>ErrorKind::ALL</code>
(<code>error.rs</code>); the design catalogue is <code>.memory/plan-stage-1.md</code> §5.
<code>compiler/tests/codes.rs</code> requires a golden test per live code (§10.6).
Find a producer with <code>grep -rn &#39;&quot;E0101&quot;&#39; compiler/src</code>.</p>

<table>
<thead>
<tr>
<th>Range</th>
<th>Stage</th>
<th>Codes</th>
</tr>
</thead>
<tbody><tr>
<td>E00xx</td>
<td>lexer</td>
<td>E0001 unexpected character · E0002 int literal out of range · E0003 inconsistent dedent · E0004 unterminated string · E0005 invalid escape · E0006 tabs and spaces mixed · E0007 unterminated interpolation · E0008 empty interpolation · E0009 syntax not supported yet · E0010 malformed number · E0011 invalid regex · E0012 malformed format spec · E0013 unterminated command · E0014 shell syntax in a command · E0015 malformed command</td>
</tr>
<tr>
<td>E01xx</td>
<td>parser</td>
<td>E0101 unexpected token · E0102 <code>if</code> without <code>else</code> · E0103 unclosed delimiter · E0104 block ends with <code>let</code>/<code>fn</code> · E0105 nested too deeply</td>
</tr>
<tr>
<td>E02xx</td>
<td>resolver</td>
<td>E0201 undefined name (did-you-mean) · E0202 <em>retired</em> · E0203 top-level name used before its definition · E0204 local mutual recursion · E0205 wrong arity to a known fn · E0206 <code>_</code> as a value · E0207 defined twice · E0208 <code>?</code> directly inside a comprehension</td>
</tr>
<tr>
<td>E03xx</td>
<td>codegen</td>
<td>E0301 limit exceeded (registers, constants, jumps, elements, captures)</td>
</tr>
<tr>
<td>E04xx</td>
<td>types</td>
<td>E0401 literal does not match its annotation · E0402 unknown type name · E0403 malformed type (e.g. wrong number of type arguments) · E0404 value of a type that can never match its annotation (argument, <code>let</code>, result, default) · E0410 missing parameter/return annotation</td>
</tr>
<tr>
<td>E042x</td>
<td>arguments</td>
<td>E0421 defaulted parameter passed by position · E0422 keyword arguments to a callee unknown at compile time · E0423 required after defaulted parameter · E0424 unknown keyword (did-you-mean) · E0425 duplicate keyword</td>
</tr>
<tr>
<td>E05xx</td>
<td>modules</td>
<td>E0501 module not found · E0502 import cycle · E0503 name not found in module/type, or private · E0504 import collision · E0505 module used as a value · E0506 statement in an imported file · E0507 unknown module or type before <code>::</code></td>
</tr>
<tr>
<td>E06xx</td>
<td>overloads, match</td>
<td>E0601 members differ in parameters · E0602 ambiguous/duplicate members · E0603 <code>overload</code> without first member or not top level · E0604 unreachable arm · E0605 wrong number of patterns · E0606 malformed text pattern</td>
</tr>
<tr>
<td>E07xx</td>
<td>types, methods</td>
<td>E0701 type contains itself without end · E0702 <code>self</code> declared or outside a method · E0703 unknown method/field of a known type · E0704 wrong constructor arguments / constructor as value · E0705 method named like a special method but not fitting it</td>
</tr>
<tr>
<td>E08xx</td>
<td>recursion</td>
<td>E0801 own call in <code>@tail</code> fn not in tail position · E0802 non-tail own call not naming every accumulator · E0803 unknown/repeated/misplaced decorator · E0804 malformed <code>@acc</code></td>
</tr>
<tr>
<td>E09xx</td>
<td>state (S38)</td>
<td>E0901 malformed/misplaced <code>@state</code> · E0902 <code>.previous</code> with <code>keep=0</code> · E0903 wrong <code>set</code>/<code>immediate_set</code> · E0904 dropped new state · E0905 <code>state&lt;X&gt;</code> of a type without <code>@state</code> · E0906 <code>with</code> of a non-state · E0907 <code>defer</code> outside a loop · E0908 malformed <code>defer</code> · E0909 misplaced <code>on</code> · E0910 <code>defer</code> directly in a loop body · E0911 <code>on</code> of a non-field</td>
</tr>
<tr>
<td>R01xx</td>
<td>arithmetic</td>
<td>R0101 integer overflow · R0102 division/modulo by zero · R0103 float → int out of range · R0104 negative exponent · R0105 repetition too large</td>
</tr>
<tr>
<td>R02xx</td>
<td>types</td>
<td>R0201 operand type mismatch · R0202 not callable · R0203 condition not a bool · R0204 value does not match annotation · R0205 values not ordered / functions compared · R0206 wrong argument type to a built-in, or invalid dict key · R0207 wrong number of arguments (unknown callee) · R0208 <code>?</code> on a non-result (incl. <code>none</code>) · R0209 no overload accepts the arguments (lists candidates) · R0210 no <code>match</code> arm / fn clause fits · R0211 no such method</td>
</tr>
<tr>
<td>R03xx</td>
<td>resources</td>
<td>R0301 stack overflow (&gt;200 000 frames, &gt;2²⁰ slots, or &gt;200 nested callbacks) · R0302 global read before set</td>
</tr>
<tr>
<td>R04xx</td>
<td>data</td>
<td>R0401 index out of range / missing key / missing field (did-you-mean) · R0402 <code>unwrap</code> of <code>none</code> · R0403 <code>unwrap</code> of <code>err</code></td>
</tr>
<tr>
<td>R05xx</td>
<td>host</td>
<td>R0501 output/input failed, key read outside raw mode, input read in a task, a task or command that cannot start</td>
</tr>
<tr>
<td>R06xx</td>
<td>results</td>
<td>R0601 unhandled <code>err</code> at top level</td>
</tr>
<tr>
<td>R07xx</td>
<td>assertions</td>
<td>R0701 assertion failed</td>
</tr>
<tr>
<td>R08xx</td>
<td>interruption</td>
<td>R0801 stopped from outside (debugger Stop, §13.5)</td>
</tr>
<tr>
<td>R09xx</td>
<td>internal</td>
<td>R0901 bad bytecode / internal error</td>
</tr>
<tr>
<td>R10xx</td>
<td>state</td>
<td>R1001 <code>commit</code> rejected a new value · R1002 a loop changed for more than 100 frames with no outside cause · R1003 <code>set</code>/<code>defer</code> in <code>commit</code>, open state used after its loop</td>
</tr>
</tbody></table>

<h2 id="83-compile-time-diagnostics">8.3 Compile-time diagnostics</h2>

<Code lang="rust"
  code={`
    pub struct Diagnostic {
        pub code: &'static str,             // "E0101"
        pub message: String,                // one line
        pub primary: Span,
        pub label: String,                  // under the primary underline; "" → "here"
        pub secondary: Vec<(Span, String)>,
        pub help: Vec<String>,              // "help: …" lines
    }
    // Diagnostic::new(code, msg, span).label(..).with(span2, "to close this \`(\`").help(..)
  `}
/>

<p><strong>Collection policy.</strong> No stage stops at its first error: the lexer and
codegen push and continue, the parser recovers per line (§4.6), the
resolver reports all names. <code>compile_program</code> runs stage by stage over all
files and stops after the first stage with errors, since later stages
would report consequences.</p>

<p><strong>Rendering</strong> — <code>render(sm, diags, color)</code>:</p>

<Code lang="text"
  code={`
    error[E0101]: expected an expression, found end of line
       ╭─[ parse_error.vl:2:4 ]
       │
     2 │ 3 *
       │    ┬
       │    ╰── expected an expression here
    ───╯
  `}
/>

<table>
<thead>
<tr>
<th>Aspect</th>
<th>Implementation</th>
</tr>
</thead>
<tbody><tr>
<td>header <code>error[CODE]: message</code></td>
<td>written by valo; <code>snippet</code> drops ariadne&#39;s own <code>Error:</code> header line (a unit test detects an ariadne change)</td>
</tr>
<tr>
<td>source box</td>
<td><code>ariadne</code> with <code>IndexType::Byte</code> (spans are byte offsets)</td>
</tr>
<tr>
<td>span safety</td>
<td><code>clamp</code> into the text so EOF spans never panic ariadne</td>
</tr>
<tr>
<td>colour</td>
<td><code>ColorChoice</code> (`--color auto</td>
</tr>
<tr>
<td>volume</td>
<td>at most <code>MAX_SHOWN = 20</code>; then <code>error: N more errors not shown</code></td>
</tr>
</tbody></table>

<h2 id="84-runtime-errors">8.4 Runtime errors</h2>

<Code lang="rust"
  code={`
    pub enum ErrorKind { IntOverflow, DivisionByZero, FloatToInt, NegativeExponent, TooLarge,
        TypeMismatch, NotCallable, ConditionNotBool, AnnotationMismatch, NotComparable,
        NativeArgType, WrongArgCount, NotResult, NoOverload, NoArm, NoMethod,
        IndexOutOfRange, UnwrapNone, UnwrapErr, UnhandledErr, StackOverflow, GlobalUninit,
        AssertionFailed, Interrupted, HostIo, Internal }      // .code() "R0101"…, .label(), ALL

    pub struct RuntimeError {
        pub kind: ErrorKind,
        pub message: String,               // "division by zero: 7 // 0"
        pub notes: Vec<String>,            // "left: 4", "right: 5", "help: …"
        pub trace: Vec<TraceEntry>,        // innermost first
        pub trail: Option<Box<ErrTrail>>,  // R0601: context chain, origin, \`?\` sites
        pub access: Option<Box<Access>>,   // R0401: index/key and length
        pub label: Option<&'static str>,   // overrides ErrorKind::label
    }
    pub struct TraceEntry { pub fn_name: Rc<str>, pub span: SrcSpan, pub tail_calls: u32, pub native: bool }
  `}
/>

<p>All wording lives in named constructors in <code>error.rs</code>
(<code>RuntimeError::division_by_zero</code>, <code>operand_types</code>, …); the VM only says
what failed. Messages include operand values (<code>Value::describe</code>: <code>type (value)</code>, previews cut at 40 characters), since values are what the
source does not show.</p>

<p><code>Vm::unwind</code> builds the trace: per frame (newest first) the span at
<code>pc − 1</code> (for callers: the pending call) and <code>tail_calls</code>, with
<code>&lt;native NAME&gt;</code> entries interleaved from <code>native_marks</code>; then clears the
frames. <code>render_runtime(sm, err, color)</code> prints the header, a source box
for the innermost instruction (label <code>ErrorKind::label</code>), notes, and the
trace:</p>

<Code lang="text"
  code={`
    error[R0102]: division by zero: 10 // 0
       ╭─[ trace3.vl:1:27 ] …
    stack trace (most recent call first):
      0: inner  at trace3.vl:1:27
      1: middle at trace3.vl:2:28
      2: outer  at trace3.vl:4:13
      3: <main> at trace3.vl:7:7
  `}
/>

<table>
<thead>
<tr>
<th>Feature</th>
<th>Rule</th>
</tr>
</thead>
<tbody><tr>
<td>tail calls</td>
<td>a frame that replaced others prints <code>(... N tail calls elided ...)</code></td>
</tr>
<tr>
<td>long traces</td>
<td>&gt; 15 entries: innermost <code>TRACE_HEAD = 10</code>, <code>... N frames omitted ...</code>, outermost <code>TRACE_TAIL = 5</code> (VM keeps all)</td>
</tr>
<tr>
<td>callbacks</td>
<td><code>&lt;native map&gt;</code> line without position between callback and caller</td>
</tr>
<tr>
<td><code>assert</code></td>
<td>message quotes the asserted source text (sliced via the <code>ASSERT</code> span); <code>ASSERT A 1</code> adds <code>left:</code>/<code>right:</code> notes</td>
</tr>
<tr>
<td><code>INDEX</code> errors</td>
<td>the access path is the source text of the failing <code>INDEX</code> minus its last <code>[…]</code> plus the actual index: <code>rows[r][3]: index out of range (len 2)</code></td>
</tr>
</tbody></table>

<h2 id="85-errors-as-values">8.5 Errors as values</h2>

<p>Library failures return <code>err(…)</code>; <code>?</code> propagates. <code>ErrVal</code> records the
origin <code>Site</code> (fn, span: the <code>err(…)</code> call or failing built-in), every <code>?</code>
site that passed it on, and <code>context(r, msg)</code> messages. Only an <code>err</code>
reaching top level — through <code>?</code> in top-level code or as the value of a
top-level expression line (lenient <code>TRY</code>, Q23) — stops the program:</p>

<Code lang="text"
  code={`
    error[R0601]: unhandled err: 'bad port'
       ╭─[ context_chain.vl:9:1 ] …
      context (outermost first):
        loading config
        parsing port
      origin: inner at context_chain.vl:1:29
      propagated by \`?\` in:
        middle at context_chain.vl:3:13
        outer at context_chain.vl:6:13
        <main> at context_chain.vl:9:1
    stack trace (most recent call first):
      0: <main> at context_chain.vl:9:1
  `}
/>

<p>This is Zig&#39;s error-return trace (Q21): the stack trace shows only
<code>&lt;main&gt;</code> because the producing frames have returned, but the value
carries its path. <code>?</code> on a non-result is R0208; <code>unwrap</code> of <code>none</code>/<code>err</code>
is R0402/R0403.</p>

<h2 id="86-exit-codes">8.6 Exit codes</h2>

<table>
<thead>
<tr>
<th align="right">Code</th>
<th>Meaning</th>
<th>Source (<code>compiler/src/main.rs</code>)</th>
</tr>
</thead>
<tbody><tr>
<td align="right">0</td>
<td>success (also <code>--help</code>, <code>--version</code>)</td>
<td></td>
</tr>
<tr>
<td align="right">1</td>
<td>runtime error; <code>valo fmt --check</code>: file would change</td>
<td><code>EXIT_RUNTIME</code>, <code>EXIT_UNFORMATTED</code></td>
</tr>
<tr>
<td align="right">2</td>
<td>compile error</td>
<td><code>EXIT_COMPILE</code> (<code>report</code>)</td>
</tr>
<tr>
<td align="right">64</td>
<td>usage error, unreadable main file, <code>valo build</code> (unimplemented)</td>
<td><code>EXIT_USAGE</code> (BSD <code>EX_USAGE</code>)</td>
</tr>
<tr>
<td align="right">70</td>
<td>formatter internal error</td>
<td><code>EXIT_INTERNAL</code> (<code>EX_SOFTWARE</code>)</td>
</tr>
</tbody></table>

<p>Distinct codes let cron/systemd/shell distinguish &quot;script is wrong&quot; (2)
from &quot;script failed while running&quot; (1).</p>

<h2 id="87-change-points">8.7 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>new compile error</td>
<td><code>Diagnostic::new(&quot;E0xxx&quot;, …)</code> in the stage; entry in <code>E_CODES</code>; <code>.memory/plan-stage-1.md</code> §5; golden test</td>
</tr>
<tr>
<td>new runtime error</td>
<td><code>ErrorKind</code> variant + <code>code</code>, <code>label</code>, <code>ALL</code>; constructor in <code>error.rs</code>; golden test</td>
</tr>
<tr>
<td>reword</td>
<td>runtime: its constructor in <code>error.rs</code>; compile: grep the code</td>
</tr>
<tr>
<td>layout</td>
<td><code>render</code> (compile), <code>render_runtime</code> (runtime, <code>TRACE_HEAD</code>/<code>TRACE_TAIL</code>)</td>
</tr>
</tbody></table>
