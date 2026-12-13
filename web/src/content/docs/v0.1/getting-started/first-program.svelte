<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Your first program',
    nav: 'First program',
    order: 2,
    description: 'A small script that reads input, works on it and prints a result, explained line by line.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink, Example, Kbd } from '$lib/docs/widgets'
</script>

<h2>Hello</h2>
<p>
  <code>print</code> writes one value and a line break. Strings are written in single quotes, and
  <code>{'{…}'}</code> inside them puts in the value of any expression:
</p>
<Example
  code={`
    let name = 'valo'
    print('hello, {name}')
    print('{name} has {len(name)} letters')
  `}
  expected={`
    hello, valo
    valo has 4 letters
  `}
/>
<p>Run it with <Kbd>Ctrl+Enter</Kbd> in the editor, or with the <strong>Run</strong> button. Then change it: every example on these pages is yours to edit.</p>

<h2>A script that does something</h2>
<p>
  This one reads lines of <code>name score</code> from standard input, skips what it cannot read, and prints a sorted
  table. The <strong>Input</strong> box under it is its standard input.
</p>
<Example
  stdin={`
    ann 42
    bob 17
    not a score
    cy 30
  `}
  code={`
    import io

    def entry as
      name: str
      score: int

    # Read standard input to its end, one line at a time.
    @acc(out = [])
    fn read_all() -> list<str>
      match io::read_line():
        none ~> out
        line: str ~> read_all(out=out->append(line))

    fn parse(line: str) -> entry | none
      match line:
        '{name} {score: int}' ~> entry(name=name, score=score)
        _ ~> none

    let entries = read_all() |> map(parse) |> compact
    let ranked = sort(entries, key=e => -e.score)
    each(ranked, e => print('{e.name:<5}{e.score:>4}'))
    print('total {sum(entries, key=e => e.score)}')
  `}
  expected={`
    ann    42
    cy     30
    bob    17
    total 89
  `}
/>

<p>What happens here:</p>
<ul>
  <li><code>import io</code> makes the standard module <code>io</code> available as <code>io::…</code>.</li>
  <li><code>def entry as</code> with indented fields defines a <strong>record</strong> type and its constructor <code>entry(name=…, score=…)</code>.</li>
  <li>
    There are no loops. <code>read_all</code> calls itself until <code>io::read_line()</code> returns <code>none</code>;
    <code>@acc(out = [])</code> gives it a private accumulator, and since the call is a tail call it runs in constant
    stack space. See <DocLink to="language/functions/recursion" />.
  </li>
  <li><code>match</code> with a string pattern <code>'{'{name}'} {'{score: int}'}'</code> takes a line apart and converts the score.</li>
  <li><code>|&gt;</code> passes a value as the first argument of the next call: <code>xs |&gt; map(parse)</code> is <code>map(xs, parse)</code>.</li>
  <li><code>{'{e.name:<5}'}</code> is interpolation with a format: left-aligned in 5 columns.</li>
</ul>

<h2>Running it from a file</h2>
<p>Save the program as <code>scores.vl</code> and give it input from a file or a pipe:</p>
<Code
  lang="bash"
  code={`
    valo scores.vl < scores.txt
    printf 'ann 42\\nbob 17\\n' | valo scores.vl
  `}
/>
<p>
  A file that starts with <code>#!/usr/bin/env valo</code> runs directly once it is executable
  (<code>chmod +x scores.vl</code>, then <code>./scores.vl</code>). Arguments after the file name belong to the
  program; <code>env::args()</code> returns them.
</p>

<h2>When something is wrong</h2>
<p>
  Mistakes the compiler can see are reported before anything runs, with a stable code and a hint. Press Run on this
  one:
</p>
<Example
  code={`
    let limit = 10
    print(limt + 1)
  `}
/>
<p>
  <code>valo check scores.vl</code> reports such errors without running the program. Errors that only show while it
  runs, such as an index out of range, stop it with exit code 1 and a stack trace.
</p>

<Callout kind="tip" title="Next">
  <p>
    The <DocLink to="language">language tour</DocLink> introduces one idea per page. The
    <DocLink to="reference/cli">command line reference</DocLink> lists every flag of <code>valo</code>.
  </p>
</Callout>
