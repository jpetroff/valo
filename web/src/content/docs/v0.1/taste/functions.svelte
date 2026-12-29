<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Functions',
    order: 4,
    description: 'Defining functions, passing them around, and calling them again.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  A function says which types it takes and which it returns. A short body goes after <code>=</code>; a longer one
  goes on indented lines, and its last line is the result. There is no <code>return</code>.
</p>
<Example
  code={`
    fn double(n: int) -> int = n * 2

    fn greet(name: str, polite: bool = false) -> str
      let hello = if polite then 'good day' else 'hi'
      '{hello}, {name}'

    print(double(21))                    # → 42
    print(greet('Ann'))                  # → hi, Ann
    print(greet('Ann', polite=true))     # → good day, Ann
  `}
/>
<p>A parameter with a default is always passed by name, so a call explains itself.</p>

<h2>Functions are values</h2>
<p>You can write a small function on the spot with <code>=&gt;</code>, and pass functions to other functions:</p>
<Example
  code={`
    let hosts = ['nas', 'raspberry', 'pi']
    print(map(hosts, h => len(h)))         # → [3, 9, 2]
    print(sort(hosts, key=len))            # → ['pi', 'nas', 'raspberry']
  `}
/>

<h2>The pipe</h2>
<p>
  <code>x |&gt; f</code> means <code>f(x)</code>. It lets you read a chain of steps in the order in which they
  happen:
</p>
<Example
  code={`
    'the quick brown fox jumps over the lazy dog'->words()
      |> filter(w => len(w) > 3)
      |> sort(key=len)
      |> each(print)
  `}
/>

<h2>Functions that call themselves</h2>
<p>
  This is how Valo writes a loop that doesn't go through a list. <code>@acc</code> gives the function values that
  change from one round to the next:
</p>
<Example
  code={`
    @acc(steps = 0)
    fn halvings(n: int) -> int
      if n <= 1: steps
      else: halvings(n // 2, steps=steps + 1)

    print(halvings(1000))                  # → 9
  `}
/>
<p>
  Read it as: start with <code>steps = 0</code>; when <code>n</code> is 1 or less, the answer is <code>steps</code>;
  otherwise go around again with half of <code>n</code> and one step more.
</p>
<p>
  You'll learn more in <DocLink to="language/functions">Functions</DocLink>, and about loops in
  <DocLink to="language/functions/recursion">Recursion</DocLink>.
</p>
