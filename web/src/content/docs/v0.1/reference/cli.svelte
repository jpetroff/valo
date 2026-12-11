<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The valo command',
    nav: 'Command line',
    order: 1,
    description: 'valo FILE, valo check and valo fmt: flags, exit codes and environment variables.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Example } from '$lib/docs/widgets'
</script>

<h2>valo FILE</h2>
<Code code="valo [--lib DIR]… [--echo] [--dump tokens|ast|resolved|bytecode] [--trace-exec] <FILE> [ARGS]…" />
<p>
  Compiles a <code>.vl</code> file and the files it imports, and runs it. The bytecode stays in memory; compiling
  takes a few milliseconds. Everything after the file belongs to the program, flags included.
</p>
<table>
  <thead><tr><th>Flag</th><th>Effect</th></tr></thead>
  <tbody>
    <tr><td><code>--lib DIR</code></td><td>search this folder for libraries; may be repeated, the first one wins</td></tr>
    <tr><td><code>--echo</code></td><td>print the value of every top-level expression line</td></tr>
    <tr><td><code>--dump KIND</code></td><td>print <code>tokens</code>, <code>ast</code>, <code>resolved</code> or <code>bytecode</code> to stderr before running</td></tr>
    <tr><td><code>--trace-exec</code></td><td>print every executed instruction to stderr</td></tr>
    <tr><td><code>--color auto|always|never</code></td><td>colour error messages</td></tr>
    <tr><td><code>-v</code>, <code>--version</code></td><td>the version, build time, branch and commit</td></tr>
  </tbody>
</table>

<h3>Arguments</h3>
<p><code>env::args()</code> returns the arguments after the file; <code>env::exit(code)</code> ends the program with an exit code of its own.</p>
<Example
  code={`
    # tool.vl, run as: valo tool.vl report.txt -v
    import env

    let args = env::args()
    let verbose = '-v' in args
    print('{len(args)} arguments, verbose={verbose}')
  `}
  expected="0 arguments, verbose=false"
/>

<h2>valo check</h2>
<Code code="valo check <FILE> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]" />
<p>
  Compiles a file and its imports and reports every compile-time error, up to 20 per run, without running anything.
  Prints nothing and exits with 0 when the program is fine.
</p>

<h2>valo fmt</h2>
<Code
  code={`
    valo fmt <FILE|DIR>… [--check] [--indent 2|4|tab]
    valo fmt --stdin [--indent 2|4|tab]
  `}
/>
<p>
  Re-indents files (two spaces by default), removes trailing spaces and collapses runs of blank lines. It does not move
  tokens: comments, strings and line breaks stay as written. <code>--check</code> changes nothing and exits with 1 when
  a file would change.
</p>

<h2>Exit codes</h2>
<table>
  <thead><tr><th>Code</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td>0</td><td>the program ran to its end</td></tr>
    <tr><td>1</td><td>a runtime error, a failed <code>assert</code>, or an <code>err</code> that reached the top level; <code>fmt --check</code>: files would change</td></tr>
    <tr><td>2</td><td>a compile error</td></tr>
    <tr><td>64</td><td>a usage error: an unknown flag, a file that cannot be read</td></tr>
  </tbody>
</table>
<p><code>print</code> writes to standard output and error messages go to standard error, so <code>valo x.vl &gt; out.txt</code> keeps them on the screen.</p>

<h2>Environment variables</h2>
<table>
  <thead><tr><th>Variable</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>VALO_PATH</code></td><td>folders with libraries, separated by <code>:</code>, searched after those of <code>--lib</code></td></tr>
    <tr><td><code>NO_COLOR</code></td><td>error messages without colour</td></tr>
  </tbody>
</table>
