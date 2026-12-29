<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Methods of the built-in types',
    nav: 'Methods',
    order: 3,
    description: 'What you can call with -> on strings, lists, tuples and dicts.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  You call a method with an arrow: <code>s-&gt;trim()</code>. None of them changes the value; they all return a new
  one. For your own types see <DocLink to="language/records#methods">Methods</DocLink>.
</p>

<h2>Strings</h2>
<table>
  <thead><tr><th>Method</th><th>What it returns</th></tr></thead>
  <tbody>
    <tr><td><code>s-&gt;trim()</code></td><td>without spaces at both ends</td></tr>
    <tr><td><code>s-&gt;upper()</code>, <code>s-&gt;lower()</code></td><td>in upper or lower case</td></tr>
    <tr><td><code>s-&gt;lines()</code>, <code>s-&gt;words()</code></td><td>a list of lines, or of words</td></tr>
    <tr><td><code>s-&gt;starts_with(t)</code>, <code>s-&gt;ends_with(t)</code>, <code>s-&gt;contains(t)</code></td><td>a bool; <code>t in s</code> is the same as the last</td></tr>
    <tr><td><code>s-&gt;len()</code>, <code>s-&gt;slice(a, b)</code></td><td>the same as <code>len(s)</code> and <code>s[a:b]</code></td></tr>
    <tr><td><code>s-&gt;split(p)</code></td><td>the same as <code>s \ p</code></td></tr>
    <tr><td><code>s-&gt;matches(p)</code>, <code>s-&gt;find_all(p)</code></td><td>the same as <code>s \? p</code> and <code>s \?? p</code></td></tr>
    <tr><td><code>s-&gt;captures(r)</code></td><td>the first match of a regex and its groups, or <code>none</code></td></tr>
    <tr><td><code>s-&gt;replace(p, new)</code>, <code>s-&gt;remove(p)</code></td><td>the same as <code>s \/ (p, new)</code> and <code>s \- p</code></td></tr>
    <tr><td><code>{"s->rewrite({'a': 'b', …})"}</code></td><td>several replacements at once; also <code>{"s \\/ {…}"}</code></td></tr>
    <tr><td><code>s-&gt;to_base64()</code>, <code>s-&gt;to_hex()</code>, <code>s-&gt;url_encode()</code></td><td>encoded text</td></tr>
    <tr><td><code>s-&gt;from_base64()</code>, <code>s-&gt;from_hex()</code></td><td>a result with the decoded text</td></tr>
    <tr><td><code>s-&gt;url_decode()</code></td><td>the decoded text</td></tr>
  </tbody>
</table>
<p>
  A pattern <code>p</code> is a string or a
  <DocLink to="language/strings#regular-expressions">regular expression</DocLink>.
</p>
<Example
  code={`
    print('  Hi  '->trim()->lower())     # → hi
    print('a=1&b=2'->split('&'))         # → ['a=1', 'b=2']
    print('cat and dog'->rewrite({'cat': 'dog', 'dog': 'cat'}))   # → dog and cat
    print('hé?'->url_encode())           # → h%C3%A9%3F
  `}
/>

<h2>Lists</h2>
<p>
  <code>len</code>, <code>get</code>, <code>contains</code>, <code>index_of</code>, <code>slice</code> and
  <code>reverse</code> work for tuples, too.
</p>
<table>
  <thead><tr><th>Method</th><th>What it returns</th></tr></thead>
  <tbody>
    <tr><td><code>xs-&gt;append(x)</code></td><td>with <code>x</code> at the end; to join two lists, use <code>+</code></td></tr>
    <tr><td><code>xs-&gt;insert(i, x)</code>, <code>xs-&gt;set(i, x)</code>, <code>xs-&gt;remove_at(i)</code></td><td>with a change at position <code>i</code></td></tr>
    <tr><td><code>xs-&gt;reverse()</code></td><td>in the opposite order</td></tr>
    <tr><td><code>xs-&gt;slice(a, b)</code></td><td>the same as <code>xs[a:b]</code></td></tr>
    <tr><td><code>xs-&gt;contains(x)</code></td><td>the same as <code>x in xs</code></td></tr>
    <tr><td><code>xs-&gt;index_of(x)</code></td><td>the position of <code>x</code>, or <code>none</code></td></tr>
    <tr><td><code>xs-&gt;len()</code>, <code>xs-&gt;get(i)</code></td><td>the same as <code>len(xs)</code> and <code>get(xs, i)</code></td></tr>
    <tr><td><code>xs-&gt;union(ys)</code>, <code>xs-&gt;intersect(ys)</code>, <code>xs-&gt;difference(ys)</code></td><td>lists used as sets</td></tr>
    <tr><td><code>xs-&gt;join(sep)</code></td><td>for a list of strings; the same as <code>xs \* sep</code></td></tr>
  </tbody>
</table>
<Example
  code={`
    let xs = ['a', 'b', 'c']
    print(xs->insert(1, 'x'))            # → ['a', 'x', 'b', 'c']
    print(xs->remove_at(0))              # → ['b', 'c']
    print(xs->index_of('c'))             # → 2
    print(xs->intersect(['c', 'a', 'z']))   # → ['a', 'c']
  `}
/>

<h2>Dicts</h2>
<table>
  <thead><tr><th>Method</th><th>What it returns</th></tr></thead>
  <tbody>
    <tr><td><code>d-&gt;get(k)</code></td><td>the value, or <code>none</code></td></tr>
    <tr><td><code>d-&gt;set(k, v)</code>, <code>d-&gt;remove(k)</code></td><td>with a change</td></tr>
    <tr><td><code>d-&gt;keys()</code>, <code>d-&gt;values()</code>, <code>d-&gt;items()</code></td><td>lists of keys, values, or pairs</td></tr>
    <tr><td><code>d-&gt;contains(k)</code>, <code>d-&gt;len()</code></td><td>the same as <code>k in d</code> and <code>len(d)</code></td></tr>
    <tr><td><code>d-&gt;merge(other, deep=false)</code></td><td>both together; <code>other</code> wins; <code>deep=true</code> also merges dicts inside</td></tr>
    <tr><td><code>d-&gt;pick(keys)</code>, <code>d-&gt;omit(keys)</code></td><td>only these keys, or all others</td></tr>
    <tr><td><code>d-&gt;map_values(f)</code></td><td>with <code>f(v)</code> for every value</td></tr>
    <tr><td><code>d-&gt;filter(p)</code></td><td>the entries for which <code>p(k, v)</code> is true</td></tr>
    <tr><td><code>d-&gt;invert()</code></td><td>from values to keys</td></tr>
  </tbody>
</table>
<Example
  code={`
    let d = {'ssh': 22, 'http': 80, 'dns': 53}
    print(d->pick(['ssh', 'dns']))       # → {'ssh': 22, 'dns': 53}
    print(d->filter((k, v) => v > 50))   # → {'http': 80, 'dns': 53}
    print(d->merge({'http': 8080, 'ftp': 21})->keys())   # → ['ssh', 'http', 'dns', 'ftp']
    print(d->invert()[22])               # → ssh
  `}
/>
