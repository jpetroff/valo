<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Source positions and spans",
    nav: "2 · Source positions and spans",
    order: 1,
    description:
      "Half-open byte spans in one multi-file position space; line index; SrcSpan in bytecode",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>compiler/src/span.rs</code>, <code>vm/src/chunk.rs</code></p>

<p><strong>Abstract.</strong> Every token, AST node and instruction carries a half-open
byte range into a single position space shared by all files of a program.
Line/column are derived only when a message is rendered. The VM crate
carries its own copy of the span type and the line tables, so runtime
errors are locatable without the compiler.</p>

<p>Files: <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/span.rs" target="_blank" rel="noreferrer"><code>compiler/src/span.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/vm/src/chunk.rs" target="_blank" rel="noreferrer"><code>vm/src/chunk.rs</code></a> (<code>SrcSpan</code>, <code>FileDesc</code>,
<code>line_starts</code>).</p>

<h2 id="21-representation">2.1 Representation</h2>

<Code lang="rust"
  code={`
    pub struct Span { pub start: u32, pub end: u32 }   // [start, end), Copy, 8 bytes
    impl Span {
        pub fn new(start: usize, end: usize) -> Span;
        pub fn to(self, other: Span) -> Span;          // smallest span covering both (min/max)
        pub fn shifted(self, by: u32) -> Span;
    }

    pub struct SourceFile { pub name: String, pub text: String, pub base: u32,
                            pub std: bool, pub line_starts: Vec<u32> }
    pub struct SourceMap  { files: Vec<SourceFile> }   // main file first
    // new(name, text), add(name, text) -> usize, add_std(name, text), main(),
    // files(), file_index(pos), file_at(pos), line_col(pos) -> (line, col), slice(span)
  `}
/>

<p>Design choices:</p>

<table>
<thead>
<tr>
<th>Choice</th>
<th>Rationale</th>
</tr>
</thead>
<tbody><tr>
<td>byte offsets, not line:col</td>
<td>O(1) copy/compare/merge; direct slicing; line index built once, used only for errors</td>
</tr>
<tr>
<td>half-open <code>[start, end)</code></td>
<td>length = <code>end - start</code>; empty span <code>n..n</code> marks a point (EOF)</td>
</tr>
<tr>
<td><code>u32</code></td>
<td>4 GiB source limit; half the size of <code>usize</code> on 64-bit</td>
</tr>
<tr>
<td>one global position space</td>
<td>no file id in <code>Span</code>; <code>to</code> remains min/max</td>
</tr>
</tbody></table>

<p>Invariant: <code>start &lt;= end</code> (<code>debug_assert!</code> in <code>Diagnostic::new</code>).</p>

<h2 id="22-multi-file-position-space">2.2 Multi-file position space</h2>

<p>Files are laid end to end (as Go&#39;s <code>token.FileSet</code>, rustc&#39;s <code>SourceMap</code>).
Each file&#39;s <code>base</code> is one past the previous file&#39;s EOF position, so an EOF
span of one file never aliases position 0 of the next.</p>

<Code lang="text"
  code={`
      file 0 "main.vl"          file 1 "lib/json.vl"
      base 0, 10 bytes          base 11, 20 bytes
      [0 ......... 9] EOF=10    [11 ........ 30] EOF=31
  `}
/>

<p><code>file_at(pos)</code> is a binary search over bases. The lexer works on plain
offsets of one text; <code>lexer::lex_file</code> shifts every span by the file&#39;s
<code>base</code>. In the main file a position equals the byte offset. Std-module
sources (<code>SourceFile::std</code>, added by <code>add_std</code>) are named <code>&lt;std&gt;/NAME.vl</code>.</p>

<h2 id="23-line-index">2.3 Line index</h2>

<p><code>valo_vm::chunk::line_starts(text)</code> gives the byte offset of each line
start, e.g. <code>&quot;ab\ncd\n\nx&quot;</code> → <code>[0, 3, 6, 7]</code>. <code>line_col(pos)</code>:</p>

<ol>
<li>subtract the file&#39;s <code>base</code>, clamp to <code>text.len()</code> (EOF spans of empty
files);</li>
<li><code>binary_search</code> in <code>line_starts</code>: <code>Ok(i)</code> → line <code>i+1</code>; <code>Err(i)</code> →
line <code>i</code>;</li>
<li>column = number of <code>char</code>s from the line start + 1 (so <code>ä</code> is one
column).</li>
</ol>

<p>Both line and column are 1-based. LSP uses a separate UTF-16 index (§12.4).</p>

<h2 id="24-spans-in-bytecode">2.4 Spans in bytecode</h2>

<p><code>SrcSpan &#123; start: u32, end: u32 &#125;</code> (VM crate) mirrors <code>Span</code>; <code>span.rs</code>
provides <code>From</code> in both directions. Each <code>Proto</code> stores
<code>spans: Vec&lt;SrcSpan&gt;</code> parallel to <code>code</code> (<code>spans[pc]</code> is the source of
<code>code[pc]</code>) plus <code>def_span</code>. <code>Program::files: Vec&lt;FileDesc &#123; name, base, std, line_starts &#125;&gt;</code> lets the VM side (<code>Program::file_at</code>,
<code>Program::line_col</code>, byte columns) locate positions without source text —
the basis for the planned <code>valo-vm</code> runner.</p>

<h2 id="25-span-flow">2.5 Span flow</h2>

<Diagram
  code={`
    flowchart LR
        L["lexer<br/>Token.span = chars"] --> P["parser<br/>Expr.span = lhs.span.to(rhs.span)<br/>(includes parentheses)"]
        P --> C["codegen<br/>emit(instr, span) → Proto.spans"]
        C --> V["VM error at pc-1<br/>→ TraceEntry.span"]
        V --> R["render_runtime<br/>SourceMap::line_col → file:line:col"]
  `}
/>

<p>Arithmetic instructions carry the span of the whole expression, so
<code>7 // (2 - 2)</code> is reported at its first column with the full expression
underlined. AST nodes also keep <code>op_span</code> where an error should point at
the operator.</p>

<h2 id="26-change-points">2.6 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>tab width in columns</td>
<td><code>SourceFile::line_col</code></td>
</tr>
<tr>
<td>point runtime errors at the operator</td>
<td><code>codegen.rs</code> <code>FuncState::expr</code>: pass <code>op_span</code> instead of <code>e.span</code> to <code>emit</code></td>
</tr>
<tr>
<td>file loading</td>
<td><code>modules.rs</code> (<code>Loader</code>); files enter via <code>SourceMap::add</code></td>
</tr>
</tbody></table>
