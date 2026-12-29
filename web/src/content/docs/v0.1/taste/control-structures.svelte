<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Control structures',
    order: 2,
    description: 'if and match, and what takes the place of loops.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>if</h2>
<p><code>if</code> chooses between two values. It is an expression, so you can use it wherever a value goes:</p>
<Example
  code={`
    let used = 87
    let level = if used > 80 then 'warn' else 'ok'
    print(level)               # → warn
  `}
/>
<p>For longer branches there is a form with blocks. The value of a block is its last line:</p>
<Example
  code={`
    let used = 95
    if used > 90:
      let over = used - 90
      print('{over} points too high')   # → 5 points too high
    elif used > 80:
      print('getting full')
    else:
      print('fine')
  `}
/>

<h2>match</h2>
<p>
  <code>match</code> compares a value with patterns, from top to bottom, and takes the first that fits. A pattern
  can name parts of the value:
</p>
<Example
  code={`
    fn answer(line: str) -> str
      match line:
        'quit' ~> 'bye'
        'hello {name}' ~> 'hello to you, {name}'
        'add {a: int} {b: int}' ~> '{a + b}'
        _ ~> 'sorry?'

    print(answer('hello Ann'))     # → hello to you, Ann
    print(answer('add 2 40'))      # → 42
    print(answer('sing'))          # → sorry?
  `}
/>
<p><code>_</code> fits everything, so it makes a good last line.</p>

<h2>No loops?</h2>
<p>
  Valo has no <code>for</code> or <code>while</code> statement. Most loops go through a list, and for that you say
  what should happen to its elements:
</p>
<Example
  code={`
    each(['nas', 'pi'], host => print('checking {host}'))
    let squares = [n * n for n in range(5)]
    print(squares)                 # → [0, 1, 4, 9, 16]
    print(sum(squares))            # → 30
  `}
/>
<p>
  <code>each</code> calls a function for every element. <code>[… for … in …]</code> is a <em>list
  comprehension</em>, which makes a new list from an old one. The few loops that remain are functions that call
  themselves, as you will see <DocLink to="./functions">in a moment</DocLink>.
</p>
<p>You'll learn more in <DocLink to="language/control-flow">Control structures</DocLink>.</p>
