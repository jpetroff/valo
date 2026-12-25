<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Overview",
    nav: "0 · Overview",
    order: 1,
    description:
      "Pipeline, crate boundaries, workspace layout, global design decisions, implementation status",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>compiler/src/lib.rs</code></p>

<p><strong>Abstract.</strong> valo is a strict, immutable, expression-oriented scripting
language with Python-like layout and Rust-like error values. It is
implemented as a single-pass compiler from source to 32-bit register
bytecode (after Lua 5) and an interpreter over a reference-counted value
stack. This section fixes the architecture, crate boundaries and the
global design decisions; §2–§9 follow one program through the pipeline,
§10–§13 cover verification and tooling.</p>

<p>The language itself is specified in <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer"><code>../lang/README.md</code></a>.
See the <a href="https://github.com/jpetroff/valo/blob/main/notes/architecture.md" target="_blank" rel="noreferrer">architecture notes</a>, <a href="https://github.com/jpetroff/valo/blob/main/notes/decisions.md" target="_blank" rel="noreferrer">syntax decisions</a> and <a href="https://github.com/jpetroff/valo/blob/main/docs/impl/11-roadmap.md" target="_blank" rel="noreferrer">roadmap</a>.</p>

<h2 id="01-pipeline">0.1 Pipeline</h2>

<Diagram
  code={`
    flowchart LR
        src["source text<br/>(SourceMap)"] --> lex["lexer<br/>lexer.rs"]
        lex -->|"Vec#lt;Token#gt;"| parse["parser<br/>parser.rs"]
        parse -->|"ast::Program"| des["desugar<br/>desugar.rs"]
        des --> mods["module loader<br/>modules.rs"]
        mods -->|"Vec#lt;Module#gt;<br/>(dependency order)"| res["resolver<br/>resolve.rs"]
        res -->|"Resolved<br/>(side tables by NodeId)"| cg["codegen<br/>codegen.rs"]
        cg -->|"chunk::Program"| vm["VM<br/>vm.rs"]
        vm --> host["Host<br/>host.rs"]
        lex & parse & mods & res & cg -.->|"Vec#lt;Diagnostic#gt;"| diag["diagnostic.rs<br/>render"]
        vm -.->|"RuntimeError"| diag
  `}
/>

<table>
<thead>
<tr>
<th>Stage</th>
<th>Input → output</th>
<th>Entry point</th>
<th>Section</th>
</tr>
</thead>
<tbody><tr>
<td>lex</td>
<td><code>&amp;SourceFile</code> → <code>Lexed &#123; tokens, diags &#125;</code></td>
<td><code>lexer::lex_file</code></td>
<td>§3</td>
</tr>
<tr>
<td>parse</td>
<td><code>&amp;[Token]</code> → <code>(ast::Program, diags)</code></td>
<td><code>parser::parse</code></td>
<td>§4</td>
</tr>
<tr>
<td>desugar</td>
<td><code>ast::Program</code> → <code>ast::Program</code> (pipes, partials, comprehensions, <code>in</code>, text ops, slices, formats)</td>
<td><code>desugar::desugar</code></td>
<td>§4.5</td>
</tr>
<tr>
<td>load</td>
<td>main key + <code>Loader</code> → <code>Vec&lt;Module&gt;</code> (topologically sorted)</td>
<td><code>modules::load</code></td>
<td>§4.7</td>
</tr>
<tr>
<td>resolve</td>
<td><code>&amp;[Module]</code> → <code>Resolved</code></td>
<td><code>resolve::resolve</code> / <code>resolve_all</code></td>
<td>§6.2</td>
</tr>
<tr>
<td>codegen</td>
<td>modules + <code>Resolved</code> → <code>chunk::Program</code></td>
<td><code>codegen::compile</code></td>
<td>§6</td>
</tr>
<tr>
<td>execute</td>
<td><code>&amp;Program</code> → <code>Result&lt;Value, RuntimeError&gt;</code></td>
<td><code>Vm::run</code></td>
<td>§7</td>
</tr>
</tbody></table>

<p>The pipeline (<code>compiler/src/lib.rs</code>) is staged: each stage processes all
files and collects all diagnostics; the pipeline stops after the first
stage that produced any (§8.3).</p>

<Code lang="rust"
  code={`
    pub fn parse_source(sm: &SourceMap) -> Result<ast::Program, Vec<Diagnostic>>;          // main file only
    pub fn compile_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader,
                           opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;        // + imports
    pub fn compile_modules(modules: &[Module], sm: &SourceMap,
                           opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;        // pre-loaded
    pub fn compile_source(sm: &SourceMap, opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>; // single file, NoLoader
    pub fn check_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Checked; // LSP: keeps Resolved despite errors
  `}
/>

<h3 id="worked-example">Worked example</h3>

<p>Source <code>ex.vl</code>:</p>

<Code lang="text"
  code={`
    (1 + 2) * 3
    -2 ** 2
  `}
/>

<table>
<thead>
<tr>
<th>Stage</th>
<th>Output (real, <code>valo check ex.vl --dump …</code>)</th>
</tr>
</thead>
<tbody><tr>
<td>tokens</td>
<td><code>0..1 (</code>, <code>1..2 1</code>, <code>3..4 +</code>, <code>5..6 2</code>, <code>6..7 )</code>, <code>8..9 *</code>, <code>10..11 3</code>, <code>11..12 NEWLINE</code>, <code>12..13 -</code>, <code>13..14 2</code>, <code>15..17 **</code>, <code>18..19 2</code>, <code>19..20 NEWLINE</code>, <code>20..20 EOF</code></td>
</tr>
<tr>
<td>ast</td>
<td><code>(expr (* (+ 1 2) 3))</code>, <code>(expr (neg (** 2 2)))</code></td>
</tr>
</tbody></table>

<Code lang="text"
  code={`
    function <main> arity=0 regs=2 consts=0 protos=0   ; ex.vl:1:1
      0000  [1:2]   LOADI     0 1
      0001  [1:6]   LOADI     1 2
      0002  [1:1]   ADD       0 0 1
      0003  [1:11]  LOADI     1 3
      0004  [1:1]   MUL       0 0 1
      0005  [1:1]   TRY       0 0 1        lenient TRY after every top-level line (§6.9)
      0006  [2:2]   LOADI     0 2
      0007  [2:7]   LOADI     1 2
      0008  [2:2]   POW       0 0 1
      0009  [2:1]   NEG       0 0
      0010  [2:1]   TRY       0 0 1
      0011  [3:1]   LOADUNIT  0
      0012  [3:1]   RETURN    0
    constants: (none)
  `}
/>

<p><code>valo ex.vl --echo</code> additionally emits <code>ECHO 0</code> after each expression
line; <code>--trace-exec</code> prints one line per executed instruction to stderr
(<code>[&lt;main&gt;] 0002 ADD 0 0 1 | R[0]=3</code>).</p>

<h2 id="02-workspace-layout">0.2 Workspace layout</h2>

<Code lang="text"
  code={`
    valo/
    ├── Cargo.toml          workspace: 4 crates, shared [workspace.dependencies], unsafe_code = "forbid"
    ├── compiler/           valo-compiler: library valo_compiler + binary \`valo\`
    │   ├── src/
    │   │   ├── lib.rs        pipeline (parse_source, compile_program, check_program, …)
    │   │   ├── main.rs       CLI (§9)
    │   │   ├── span.rs       Span, SourceFile, SourceMap (§2)
    │   │   ├── token.rs      TokenKind, Keyword (§3)
    │   │   ├── lexer.rs      lex, lex_file, dump (§3)
    │   │   ├── ast.rs        Program, Item, Expr/ExprKind, TypeExpr, Pattern (§4)
    │   │   ├── parser.rs     parse, parse_std (§4)
    │   │   ├── desugar.rs    syntax rewrites (§4.5)
    │   │   ├── modules.rs    load, Loader, DiskLoader, Libraries (§4.7)
    │   │   ├── headers.rs    std/*.vl: built-in and std-module headers (§7.8)
    │   │   ├── std/          bool dict env float fs int io json list prelude regex str tree tty tuple .vl
    │   │   ├── resolve.rs    names, captures, call plans, known types (§6.2)
    │   │   ├── types.rs      TypeExpr → chunk::Type lowering (§6.10)
    │   │   ├── overload.rs   overload families, Kinds (§6.11)
    │   │   ├── pattern.rs    match reachability (§6.12)
    │   │   ├── codegen.rs    compile, FuncState (§6)
    │   │   ├── diagnostic.rs Diagnostic, E_CODES, render, render_runtime (§8)
    │   │   ├── format.rs     source formatter (§12.5)
    │   │   └── snapshots/    insta snapshots (§10.2)
    │   └── tests/          golden.rs + golden/, cli.rs, codes.rs, fmt.rs, host.rs, tty.rs, term.rs, prompt.rs, guide.rs, smoke.rs, common/
    ├── vm/                 valo-vm: library valo_vm + binary \`valo-vm\`
    │   └── src/
    │       ├── opcode.rs     OpCode (opcodes! macro), Instr (§5.1)
    │       ├── chunk.rs      Proto, Program, Const, Type, TypeDesc, ProtoBuilder (§5.3)
    │       ├── disasm.rs     disassemble (§5.5)
    │       ├── value.rs      Value, Closure, ErrVal, Obj, Dict, Key (§7.2)
    │       ├── vm.rs         Vm, Frame, execute, arith, find_mismatch (§7)
    │       ├── signature.rs  fn_fits, TypeEnv (§7.5)
    │       ├── builtins.rs   NATIVES table (§7.8)
    │       ├── text.rs       text operators, text patterns; format.rs: format specs
    │       ├── json.rs       std module json natives
    │       ├── host.rs       Host, StdHost, TestHost (§7.9)
    │       ├── tty.rs        key decoding, raw mode, text width
    │       ├── debug.rs      DebugHook, VmView, LineTable (§13)
    │       ├── error.rs      RuntimeError, ErrorKind (§8.4); suggest.rs: did-you-mean
    │       └── bin/valo-vm.rs placeholder binary
    ├── tooling/            lsp/ (valo-lsp), dap/ (valo-dap), vscode/, prettier-plugin-valo/ (§12, §13)
    ├── libs/               extension libraries in valo: term, layout, prompt (guide: libs/README.md)
    ├── examples/           sample programs
    └── docs/               impl/ (this paper), lang/ (language manual)
  `}
/>

<h2 id="03-crate-dependencies">0.3 Crate dependencies</h2>

<Diagram
  code={`
    flowchart BT
        compiler["valo-compiler"] --> vm["valo-vm"]
        lsp["valo-lsp"] --> compiler
        dap["valo-dap"] --> compiler
        dap --> vm
  `}
/>

<p>The VM crate has no dependency on the compiler. Consequently the bytecode
format (<code>opcode.rs</code>, <code>chunk.rs</code>) lives in the VM crate and the compiler
imports it; <code>Span</code> (compiler) and <code>SrcSpan</code> (VM) are distinct types with
<code>From</code> conversions. This lets the VM build independently of the compiler.</p>

<p>Third-party crates: <code>thiserror</code>, <code>ariadne</code> (diagnostic rendering), <code>clap</code>
(CLI), <code>indexmap</code> (ordered dicts), <code>regex</code>/<code>regex-syntax</code>, <code>serde</code>/
<code>serde_json</code> (std <code>json</code>, LSP/DAP messages), <code>rustix</code> (termios),
<code>unicode-width</code>, <code>lsp-server</code>/<code>lsp-types</code>; tests: <code>insta</code>, <code>proptest</code>,
<code>pretty_assertions</code>. MSRV 1.85, edition 2024.</p>

<h2 id="04-global-design-decisions">0.4 Global design decisions</h2>

<table>
<thead>
<tr>
<th>Decision</th>
<th>Rejected alternative</th>
<th>Rationale (plan ref.)</th>
</tr>
</thead>
<tbody><tr>
<td>hand-written lexer with layout tokens</td>
<td>generator (<code>logos</code>)</td>
<td>INDENT/DEDENT and string modes need custom state; error quality</td>
</tr>
<tr>
<td>recursive descent + Pratt expressions</td>
<td>LR generator (<code>lalrpop</code>, <code>pest</code>)</td>
<td>error messages and recovery; precedence as a table</td>
</tr>
<tr>
<td>AST → bytecode in one pass, no IR</td>
<td>ANF/SSA IR</td>
<td>Direct code generation keeps the pipeline short (D1). See I09 for the optimization study.</td>
</tr>
<tr>
<td>register VM (Lua 5)</td>
<td>stack VM</td>
<td>fewer instructions and copies</td>
</tr>
<tr>
<td>fixed 32-bit instructions, byte-aligned fields</td>
<td>variable-length encoding; Lua&#39;s 7/8/9-bit fields</td>
<td>trivial decode, readable hex (D2)</td>
</tr>
<tr>
<td><code>Rc</code> + immutable values, no tracing GC</td>
<td>tracing GC</td>
<td>immutable values in a strict language cannot form cycles (D3)</td>
</tr>
<tr>
<td>closures capture by copy</td>
<td>Lua open upvalues</td>
<td>bindings are immutable; no <code>CLOSE</code>, no <code>RefCell</code> (D5)</td>
</tr>
<tr>
<td>checked integer arithmetic</td>
<td>wrapping</td>
<td>silent overflow is a bug source (D8)</td>
</tr>
<tr>
<td>Python <code>//</code>, <code>%</code> floor semantics; no implicit int/float mixing except <code>/</code></td>
<td>C/Rust truncation; implicit promotion</td>
<td>target users; explicitness (D9, D10)</td>
</tr>
<tr>
<td>all effects through one <code>Host</code> trait</td>
<td>direct <code>std::io</code></td>
<td>Tests, the browser and the debugger supply their own hosts.</td>
</tr>
<tr>
<td>errors as values (<code>ok</code>/<code>err</code>, <code>?</code>) with origin and propagation sites</td>
<td>exceptions</td>
<td>Zig-style error return traces (Q21)</td>
</tr>
<tr>
<td>annotations checked at run time (<code>CHECKTYPE</code>) plus compile-time checks of literals and known types</td>
<td>runtime checks alone</td>
<td>Known mismatches can be caught before execution. Runtime checks handle values whose types depend on the input.</td>
</tr>
</tbody></table>

<h2 id="05-implementation-status">0.5 Implementation status</h2>

<p>All MVP milestones (M0–M10) and the post-MVP stages I0–I4 (modules),
O1–O3 (overloads, <code>match</code>, clauses), C0–C4 (tuples, dicts, records,
classes, methods, std <code>json</code>), A1–A3 (<code>@tail</code>, <code>@acc</code>, own-call loops),
F1–F3 (function types), T1–T5 (text operators, regex, slices, text
patterns, formats), L1–L4/L6 (libraries, <code>env</code>, <code>tty</code>) and X1–X5 (special
methods, generic <code>def</code>, std <code>tree</code>) are implemented. Milestone-to-component
mapping and open work: §11.</p>
