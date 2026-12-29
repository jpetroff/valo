<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Control structures',
    order: 4,
    description: 'if, match and its patterns, and the many ways to repeat something.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Valo has two ways to decide, <code>if</code> and <code>match</code>, and both are expressions: they have a value.
  Repetition is done with functions.
</p>

<h2>if</h2>
<p>
  The short form fits on a line. It needs an <code>else</code>, because the expression must have a value either way:
</p>
<Example
  code={`
    let used = 87
    let level = if used > 90 then 'crit' else if used > 80 then 'warn' else 'ok'
    print(level)                         # → warn
  `}
/>
<p>The long form uses colons and blocks, with <code>elif</code> for more cases:</p>
<Example
  code={`
    let used = 95
    let message = if used > 90:
        let over = used - 90
        'over the limit by {over}'
      elif used > 80:
        'getting full'
      else:
        'fine'
    print(message)                       # → over the limit by 5
  `}
/>
<p>When there is nothing to do otherwise, write <code>else: ()</code>.</p>

<h2>match</h2>
<p>
  <code>match</code> compares a value with <em>patterns</em>, from top to bottom. The first that fits decides the
  result. After <code>~&gt;</code> comes an expression, or a block:
</p>
<Example
  code={`
    fn describe(n: int) -> str
      match n:
        0 ~> 'nothing'
        1 ~> 'one'
        x if x < 0 ~> 'negative'
        x ~>
          let size = if x > 100 then 'big' else 'small'
          'a {size} number'

    print(describe(0))                   # → nothing
    print(describe(-5))                  # → negative
    print(describe(1000))                # → a big number
  `}
/>
<p>You see three kinds of patterns here:</p>
<ul>
  <li>a <em>literal</em> like <code>0</code> fits that value;</li>
  <li>a <em>name</em> like <code>x</code> fits everything, and gives the value that name;</li>
  <li>a <em>guard</em>, <code>if …</code>, adds a condition.</li>
</ul>
<p>
  <code>_</code> also fits everything, without a name. If no pattern fits, the program stops with an error, so most
  matches end with a name or <code>_</code>.
</p>
<Callout kind="warning" title="A name is always a new name">
  <p>
    The pattern <code>limit</code> does not compare with a variable <code>limit</code>; it fits everything. To
    compare, use a guard: <code>x if x == limit ~&gt; …</code>.
  </p>
</Callout>

<h3>Matching types</h3>
<p>A name with a type fits only values of that type. This is how you handle a value that can be several things:</p>
<Example
  code={`
    fn show(x: any) -> str
      match x:
        none ~> 'nothing'
        n: int | float ~> 'the number {n}'
        s: str ~> 'the text "{s}"'
        xs: list<any> ~> 'a list of {len(xs)}'
        _ ~> 'something else'

    print(map([none, 1.5, 'hi', [1, 2], true], show))
  `}
/>
<p>
  <code>ok(…)</code> and <code>err(…)</code> are patterns too, as you will see in
  <DocLink to="./errors">Handling errors</DocLink>.
</p>

<h3 id="text-patterns">Text patterns</h3>
<p>A string with holes is a pattern for text. Each hole gets a name, and with a type it converts what it found:</p>
<Example
  code={`
    fn handle(line: str) -> str
      match line:
        'GET {path}' ~> 'read {path}'
        'SET {key}={n: int}' ~> '{key} is {n}, plus one is {n + 1}'
        'SET {key}={text}' ~> '{key} is the text {text}'
        _ ~> 'unknown: {line}'

    print(handle('GET /index.html'))     # → read /index.html
    print(handle('SET volume=11'))       # → volume is 11, plus one is 12
    print(handle('SET name=nas'))        # → name is the text nas
    print(handle('DELETE all'))          # → unknown: DELETE all
  `}
/>
<p>
  The whole string must fit. <code>SET name=nas</code> does not fit the second pattern, since <code>nas</code> is
  not an int, so the third gets its turn.
</p>
<p>When you need more power, use a regular expression with named groups. It may fit anywhere in the text:</p>
<Example
  code={String.raw`
    fn percent(line: str) -> int | none
      match line:
        re'(?<n>\d+)%' ~> int::parse(n)
        _ ~> none

    print(percent('disk at 93% of 2T'))  # → 93
  `}
/>

<h3>What patterns can't do</h3>
<p>
  There are no patterns for the elements of a list or tuple, or for the fields of a record. Match on the part that
  interests you, or use <code>if</code>:
</p>
<Example
  code={`
    let point = (0, 7)
    let where = if point == (0, 0) then 'origin' else if point[0] == 0 then 'y axis' else 'elsewhere'
    print(where)                         # → y axis
  `}
/>

<h2>Repeating things</h2>
<p>
  You might wonder how a language without <code>for</code> and <code>while</code> gets anything done. The trick is
  to ask <em>why</em> you want to repeat something. There are only a few reasons, and each has its own tool.
</p>
<p><strong>To do something with every element</strong>, use <code>each</code>:</p>
<Example
  code={`
    each(['nas', 'pi'], host => print('checking {host}'))
    each(range(3), i => print('round {i}'))
  `}
/>
<p>
  <strong>To make a new list from an old one</strong>, use a <em>comprehension</em> or <code>map</code> and
  <code>filter</code>:
</p>
<Example
  code={`
    let words = ['tree', 'house', 'car']
    print([w->upper() for w in words if len(w) > 3])   # → ['TREE', 'HOUSE']
  `}
/>
<p>
  <strong>To boil a list down to one value</strong>, there is <code>sum</code>, <code>count</code>, <code>max</code>
  and others, and <code>reduce</code> for everything else:
</p>
<Example
  code={`
    print(sum([3, 4, 5]))                              # → 12
    print(reduce([3, 4, 5], 1, (so_far, x) => so_far * x))   # → 60
  `}
/>
<p>
  <strong>To go on until something happens</strong>, write a function that calls itself.
  <DocLink to="./functions/recursion">Recursion</DocLink> explains how:
</p>
<Example
  code={`
    # How often can you double 1 before it passes the limit?
    @acc(n = 1, times = 0)
    fn doublings(limit: int) -> int
      if n > limit: times
      else: doublings(limit, n=n * 2, times=times + 1)

    print(doublings(1000))                             # → 10
  `}
/>
<p>
  <strong>To wait for keys, time or requests</strong>, there are special loops for
  <DocLink to="programs/interactive">interactive programs</DocLink>.
</p>
<p>Next, we give our data a shape: <DocLink to="./records">Domain modelling</DocLink>.</p>
