<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Control flow',
    order: 4,
    description: 'if, blocks as expressions, match with its patterns, and functions written as clauses.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Example } from '$lib/docs/widgets'
</script>

<h2>if</h2>
<p>
  <code>if</code> is an expression, so <strong>both branches are required</strong>. The condition must be a
  <code>bool</code>. The inline form uses <code>then</code> and <code>else</code>; the block form uses <code>:</code>,
  <code>elif</code> and <code>else</code>.
</p>
<Example
  code={`
    let n = 7
    print(if n % 2 == 0 then 'even' else 'odd')   # → odd

    fn describe(n: int) -> str
      if n > 100:
        let excess = n - 100
        'too big by {excess}'
      elif n < 0: 'negative'
      else: 'fine'

    print(describe(130))                           # → too big by 30
    print(describe(5))                             # → fine
  `}
  expected={`
    odd
    too big by 30
    fine
  `}
/>

<h2>Blocks are expressions</h2>
<p>An indented block's value is its last line, and the names bound inside it end with it:</p>
<Example
  code={`
    let area = if true:
      let w = 3
      let h = 4
      w * h
    else: 0
    print(area)                            # → 12
  `}
  expected="12"
/>

<h2>match</h2>
<p><code>match</code> tries <strong>patterns</strong> from top to bottom and evaluates the first arm that fits. <code>~&gt;</code> separates a pattern from its value.</p>
<Example
  code={`
    fn describe(x: any) -> str
      match x:
        0 ~> 'zero'
        n: int if n < 0 ~> 'negative'
        n: int ~> 'int {n}'
        s: str | none ~> 'text or nothing'
        ok(v) ~> 'fine: {v}'
        err(e) ~> 'failed: {e}'
        _ ~> 'something else'

    print(describe(-3))                    # → negative
    print(describe(7))                     # → int 7
    print(describe(none))                  # → text or nothing
    print(describe(ok(1)))                 # → fine: 1
    print(describe(1.5))                   # → something else
  `}
  expected={`
    negative
    int 7
    text or nothing
    fine: 1
    something else
  `}
/>
<table>
  <thead><tr><th>Pattern</th><th>Fits</th></tr></thead>
  <tbody>
    <tr><td><code>1</code>, <code>'a'</code>, <code>true</code>, <code>none</code></td><td>an equal value of the same type</td></tr>
    <tr><td><code>n</code></td><td>anything, and names it <code>n</code></td></tr>
    <tr><td><code>_</code></td><td>anything</td></tr>
    <tr><td><code>n: int</code>, <code>c: circle</code></td><td>a value of that type</td></tr>
    <tr><td><code>ok(p)</code>, <code>err(p)</code></td><td>a result whose content fits <code>p</code></td></tr>
    <tr><td><code>'GET {'{path}'}'</code></td><td>a string of this form</td></tr>
    <tr><td><code>re'(?&lt;n&gt;\d+)%'</code></td><td>a string in which the regex is found</td></tr>
  </tbody>
</table>
<Callout kind="warning" title="A bare name always binds">
  <p>
    <code>limit ~&gt; …</code> does not compare with an existing <code>limit</code>: it names whatever comes. Compare with
    a guard: <code>x if x == limit ~&gt; …</code>.
  </p>
</Callout>

<h3>Text patterns</h3>
<p>A string with holes takes a string apart; holes may convert to <code>int</code> or <code>float</code>. A regex pattern binds its named groups.</p>
<Example
  code={String.raw`
    fn route(line: str) -> str
      match line:
        'GET {path} HTTP/{v: float}' ~> '{path} ({v})'
        re'^(?<word>\w+)!(?<n>\d)?$' ~> '{word} {or_else(n, '-')}'
        _ ~> 'other'

    print(route('GET /a b HTTP/1.1'))      # → /a b (1.1)
    print(route('hey!'))                   # → hey -
    print(route('nothing'))                # → other
  `}
  expected={`
    /a b (1.1)
    hey -
    other
  `}
/>

<h2 id="clauses">Clauses</h2>
<p>A function that only matches its parameters can be written as clauses, one pattern per parameter:</p>
<Example
  code={`
    fn gcd(a: int, b: int) -> int
      | a, 0 ~> a
      | a, b ~> gcd(b, a % b)

    fn sign(n: int) -> str
      | 0 ~> 'zero'
      | n if n < 0 ~> 'minus'
      | _ ~> 'plus'

    print(gcd(1071, 462))                  # → 21
    print(sign(-4))                        # → minus
  `}
  expected={`
    21
    minus
  `}
/>
<p>An arm that can never run is a compile error. If no arm fits, the program stops with R0210.</p>
