<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Your first program',
    nav: 'First program',
    order: 2,
    description: 'From “hello” to a small script that reads input and prints a table, explained line by line.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink, Example, Kbd } from '$lib/docs/widgets'
</script>

<p>We start with the traditional greeting and end with a script that does something useful.</p>

<h2>Hello</h2>
<Example
  code={`
    let name = 'valo'
    print('hello, {name}')                   # → hello, valo
    print('{name} has {len(name)} letters')  # → valo has 4 letters
  `}
/>
<p>
  <code>let</code> gives a value a name. <code>print</code> writes a value and a line break. Strings stand in single
  quotes, and <code>{"{…}"}</code> inside a string puts in the value of any expression.
</p>
<p>
  Press <strong>Run</strong>, or <Kbd>Ctrl+Enter</Kbd> in the editor. In this book, a comment <code># → …</code>
  shows what a line prints.
</p>

<h2>A script that does something</h2>
<p>
  The next program reads lines with a name and a score, skips what it cannot read, and prints the best first. The
  box under the program is its <em>standard input</em>, which is what you would type or pipe into it.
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

    fn parse(line: str) -> entry | none
      match line:
        '{name} {score: int}' ~> entry(name=name, score=score)
        _ ~> none

    @acc(lines = [])
    fn read_all() -> list<str>
      match io::read_line():
        none ~> lines
        line ~> read_all(lines=lines->append(line))

    let entries = read_all() |> map(parse) |> compact
    let ranked = sort(entries, key=e => -e.score)
    each(ranked, e => print('{e.name:<5}{e.score:>4}'))
    print('total {sum(entries, key=e => e.score)}')
  `}
/>
<Callout kind="note" title="How to type the arrows">
  <p>
    The font of this site draws some pairs of characters as one symbol. You type the arrow after a function's
    parameters as <code>-</code> and <code>&gt;</code>, the one in a <code>match</code> as <code>~</code> and
    <code>&gt;</code>, and the one in <code>e =&gt; …</code> as <code>=</code> and <code>&gt;</code>.
  </p>
</Callout>
<p>There is a lot in these lines, and every piece has a chapter of its own later. For now, here is the story:</p>
<ol>
  <li>
    <code>import io</code> makes the functions for input available, with names such as <code>io::read_line</code>.
  </li>
  <li>
    <code>def entry as</code> defines a <em>record</em>: a type with named fields.
    <code>entry(name=…, score=…)</code> makes one.
  </li>
  <li>
    <code>parse</code> takes a line apart with a <em>text pattern</em>. If the line looks like <code>ann 42</code>,
    then <code>name</code> is <code>'ann'</code> and <code>score</code> is the number 42. Any other line gives
    <code>none</code>, which means "no value".
  </li>
  <li>
    <code>read_all</code> calls itself until there is no more input, and collects the lines on the way. Valo has no
    loop statements; <DocLink to="language/functions/recursion">Recursion</DocLink> shows how this works, and why it
    does not run out of stack.
  </li>
  <li>
    <code>|&gt;</code> hands a value to the next function: read all lines, parse each, drop the <code>none</code>s.
  </li>
  <li><code>{"{e.name:<5}"}</code> puts in a value with a <em>format</em>: here, left-aligned in 5 columns.</li>
</ol>

<h2>Running it from a file</h2>
<p>Save the program as <code>scores.vl</code> and give it some input:</p>
<Code lang="bash" code={String.raw`
  printf 'ann 42\nbob 17\n' | valo scores.vl
  valo scores.vl < scores.txt
`} />
<p>To call it like any other command, make its first line <code>#!/usr/bin/env valo</code> and make it executable:</p>
<Code lang="bash" code={`
  chmod +x scores.vl
  ./scores.vl < scores.txt
`} />

<h2>When something is wrong</h2>
<p>Everybody mistypes a name now and then. Press <strong>Run</strong> on this one:</p>
<Example
  code={`
    let limit = 10
    print(limt + 1)      # error[E0201]
  `}
/>
<p>
  Valo found the mistake before the program started, and guessed what you meant. <code>valo check scores.vl</code>
  looks for such errors without running anything. Other mistakes, such as dividing by zero, only show while a
  program runs; they stop it with a message that points to the line.
</p>
<p>
  Every kind of error has a code. In this book, a comment <code># error[…]</code> marks an example that fails on
  purpose.
</p>
<p>
  Next: <DocLink to="./tools">tools and editors</DocLink>, or go straight to
  <DocLink to="taste">a taste of Valo</DocLink>.
</p>
