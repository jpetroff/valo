<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Name resolution and code generation",
    nav: "6 · Name resolution and code generation",
    order: 5,
    description:
      "Resolver side tables; stack register allocation; jumps with backpatching; calls, keywords, tail calls, own-call loops; closures by copy; type checks; overload dispatchers; match",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>resolve.rs</code>, <code>codegen.rs</code>, <code>types.rs</code>, <code>overload.rs</code>, <code>pattern.rs</code></p>

<p><strong>Abstract.</strong> Code is generated directly from the desugared AST in one
pass per function (no IR, D1), after a resolver pass that binds every name
to a global slot, a register-resident local, a capture or the running
closure, and records call plans, tail positions, known types and capture
lists in side tables. Registers are allocated as a stack, exploiting the
nested lifetimes of expression temporaries; control flow uses
<code>TEST</code>/<code>JMP</code> pairs with backpatching. Annotations are lowered to runtime
checks; overloads and <code>match</code> compile to type tests.</p>

<p>Files (all <code>compiler/src/</code>): <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/resolve.rs" target="_blank" rel="noreferrer"><code>resolve.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/codegen.rs" target="_blank" rel="noreferrer"><code>codegen.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/types.rs" target="_blank" rel="noreferrer"><code>types.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/overload.rs" target="_blank" rel="noreferrer"><code>overload.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/pattern.rs" target="_blank" rel="noreferrer"><code>pattern.rs</code></a>.</p>

<Code lang="rust"
  code={`
    pub fn resolve(modules: &[Module]) -> Result<Resolved, Vec<Diagnostic>>;
    pub fn resolve_all(modules: &[Module]) -> (Resolved, Vec<Diagnostic>);   // partial result + errors (LSP)
    pub fn compile(modules: &[Module], resolved: &Resolved, sm: &SourceMap, opts: Options)
        -> Result<Program, Vec<Diagnostic>>;
  `}
/>

<h2 id="61-register-allocation">6.1 Register allocation</h2>

<p>Within an expression, temporaries have nested lifetimes, so registers are
a stack: <code>free_reg</code> is the first free register, <code>alloc</code> returns and bumps
it, <code>free_to(r)</code> resets it. The central function compiles <em>into a
caller-chosen destination</em>:</p>

<Code lang="rust"
  code={`
    fn expr(&mut self, e: &Expr, dst: u8)            // FuncState::expr → expr_at(e, dst, tail = false)
  `}
/>

<table>
<thead>
<tr>
<th>Expression</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td>small int</td>
<td><code>LOADI dst n</code></td>
</tr>
<tr>
<td>other int, float</td>
<td><code>LOADK dst k</code></td>
</tr>
<tr>
<td><code>-lit</code></td>
<td>folded: <code>LOADI dst -n</code> / <code>LOADK</code></td>
</tr>
<tr>
<td><code>-e</code></td>
<td><code>e → dst; NEG dst dst</code></td>
</tr>
<tr>
<td><code>a op b</code></td>
<td><code>a → dst; t = alloc(); b → t; OP dst dst t; free_to(t)</code></td>
</tr>
</tbody></table>

<p>The left operand reuses <code>dst</code>; the right gets one fresh temporary. The
register need is 1 + the depth of the deepest chain of nested right
operands. Sethi–Ullman reordering would need fewer registers but is not
applied: evaluation order is strictly left to right, matching source
order of effects. Worked example (<code>three_op_expression</code> snapshot),
<code>(1 + 70000) * -3 - 2 ** 2</code>:</p>

<Code lang="text"
  code={`
    LOADI 0 1; LOADK 1 0 (70000); ADD 0 0 1; LOADI 1 -3; MUL 0 0 1;
    LOADI 1 2; LOADI 2 2; POW 1 1 2; SUB 0 0 1                    regs = 3
  `}
/>

<p>Limits: more than 255 registers (<code>MAX_REGS</code>), 65536 constants, or a jump
beyond ±2²³ is E0301. <code>alloc</code> keeps returning a dummy register after the
error so that all errors are reported in one run; counters are <code>u16</code> so
that 255 is detectable without overflow.</p>

<h2 id="62-resolver">6.2 Resolver</h2>

<p>The resolver walks all modules in dependency order with a stack of
function scopes (<code>FnScope</code>), each a stack of block scopes, and produces
<code>Resolved</code>:</p>

<table>
<thead>
<tr>
<th>Table</th>
<th>Content</th>
</tr>
</thead>
<tbody><tr>
<td><code>names: NodeId → Res</code></td>
<td><code>Local(BindingId)</code>, <code>Global(GlobalId)</code>, <code>Upvalue &#123; index &#125;</code>, <code>SelfRef(BindingId)</code></td>
</tr>
<tr>
<td><code>lets: NodeId → Option&lt;Res&gt;</code></td>
<td>slot defined by each <code>let</code></td>
</tr>
<tr>
<td><code>globals</code>, <code>locals</code>, <code>uses</code></td>
<td>definitions and every name use with span (LSP, <code>--dump resolved</code>)</td>
</tr>
<tr>
<td><code>calls: NodeId → CallPlan</code></td>
<td><code>slots: Vec&lt;Slot&gt;</code> (<code>Arg(i)</code>, <code>Missing</code>, <code>Spread</code>, <code>Keep</code>), <code>spread</code>, <code>accs</code></td>
</tr>
<tr>
<td><code>captures: NodeId → FnCaptures</code></td>
<td>what each lambda/local fn captures</td>
</tr>
<tr>
<td><code>sigs</code>, <code>known</code></td>
<td>signatures of known functions by <code>SigKey</code></td>
</tr>
<tr>
<td><code>families</code></td>
<td>overload families</td>
</tr>
<tr>
<td><code>types</code>, <code>type_defs</code>, <code>type_names: Span → TypeId</code></td>
<td>user types; a type name is resolved by <em>position</em> (same name may differ between files)</td>
</tr>
<tr>
<td><code>methods</code>, <code>own_calls</code>, <code>lambda_types</code>, <code>inherited</code>, <code>hooks: Span → GlobalId</code></td>
<td>method slots, own calls (A2), lambda types from context (S32), special-method calls (S36)</td>
</tr>
<tr>
<td><code>scopes</code></td>
<td>per-module scopes for lookup by spelling (LSP)</td>
</tr>
</tbody></table>

<p>Rules:</p>

<ul>
<li>Top-level <code>let</code>/<code>fn</code>/<code>def</code> → global slots (D4); globals of all modules
share one table, qualified for display as <code>json::new</code>
(<code>Module::qualified</code>). Slots <code>0..N</code> are the natives (<code>GlobalKind::Native</code>),
never written. Inside blocks, <code>let</code> → local.</li>
<li>Shadowing (S5): the initialiser of <code>let x = x + 1</code> is resolved before the
new binding is pushed; lookup is innermost scope first, newest binding
first.</li>
<li>A name found in an enclosing function becomes a capture of <em>every</em>
function in between (Lua&#39;s <code>singlevar</code>), and the use becomes
<code>Res::Upvalue</code>.</li>
<li>Known types (<code>Resolver::infer</code>): a forward-only, sound
under-approximation of each expression&#39;s type from annotations, fields,
declared results and operator semantics (&quot;unknown&quot; is always valid).
Used to choose static method calls, report E0703/E0404 (arguments,
annotated <code>let</code>s, declared results, defaults), and record
special-method calls (<code>hooks</code>). One flow is inward: <code>Resolver::expect</code>
passes the type required by the context to lambdas
(<code>Resolved::lambda_types</code>, S32).</li>
<li>Tail positions are tracked (<code>Pos</code>) so E0801/E0802 can say why a call is
not a tail call; codegen recomputes tail positions (<code>expr_at</code>) and
asserts agreement.</li>
</ul>

<p>Resolver errors: E0201 undefined name (did-you-mean by edit distance over
visible names), E0203 top-level name used above its definition, E0204
local mutual recursion, E0205 wrong arity to a known fn, E0206 <code>_</code> as a
value, E0207 defined twice, E0208 <code>?</code> in a comprehension, E0402/E0403
types, E0404, E0421–E0425 keyword arguments, E05xx modules, E06xx
overloads/match, E0701–E0705 types and methods, E0801–E0802 recursion
(§8.2).</p>

<h2 id="63-funcstate">6.3 FuncState</h2>

<p>One <code>FuncState</code> per function being compiled (Lua&#39;s <code>FuncState</code>):</p>

<Code lang="rust"
  code={`
    struct FuncState<'r> {
        resolved: &'r Resolved, sm: &'r SourceMap,
        locals: HashMap<BindingId, u8>,      // binding → register
        proto: Proto,                        // being filled (§5.3)
        free_reg: u16, max_reg: u16,         // stack allocator; max → proto.num_regs
        consts: HashMap<ConstKey, u16>,      // constant dedup
        slot_checks: Vec<Option<u16>>, body_start: usize,
        last_reads: HashSet<NodeId>,         // reads eligible for TAKE (§6.7)
        diags: Vec<Diagnostic>,
    }
  `}
/>

<table>
<thead>
<tr>
<th>Method</th>
<th>Role</th>
</tr>
</thead>
<tbody><tr>
<td><code>emit(instr, span)</code></td>
<td>the only way to append code; appends to <code>code</code> and <code>spans</code> together (invariant: equal lengths)</td>
</tr>
<tr>
<td><code>alloc</code>, <code>free_to</code></td>
<td>register stack</td>
</tr>
<tr>
<td><code>constant(k, span)</code></td>
<td>deduplicated pool index</td>
</tr>
<tr>
<td><code>load_int</code>, <code>load_float</code>, <code>load_str</code></td>
<td>immediates vs. pool</td>
</tr>
<tr>
<td><code>expr_at(e, dst, tail)</code></td>
<td>the recursive compiler</td>
</tr>
<tr>
<td><code>emit_jmp</code>, <code>patch_here</code></td>
<td>backpatching</td>
</tr>
<tr>
<td><code>declare_local</code>, <code>close_locals</code></td>
<td><code>Proto::locals</code> debug ranges</td>
</tr>
<tr>
<td><code>finish(self)</code></td>
<td>sets <code>num_regs</code>, returns <code>Proto</code> or diagnostics</td>
</tr>
</tbody></table>

<h2 id="64-program-and-module-compilation">6.4 Program and module compilation</h2>

<p><code>compile</code> calls <code>compile_module</code> per module in dependency order (main
last). For each:</p>

<ol>
<li>Create <code>&lt;main&gt;</code> (main file) or <code>&lt;module NAME&gt;</code> (<code>FuncState</code>).</li>
<li><strong>Hoisting:</strong> for every top-level fn, <code>CLOSURE r k; SETGLOBAL r g</code>
before any other line, so fns may be called above their definition and
be mutually recursive.</li>
<li>Each top-level expression: compile into <code>R0</code>, <code>ECHO</code> if <code>--echo</code>, then
lenient <code>TRY R0 R0 1</code> (an unobserved <code>err</code> must not vanish, Q23).
Each top-level <code>let</code>: compile into a temporary, <code>CHECKTYPE</code> if
annotated, <code>SETGLOBAL</code>.</li>
<li><code>LOADUNIT r; RETURN r</code>, positioned on the line after the last (the
debugger skips it, §13.5).</li>
</ol>

<p>The <code>Program</code> collects the module protos as <code>inits</code>, the main proto, the
global table, types, native signatures and the file table.</p>

<h2 id="65-blocks-and-locals">6.5 Blocks and locals</h2>

<p><code>FuncState::block(items, dst)</code> records <code>free_reg</code>, gives each <code>let</code> the
next register (initialiser compiled directly into it), compiles
intermediate expression lines into a temporary and the last line into
<code>dst</code>, then frees back to the mark. Sequential blocks reuse registers
(<code>block_registers_are_reused</code>). Because bindings are immutable, a local&#39;s
register is written exactly once; a use is <code>MOVE dst r</code> or nothing if
<code>r == dst</code>.</p>

<p>Debug ranges: a <code>let</code> is live from the instruction after its initialiser
to the end of its block; a parameter for the whole function.</p>

<h2 id="66-control-flow">6.6 Control flow</h2>

<p>Conditional branch = <code>TEST r B; JMP off</code>. Forward targets are unknown at
emission: <code>emit_jmp</code> writes a placeholder and returns its pc;
<code>patch_here(pc)</code> fills in the offset.</p>

<Code lang="text"
  code={`
    if c then a else b          a and b                    a < b <= c
      c → dst                     a → dst                    a → dst; b → t1
      TEST dst 0                  TEST dst 0                 LT dst dst t1
      JMP else                    JMP end                    TEST dst 0
      a → dst                     b → dst                    JMP end
      JMP end                     [TEST dst 0; JMP +0]       c → t2
    else: b → dst               end:                         LE dst t1 t2
    end:                                                   end:
  `}
/>

<ul>
<li>The condition is computed into <code>dst</code>; both branches overwrite it.</li>
<li><code>or</code> is <code>and</code> with <code>TEST dst 1</code>.</li>
<li><code>and</code>/<code>or</code> operands must be bools. The right operand is checked with
<code>TEST dst 0; JMP +0</code> unless it is bool by construction (comparison,
<code>not</code>, bool literal, nested <code>and</code>/<code>or</code>).</li>
<li>Chains evaluate each operand once, left to right, short-circuiting
(<code>5 &lt; 1 &lt; 1 // 0</code> is <code>false</code>).</li>
<li><code>a &gt; b</code> ≡ <code>LT dst b a</code>; <code>a &gt;= b</code> ≡ <code>LE dst b a</code>.</li>
<li><code>assert e</code>: <code>e → t; ASSERT t 0</code>; if <code>e</code> is a single comparison, both
sides go to <code>t+1</code>, <code>t+2</code> and the instruction is <code>ASSERT t 1</code> so the
failure prints them.</li>
</ul>

<h2 id="67-functions-and-calls">6.7 Functions and calls</h2>

<p><strong>Functions.</strong> <code>compile_function</code> builds a child <code>Proto</code>: parameters in
<code>R0…R(arity−1)</code>, accumulators after them, then a prologue (defaults,
checks), the body into the next register, <code>RETURN</code>.</p>

<Diagram
  code={`
    flowchart LR
        A["JMPIFSET p skip<br/>default of p<br/>(per defaulted param)"] --> B["CHECKTYPE i k<br/>(per annotated param)"]
        B --> C["accumulator start values<br/>JMPIFSET + init + CHECKTYPE"]
        C --> D["body → R(n)<br/>loop_start"] --> E["RETURN R(n)"]
  `}
/>

<p><strong>Call window.</strong> For <code>f(a, b)</code> into <code>dst</code>, <code>FuncState::call</code> reserves
consecutive registers <code>base..base+2</code> for callee and arguments (<code>base = dst</code> when <code>dst</code> is topmost, saving a <code>MOVE</code>), evaluates into them, then
emits <code>CALL base 2</code>. Reserving first permits any evaluation order: a
piped value is evaluated before the callee (Q17); keyword arguments are
evaluated in source order into their parameters&#39; slots.</p>

<Code lang="text"
  code={`
    print(sq(3))              5 |> add(1)            f(1, c=3) with fn f(a, b = 1, c = a * 2)
      GETGLOBAL 0 print         LOADI 1 5              GETGLOBAL 0 f
      GETGLOBAL 1 sq            GETGLOBAL 0 add        LOADI 1 1        a
      LOADI 2 3                 LOADI 2 1              LOADI 3 3        c → slot 3
      CALL 1 1                  CALL 0 2               LOADMISSING 2    b omitted
      CALL 0 1                                         CALL 0 3
  `}
/>

<p><strong>Keyword arguments and defaults</strong> (M4b, D28). For a call to a known fn
the resolver&#39;s <code>CallPlan</code> maps arguments to parameter slots;
<code>Slot::Missing</code> emits <code>LOADMISSING</code>; trailing omitted parameters are not
passed (the VM pads with <code>Missing</code>). Defaults are computed by the callee
(<code>JMPIFSET</code> prologue): they may depend on earlier parameters, must work
for calls through function values, and are evaluated per call.</p>

<p><strong>Tail calls</strong> (M5). <code>expr_at(e, dst, tail)</code> propagates tail position
through fn bodies, both <code>if</code> branches, <code>match</code> arms and the last line of a
block — not through <code>and</code>/<code>or</code>, comparisons, or anything in <code>&lt;main&gt;</code>. A
call in tail position is <code>TAILCALL</code>.</p>

<p><strong>Own calls and accumulators</strong> (A2, S31). An own call is a call of a fn
inside itself (same <code>SigKey</code>; <code>Resolver::own_call</code>). Accumulators are
registers after the parameters that only own calls pass (<code>CALLOWN</code>,
<code>TAILOWN</code>), so <code>Proto::arity</code> excludes them and calls through unknown
values cannot reach them. In a tail own call, an accumulator not
mentioned is <code>Slot::Keep</code> (a <code>MOVE</code> from its own register).</p>

<p><strong>Own loops</strong> (A3, <code>FuncState::own_loop</code>). A tail own call that omits no
ordinary default compiles to: checks of arguments that are not the same
parameter, <code>LOOP A n</code> (shift the new values down), <code>JMP</code> back to
<code>loop_start</code> (past the prologue). Unchanged <code>list&lt;T&gt;</code> parameters are not
re-checked, avoiding quadratic cost. <code>own_tail_call</code> replaces the last
read of a register that receives a new value by <code>TAKE</code>, so a list held
only by that register stays unshared and <code>append</code> mutates it in place
(<code>Rc::make_mut</code>). Reads are counted per register; captured values are
never taken.</p>

<Code lang="text"
  code={`
    else: sum(xs, i=i + 1)      MOVE 3 0 / TAKE 4 1 / LOADI 5 1 / ADD 4 4 5
                                LOOP 3 2
                                JMP -15        ; to loop_start
  `}
/>

<h2 id="68-closures">6.8 Closures</h2>

<p>Lambdas and local fns are compiled by <code>compile_function</code> like top-level
fns; <code>CLOSURE dst k</code> instantiates child <code>k</code>. Only the enclosing function
knows where each captured value lives, so <code>FuncState::closure</code> translates
the resolver&#39;s capture list into <code>Proto::upvals</code>:</p>

<table>
<thead>
<tr>
<th><code>UpvalSrc</code></th>
<th>Captured from</th>
</tr>
</thead>
<tbody><tr>
<td><code>Reg(r)</code></td>
<td>enclosing function&#39;s register <code>r</code></td>
</tr>
<tr>
<td><code>Upval(i)</code></td>
<td>enclosing function&#39;s own capture <code>i</code></td>
</tr>
<tr>
<td><code>Current</code></td>
<td>enclosing function&#39;s own closure</td>
</tr>
</tbody></table>

<p>In the callee a captured name is <code>GETUPVAL dst i</code>; a local fn referring to
itself is <code>GETSELF dst</code> (it never captures itself, so no <code>Rc</code> cycle).</p>

<Code lang="text"
  code={`
    fn outer(a: int) -> int                 captures (--dump resolved)
        fn mid(b: int) -> int                 mid     #0 a <- local#0
            let f = c => a + b + mid(0)       lambda  #0 a <- upval#0, #1 b <- local#2, #2 mid <- self
            f(1)
        mid(10)
  `}
/>

<p>Captures are copies (D5): bindings are immutable, so no open upvalues and
no <code>CLOSE</code>; a closure keeps the value it saw even if the name is later
shadowed.</p>

<p>Names (D23): a local fn keeps its name; a lambda bound directly by <code>let</code>
takes the binding name (<code>&lt;fn sq/1&gt;</code>); other lambdas <code>&lt;lambda@l:c&gt;</code>;
partials <code>&lt;partial f@l:c&gt;</code>; comprehension lambdas
<code>&lt;comprehension@l:c&gt;</code>. A partial&#39;s inner call is a tail call, so loops
through partials run in constant stack.</p>

<h2 id="69-strings-none-">6.9 Strings, <code>none</code>, <code>?</code></h2>

<table>
<thead>
<tr>
<th>Construct</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td><code>&#39;text&#39;</code></td>
<td><code>LOADK dst k</code> (<code>Const::Str</code>, deduplicated)</td>
</tr>
<tr>
<td><code>&#39;a &#123;x&#125; b&#39;</code></td>
<td>parts into consecutive registers, one <code>CONCAT dst base n</code> (D25; <code>FuncState::interp</code>) — one allocation instead of one per <code>+</code></td>
</tr>
<tr>
<td><code>none</code></td>
<td><code>LOADNONE dst</code></td>
</tr>
<tr>
<td><code>e?</code></td>
<td><code>e → dst; TRY dst dst 0</code> — fused test/return that also records the <code>?</code> site (D26)</td>
</tr>
<tr>
<td>top-level expression line</td>
<td>lenient <code>TRY dst dst 1</code></td>
</tr>
</tbody></table>

<p><code>?</code> inside a lambda returns from the lambda (<code>TRY</code> acts on the running
frame).</p>

<h2 id="610-type-annotations">6.10 Type annotations</h2>

<p><code>Types::lower</code> (<code>types.rs</code>) maps <code>TypeExpr</code> → <code>chunk::Type</code>: scalars,
<code>list&lt;T&gt;</code> → <code>List</code>, tuples, <code>dict&lt;K, V&gt;</code>, <code>A | B | none</code> → one flattened
<code>Union</code>, <code>T ! E</code> → <code>Result</code>, user types → <code>Named(TypeId)</code>, other names →
<code>Var</code> (type variable or <code>err</code>; accepts all). Generic aliases are
substituted (<code>Types::instance</code>, <code>substitute</code>); type arguments of records
and classes are erased.</p>

<table>
<thead>
<tr>
<th>Site</th>
<th>Check</th>
</tr>
</thead>
<tbody><tr>
<td>parameter</td>
<td><code>CHECKTYPE i k</code> after the defaults prologue (so computed defaults and calls through values are checked)</td>
</tr>
<tr>
<td><code>let x: T = e</code></td>
<td><code>CHECKTYPE</code> after the initialiser</td>
</tr>
<tr>
<td>return type</td>
<td><code>Proto::ret_type</code>, checked at <code>RETURN</code></td>
</tr>
<tr>
<td>lambda in typed context</td>
<td>types from <code>Resolved::lambda_types</code> → <code>CHECKTYPE</code>, <code>ret_type</code>, <code>sigs</code></td>
</tr>
<tr>
<td>literal initialiser / default / argument</td>
<td>checked at compile time with the VM&#39;s <code>find_mismatch</code>; mismatch → E0401 (<code>let r: float = 1</code> → &quot;write it as a float: 1.0&quot;); match → no instruction. A literal is a scalar (<code>literal_value</code>) or a list, tuple or dict literal of literals at any depth (<code>constant_value</code>, built like <code>NEWLIST</code>/<code>NEWTUPLE</code>/<code>NEWDICT</code> would); the message names the path (<code>element [&#39;one&#39;]</code>, <code>mismatch_text</code>, shared with R0204) and the label points at the bad part. The container is still built at run time; only its check moves. A default is also checked at run time, for the values callers pass</td>
</tr>
<tr>
<td><code>any</code>, type variables</td>
<td>nothing</td>
</tr>
</tbody></table>

<h2 id="611-overloads">6.11 Overloads</h2>

<p>A family (<code>fn add</code> + <code>overload fn add</code>, O1) compiles to its members plus a
<strong>dispatcher</strong> (<code>compile_family</code>) that owns the global slot and captures
the members as upvalues:</p>

<Code lang="text"
  code={`
    function add arity=2 overloads=2
      ISTYPE 0 0 ; a: int     JMP to 7
      ISTYPE 1 1 ; b: int     JMP to 7
      GETUPVAL 2 0 ; $add     MOVE 3 0; MOVE 4 1; TAILCALL 2 2
      …                       (pc 7: next member)
      NOMATCH 0 2             R0209
  `}
/>

<p>Tests use outer types only (<code>Type::outer</code>). Member order is fixed at
compile time by specificity over <code>overload::Kinds</code> (a type as a set of
value kinds: <code>int | none</code> = &#123;int, none&#125;, <code>any</code> = all): a member whose sets
are all contained in another&#39;s comes first; other overlaps are E0602.
Dispatch is a tail call, so it adds no frame and is not counted as an
elided tail call (<code>Proto::overloads</code> marks dispatchers); omitted
parameters pass through as <code>Missing</code>.</p>

<h2 id="612-match">6.12 Match</h2>

<p><code>FuncState::match_expr</code> compiles arms sequentially; each test is followed
by a <code>JMP next_arm</code> that the test skips on success.</p>

<table>
<thead>
<tr>
<th>Pattern</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td><code>n: T</code></td>
<td><code>ISTYPE r k; JMP next</code></td>
</tr>
<tr>
<td>literal <code>1</code>, <code>&#39;a&#39;</code></td>
<td><code>ISTYPE r k; JMP next; EQ t r lit; TEST t 0; JMP next</code> (type first: <code>EQ</code> of different types is R0201)</td>
</tr>
<tr>
<td><code>true</code></td>
<td><code>ISTYPE r k; JMP next; TEST r 0; JMP next</code></td>
</tr>
<tr>
<td><code>none</code>, <code>()</code></td>
<td><code>ISTYPE r k; JMP next</code></td>
</tr>
<tr>
<td><code>ok(p)</code> / <code>err(p)</code></td>
<td><code>UNPACK q r 0/1; JMP next</code>, then <code>p</code> against <code>R[q]</code></td>
</tr>
<tr>
<td>text pattern</td>
<td><code>MATCHTEXT r k; JMP next</code></td>
</tr>
<tr>
<td><code>n</code>, <code>_</code></td>
<td>nothing (a bound name aliases the subject register)</td>
</tr>
</tbody></table>

<p>Guards are ordinary <code>TEST</code>s. The match ends with <code>NOMATCH … 1</code> (R0210)
unless the last arm is irrefutable (<code>pattern::always_taken</code>). Clauses
(O3) are a <code>Match</code> over the parameter registers, ending in <code>NOMATCH 0 n 2</code>.
<code>pattern.rs</code> reports unreachable arms (E0604): arm <em>i</em> is unreachable if an
earlier unguarded arm covers it (pairwise only; <code>true</code> + <code>false</code> do not
jointly cover <code>bool</code>).</p>

<h2 id="613-collections-records-and-methods">6.13 Collections, records and methods</h2>

<table>
<thead>
<tr>
<th>Construct</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td><code>[a, b, …]</code></td>
<td>elements into consecutive registers, <code>NEWLIST dst base n</code> (≤ 255 elements, else E0301)</td>
</tr>
<tr>
<td><code>(a, b)</code>, <code>&#123;k: v&#125;</code></td>
<td><code>FuncState::sequence</code>: <code>NEWTUPLE dst base n</code>; <code>NEWDICT dst base n</code> over 2n registers (≤ 127 entries)</td>
</tr>
<tr>
<td><code>xs[i]</code></td>
<td><code>INDEX dst dst t</code>, span of the whole expression (CLI names the access path in R0401)</td>
</tr>
<tr>
<td><code>d.key</code></td>
<td><code>GETFIELD dst k</code> (in place)</td>
</tr>
<tr>
<td>built-in in a rewrite</td>
<td><code>GETGLOBAL dst id</code> (<code>ExprKind::Builtin</code>)</td>
</tr>
<tr>
<td>record constructor</td>
<td><code>compile_constructor</code>: prologue (defaults, <code>CHECKTYPE</code> per field), <code>NEWOBJ</code>; called only with a full <code>CallPlan</code>; <code>**d</code> fills other fields by <code>GETFIELD</code> (<code>Slot::Spread</code>)</td>
</tr>
<tr>
<td><code>x-&gt;m(a)</code>, type known</td>
<td><code>GETGLOBAL</code> of the method slot (<code>disk-&gt;full</code>, or the native <code>str-&gt;trim</code> for built-in types), receiver as first argument</td>
</tr>
<tr>
<td><code>x-&gt;m(a)</code>, type unknown or class-inherited method</td>
<td><code>MOVE base+1 x; METHOD base &#39;m&#39;; …; CALL</code></td>
</tr>
</tbody></table>

<Code lang="text"
  code={`
    d->full(k=1)    (known)      x->full()   (unknown)
      GETGLOBAL 1 d                MOVE   1 x
      GETGLOBAL 0 disk->full       METHOD 0 'full'
      LOADI 2 1                    CALL   0 1
      CALL 0 2
  `}
/>

<p>Operators on records compile as ordinary opcodes; the VM dispatches to
operator methods (§7.7).</p>

<h2 id="614-local-optimisations-and-non-goals">6.14 Local optimisations and non-goals</h2>

<p>Peephole decisions made during emission: constant deduplication
(<code>constants_are_deduplicated</code>), immediates for −32768…32767, folding of
negated literals (safe because lexer literals are non-negative and ≤
<code>i64::MAX</code>). No constant folding, dead-code elimination or static type
inference: <code>1 + 2.0</code> compiles and fails at run time (R0201); operator
semantics (<code>//</code> on negatives) are defined once, in the VM.</p>

<h2 id="615-change-points">6.15 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>new expression kind</td>
<td><code>FuncState::expr_at</code>, new arm</td>
</tr>
<tr>
<td>operator → opcode</td>
<td><code>let opcode = match op &#123; … &#125;</code> in the <code>Binary</code> arm</td>
</tr>
<tr>
<td>name loading</td>
<td><code>FuncState::name</code> (<code>GETGLOBAL</code>/<code>MOVE</code>/<code>GETUPVAL</code>/<code>GETSELF</code>); meaning: <code>resolve.rs</code></td>
</tr>
<tr>
<td>branching construct</td>
<td><code>emit_jmp</code>, <code>patch_here</code>; see <code>if_expr</code>, <code>logic</code>, <code>compare</code></td>
</tr>
<tr>
<td>local lifetime</td>
<td><code>FuncState::block</code></td>
</tr>
<tr>
<td>function compilation</td>
<td><code>compile_function</code>; captures: <code>lookup_in</code> (resolver), <code>FuncState::closure</code></td>
</tr>
<tr>
<td>calls</td>
<td><code>FuncState::call</code>; own calls: <code>own_tail_call</code>, <code>own_loop</code></td>
</tr>
<tr>
<td>annotation checks</td>
<td><code>Types::lower</code>, <code>FuncState::check_annotation</code>, <code>check_literal</code></td>
</tr>
<tr>
<td>overloads / match</td>
<td><code>compile_family</code>, <code>overload.rs</code>; <code>match_expr</code>, <code>pattern.rs</code></td>
</tr>
</tbody></table>
