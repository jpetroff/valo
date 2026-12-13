<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Rust idioms used in this codebase",
    nav: "1 · Rust idioms",
    order: 9,
    description:
      "Rust features whose use is a design decision (Rc, trait objects, exhaustive matches, opcodes! macro); headings referenced by source-file guides",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code } from '$lib/docs/widgets'
</script>

<p><strong>Abstract.</strong> The implementation is safe Rust 2024 (<code>unsafe_code = &quot;forbid&quot;</code>, MSRV 1.85). This appendix lists the idioms whose use is a
design decision rather than incidental, with the place they matter. Source
files reference these headings in their <code>//!</code> guides (e.g. &quot;<em>Pattern
matching</em>&quot;); <code>// RUST:</code> comments explain idioms at their point of use.</p>

<h2 id="cargo-crates-and-workspaces">Cargo, crates and workspaces</h2>

<p>Four crates in one workspace (<code>compiler</code>, <code>vm</code>, <code>tooling/lsp</code>,
<code>tooling/dap</code>), one <code>Cargo.lock</code>, one <code>target/</code>. Dependency versions are
declared once in <code>[workspace.dependencies]</code>; crates opt in with
<code>name.workspace = true</code>. Package names use <code>-</code>, paths use <code>_</code>
(<code>valo-vm</code> → <code>valo_vm</code>).</p>

<Code lang="bash"
  code={`
    cargo build --workspace
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all
    cargo doc --workspace --no-deps --open
    cargo run -q --bin valo -- file.vl --echo
  `}
/>

<h2 id="modules-and-use">Modules and use</h2>

<p>One module per file, declared in <code>lib.rs</code> (<code>pub mod lexer;</code>). Items are
private unless <code>pub</code>/<code>pub(crate)</code> (e.g. <code>vm::Frame</code> is <code>pub(crate)</code> so
<code>debug.rs</code> can read it).</p>

<h2 id="structs">Structs</h2>

<p>Newtypes give distinct index types: <code>NodeId(u32)</code>, <code>TypeId(u32)</code>,
<code>NativeId(u16)</code>, <code>Instr(u32)</code> (<code>#[repr(transparent)]</code>). Builders consume
and return <code>self</code>: <code>Diagnostic::new(..).label(..).help(..)</code>,
<code>ProtoBuilder::new(..).op(..).program()</code>.</p>

<h2 id="enums">Enums</h2>

<p>Tagged unions model every tree and value: <code>TokenKind</code>, <code>ExprKind</code>,
<code>Value</code>, <code>Type</code>, <code>Const</code>. <code>#[repr(u8)]</code> on <code>OpCode</code> fixes the opcode byte.</p>

<h2 id="pattern-matching">Pattern matching</h2>

<p><code>match</code> must be exhaustive, so adding a variant to <code>ExprKind</code>, <code>Value</code> or
<code>OpCode</code> makes the compiler list every site to update. Guards implement
maximal munch in the lexer (<code>&#39;*&#39; if two(self, &quot;**&quot;) =&gt; …</code>). <code>let … else</code>
and <code>if let</code>/<code>while let</code> are used for cursor loops.</p>

<h2 id="option-and-result">Option and Result</h2>

<p>No exceptions, no panics on user input. Stages return
<code>Result&lt;T, Vec&lt;Diagnostic&gt;&gt;</code>; the VM returns <code>Result&lt;Value, RuntimeError&gt;</code>
and propagates with <code>?</code>. The parser uses <code>type PResult&lt;T&gt; = Result&lt;T, Failed&gt;</code> where <code>Failed</code> carries no data (the diagnostic is already
recorded). <code>expect</code> is reserved for internal invariants.</p>

<h2 id="errors-and-panics">Errors and panics</h2>

<p>A panic is a bug, never a user error. Where a bug must not take down a
long-running process, the call is isolated with <code>std::panic::catch_unwind</code>
(LSP <code>server::check</code>; the DAP program thread, whose panic becomes an exit
code). Library error types implement <code>Display</code> + <code>std::error::Error</code>
(<code>FormatError</code>; <code>RuntimeError</code> via <code>thiserror</code>).</p>

<h2 id="collections">Collections</h2>

<p><code>Vec&lt;T&gt;</code> (stacks: indent stack, frames, registers), <code>HashMap</code> (side tables
keyed by <code>NodeId</code>/<code>Span</code>), <code>IndexMap</code> (valo dicts, insertion-ordered),
<code>binary_search</code> on sorted line-start tables, <code>slice::chunk_by</code> for runs.</p>

<h2 id="ownership-and-borrowing">Ownership and borrowing</h2>

<p><code>Box&lt;Expr&gt;</code> for recursive AST nodes. <code>FuncState::finish(self)</code> consumes
its state. Borrow-checker constraint visible in <code>Vm::execute</code>: the running
<code>Rc&lt;Proto&gt;</code> is cloned before <code>self</code> is borrowed mutably.</p>

<h2 id="lifetimes">Lifetimes</h2>

<p>Borrowing structs: <code>Lexer&lt;&#39;a&gt; &#123; src: &amp;&#39;a str &#125;</code>, <code>Vm&lt;&#39;h&gt; &#123; host: &amp;&#39;h mut dyn Host, hook: Option&lt;&amp;&#39;h mut dyn DebugHook&gt; &#125;</code>. <code>&amp;&#39;static str</code> for error
codes and native names baked into the binary.</p>

<h2 id="rc-shared-ownership">Rc shared ownership</h2>

<p>All heap values (<code>Str</code>, <code>List</code>, <code>Dict</code>, <code>Closure</code>, …) are <code>Rc</code>, which is
sound because values are immutable and acyclic (D3). <code>Rc::make_mut</code>
implements in-place update of unshared lists and <code>ErrVal</code> histories.
<code>Rc&lt;str&gt;</code> for names copied into every trace entry. <code>Rc</code> is <code>!Send</code>: the
debugger compiles and runs the program on one thread (§13.4).</p>

<h2 id="traits-impl-and-derive">Traits, impl and derive</h2>

<p><code>Host</code> and <code>DebugHook</code> are trait objects (<code>&amp;mut dyn Host</code>), giving
<code>StdHost</code>/<code>TestHost</code>/<code>DapHost</code> and the DAP hook. <code>Loader</code> abstracts file
access (<code>DiskLoader</code>, <code>NoLoader</code>, the LSP&#39;s <code>EditorLoader</code>).
<code>From&lt;Span&gt; for SrcSpan</code>, <code>TryFrom&lt;u8&gt; for OpCode</code>. Derives used:
<code>Debug, Clone, Copy, PartialEq, Eq, Hash, Default</code>, plus
<code>thiserror::Error</code> and <code>clap::Parser</code>/<code>Subcommand</code>/<code>ValueEnum</code>. <code>Value</code>
implements <code>Clone</code> by hand so that scalar clones are a tag test and a copy.</p>

<h2 id="closures-and-iterators">Closures and iterators</h2>

<p>Iterator chains for trace construction and table building
(<code>frames.iter().rev().map(..).collect()</code>); closures for lazy error
construction (<code>checked_add(y).ok_or_else(ovf)</code>).</p>

<h2 id="strings-and-characters">Strings and characters</h2>

<p>Text is UTF-8; slicing is by byte offset and panics inside a code point,
hence spans store byte offsets and the lexer advances by <code>len_utf8()</code>
(guarded by a property test, §10.3). Columns for humans count <code>char</code>s;
LSP columns count UTF-16 units (§12.4).</p>

<h2 id="integer-types-and-casts">Integer types and casts</h2>

<table>
<thead>
<tr>
<th>Type</th>
<th>Used for</th>
</tr>
</thead>
<tbody><tr>
<td><code>i64</code></td>
<td>valo <code>int</code></td>
</tr>
<tr>
<td><code>u8</code></td>
<td>opcode, register operands</td>
</tr>
<tr>
<td><code>u16</code> / <code>i16</code></td>
<td><code>Bx</code> / <code>sBx</code> operands, constant and global indices</td>
</tr>
<tr>
<td><code>u32</code></td>
<td>instructions, source positions</td>
</tr>
<tr>
<td><code>usize</code></td>
<td>indices into <code>Vec</code>s and strings</td>
</tr>
</tbody></table>

<p><code>as</code> only where the range is known; <code>try_from</code> otherwise. VM integer
arithmetic uses <code>checked_*</code> exclusively (debug-build <code>+</code> would panic).</p>

<h2 id="macros">Macros</h2>

<p><code>opcodes! &#123; NAME = n, FORMAT; … &#125;</code> (<code>vm/src/opcode.rs</code>, <code>macro_rules!</code>)
generates <code>OpCode</code>, <code>OpCode::ALL</code>, <code>name</code>, <code>format</code> and <code>TryFrom&lt;u8&gt;</code> from
one list.</p>

<h2 id="tests">Tests</h2>

<p><code>#[cfg(test)] mod tests</code> per file; integration tests in <code>*/tests/</code>;
<code>insta::assert_snapshot!</code>; <code>proptest!</code>; doctests in <code>///</code> blocks (§10).</p>

<h2 id="doc-comments-and-attributes">Doc comments and attributes</h2>

<p><code>//!</code> file guides (purpose, pipeline position, change table, idioms used),
<code>///</code> item docs, <code>// EXTEND:</code> extension points
(<code>grep -rn EXTEND compiler/src vm/src</code>).</p>
