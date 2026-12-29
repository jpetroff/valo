<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Values',
    order: 1,
    description: 'Names, numbers, strings and the types of things.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>Names</h2>
<p><code>let</code> gives a value a name:</p>
<Example
  code={`
    let host = 'nas'
    let port = 8080
    print('{host}:{port}')     # → nas:8080
  `}
/>
<p>
  A name always keeps its value. There is no way to assign a new one, but you can use the same name again for a new
  value that is made from the old one:
</p>
<Example
  code={`
    let title = '  Hello  '
    let title = title->trim()
    print('[{title}]')         # → [Hello]
  `}
/>

<h2>Types</h2>
<p>Every value has a type. You rarely write it on a <code>let</code>, but you can, and then Valo checks it:</p>
<Example
  code={`
    let count: int = 3
    let ratio: float = 0.5
    let ready: bool = true
    let name: str = 'valo'
    let port: int = '8080'     # error[E0401]
  `}
/>
<p>These are the types you will meet most:</p>
<table>
  <thead><tr><th>Type</th><th>Example</th></tr></thead>
  <tbody>
    <tr><td><code>int</code></td><td><code>42</code>, <code>1_000_000</code></td></tr>
    <tr><td><code>float</code></td><td><code>1.5</code>, <code>2e3</code></td></tr>
    <tr><td><code>bool</code></td><td><code>true</code>, <code>false</code></td></tr>
    <tr><td><code>str</code></td><td><code>'text'</code></td></tr>
    <tr><td><code>list&lt;int&gt;</code></td><td><code>[1, 2, 3]</code></td></tr>
    <tr><td><code>dict&lt;str, int&gt;</code></td><td><code>{"{'a': 1}"}</code></td></tr>
    <tr><td><code>none</code></td><td><code>none</code>: no value</td></tr>
  </tbody>
</table>
<p>
  Valo never converts a value on its own. <code>'port ' + 8080</code> is an error, and so is <code>1 + 0.5</code>:
  say what you mean with <code>str(8080)</code> or <code>float(1)</code>.
</p>

<h2>Strings</h2>
<p>
  Strings stand in single quotes. <code>{"{…}"}</code> inside a string puts in the value of an expression, and may
  say how to format it:
</p>
<Example
  code={`
    let item = 'coffee'
    let price = 3.5
    print('{item:<10}{price:>6.2}')      # → coffee      3.50
    print('two cost {price * 2.0:.2}')   # → two cost 7.00
  `}
/>
<p>Text is what scripts are made of, so there are operators for it. They all start with a backslash:</p>
<Example
  code={String.raw`
    let line = 'nas,pi,mac'
    print(line \ ',')                    # → ['nas', 'pi', 'mac']
    print(['a', 'b'] \* ' and ')         # → a and b
    print('a1b22' \?? re'\d+')           # → ['1', '22']
  `}
/>
<p><code>\</code> splits, <code>\*</code> joins, and <code>\??</code> finds everything that fits a pattern.</p>
<p>
  You'll learn more in <DocLink to="language/values-and-types">Values and types</DocLink> and
  <DocLink to="language/strings">Strings and text</DocLink>.
</p>
