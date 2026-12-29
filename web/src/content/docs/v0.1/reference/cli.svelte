<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The valo command',
    nav: 'Command line',
    order: 1,
    description:
      'Running, checking, formatting and building programs: commands, flags, exit codes and environment variables.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, DocLink } from '$lib/docs/widgets'
</script>

<h2>valo FILE</h2>
<Code lang="bash" code={`valo [FLAGS] FILE [ARGS]…`} />
<p>
  Compiles a program and the files it imports, and runs it. Flags of <code>valo</code> go before the file.
  Everything after the file belongs to the program, which gets it from <code>env::args()</code>.
</p>
<table>
  <thead><tr><th>Flag</th><th>Effect</th></tr></thead>
  <tbody>
    <tr><td><code>--echo</code></td><td>print the value of every top-level expression</td></tr>
    <tr><td><code>--lib DIR</code></td><td>look for libraries in this folder first; may be repeated</td></tr>
    <tr><td><code>--deny net,proc</code></td><td>run without these parts of the standard library</td></tr>
    <tr><td><code>--events FILE</code></td><td>play keys and requests from a file, for <DocLink to="programs/testing#programs-that-wait">tests</DocLink></td></tr>
    <tr><td><code>--no-cache</code></td><td>compile again, even if nothing has changed</td></tr>
    <tr><td><code>--color auto|always|never</code></td><td>colour error messages</td></tr>
    <tr><td><code>--dump KIND</code></td><td>show how the compiler sees the program: <code>tokens</code>, <code>ast</code>, <code>resolved</code> or <code>bytecode</code></td></tr>
    <tr><td><code>--trace-exec</code></td><td>print every instruction that is executed</td></tr>
    <tr><td><code>-v</code>, <code>--version</code></td><td>print the version, and which parts of the library it has</td></tr>
  </tbody>
</table>
<p>
  Valo keeps compiled programs in <code>~/.cache/valo</code>, so a script starts faster the second time. It notices
  by itself when a file has changed.
</p>

<h2>valo check</h2>
<Code lang="bash" code={`valo check FILE`} />
<p>
  Looks for errors without running anything. Prints nothing and ends with exit code 0 if the program is fine. It
  takes <code>--lib</code> and <code>--dump</code> too.
</p>

<h2>valo fmt</h2>
<Code lang="bash" code={`valo fmt FILE|DIR…`} />
<p>
  Corrects the indentation of files, and removes trailing spaces and extra blank lines. It never moves code to
  another line.
</p>
<table>
  <thead><tr><th>Flag</th><th>Effect</th></tr></thead>
  <tbody>
    <tr><td><code>--check</code></td><td>change nothing; exit code 1 if a file would change</td></tr>
    <tr><td><code>--indent 2|4|tab</code></td><td>the indentation to use; two spaces by default</td></tr>
    <tr><td><code>--stdin</code></td><td>read from standard input and write to standard output</td></tr>
  </tbody>
</table>

<h2>valo build</h2>
<Code lang="bash" code={`
  valo build tool.vl -o tool.vlc
  valo-vm tool.vlc
`} />
<p>
  Compiles a program ahead of time into one file with everything it imports. <code>valo-vm</code>, a smaller program
  without the compiler, runs it. Both must have the same version. As with any program, only run <code>.vlc</code>
  files that you trust.
</p>

<h2>Exit codes</h2>
<table>
  <thead><tr><th>Code</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td>0</td><td>the program ran to its end</td></tr>
    <tr><td>1</td><td>an error stopped the program: a runtime error, a failed <code>assert</code>, or an <code>err</code> at the top level</td></tr>
    <tr><td>2</td><td>a compile error; nothing was run</td></tr>
    <tr><td>64</td><td>a wrong flag, or a file that cannot be read</td></tr>
    <tr><td>130</td><td>Ctrl+C in a program that waits for keys</td></tr>
  </tbody>
</table>
<p>A program can end with a code of its own: <code>env::exit(3)</code>.</p>
<p>
  What <code>print</code> writes goes to standard output, and errors go to standard error. So
  <code>valo report.vl &gt; out.txt</code> leaves the errors on your screen.
</p>

<h2>Environment variables</h2>
<table>
  <thead><tr><th>Variable</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>VALO_PATH</code></td><td>folders with libraries, separated by <code>:</code></td></tr>
    <tr><td><code>VALO_CACHE</code></td><td>another folder for compiled programs, or <code>off</code></td></tr>
    <tr><td><code>NO_COLOR</code></td><td>no colours in error messages</td></tr>
  </tbody>
</table>
