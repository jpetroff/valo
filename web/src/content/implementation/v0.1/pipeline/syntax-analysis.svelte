<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Syntax analysis, desugaring and module loading",
    nav: "4 · Syntax analysis, desugaring and module loading",
    order: 3,
    description:
      "AST; recursive descent + Pratt binding-power table; line-granular recovery; desugaring rewrites; module loading in dependency order; library search",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>parser.rs</code>, <code>ast.rs</code>, <code>desugar.rs</code>, <code>modules.rs</code></p>

<p><strong>Abstract.</strong> A hand-written recursive-descent parser handles items,
blocks, types and patterns; expressions use Pratt parsing with a single
binding-power table. The parser never stops at the first error: it
recovers per logical line. A separate desugaring pass rewrites
convenience syntax (pipes, partials, comprehensions, membership, text
operators, slices, formats) into calls, so later passes see a small core.
The module loader parses and desugars every reachable file and returns
them in dependency order.</p>

<p>Files: <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/ast.rs" target="_blank" rel="noreferrer"><code>ast.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/parser.rs" target="_blank" rel="noreferrer"><code>parser.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/desugar.rs" target="_blank" rel="noreferrer"><code>desugar.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/modules.rs" target="_blank" rel="noreferrer"><code>modules.rs</code></a> (all in <code>compiler/src/</code>).</p>

<Code lang="rust"
  code={`
    pub fn parse(tokens: &[Token]) -> (Program, Vec<Diagnostic>);
    pub fn parse_std(tokens: &[Token], first_id: u32) -> (Program, Vec<Diagnostic>); // std headers: bodiless fns allowed
    pub fn desugar(program: Program) -> Program;
    pub fn load(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Result<Vec<Module>, Vec<Diagnostic>>;
  `}
/>

<h2 id="41-abstract-syntax-tree">4.1 Abstract syntax tree</h2>

<Code lang="rust"
  code={`
    pub struct Program { pub imports: Vec<Import>, pub items: Vec<Item>, pub next_id: u32 }
    pub enum Item { Expr(Expr), Let(Binding), Fn(FnDef), Def(TypeDef) }
    pub struct Expr { pub id: NodeId, pub span: Span, pub kind: ExprKind }
  `}
/>

<table>
<thead>
<tr>
<th><code>ExprKind</code> group</th>
<th>Variants</th>
</tr>
</thead>
<tbody><tr>
<td>literals</td>
<td><code>Int</code>, <code>Float</code>, <code>Bool</code>, <code>Unit</code>, <code>Str</code>, <code>Interp(Vec&lt;StrPart&gt;)</code>, <code>Regex</code>, <code>None</code></td>
</tr>
<tr>
<td>names</td>
<td><code>Name</code>, <code>Path</code> (<code>m::x</code>), <code>Builtin(u16)</code> (desugar only)</td>
</tr>
<tr>
<td>operators</td>
<td><code>Unary</code>, <code>Binary &#123;op, op_span, lhs, rhs&#125;</code>, <code>Not</code>, <code>Logic</code>, <code>Compare &#123;first, rest: Vec&lt;CmpLink&gt;&#125;</code>, <code>In &#123;negated&#125;</code>, <code>Text</code>, <code>Pipe</code>, <code>Try</code></td>
</tr>
<tr>
<td>control</td>
<td><code>If</code>, <code>Match(Box&lt;Match&gt;)</code>, <code>Block(Vec&lt;Item&gt;)</code>, <code>Assert</code></td>
</tr>
<tr>
<td>calls</td>
<td><code>Call &#123;callee, args, piped&#125;</code>, <code>MethodCall</code> (<code>x-&gt;f(a)</code>), <code>Lambda</code></td>
</tr>
<tr>
<td>collections</td>
<td><code>List</code>, <code>Tuple</code>, <code>Dict</code>, <code>Index</code>, <code>Slice</code>, <code>Field &#123;base, name, name_span&#125;</code>, <code>Comprehension</code></td>
</tr>
<tr>
<td>text</td>
<td><code>Format</code></td>
</tr>
</tbody></table>

<p><code>FnDef &#123; id, name, name_span, type_params, params, ret, body, span, public, overload, tail, accs, acc_span, native, … &#125;</code>; <code>TypeDef</code> holds an alias
(<code>TypeExpr</code>), a record (fields as <code>Param</code>s — the constructor&#39;s parameters)
or a class (one wrapped value), plus methods and type parameters.
<code>TypeExpr</code> is a separate small tree (<code>int</code>, <code>list&lt;int&gt;</code>, <code>int | none</code>,
<code>T ! E</code>, <code>(A, B) -&gt; C</code>, tuples, <code>()</code>), printed as S-expressions
(<code>(! (| int none) error)</code>).</p>

<p>Structural invariants:</p>

<ul>
<li><code>NodeId</code> is unique across all files of a program (one counter,
<code>parse_from(tokens, first_id)</code>); later passes attach data in side tables
keyed by <code>NodeId</code> or <code>Span</code> instead of mutating the tree.</li>
<li>Parentheses produce no node; the inner node&#39;s span is widened.</li>
<li><code>elif</code> has no node: <code>if a: x elif b: y else: z</code> ≡ <code>If(a, x, If(b, y, z))</code>.</li>
<li>A comparison chain is one <code>Compare</code> node (<code>a &lt; b &lt;= c</code> evaluates <code>b</code>
once), not nested binaries.</li>
<li>Methods are <code>FnDef</code>s whose first parameter <code>self</code> is inserted by the
parser; <code>self</code> is a keyword, so no other parameter can be named so.
Operator methods (<code>fn +(other: vec)</code>, <code>fn [](i: int)</code>, <code>fn -()</code>) use
<code>operator_name</code>.</li>
<li>Decorators (S31) are fields of the <code>FnDef</code> (<code>tail</code>, <code>accs</code> whose
<code>default</code> is the start value), not wrapper functions.</li>
</ul>

<p><code>impl Display for Expr</code> prints S-expressions (<code>--dump ast</code>), e.g.
<code>[x * 2 for x in xs if x &gt; 0]</code> → <code>(comp (* x 2) (for x xs) (if (&gt; x 0)))</code>,
<code>cfg.server.port</code> → <code>(. (. cfg server) port)</code>.</p>

<h2 id="42-items-recursive-descent">4.2 Items: recursive descent</h2>

<Code lang="text"
  code={`
    program     := import* ( NEWLINE | DEDENT | item )* EOF                     Parser::program
    item        := ( let_binding | decorators fn_def | def | expr ) ( NEWLINE | EOF )   Parser::item
    decorators  := ( '@' NAME ( '(' acc, … ')' )? NEWLINE )*                     Parser::decorators
    acc         := NAME ( ':' type )? '=' expr                                  Parser::acc
    let_binding := 'let' NAME ( ':' type )? '=' expr                            Parser::let_binding
    fn_def      := 'fn' NAME ( '[' NAME, … ']' )? '(' params ')' ( '->' type )?
                   ( '=' expr | '=' NEWLINE INDENT expr DEDENT | NEWLINE INDENT block )   Parser::fn_def
    param       := NAME ( ':' type )? ( '=' expr )?                             Parser::params
    type        := type_result ( '->' type )?        type_expr (right-assoc)
    type_result := type_union ( '!' type_union )?    type_result
    type_union  := type_primary ( '|' type_primary )*                           type_union
    type_primary:= NAME | NAME '[' type, … ']' | '(' ')' | '(' type ')' | tuple  type_primary
  `}
/>

<p>Constraints enforced during parsing:</p>

<table>
<thead>
<tr>
<th>Rule</th>
<th>Code</th>
</tr>
</thead>
<tbody><tr>
<td>every parameter and the return type annotated (S13); reported, parsing continues</td>
<td>E0410</td>
</tr>
<tr>
<td>defaulted parameters are keyword-only and follow required ones (S19)</td>
<td>E0423</td>
</tr>
<tr>
<td><code>fn</code> block body takes no <code>:</code> (reported, then skipped)</td>
<td>E0101</td>
</tr>
<tr>
<td><code>fn</code> header without <code>=</code> or indented body</td>
<td>E0101</td>
</tr>
<tr>
<td><code>INDENT</code> not opened by <code>:</code>, <code>=&gt;</code>, <code>=</code> or a <code>fn</code> header</td>
<td>E0101</td>
</tr>
<tr>
<td>decorator not followed by <code>fn</code>; repeated/unknown decorator</td>
<td>E0803</td>
</tr>
<tr>
<td>malformed <code>@acc</code></td>
<td>E0804</td>
</tr>
<tr>
<td>malformed <code>@state</code>, or above an alias / a type with a field <code>current</code>, <code>previous</code> or <code>stack</code></td>
<td>E0901</td>
</tr>
<tr>
<td>option of <code>defer</code> other than <code>after=</code>/<code>key=</code>, repeated or positional</td>
<td>E0908</td>
</tr>
</tbody></table>

<p>Trailing commas are permitted in parameter and argument lists. Blank lines
and comments between decorator lines produce no tokens; an <code>INDENT</code>/
<code>DEDENT</code> there means the decorator is at a different indentation level.</p>

<h2 id="43-expressions-pratt-parsing">4.3 Expressions: Pratt parsing</h2>

<p><code>Parser::expr(min_bp)</code> (wrapper over <code>expr_inner</code> with a depth counter):</p>

<Code lang="text"
  code={`
    expr(min_bp):
        lhs = prefix()
        loop:
            (l_bp, r_bp) = infix_bp(peek()) else break
            if l_bp < min_bp: break
            lhs = infix(lhs, r_bp)        # binary: rhs = expr(r_bp); postfix forms read their own operands
        return lhs
  `}
/>

<p><code>r_bp = l_bp + 1</code> → left-associative; <code>r_bp = l_bp − 1</code> → right-associative.
Precedence follows Python (S11):</p>

<table>
<thead>
<tr>
<th>Operator(s)</th>
<th align="right"><code>l_bp</code></th>
<th align="right"><code>r_bp</code></th>
<th>Notes</th>
</tr>
</thead>
<tbody><tr>
<td><code>|&gt;</code></td>
<td align="right">1</td>
<td align="right">2</td>
<td>weakest: <code>a + 1 |&gt; f</code> ≡ <code>f(a + 1)</code></td>
</tr>
<tr>
<td><code>or</code></td>
<td align="right">3</td>
<td align="right">4</td>
<td></td>
</tr>
<tr>
<td><code>and</code></td>
<td align="right">5</td>
<td align="right">6</td>
<td></td>
</tr>
<tr>
<td>prefix <code>not</code></td>
<td align="right">—</td>
<td align="right">7</td>
<td><code>PREFIX_NOT_BP</code>: <code>not a == b</code> ≡ <code>not (a == b)</code></td>
</tr>
<tr>
<td><code>== != &lt; &lt;= &gt; &gt;=</code>, <code>in</code>, <code>not in</code>, <code>\?</code></td>
<td align="right">8</td>
<td align="right">9</td>
<td><code>CMP_BP</code>; comparisons chain via <code>compare_chain</code> (operands at <code>expr(9)</code>); <code>in</code>/<code>\?</code> do not chain (<code>a &lt; b in c</code> is E0101)</td>
</tr>
<tr>
<td><code>+ -</code></td>
<td align="right">10</td>
<td align="right">11</td>
<td></td>
</tr>
<tr>
<td><code>* / // %</code>, <code>\ \* \?? \- \/</code></td>
<td align="right">20</td>
<td align="right">21</td>
<td></td>
</tr>
<tr>
<td>prefix <code>-</code></td>
<td align="right">—</td>
<td align="right">30</td>
<td><code>PREFIX_NEG_BP</code></td>
</tr>
<tr>
<td><code>**</code></td>
<td align="right">41</td>
<td align="right">40</td>
<td>right-assoc; binds tighter than prefix <code>-</code>: <code>-2 ** 2</code> ≡ <code>-(2 ** 2)</code>; <code>2 ** -1</code> parses (prefix allowed on rhs)</td>
</tr>
<tr>
<td>call <code>(</code>, index <code>[</code>, field <code>.</code>, method <code>-&gt;</code>, <code>?</code></td>
<td align="right">50</td>
<td align="right">—</td>
<td><code>CALL_BP</code>, postfix</td>
</tr>
</tbody></table>

<p>Snapshot <code>precedence_and_associativity</code> (<code>parser.rs</code>) fixes nine cases,
e.g. <code>(expr (% (// (neg 7) 2) 3))</code>, <code>(expr (* (** 2 (neg 1)) 3))</code>.</p>

<p><strong>Prefix forms</strong> (<code>Parser::prefix</code>): literals, names/paths, <code>-</code>
(<code>expr(30)</code>), <code>not</code> (<code>expr(7)</code>), <code>(</code> (group, tuple if followed by <code>,</code> —
<code>(1,)</code> is a tuple, <code>(1)</code> is not — or lambda), <code>[</code> (list or comprehension),
<code>&#123;</code> (dict or dict comprehension), <code>if</code>, <code>match</code>, <code>assert</code>, string tokens,
lambdas <code>x =&gt; e</code>.</p>

<p><strong>Postfix forms</strong> (<code>Parser::postfix</code>, a separate function to keep the
stack frame of <code>expr_inner</code> small enough for 200 levels on a test
thread):</p>

<table>
<thead>
<tr>
<th>Form</th>
<th>Parsing</th>
</tr>
</thead>
<tbody><tr>
<td>call <code>f(…)</code></td>
<td><code>call_args</code>: positional, <code>name=value</code> (no positional after a keyword), <code>_</code> placeholder, <code>**d</code> spread (<code>Arg::Spread</code>); chains <code>f(1)(2)</code></td>
</tr>
<tr>
<td>index / slice</td>
<td><code>[</code> then <code>index_rest</code>: a <code>:</code> makes <code>ExprKind::Slice</code></td>
</tr>
<tr>
<td>field</td>
<td><code>.name</code>; the name may be a keyword (<code>field_name</code>)</td>
</tr>
<tr>
<td>method call</td>
<td><code>x-&gt;f(a)</code> → <code>MethodCall</code></td>
</tr>
<tr>
<td><code>?</code></td>
<td><code>Try</code>; <code>1 + f(x)?</code> ≡ <code>1 + (f(x)?)</code></td>
</tr>
</tbody></table>

<p><strong>Lambdas</strong> (S3). <code>x =&gt;</code> is detected by one-token lookahead. For <code>(</code>,
<code>paren_lambda_ahead</code> scans to the matching <code>)</code> and tests for <code>=&gt;</code> — a
decision made before parsing, so no backtracking. The body is <code>expr(0)</code>
(maximal extent); <code>=&gt;</code> at end of line opens an indented block. Because
newlines are ignored inside brackets, a block-bodied lambda cannot appear
directly inside a call argument list. Lambda parameters may be annotated
but have no defaults.</p>

<p><strong>Strings</strong> arrive split (§3.6). <code>Parser::string</code> parses each
interpolation with <code>expr(0)</code>; no interpolation → <code>Str</code>, otherwise
<code>Interp</code>. A <code>Format</code> token after an interpolated expression makes
<code>ExprKind::Format</code> (<code>formatted</code>).</p>

<p><strong>Text patterns</strong> (S34, in <code>match</code>): <code>string_pattern</code> reads string tokens
with <code>&#123;…&#125;</code> as holes; <code>regex_pattern</code> extracts named groups (and which may
be absent) from the <code>regex-syntax</code> AST. Both produce <code>TextPat</code>.</p>

<h2 id="44-blocks-and-layout-in-the-grammar">4.4 Blocks and layout in the grammar</h2>

<Code lang="text"
  code={`
    if_expr := 'if' expr 'then' expr 'else' expr
             | 'if' expr ':' branch ( 'elif' expr ':' branch )* 'else' ':' branch
    branch  := NEWLINE INDENT item+ DEDENT | expr                     Parser::branch
  `}
/>

<p>Layout rules required to parse branch sequences:</p>

<ol>
<li>After an inline branch, <code>NEWLINE</code> followed by <code>elif</code>/<code>else</code> is skipped
(<code>skip_newline_before_else</code>).</li>
<li>Because the lexer emits a line&#39;s <code>NEWLINE</code> before the closing <code>DEDENT</code>s
(§3.3), <code>end_of_line</code> also accepts a just-consumed <code>DEDENT</code>, and
<code>sync_line</code> skips nothing after one.</li>
<li>Indented <code>elif</code>/<code>else</code> chains: <code>if_arms</code> detects the <code>INDENT</code> after the
first arm (<code>continuation_indent</code>), <code>lined_up</code> checks later arms,
<code>close_continuation</code> consumes the closing <code>DEDENT</code>. An expression ending
in <code>DEDENT</code> accepts no further operands.</li>
</ol>

<p>Semantic constraints: a block&#39;s value is its last item, which must be an
expression (E0104); every <code>if</code> needs <code>else</code> (E0102, D22). <code>match</code> arms and
fn clauses (<code>| a, 0 ~&gt; …</code>, O3, <code>Parser::clauses</code>) produce a <code>Match</code> whose
subjects for clauses are the parameter names.</p>

<p><strong>Nesting limit.</strong> <code>expr</code> counts recursion depth; beyond <code>MAX_DEPTH = 200</code>
(≈100 nested parentheses) it reports E0105, protecting this and every
later recursive pass from stack overflow.</p>

<p><strong>Unsupported syntax.</strong> Valid but unimplemented constructs (tagged unions,
<code>|</code> in patterns, destructuring in comprehension heads, …) are reported as
E0009 at the point of recognition (<code>Parser::prefix</code>, the operator table,
<code>def</code>), never as a generic &quot;unexpected token&quot;.</p>

<h2 id="45-desugaring">4.5 Desugaring</h2>

<p><code>desugar.rs</code> runs on every file right after parsing; <code>--dump ast</code> shows
the tree before it.</p>

<table>
<thead>
<tr>
<th>Source</th>
<th>Rewritten to</th>
</tr>
</thead>
<tbody><tr>
<td><code>x |&gt; f(a, b)</code></td>
<td><code>f(x, a, b)</code> with <code>Call::piped = Some(0)</code> (x evaluated before the callee, Q17)</td>
</tr>
<tr>
<td><code>x |&gt; f(a, _)</code></td>
<td><code>f(a, x)</code> (no lambda)</td>
</tr>
<tr>
<td><code>x |&gt; f</code></td>
<td><code>f(x)</code></td>
</tr>
<tr>
<td><code>x |&gt; f(a)?</code></td>
<td><code>(? (call f x a))</code> — <code>?</code> ends the whole stage (S10)</td>
</tr>
<tr>
<td><code>f(a, _, k=b)</code></td>
<td>block <code>let $a0 = a; let $a1 = b; ($p0) =&gt; f($a0, $p0, k=$a1)</code>, lambda marked <code>partial_of</code> (<code>&lt;partial f@l:c&gt;</code>); non-name callee bound to <code>$c</code> first</td>
</tr>
<tr>
<td><code>x in xs</code> / <code>x not in xs</code></td>
<td><code>list-&gt;contains(xs, x)</code> (x first) / <code>not(…)</code></td>
</tr>
<tr>
<td><code>[e for x in xs if c]</code></td>
<td><code>map(filter(xs, x =&gt; c), x =&gt; e)</code></td>
</tr>
<tr>
<td><code>[e for x in a for y in b]</code></td>
<td><code>flat_map(a, x =&gt; map(b, y =&gt; e))</code></td>
</tr>
<tr>
<td><code>&#123;k: v for x in xs&#125;</code></td>
<td><code>dict(map(xs, x =&gt; (k, v)))</code></td>
</tr>
<tr>
<td><code>x[a:b]</code></td>
<td><code>list-&gt;slice(x, a, b)</code> (<code>none</code> for an omitted bound)</td>
</tr>
<tr>
<td><code>s \ p</code>, <code>\*</code>, <code>\?</code>, <code>\??</code>, <code>\-</code>, <code>\/</code></td>
<td><code>str-&gt;split</code>, <code>list-&gt;join</code>, <code>str-&gt;matches</code>, <code>str-&gt;find_all</code>, <code>str-&gt;remove</code>, <code>str-&gt;rewrite</code></td>
</tr>
<tr>
<td><code>&#39;&#123;x:&gt;8&#125;&#39;</code></td>
<td><code>&#39;&#123;str::format(x, &#39;&gt;8&#39;)&#125;&#39;</code></td>
</tr>
</tbody></table>

<p>Invariants: generated names start with <code>$</code> (unspellable in source);
generated nodes take the originating call&#39;s span; built-ins used by
rewrites are <code>ExprKind::Builtin(id)</code> (a global slot number), so user
rebinding of <code>map</code> etc. cannot change their meaning. Generated
comprehension lambdas are named <code>&lt;comprehension@l:c&gt;</code>; a <code>?</code> directly
inside one is rejected by the resolver (E0208).</p>

<h2 id="46-error-recovery">4.6 Error recovery</h2>

<p>Panic-mode recovery at line granularity:</p>

<Diagram
  code={`
    flowchart LR
        A["parse fn detects error"] -->|"push Diagnostic;<br/>return Err(Failed)"| B["? propagates to<br/>Parser::program"]
        B --> C["sync_line(): skip to and including<br/>next NEWLINE; skip_block() for<br/>indented blocks"]
        C --> D["continue with next item"]
  `}
/>

<p>When the non-expression token found by <code>prefix</code> is <code>NEWLINE</code>/<code>INDENT</code>/
<code>DEDENT</code>, the cursor steps back before reporting so <code>sync_line</code> does not
consume the following line. <code>1 +\n2 2\n3\n(1</code> yields E0101, E0101, E0103
in one run (test <code>errors_recover_per_line</code>). The token cursor (<code>peek</code>)
returns <code>EOF</code> indefinitely past the end.</p>

<table>
<thead>
<tr>
<th>Code</th>
<th>Meaning</th>
<th>Example</th>
</tr>
</thead>
<tbody><tr>
<td>E0101</td>
<td>unexpected token / expected X</td>
<td><code>1 +</code>, <code>1 2</code>, <code>let = 1</code></td>
</tr>
<tr>
<td>E0102</td>
<td><code>if</code> without <code>else</code></td>
<td><code>if x &gt; 0: 1</code></td>
</tr>
<tr>
<td>E0103</td>
<td>unclosed delimiter (label on the opener)</td>
<td><code>(4 + 5</code> at EOF</td>
</tr>
<tr>
<td>E0104</td>
<td>block ends with <code>let</code>/<code>fn</code></td>
<td></td>
</tr>
<tr>
<td>E0105</td>
<td>nesting too deep</td>
<td>150 nested <code>(</code></td>
</tr>
<tr>
<td>E0410, E0423, E0803, E0804</td>
<td>see §4.2</td>
<td></td>
</tr>
<tr>
<td>E0009</td>
<td>valid syntax, not supported yet</td>
<td><code>`ls`</code>, <code>|</code> in a pattern</td>
</tr>
</tbody></table>

<h2 id="47-modules-and-libraries">4.7 Modules and libraries</h2>

<p><code>import</code> lines precede items (<code>Program::imports</code>). Paths such as
<code>./lib/json</code> have no token of their own; <code>Parser::import_path</code> joins
adjacent <code>.</code>, <code>/</code> and name tokens.</p>

<Code lang="text"
  code={`
    visit(file):  parse + desugar
                  mark Active; push on stack
                  for each import:  Done → reuse;  Active → E0502 (cycle);
                                    new → Loader::load, SourceMap::add, visit
                  pop; append to list; mark Done
  `}
/>

<p>Appending after the imports yields a topological order (dependencies
first, main file last); all later stages iterate the list. File identity
is the canonical path (<code>Located::key</code>); <code>Located::name</code> is the display
name.</p>

<table>
<thead>
<tr>
<th><code>Loader</code> impl</th>
<th>Used by</th>
<th>Source of text</th>
</tr>
</thead>
<tbody><tr>
<td><code>DiskLoader</code></td>
<td>CLI, debugger</td>
<td>file system</td>
</tr>
<tr>
<td><code>NoLoader</code></td>
<td><code>compile_source</code></td>
<td>none (<code>import ./x</code> → E0501)</td>
</tr>
<tr>
<td><code>EditorLoader</code></td>
<td>language server</td>
<td>open buffers, then disk</td>
</tr>
</tbody></table>

<p>A bare name (<code>import term</code>) resolves via <code>Walk::import</code>: first standard
modules (<code>std/*.vl</code> embedded via <code>headers.rs</code>; loaded by <code>Walk::std_module</code>
as <code>&lt;std&gt;/NAME.vl</code>), then libraries (S35) via <code>Loader::library</code>, searched
relative to the <strong>main</strong> file: <code>--lib</code> folders, <code>VALO_PATH</code> entries, then
<code>libs/</code> in the main file&#39;s folder and each ancestor (<code>Libraries</code>,
<code>candidates</code>). A file named like a built-in type is never a library. Not
found → E0501 listing the searched places (<code>unknown_std</code>,
<code>Loader::searched</code>).</p>

<h2 id="48-change-points">4.8 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>binary operator</td>
<td><code>BinOp</code> + <code>as_str</code> (<code>ast.rs</code>); row in <code>Parser::expr</code>; opcode mapping in <code>codegen.rs</code></td>
</tr>
<tr>
<td>precedence</td>
<td>numbers in <code>Parser::expr</code>, <code>PREFIX_NEG_BP</code>, <code>PREFIX_NOT_BP</code>, <code>CMP_BP</code>, <code>CALL_BP</code></td>
</tr>
<tr>
<td>new expression start</td>
<td><code>ExprKind</code> variant + arm in <code>Parser::prefix</code></td>
</tr>
<tr>
<td>new postfix form</td>
<td>row with <code>CALL_BP</code> in <code>Parser::expr</code> + <code>Parser::postfix</code></td>
</tr>
<tr>
<td>new statement</td>
<td>dispatch in <code>Parser::item</code></td>
</tr>
<tr>
<td>decorators</td>
<td><code>Parser::decorators</code>, <code>decorate</code>, <code>FnDef</code> fields</td>
</tr>
<tr>
<td>type syntax</td>
<td><code>type_expr</code> → <code>type_result</code> → <code>type_union</code> → <code>type_primary</code></td>
</tr>
<tr>
<td>construct with indented body</td>
<td>after <code>:</code> call <code>branch</code> (cf. <code>if_block_rest</code>) or <code>block</code> (cf. <code>fn_def</code>)</td>
</tr>
<tr>
<td>new syntax rewrite</td>
<td><code>Desugar::expr</code>; <code>Desugar::children</code> for new kinds</td>
</tr>
<tr>
<td>import syntax / search path</td>
<td><code>Parser::import</code>, <code>import_path</code>; <code>Libraries</code> in <code>modules.rs</code></td>
</tr>
</tbody></table>
