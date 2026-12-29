<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Recursion',
    order: 2,
    description: 'Loops without loop statements: functions that call themselves, and accumulators.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Most repetition is about lists, and <DocLink to="language/collections">list functions</DocLink> take care of it.
  For the rest, a function calls itself. This is called <em>recursion</em>, and in Valo it does what
  <code>while</code> does elsewhere.
</p>

<h2>A function that calls itself</h2>
<p>To add up the numbers from 1 to <code>n</code>, add <code>n</code> to the sum of the numbers before it:</p>
<Example
  code={`
    fn total(n: int) -> int
      if n == 0: 0
      else: n + total(n - 1)

    print(total(4))                      # → 10
  `}
/>
<p>
  Every recursive function has these two parts: a case that is so simple that the answer is known
  (<code>n == 0</code>), and a step that brings you closer to it (<code>n - 1</code>). This is what happens for
  <code>total(4)</code>:
</p>
<Code code={`
  total(4)
  = 4 + total(3)
  = 4 + (3 + total(2))
  = 4 + (3 + (2 + total(1)))
  = 4 + (3 + (2 + (1 + total(0))))
  = 4 + (3 + (2 + (1 + 0)))
  = 10
`} />
<p>
  The first few lines get longer and longer, because each call has to wait for the next one before it can do its
  addition. All these waiting calls take up memory. With a big number there are too many of them:
</p>
<Example
  code={`
    fn total(n: int) -> int = if n == 0 then 0 else n + total(n - 1)
    print(total(1_000_000))              # error[R0301]
  `}
/>

<h2>Carrying the result along</h2>
<p>
  We can avoid the waiting by doing the addition <em>before</em> the next call, and carrying the sum so far along.
  Such a value is called an <em>accumulator</em>, and <code>@acc</code> declares it with its first value:
</p>
<Example
  code={`
    @acc(sum = 0)
    fn total(n: int) -> int
      if n == 0: sum
      else: total(n - 1, sum=sum + n)

    print(total(4))                      # → 10
    print(total(1_000_000))              # → 500000500000
  `}
/>
<p>
  Now nothing is left to do after the inner call: its result is the result. This is called a <em>tail call</em>, and
  Valo runs it without keeping the outer call around. The function can go around a million times, or for ever.
</p>
<Code code={`
  total(4)            sum = 0
  total(3)            sum = 4
  total(2)            sum = 7
  total(1)            sum = 9
  total(0)            sum = 10     → 10
`} />
<p>Callers never see the accumulator. They write <code>total(4)</code>, and it starts at 0 each time.</p>

<h2>Translating a loop</h2>
<p>If you have a <code>while</code> loop in mind, you can translate it step by step. Take this one, in Python:</p>
<Code lang="python" code={`
  def collatz(n):
      steps = 0
      while n != 1:
          n = n // 2 if n % 2 == 0 else 3 * n + 1
          steps += 1
      return steps
`} />
<ol>
  <li>The variables that change become accumulators, or parameters if the caller gives them.</li>
  <li>The end of the loop becomes the first <code>if</code>, which returns the result.</li>
  <li>"Go around again" becomes a call with the new values.</li>
</ol>
<Example
  code={`
    @acc(steps = 0)
    fn collatz(n: int) -> int
      if n == 1: steps
      elif n % 2 == 0: collatz(n // 2, steps=steps + 1)
      else: collatz(3 * n + 1, steps=steps + 1)

    print(collatz(27))                   # → 111
  `}
/>
<p>With several accumulators, you only name those that change; the others keep their values:</p>
<Example
  code={`
    @acc(i = 0, evens = [], odds = 0)
    fn split(xs: list<int>) -> str
      if i == len(xs): 'evens {evens}, {odds} odd'
      elif xs[i] % 2 == 0: split(xs, i=i + 1, evens=evens->append(xs[i]))
      else: split(xs, i=i + 1, odds=odds + 1)

    print(split([3, 4, 8, 5, 7]))        # → evens [4, 8], 3 odd
  `}
/>
<p>Appending to a list in an accumulator is fast, however long the list gets.</p>
<Callout kind="tip" title="Let Valo check it">
  <p>
    Write <code>@tail</code> above the function, and Valo reports an error if a call to itself is not a tail call.
    That is a good idea for loops that may run for long.
  </p>
</Callout>

<h2>When plain recursion is better</h2>
<p>
  Not every recursive function should become a loop. When the data has the shape of a tree, let the calls follow the
  tree:
</p>
<Example
  code={`
    def folder as
      name: str
      size: int = 0
      inside: list<folder> = []

    fn total_size(f: folder) -> int = f.size + sum(f.inside, key=total_size)

    let home = folder(name='home', inside=[
      folder(name='music', size=700),
      folder(name='work', size=5, inside=[folder(name='old', size=95)]),
    ])
    print(total_size(home))              # → 800
  `}
/>
<p>
  The calls are only nested as deep as the tree, which is no problem at all. Through a list function, as here, up to
  200 levels are fine.
</p>

<h2>Clauses</h2>
<p>
  Functions that do nothing but look at their parameters have a compact form: patterns right below the header, one
  for each parameter.
</p>
<Example
  code={`
    fn gcd(a: int, b: int) -> int
      | a, 0 ~> a
      | a, b ~> gcd(b, a % b)

    print(gcd(1071, 462))                # → 21
  `}
/>
