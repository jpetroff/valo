<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Running commands',
    nav: 'Commands',
    order: 2,
    description: 'Start other programs with $(…), read what they print, and handle their failures.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, DocLink } from '$lib/docs/widgets'
</script>

<p>Many scripts are glue between other programs. In Valo, <code>$(…)</code> runs one and waits for it:</p>
<Code lang="valo" code={`
  let r = $(git status --short)?
  let changed = r.stdout->lines()
  print('{len(changed)} files changed')
`} />
<p>
  The result is an <code>ok</code> with what the program printed (<code>stdout</code>, <code>stderr</code>), its
  exit <code>code</code> and its <code>duration</code> in seconds. If the program can't be started or ends with an
  exit code other than 0, you get an <code>err</code>. The <code>?</code> handles it as
  <DocLink to="language/errors">any other error</DocLink>.
</p>

<h2>Values become arguments</h2>
<p>
  <code>{"{…}"}</code> puts a value into the command. It is always <em>one</em> argument, even if it contains spaces
  or quotes. <code>{"{*list}"}</code> adds every element of a list as an argument of its own:
</p>
<Code lang="valo" code={`
  let name = 'my file.txt'
  let more = ['b.txt', 'c d.txt']
  let r = $(printf '[%s]' {name} {*more})?
  print(r.stdout)                      # → [my file.txt][b.txt][c d.txt]
`} />
<p>
  If you have written shell scripts, you know why this matters: there is nothing to quote and nothing to forget. A
  file name with a space, or even one like <code>; rm -rf ~</code>, is only a name.
</p>

<h2>Pipelines</h2>
<p>
  <code>|</code> connects programs, as in a shell. If any of them fails, the whole pipeline is an <code>err</code>:
</p>
<Code lang="valo" code={String.raw`print($(printf 'pear\napple\n' | sort)?.stdout->lines())   # → ['apple', 'pear']`} />
<p>Often you need only the first program, since Valo can do the rest:</p>
<Code lang="valo" code={String.raw`
  $(du -sk /var/log)?.stdout \ re'\s+'
    |> head
    |> print
`} />

<h2>What the shell does and Valo doesn't</h2>
<p>
  No shell is involved, so there is no <code>*.txt</code>, no <code>&gt;</code> and no <code>&amp;&amp;</code>. Valo
  has its own ways:
</p>
<table>
  <thead><tr><th>Shell</th><th>Valo</th></tr></thead>
  <tbody>
    <tr><td><code>rm *.tmp</code></td><td><code>fs::list('.')?</code>, then filter and <code>fs::remove</code></td></tr>
    <tr><td><code>cmd &gt; out.txt</code></td><td><code>fs::write('out.txt', $(cmd)?.stdout)?</code></td></tr>
    <tr><td><code>a &amp;&amp; b</code></td><td><code>$(a)?</code> on one line, <code>$(b)?</code> on the next</td></tr>
    <tr><td><code>VAR=1 cmd</code></td><td><code>{"proc::run(['cmd'], env={'VAR': '1'})"}</code></td></tr>
  </tbody>
</table>
<p>If you really want a shell, start one: <code>$(sh -c 'ls *.txt | wc -l')</code>.</p>

<h2>More control</h2>
<p><code>proc::run</code> takes the command as a list and has options for everything else:</p>
<Code lang="valo" code={String.raw`
  import proc

  let r = proc::run(['grep', 'pi'], stdin='nas\npi\n')?
  print(r.stdout->trim())              # → pi

  let missing = proc::run(['grep', 'mac'], stdin='nas\npi\n', allow_fail=true)?
  print(missing.code)                  # → 1
`} />
<p>
  <code>allow_fail=true</code> is for programs whose exit code is an answer rather than a failure, like
  <code>grep</code>. The other options are <code>timeout</code> in seconds (30 if you don't say otherwise, 0 for
  none), <code>env</code> and <code>cwd</code>.
</p>

<h2>In the background</h2>
<p><code>$&amp;(…)</code> starts a program and doesn't wait. You get a handle that you can ask later:</p>
<Code lang="valo" code={`
  let server = $&(python3 -m http.server 8000)
  let page = $(curl -sS --retry 5 --retry-connrefused http://localhost:8000/)?
  print('{len(page.stdout)} characters')
  server->kill()?
`} />
<p>
  <code>server-&gt;status()</code> tells you whether it is still running and what it has printed, and
  <code>server-&gt;wait()</code> waits for its end.
</p>
