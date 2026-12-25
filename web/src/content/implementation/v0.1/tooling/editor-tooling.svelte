<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Editor tooling",
    nav: "12 · Editor tooling",
    order: 1,
    description:
      "VS Code extension, TextMate grammar, language server, position encodings, the re-indenting formatter and its routes (CLI, LSP, Prettier)",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>tooling/lsp/</code>, <code>tooling/vscode/</code>, <code>compiler/src/format.rs</code>, <code>tooling/prettier-plugin-valo/</code></p>

<p><strong>Abstract.</strong> Editor support has a syntactic layer (a TextMate grammar
and language configuration, evaluated by the editor without valo code)
and a semantic layer (a Language Server Protocol server that reuses the
compiler library, so editor diagnostics are exactly the compiler&#39;s).
A single formatter in Rust re-indents physical lines from the lexer&#39;s
layout tokens and verifies its output by re-lexing; the CLI, the language
server and a Prettier plugin are thin routes to it.</p>

<h2 id="121-architecture">12.1 Architecture</h2>

<Diagram
  code={`
    flowchart LR
        subgraph VSCode["VS Code"]
            TM["TextMate grammar<br/>syntaxes/valo.tmLanguage.json"]
            LC["language-configuration.json"]
            EXT["extension.js<br/>LanguageClient"]
            PR["Prettier extension"]
        end
        EXT -->|"LSP over stdio"| LSP["valo-lsp<br/>tooling/lsp"]
        EXT -->|"DAP over stdio"| DAP["valo-dap (§13)"]
        PR --> PP["prettier-plugin-valo"] -->|"spawn valo fmt --stdin"| CLI["valo"]
        LSP --> LIB["valo_compiler<br/>check_program, format"]
        CLI --> LIB
  `}
/>

<table>
<thead>
<tr>
<th>Layer</th>
<th>Knowledge</th>
<th>Mechanism</th>
<th>Files</th>
</tr>
</thead>
<tbody><tr>
<td>syntactic</td>
<td>appearance: highlighting, brackets, comments, auto-indent, folding</td>
<td>declarative JSON + regexes, in the editor</td>
<td><code>tooling/vscode/syntaxes/</code>, <code>language-configuration.json</code></td>
</tr>
<tr>
<td>semantic</td>
<td>meaning: diagnostics, hover, definition, signature help, completion, formatting</td>
<td>the compiler, in a separate process</td>
<td><code>tooling/lsp/</code> (crate <code>valo-lsp</code>)</td>
</tr>
</tbody></table>

<h2 id="122-vs-code-extension">12.2 VS Code extension</h2>

<p><code>tooling/vscode/package.json</code> contributes: language <code>valo</code> (<code>.vl</code>,
shebang <code>^#!.*\bvalo\b</code>), grammar <code>source.valo</code>, configuration defaults
for <code>[valo]</code> (<code>editor.tabSize: 2</code>, <code>insertSpaces: true</code>,
<code>detectIndentation: true</code>, <code>defaultFormatter: valo-lang.valo</code>), settings
(<code>valo.server.path</code>, <code>valo.trace.server</code>, <code>valo.debugger.path</code>,
<code>valo.trace.debugger</code>), commands (<code>valo.restartServer</code>, <code>valo.runFile</code>,
<code>valo.debugFile</code>), breakpoints and the <code>valo</code> debugger (§13.3).
Activation: <code>onLanguage:valo</code>, <code>onDebugResolve:valo</code>,
<code>onDebugDynamicConfigurations:valo</code>.</p>

<p><strong>Language configuration.</strong> Line comment <code>#</code>; bracket pairs,
auto-closing and surrounding pairs; <code>onEnterRules</code> indent after lines
ending in <code>:</code>, <code>=&gt;</code>, <code>~&gt;</code>, <code>=</code>, <code>as</code>, and after a <code>fn</code> header ending in
its return type (block bodies take no <code>:</code>); <code>folding.offSide: true</code>
(fold by indentation).</p>

<p><strong>TextMate grammar.</strong> Ordered regex rules assign conventional scope names
(<code>keyword.control</code>, <code>string.quoted.single</code>, <code>entity.name.function</code>,
<code>constant.numeric</code>, …); the theme maps scopes to colours.
<code>begin</code>/<code>end</code> regions nest: a string interpolation region includes
<code>source.valo</code>, so code inside <code>&#39;&#123;…&#125;&#39;</code> is highlighted. The grammar is a
per-line regex approximation without name resolution. Debug with <em>Developer: Inspect Editor Tokens and Scopes</em>.</p>

<p><strong>Client.</strong> <code>extension.js</code> creates a <code>LanguageClient</code>
(<code>vscode-languageclient</code>) for documents <code>&#123; language: &quot;valo&quot; &#125;</code>. Server
binary (<code>serverCommand</code> → <code>findBinary</code>): setting <code>valo.server.path</code>, else
<code>target/debug/valo-lsp</code> of an open valo checkout, else <code>valo-lsp</code> on
<code>PATH</code>. Protocol tracing: set the <em>Valo Language Server</em> output channel
log level to Trace and <code>valo.trace.server</code> to <code>verbose</code>.</p>

<h2 id="123-language-server">12.3 Language server</h2>

<p>Protocol essentials: JSON-RPC 2.0 over stdio with <code>Content-Length</code>
framing; requests (with <code>id</code>, one response) and notifications; feature
negotiation in <code>initialize</code>. The client sends full document text on every
change (<code>TextDocumentSyncKind::FULL</code>), since the disk copy is stale while
typing.</p>

<Code lang="text"
  code={`
     client                                         valo-lsp
       ── initialize ─────────────────────────────▶ main.rs (Connection::stdio)
       ◀── capabilities ─────────────────────────── server::capabilities
       ── textDocument/didOpen {uri, text} ───────▶ Server::handle_notification
                                                    → check_program (§0.1)
       ◀── textDocument/publishDiagnostics ──────── convert::diagnostic
       ── didChange {full text} ──────────────────▶ re-check all open documents
       ── hover / definition / signatureHelp / completion / formatting ─▶ Server::handle_request
       ── shutdown, exit
  `}
/>

<table>
<thead>
<tr>
<th>File (<code>tooling/lsp/src/</code>)</th>
<th>Role</th>
</tr>
</thead>
<tbody><tr>
<td><code>main.rs</code></td>
<td>stdio transport (<code>lsp_server::Connection::stdio</code>), handshake</td>
</tr>
<tr>
<td><code>server.rs</code></td>
<td>message loop, open documents (<code>HashMap</code> by URI), <code>capabilities</code>, <code>handle_request</code>, <code>handle_notification</code>, <code>publish</code>, <code>format_options</code></td>
</tr>
<tr>
<td><code>analysis.rs</code></td>
<td><code>Analysis</code>: hover, definition, signature help, completion</td>
</tr>
<tr>
<td><code>convert.rs</code></td>
<td>compiler <code>Diagnostic</code> → LSP <code>Diagnostic</code></td>
</tr>
<tr>
<td><code>line_index.rs</code></td>
<td>byte offset ↔ LSP position</td>
</tr>
<tr>
<td><code>uri.rs</code></td>
<td>file URI ↔ path</td>
</tr>
<tr>
<td><code>../tests/smoke.rs</code></td>
<td>editor-side protocol against <code>server::run</code> over <code>Connection::memory()</code></td>
</tr>
</tbody></table>

<p>Capabilities: full text sync, hover, definition, signature help (triggers
<code>(</code>, <code>,</code>, <code>=</code>), completion, document formatting. Libraries:
<code>lsp-server</code> (rust-analyzer&#39;s synchronous transport) and <code>lsp-types</code>; a
synchronous loop suffices because the compiler is synchronous and fast.</p>

<p><strong>Diagnostics.</strong> <code>server::check</code> builds a <code>SourceMap</code> from the buffer and
calls <code>check_program</code> — the same pipeline as <code>valo check</code> — inside
<code>catch_unwind</code>, so a compiler panic on half-typed code costs one round of
diagnostics, not the server. Every open document is re-checked as a main
file on each change (an edit may break importers); errors are grouped by
the file they are in (possibly an unopened import) and only changed lists
are published. <code>EditorLoader</code> prefers open buffers over disk. Library
search is as in §4.7 from the checked document, with the server&#39;s
<code>VALO_PATH</code> and no <code>--lib</code>.</p>

<p><strong>Analysis.</strong> <code>check_program</code> also returns the parsed modules and
<code>Resolved</code> (<code>Checked::resolved</code>, available despite name errors via
<code>resolve_all</code>); the server keeps the last error-free analysis per
document.</p>

<table>
<thead>
<tr>
<th>Request</th>
<th>Method</th>
<th>Basis</th>
</tr>
</thead>
<tbody><tr>
<td>hover</td>
<td><code>Analysis::hover</code></td>
<td><code>Resolved::uses</code> → <code>Res</code>; definition spans from <code>globals</code>/<code>locals</code>; <code>Sig::label</code> printed from source text; <code>##</code> doc lines above the definition; for built-ins that call a special method of a known-typed first argument (<code>len str int float get head last</code>, list built-ins via <code>iter</code>, <code>x in v</code>), the method from <code>Resolved::hooks</code> (<code>in_at</code> finds the <code>in</code> keyword)</td>
</tr>
<tr>
<td>definition</td>
<td><code>Analysis::definition</code></td>
<td><code>Use</code>, <code>GlobalInfo</code>, <code>DefInfo</code></td>
</tr>
<tr>
<td>signature help</td>
<td><code>Analysis::signature_help</code></td>
<td>token scan before the cursor (<code>open_call</code>), no tree needed</td>
</tr>
<tr>
<td>completion</td>
<td><code>Analysis::completion</code></td>
<td>same scan: keyword arguments of the open call</td>
</tr>
<tr>
<td>formatting</td>
<td><code>Server::formatting</code></td>
<td><code>format::format</code> (§12.5)</td>
</tr>
</tbody></table>

<p>When the current text differs from the analysed one, spans are stale, so
names are looked up by spelling in <code>Resolved::scopes</code>
(<code>Analysis::by_name</code>). Built-ins have no source; their docs come from the
std headers (<code>headers.rs</code>).</p>

<h2 id="124-position-encodings">12.4 Position encodings</h2>

<table>
<thead>
<tr>
<th>Text</th>
<th align="right">UTF-8 bytes</th>
<th align="right">chars</th>
<th align="right">UTF-16 units</th>
</tr>
</thead>
<tbody><tr>
<td><code>a</code></td>
<td align="right">1</td>
<td align="right">1</td>
<td align="right">1</td>
</tr>
<tr>
<td><code>ä</code></td>
<td align="right">2</td>
<td align="right">1</td>
<td align="right">1</td>
</tr>
<tr>
<td><code>😀</code></td>
<td align="right">4</td>
<td align="right">1</td>
<td align="right">2</td>
</tr>
</tbody></table>

<p>Compiler spans are byte offsets (§2); human columns count chars,
1-based; LSP positions are 0-based <code>(line, UTF-16 units)</code>. <code>LineIndex</code>
stores line starts, binary-searches the line, then sums
<code>char::len_utf16</code> (unit test <code>utf16_columns</code>). VS Code does not accept
UTF-8 position negotiation (LSP 3.17), hence the conversion.</p>

<h2 id="125-formatter">12.5 Formatter</h2>

<p>File: <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/format.rs" target="_blank" rel="noreferrer"><code>compiler/src/format.rs</code></a>;
<code>format(src, &amp;FormatOptions) -&gt; Result&lt;String, FormatError&gt;</code>.</p>

<table>
<thead>
<tr>
<th>Route</th>
<th>Invocation</th>
<th>Indent unit from</th>
<th>Unsupported setting</th>
</tr>
</thead>
<tbody><tr>
<td>CLI</td>
<td><code>valo fmt FILE|DIR…</code>, <code>--check</code>, <code>--stdin</code></td>
<td><code>--indent 2|4|tab</code> (default 2)</td>
<td>usage error, exit 64</td>
</tr>
<tr>
<td>LSP</td>
<td><em>Format Document</em> (<code>textDocument/formatting</code>)</td>
<td><code>FormattingOptions &#123; tabSize, insertSpaces &#125;</code> via <code>server::format_options</code> (<code>insertSpaces: false</code> → tab)</td>
<td>falls back to 2 spaces</td>
</tr>
<tr>
<td>Prettier</td>
<td><code>prettier --write</code></td>
<td><code>tabWidth</code>/<code>useTabs</code> via <code>fmtArgs</code></td>
<td>error naming allowed values</td>
</tr>
</tbody></table>

<p><strong>Algorithm: re-indentation of physical lines, not tree printing.</strong> The
lexer already encodes layout (<code>INDENT</code>/<code>DEDENT</code>), so each line&#39;s
indentation is recomputed from its block level and its text is copied
verbatim (comments and strings are never touched; long lines are not
wrapped).</p>

<ul>
<li>Lines inside brackets or starting with <code>|&gt;</code> keep their offset from the
logical line, split into <em>levels</em> (converted to the new unit) and
<em>alignment</em> (spaces): in a space-indented file whole multiples of the old
unit are levels; in a tab-indented file leading tabs are levels.</li>
<li>Comment lines move to the open level matching their column.</li>
<li>Indented <code>elif</code>/<code>else</code> chains (detected as an <code>INDENT</code> whose <code>DEDENT</code> is
followed by <code>INDENT elif</code>) are placed one unit deeper than the <code>if</code>,
their bodies two.</li>
<li>Normalised: block indentation, blank-line runs (to one; none at start or
end), trailing spaces, <code>\r\n</code>, final newline.</li>
</ul>

<p><strong>Safety invariant.</strong> The output is re-lexed and its token kinds
(including layout tokens) compared with the input&#39;s; equal token streams
parse to the same tree. A mismatch is <code>FormatError::Internal</code> (exit 70);
an input with lexical/syntax errors is refused (<code>FormatError::Syntax</code>);
an unsupported unit is <code>FormatError::Unsupported</code>. Supported units
(<code>IndentUnit::is_supported</code>): <code>Spaces(2)</code> (default), <code>Spaces(4)</code>, <code>Tab</code>
(tabs for levels, spaces for alignment). Any accepted input indentation
converts to any supported unit. <code>compiler/tests/fmt.rs</code> checks
tree preservation, idempotence and unit round trips over all repository
sources (§10.5).</p>

<h2 id="126-prettier-plugin">12.6 Prettier plugin</h2>

<p><code>tooling/prettier-plugin-valo</code> (Prettier 3): <code>languages</code> (<code>.vl</code> →
parser <code>valo</code>, VS Code id <code>valo</code>), an asynchronous <code>parse</code> that spawns
<code>valo fmt --stdin</code> and returns one node holding the formatted text, and a
printer that emits it. A valo error becomes an error with <code>loc</code>, so
Prettier shows a code frame.</p>

<table>
<thead>
<tr>
<th>Option considered</th>
<th>Trade-off</th>
</tr>
</thead>
<tbody><tr>
<td>reimplement in JavaScript</td>
<td>no binary needed; two formatters and two layout implementations drift</td>
</tr>
<tr>
<td>compile <code>format.rs</code> to WebAssembly</td>
<td>one source; extra build and wrapper to keep in step</td>
</tr>
<tr>
<td><strong>spawn <code>valo fmt --stdin</code></strong> (chosen)</td>
<td>one source, no build; one process per file (ms), <code>valo</code> must be on <code>PATH</code></td>
</tr>
</tbody></table>

<p>Setup: <code>npm install -D prettier ./tooling/prettier-plugin-valo</code>,
<code>.prettierrc</code> <code>&#123; &quot;plugins&quot;: [&quot;prettier-plugin-valo&quot;] &#125;</code>, and in VS Code
<code>&quot;[valo]&quot;: &#123; &quot;editor.defaultFormatter&quot;: &quot;esbenp.prettier-vscode&quot; &#125;</code> with
<code>prettier.documentSelectors: [&quot;**/*.vl&quot;]</code>.</p>

<h2 id="127-planned">12.7 Planned</h2>

<p>The <a href="https://github.com/jpetroff/valo/blob/main/notes/phase-8-backlog.md" target="_blank" rel="noreferrer">editor backlog</a> covers references, safe rename, outlines, scope-aware completion and field navigation. It also covers semantic tokens inside strings, quick fixes, inlay hints, range formatting, incremental workspace indexing and navigation into standard library sources. Coverage feedback, effect hints and test actions depend on diagnostics, metadata or targets supplied by the host.</p>

<h2 id="128-change-points">12.8 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>highlight new syntax</td>
<td><code>tooling/vscode/syntaxes/valo.tmLanguage.json</code> + <code>samples/showcase.vl</code></td>
</tr>
<tr>
<td>Enter/indent/bracket behaviour</td>
<td><code>tooling/vscode/language-configuration.json</code></td>
</tr>
<tr>
<td>new LSP feature</td>
<td><code>server.rs</code> → <code>capabilities</code>, <code>Server::handle_request</code>; <code>analysis.rs</code></td>
</tr>
<tr>
<td>editor rendering of errors</td>
<td><code>tooling/lsp/src/convert.rs</code></td>
</tr>
<tr>
<td>server binary discovery</td>
<td><code>extension.js</code> → <code>serverCommand</code>, <code>findBinary</code></td>
</tr>
<tr>
<td>formatter rules</td>
<td><code>compiler/src/format.rs</code> (module docs list the rules)</td>
</tr>
<tr>
<td>editor tab settings → formatter</td>
<td><code>server.rs</code> → <code>format_options</code></td>
</tr>
<tr>
<td>Prettier options → flags</td>
<td><code>tooling/prettier-plugin-valo/index.mjs</code> → <code>fmtArgs</code></td>
</tr>
<tr>
<td>build, install, package</td>
<td><a href="https://github.com/jpetroff/valo/blob/main/tooling/README.md" target="_blank" rel="noreferrer"><code>tooling/README.md</code></a></td>
</tr>
</tbody></table>
