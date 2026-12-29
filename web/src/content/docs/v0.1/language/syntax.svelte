<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Lines, blocks and names',
    nav: 'Lines and blocks',
    order: 1,
    description: 'How a program is laid out: indentation, long lines, comments and names.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, Example } from '$lib/docs/widgets'
</script>

<p>
  A program is a list of lines, and it runs from the first to the last. There is no <code>main</code> function to
  write. Each line is one of these:
</p>
<ul>
  <li>a definition: <code>let</code>, <code>fn</code> or <code>def</code>;</li>
  <li>an <code>import</code>, before everything else;</li>
  <li>an expression, such as <code>print('hi')</code>.</li>
</ul>

<h2>Blocks</h2>
<p>
  Some lines are followed by a <em>block</em>: lines that are indented a bit more. The value of a block is the value
  of its last line. That one rule explains function bodies, branches and more:
</p>
<Example
  code={`
    fn classify(n: int) -> str
      if n < 0:
        'negative'
      else:
        let half = n // 2
        if half * 2 == n: 'even'
        else: 'odd'

    print(classify(-3))        # → negative
    print(classify(7))         # → odd
  `}
/>
<p>
  <code>classify</code> returns the value of its <code>if</code>; the <code>if</code> has the value of the branch
  that was taken; and the value of the second branch is the inner <code>if</code>. No <code>return</code> is needed
  anywhere.
</p>
<p>Since the last line is the value, a block can't end with a <code>let</code>: there would be nothing to return.</p>
<Callout kind="note" title="Spaces or tabs?">
  <p>
    Either, but not both in one file. Two spaces per level is the usual style, and what <code>valo fmt</code>
    writes.
  </p>
</Callout>

<h2>Long lines</h2>
<p>
  A line goes on in the next one in two cases. The first is an open bracket: until it is closed, line breaks and
  indentation don't matter.
</p>
<Example
  code={`
    let total = (1 + 2 + 3
      + 4 + 5)
    let hosts = [
      'nas',
      'pi',
    ]
    print((total, len(hosts)))   # → (15, 2)
  `}
/>
<p>The second is a line that starts with the pipe <code>|&gt;</code>:</p>
<Example
  code={`
    let shouted = 'hello'
      |> (s => s->upper())
      |> (s => s + '!')
    print(shouted)               # → HELLO!
  `}
/>
<p>So when an expression gets too long, put parentheses around it.</p>
<p>
  There is one more thing to know about brackets. Because layout means nothing inside them, a block can't stand
  there either. If you want to pass a function of several lines to <code>map</code>, give it a name first:
</p>
<Example
  code={`
    fn describe(n: int) -> str
      let kind = if n % 2 == 0 then 'even' else 'odd'
      '{n} is {kind}'

    print(map([1, 2], describe))   # → ['1 is odd', '2 is even']
  `}
/>

<h2>Comments</h2>
<p>
  <code>#</code> starts a comment that goes to the end of the line. Two of them right above a definition are its
  <em>documentation</em>, which editors show:
</p>
<Example
  code={`
    ## The number of seconds in \`n\` minutes.
    fn seconds(n: int) -> int = n * 60   # an ordinary comment

    print(seconds(2))            # → 120
  `}
/>

<h2>Names</h2>
<p>
  Names consist of letters, digits and <code>_</code>, and don't start with a digit. Letters of all alphabets are
  welcome. By convention, all names are written in lower case with <code>_</code> between words, also those of
  types: <code>read_all</code>, <code>disk_usage</code>.
</p>
<p>A few words are part of the language and can't be used as names:</p>
<Code code={`
  and as assert def defer elif else false fn for from if import in let match mock
  none not on or overload pub self test then true with
`} />
<p>
  A lone <code>_</code> is special. It means "I don't care about this value", so it can be written but never read:
</p>
<Example
  code={`
    let _ = 'not interesting'
    print(map(range(3), _ => 'x'))   # → ['x', 'x', 'x']
  `}
/>
