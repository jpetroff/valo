<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "valo implementation",
    nav: "Introduction",
    description:
      "How the valo compiler, virtual machine and editor tooling are built, following one program through the pipeline.",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink } from '$lib/docs/widgets'
</script>

<p>A technical description of how the valo compiler, virtual machine and
editor tooling are built, as implemented on this branch. The language
itself is specified in <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer"><code>../lang/README.md</code></a>.
Sections follow one program through the pipeline (§2–§9), then cover
verification, history and tooling.</p>

<table>
<thead>
<tr>
<th>§</th>
<th>Section</th>
<th>Abstract</th>
<th>Main code</th>
</tr>
</thead>
<tbody><tr>
<td>0</td>
<td><DocLink to="overview">Overview</DocLink></td>
<td>Pipeline, crate boundaries, workspace layout, global design decisions, implementation status</td>
<td><code>compiler/src/lib.rs</code></td>
</tr>
<tr>
<td>1</td>
<td><DocLink to="appendix/rust-idioms">Appendix: Rust idioms</DocLink></td>
<td>Rust features whose use is a design decision (Rc, trait objects, exhaustive matches, <code>opcodes!</code> macro); headings referenced by source-file guides</td>
<td>—</td>
</tr>
<tr>
<td>2</td>
<td><DocLink to="pipeline/source-text-and-spans">Source positions and spans</DocLink></td>
<td>Half-open byte spans in one multi-file position space; line index; <code>SrcSpan</code> in bytecode</td>
<td><code>compiler/src/span.rs</code>, <code>vm/src/chunk.rs</code></td>
</tr>
<tr>
<td>3</td>
<td><DocLink to="pipeline/lexical-analysis">Lexical analysis</DocLink></td>
<td>Hand-written scanner with layout tokens (offside rule), deferred NEWLINE for pipe continuation, moded string lexing, E00xx</td>
<td><code>compiler/src/lexer.rs</code>, <code>token.rs</code></td>
</tr>
<tr>
<td>4</td>
<td><DocLink to="pipeline/syntax-analysis">Syntax analysis, desugaring, modules</DocLink></td>
<td>AST; recursive descent + Pratt binding-power table; line-granular recovery; desugaring rewrites; module loading in dependency order; library search</td>
<td><code>parser.rs</code>, <code>ast.rs</code>, <code>desugar.rs</code>, <code>modules.rs</code></td>
</tr>
<tr>
<td>5</td>
<td><DocLink to="pipeline/bytecode-format">Bytecode format</DocLink></td>
<td>32-bit instruction encoding, the 51-opcode instruction set, <code>Proto</code>/<code>Program</code> layout, constant pool, disassembly format</td>
<td><code>vm/src/opcode.rs</code>, <code>chunk.rs</code>, <code>disasm.rs</code></td>
</tr>
<tr>
<td>6</td>
<td><DocLink to="pipeline/code-generation">Name resolution and code generation</DocLink></td>
<td>Resolver side tables; stack register allocation; jumps with backpatching; calls, keywords, tail calls, own-call loops; closures by copy; type checks; overload dispatchers; <code>match</code></td>
<td><code>resolve.rs</code>, <code>codegen.rs</code>, <code>types.rs</code>, <code>overload.rs</code>, <code>pattern.rs</code></td>
</tr>
<tr>
<td>7</td>
<td><DocLink to="pipeline/virtual-machine">Virtual machine</DocLink></td>
<td>Frame/stack layout, values, dispatch loop, arithmetic and comparison semantics, type checks, calls and callbacks, special-method hooks, built-ins, std modules, <code>Host</code>, terminal</td>
<td><code>vm/src/vm.rs</code>, <code>value.rs</code>, <code>builtins.rs</code>, <code>host.rs</code>, <code>tty.rs</code></td>
</tr>
<tr>
<td>8</td>
<td><DocLink to="pipeline/errors-and-diagnostics">Errors and diagnostics</DocLink></td>
<td>Error flow, the full E/R code catalogue, rendering, stack traces, errors as values with origin and <code>?</code> trail, exit codes</td>
<td><code>compiler/src/diagnostic.rs</code>, <code>vm/src/error.rs</code></td>
</tr>
<tr>
<td>9</td>
<td><DocLink to="pipeline/driver-and-cli">Driver and CLI</DocLink></td>
<td><code>valo FILE</code>, <code>valo check</code>, <code>valo fmt</code>, <code>--version</code>, flags, output routing, control flow, library API</td>
<td><code>compiler/src/main.rs</code></td>
</tr>
<tr>
<td>10</td>
<td><DocLink to="project/verification">Verification</DocLink></td>
<td>Unit, snapshot, property, golden, CLI/formatter, pseudo-terminal tests; error-code coverage</td>
<td><code>compiler/tests/</code>, <code>#[cfg(test)]</code> modules</td>
</tr>
<tr>
<td>11</td>
<td><DocLink to="project/roadmap">Milestones and roadmap</DocLink></td>
<td>Completed milestones, planned work and extension recipes</td>
<td><a href="https://github.com/jpetroff/valo/blob/main/notes/phase-8-backlog.md" target="_blank" rel="noreferrer">Active backlog</a></td>
</tr>
<tr>
<td>12</td>
<td><DocLink to="tooling/editor-tooling">Editor tooling</DocLink></td>
<td>VS Code extension, TextMate grammar, language server, position encodings, the re-indenting formatter and its routes (CLI, LSP, Prettier)</td>
<td><code>tooling/lsp/</code>, <code>tooling/vscode/</code>, <code>compiler/src/format.rs</code>, <code>tooling/prettier-plugin-valo/</code></td>
</tr>
<tr>
<td>13</td>
<td><DocLink to="tooling/debugger">Debugger</DocLink></td>
<td>In-process DAP adapter, VM debug hook and view, line starts, stepping, variables from register live ranges, stop on error</td>
<td><code>tooling/dap/</code>, <code>vm/src/debug.rs</code></td>
</tr>
<tr>
<td>14</td>
<td><DocLink to="runtime/tasks-and-processes">Tasks and processes</DocLink></td>
<td>Worker VMs on OS threads, portable copies of values and of the program, structured end, shared host, <code>$(…)</code>/<code>$&amp;(…)</code> from lexer to <code>process.rs</code></td>
<td><code>vm/src/task.rs</code>, <code>portable.rs</code>, <code>process.rs</code></td>
</tr>
<tr>
<td>15</td>
<td><DocLink to="runtime/state-loops">State loops</DocLink></td>
<td><code>@state</code> and <code>state&lt;T&gt;</code>, frames over a <code>Driver</code>, the VM&#39;s driver, <code>on</code>, sources and tasks, child loops, tooling</td>
<td><code>vm/src/state_loop.rs</code>, <code>vm/src/state.rs</code>, <code>compiler/src/codegen.rs</code> (<code>with_loop</code>)</td>
</tr>
</tbody></table>

<h2 id="source-conventions">Source conventions</h2>

<ul>
<li>Every <code>.rs</code> file starts with a <code>//!</code> guide: purpose, pipeline position,
<em>where to change things</em> table, Rust idioms used (headings of §1). Its
&quot;Textbook chapter&quot; line names the section of this paper.</li>
<li><code>// RUST:</code> explains a Rust idiom at its use; <code>// EXTEND:</code> marks an
extension point (<code>grep -rn EXTEND compiler/src vm/src</code>).</li>
<li><code>cargo doc --workspace --no-deps --open</code> renders <code>///</code> and <code>//!</code> docs.</li>
</ul>

<h2 id="related-documents">Related documents</h2>

<ul>
<li><a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer"><code>../lang/</code></a> — language manual and grammar.</li>
<li><a href="https://github.com/jpetroff/valo/blob/main/libs/README.md" target="_blank" rel="noreferrer"><code>../../libs/README.md</code></a> — extension libraries
(<code>term</code>, <code>layout</code>, <code>prompt</code>).</li>
<li><a href="https://github.com/jpetroff/valo/blob/main/tooling/README.md" target="_blank" rel="noreferrer"><code>../../tooling/README.md</code></a> — build, install and
package the editor tools.</li>
<li><a href="https://github.com/jpetroff/valo/blob/main/notes/README.md" target="_blank" rel="noreferrer">Phase index</a> and <a href="https://github.com/jpetroff/valo/blob/main/notes/decisions.md" target="_blank" rel="noreferrer">syntax decisions</a>.</li>
</ul>
