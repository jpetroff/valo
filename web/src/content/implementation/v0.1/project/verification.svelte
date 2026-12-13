<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Verification",
    nav: "10 · Verification",
    order: 1,
    description:
      "Unit, snapshot, property, golden, CLI/formatter, pseudo-terminal tests; error-code coverage",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>compiler/tests/</code>, <code>#[cfg(test)]</code> modules</p>

<p><strong>Abstract.</strong> Correctness is established by five complementary test
layers: unit tests beside the code, insta snapshot tests of intermediate
representations, proptest properties, end-to-end golden tests of the real
binary (the main regression suite, 574 programs), and process-level tests
with a pseudo-terminal. A meta-test guarantees every error code is
exercised. The acceptance gate for a milestone is all tests, clippy with
<code>-D warnings</code> and <code>cargo fmt --check</code> passing.</p>

<Code lang="bash"
  code={`
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --check
  `}
/>

<p>Doctests (<code>ProtoBuilder</code>, <code>Diagnostic::new</code>) run as part of <code>cargo test</code>.</p>

<h2 id="101-layers">10.1 Layers</h2>

<table>
<thead>
<tr>
<th>Layer</th>
<th>Location</th>
<th>Catches</th>
</tr>
</thead>
<tbody><tr>
<td>unit</td>
<td><code>#[cfg(test)] mod tests</code> per file</td>
<td>local logic: opcode numbering and extremes, line index, column counting, layout cases, recovery, constant dedup, E0301, VM semantics via <code>ProtoBuilder</code> + <code>TestHost</code> (no compiler)</td>
</tr>
<tr>
<td>snapshot</td>
<td><code>compiler/src/snapshots/*.snap</code></td>
<td>unintended changes of token dumps, ASTs, resolution, disassembly, rendered diagnostics</td>
</tr>
<tr>
<td>property</td>
<td><code>proptest!</code> blocks</td>
<td>whole bug classes on random inputs</td>
</tr>
<tr>
<td>golden</td>
<td><code>compiler/tests/golden.rs</code>, <code>golden/</code></td>
<td>user-visible behaviour: stdout, stderr wording, exit code</td>
</tr>
<tr>
<td>CLI / formatter / terminal</td>
<td><code>compiler/tests/*.rs</code></td>
<td>flags, exit codes, streams, formatter invariants, raw-mode behaviour</td>
</tr>
<tr>
<td>tooling</td>
<td><code>tooling/lsp/tests/smoke.rs</code>, <code>tooling/dap/tests/smoke.rs</code></td>
<td>protocol sessions against the real server loops in memory</td>
</tr>
</tbody></table>

<p><code>cargo test -p valo-compiler lexer</code> runs a subset by name.</p>

<h2 id="102-snapshot-tests">10.2 Snapshot tests</h2>

<p><code>insta::assert_snapshot!(text)</code> stores
<code>src/snapshots/&lt;crate&gt;__&lt;module&gt;__tests__&lt;name&gt;.snap</code>. Current set
(compiler crate): codegen 19, parser 7, diagnostic 6, resolve 4, lexer 3
(e.g. <code>three_op_expression</code>, <code>closures</code>, <code>overload_dispatcher</code>,
<code>own_loops</code>, <code>precedence_and_associativity</code>, <code>operators_maximal_munch</code>,
<code>indentation_blocks</code>, <code>capture_chain</code>, <code>traces_name_each_file</code>). Intended
changes: <code>INSTA_UPDATE=always cargo test --workspace</code>, then review the
<code>.snap</code> diff.</p>

<h2 id="103-properties">10.3 Properties</h2>

<table>
<thead>
<tr>
<th>Property</th>
<th>Test (file)</th>
</tr>
</thead>
<tbody><tr>
<td>encode → decode is identity for every format</td>
<td><code>abc_roundtrip</code>, <code>abx_roundtrip</code>, <code>asbx_roundtrip</code>, <code>sj_roundtrip</code> (<code>vm/src/opcode.rs</code>)</td>
</tr>
<tr>
<td><code>+ - *</code> agree with <code>checked_*</code></td>
<td><code>add_sub_mul_match_checked</code> (<code>vm/src/vm.rs</code>)</td>
</tr>
<tr>
<td>floor identity; remainder sign and magnitude</td>
<td><code>floor_div_mod_identity</code> (<code>vm.rs</code>)</td>
</tr>
<tr>
<td>lexer never panics, always ends with <code>EOF</code> (random Unicode; guards byte slicing inside code points)</td>
<td><code>never_panics_and_ends_with_eof</code>, <code>text_syntax_never_panics</code> (<code>compiler/src/lexer.rs</code>)</td>
</tr>
<tr>
<td>DEDENTs never exceed INDENTs</td>
<td><code>indents_balance</code> (<code>lexer.rs</code>)</td>
</tr>
<tr>
<td>text patterns agree with an equivalent regex; slices agree with a char list</td>
<td><code>holes_match_like_a_regex</code>, <code>slices_like_a_list_of_chars</code> (<code>vm/src/text.rs</code>)</td>
</tr>
<tr>
<td>JSON escape/reformat round trips; errors are located</td>
<td><code>escape_round_trip</code>, <code>reformat_keeps_the_value</code>, <code>round_trip</code>, <code>errors_have_a_place</code> (<code>vm/src/json.rs</code>)</td>
</tr>
</tbody></table>

<h2 id="104-golden-tests">10.4 Golden tests</h2>

<p>Each <code>compiler/tests/golden/&lt;area&gt;/&lt;topic&gt;/&lt;name&gt;.vl</code> is run through the real
<code>valo</code> binary in a fresh scratch directory under <code>target/</code> (with a
copy of the program and its fixtures, so paths in messages are stable and
written files stay contained). Folders are grouped by language area (<code>basics</code>, <code>collections</code>,
<code>diagnostics</code>, <code>functions</code>, <code>libs</code>, <code>match</code>, <code>modules</code>, <code>recursion</code>,
<code>results</code>, <code>std</code>, <code>text</code>, <code>types</code>); the index is
<a href="https://github.com/jpetroff/valo/blob/main/compiler/tests/golden/README.md" target="_blank" rel="noreferrer"><code>compiler/tests/golden/README.md</code></a>.</p>

<table>
<thead>
<tr>
<th>File</th>
<th>Meaning</th>
</tr>
</thead>
<tbody><tr>
<td><code>.vl</code></td>
<td>program</td>
</tr>
<tr>
<td><code>.stdout</code></td>
<td>expected stdout (required)</td>
</tr>
<tr>
<td><code>.stderr</code></td>
<td>expected stderr (absent = empty)</td>
</tr>
<tr>
<td><code>.exit</code></td>
<td>expected exit code (absent = 0)</td>
</tr>
<tr>
<td><code>.args</code></td>
<td>extra <code>valo</code> flags</td>
</tr>
<tr>
<td><code>.stdin</code></td>
<td>input</td>
</tr>
<tr>
<td><code>.env</code></td>
<td><code>KEY=VALUE</code> sets, bare <code>KEY</code> removes a variable</td>
</tr>
<tr>
<td><code>.files/</code></td>
<td>fixtures copied next to the program (data files, imported modules)</td>
</tr>
<tr>
<td><code>.events</code></td>
<td>timed keys and window sizes on a virtual clock (<code>&lt;ms&gt; key &lt;name&gt;</code>, <code>&lt;ms&gt; resize &lt;c&gt; &lt;r&gt;</code>), and HTTP clients (<code>&lt;ms&gt; request GET /p [body]</code>, <code>socket /p</code>, <code>message &lt;n&gt; &lt;text&gt;</code>, <code>close &lt;n&gt;</code>; 11.5), passed as <code>valo --events</code> (10.1)</td>
</tr>
</tbody></table>

<p>Environment normalisation (<code>compiler/tests/common/mod.rs</code>, <code>set_env</code>):
<code>NO_COLOR=1</code>; terminal-describing variables (<code>TERM</code>, <code>LANG</code>, <code>COLUMNS</code>, …)
removed unless <code>.env</code> sets them; <code>VALO_PATH</code> = repository <code>libs/</code>, written
<code>&lt;libs&gt;</code> in expected output.</p>

<p>Workflow: write <code>.vl</code> and a hand-written <code>.stdout</code> first; for error tests
generate <code>.stderr</code>/<code>.exit</code> with <code>VALO_BLESS=1 cargo test -p valo-compiler --test golden</code> and review them. <code>VALO_GOLDEN=&lt;substring&gt;</code> filters by path.
Goldens of earlier milestones must pass unchanged unless a change is
intended.</p>

<h2 id="105-cli-formatter-and-terminal-tests">10.5 CLI, formatter and terminal tests</h2>

<table>
<thead>
<tr>
<th>File (<code>compiler/tests/</code>)</th>
<th>Scope</th>
</tr>
</thead>
<tbody><tr>
<td><code>cli.rs</code></td>
<td>exit 64 (missing file, bad args), 0 (<code>--help</code>, <code>--version</code>), <code>check --dump bytecode</code>, <code>--color</code>, <code>--lib</code> and <code>libs/</code> lookup from another folder, R0501 writing to <code>/dev/full</code> (Linux), <code>valo fmt</code> (in place, folders, <code>--check</code>, <code>--stdin</code>, <code>--indent 2|4|tab</code>, files with errors)</td>
</tr>
<tr>
<td><code>fmt.rs</code></td>
<td>every <code>.vl</code> in the repository (examples, <code>libs/</code>, std headers, VS Code showcase, goldens): formatting preserves the syntax tree and is idempotent for 2/4/tab; 2 → tab → 4 → 2 round trip is identity</td>
</tr>
<tr>
<td><code>host.rs</code></td>
<td>programs on a <code>TestHost</code> with scripted keys, variables, window size</td>
</tr>
<tr>
<td><code>common/pty.rs</code></td>
<td><code>Pty</code>: pseudo-terminal driver (send keys, read output, resize, compare termios before/after)</td>
</tr>
<tr>
<td><code>common/screen.rs</code></td>
<td><code>Screen</code>: minimal terminal emulator (visible lines after output and resizes)</td>
</tr>
<tr>
<td><code>tty.rs</code></td>
<td>keys, raw mode, window size; terminal restored after ok, err, runtime error and Ctrl+C</td>
</tr>
<tr>
<td><code>term.rs</code>, <code>prompt.rs</code></td>
<td>libraries <code>term</code>, <code>prompt</code> in a <code>Pty</code> (<code>prompt.rs</code> inspects the <code>Screen</code>)</td>
</tr>
<tr>
<td><code>guide.rs</code></td>
<td>runs every program in <code>libs/README.md</code> and compares with the guide; <code>examples/rich.vl</code></td>
</tr>
<tr>
<td><code>smoke.rs</code></td>
<td>crate links</td>
</tr>
</tbody></table>

<p>All except <code>host.rs</code> and most of <code>guide.rs</code> require Linux. Timeouts: any
expected output not shown within 10 s fails with the output so far; keys
are sent only after the program has drawn in raw mode. Key decoding and
text width are pure functions with unit tests in <code>vm/src/tty.rs</code>;
libraries also have goldens (<code>libs/term</code>, <code>libs/layout</code>, <code>libs/prompt</code>).</p>

<h2 id="106-error-code-coverage">10.6 Error-code coverage</h2>

<p><code>compiler/tests/codes.rs</code> scans all expected <code>.stderr</code> files and requires
every code of <code>E_CODES</code> and <code>ErrorKind::ALL</code> to appear at least once.
Exempt: retired codes (<code>E_RETIRED</code>), R0801 (debugger only), R0901
(internal, unreachable from valid bytecode), R0501 (covered by <code>cli.rs</code>).
Goldens for codes not needed by any milestone live in <code>golden/diagnostics/codes/</code>.</p>
