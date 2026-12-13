<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Standard functions',
    nav: 'Standard functions',
    order: 2,
    description: 'The prelude: functions every program has without an import.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  These functions need no import. Like any global name they can be shadowed by your own <code>let</code> or
  <code>fn</code>. List functions take the list first, so they read well in a pipe.
</p>

<h2>Output and conversion</h2>
<table>
  <thead><tr><th>Function</th><th>Result</th></tr></thead>
  <tbody>
    <tr><td><code>print(x, end='\n')</code></td><td>writes <code>x</code>, then <code>end</code>; one value only</td></tr>
    <tr><td><code>str(x)</code></td><td>the text that <code>print</code> shows</td></tr>
    <tr><td><code>int(x)</code>, <code>float(x)</code></td><td>number conversions; <code>int</code> truncates toward zero</td></tr>
  </tbody>
</table>

<h2>Collections</h2>
<table>
  <thead><tr><th>Function</th><th>Result</th></tr></thead>
  <tbody>
    <tr><td><code>len(x)</code></td><td>elements of a list, tuple or dict; characters of a string</td></tr>
    <tr><td><code>get(xs, i)</code></td><td><code>xs[i]</code>, or <code>none</code> when it is not there</td></tr>
    <tr><td><code>range(a, b=0, step=1)</code></td><td><code>range(n)</code> is <code>[0, …, n-1]</code>; <code>range(a, b)</code> is <code>[a, …, b-1]</code></td></tr>
    <tr><td><code>dict(pairs)</code></td><td>a dict from <code>(key, value)</code> pairs</td></tr>
    <tr><td><code>head(xs)</code>, <code>last(xs)</code></td><td>the first / last element, or <code>none</code></td></tr>
  </tbody>
</table>
<Example
  code={`
    print((len('naïve'), len([1, 2]), len({'a': 1})))   # → (5, 2, 1)
    print((range(3), range(2, 5)))                     # → ([0, 1, 2], [2, 3, 4])
    print(range(10, 0, step=-3))                       # → [10, 7, 4, 1]
    print((head('abc'), last([1, 2]), head([])))       # → ('a', 2, none)
  `}
  expected={`
    (5, 2, 1)
    ([0, 1, 2], [2, 3, 4])
    [10, 7, 4, 1]
    ('a', 2, none)
  `}
/>

<h2>List functions</h2>
<table>
  <thead><tr><th>Function</th><th>Result</th></tr></thead>
  <tbody>
    <tr><td><code>map(xs, f)</code></td><td><code>[f(x) for x in xs]</code></td></tr>
    <tr><td><code>filter(xs, p)</code></td><td>the elements for which <code>p</code> is true</td></tr>
    <tr><td><code>reduce(xs, init, f)</code></td><td><code>f(…f(f(init, x0), x1)…)</code></td></tr>
    <tr><td><code>flat_map(xs, f)</code></td><td>the lists <code>f(x)</code> joined into one</td></tr>
    <tr><td><code>each(xs, f)</code></td><td>calls <code>f(x)</code> for every element, for its effects</td></tr>
    <tr><td><code>sort(xs, key=none)</code></td><td>ascending, by <code>&lt;</code> or by <code>key(x)</code>; stable</td></tr>
    <tr><td><code>min(xs, key=none)</code>, <code>max(xs, key=none)</code></td><td>the least / greatest element, or <code>none</code></td></tr>
  </tbody>
</table>
<Example
  code={`
    let words = 'the quick brown fox jumps'->words()
    print(map(words, len))                             # → [3, 5, 5, 3, 5]
    print(filter(words, w => 'o' in w))                # → ['brown', 'fox']
    print(reduce(words, 0, (n, w) => n + len(w)))      # → 21
    print(sort(words, key=len))                        # → ['the', 'fox', 'quick', 'brown', 'jumps']
    print((min(words), max(words, key=len)))           # → ('brown', 'quick')
  `}
  expected={`
    [3, 5, 5, 3, 5]
    ['brown', 'fox']
    21
    ['the', 'fox', 'quick', 'brown', 'jumps']
    ('brown', 'quick')
  `}
/>

<h2>More helpers</h2>
<table>
  <thead><tr><th>Function</th><th>Result</th></tr></thead>
  <tbody>
    <tr><td><code>zip(a, b)</code>, <code>enumerate(xs)</code></td><td>pairs by index; <code>(index, element)</code> pairs</td></tr>
    <tr><td><code>find(xs, p)</code>, <code>find_index(xs, p)</code></td><td>the first element for which <code>p</code> is true, or its index</td></tr>
    <tr><td><code>any(xs, p)</code>, <code>all(xs, p)</code>, <code>count(xs, p)</code></td><td>whether some / every element fits; how many do</td></tr>
    <tr><td><code>sum(xs, key=none)</code></td><td>the sum of the elements, or of <code>key(x)</code></td></tr>
    <tr><td><code>uniq(xs, key=none)</code></td><td>without repeats, the first kept</td></tr>
    <tr><td><code>group_by(xs, key)</code>, <code>count_by(xs, key)</code>, <code>index_by(xs, key)</code></td><td>dicts by <code>key(x)</code></td></tr>
    <tr><td><code>partition(xs, p)</code>, <code>chunk(xs, n)</code></td><td>split in two by <code>p</code>; lists of <code>n</code></td></tr>
    <tr><td><code>take</code>, <code>drop</code>, <code>take_while</code>, <code>drop_while</code></td><td>the front / the rest of a list</td></tr>
    <tr><td><code>flatten(xs)</code>, <code>compact(xs)</code></td><td>one level of nesting removed; <code>none</code>s removed</td></tr>
  </tbody>
</table>
<Example
  code={`
    let sales = [
      {'who': 'ann', 'region': 'north', 'amount': 120},
      {'who': 'bob', 'region': 'south', 'amount': 80},
      {'who': 'ann', 'region': 'south', 'amount': 45},
      {'who': 'cy', 'region': 'north', 'amount': 200},
    ]
    print(sum(sales, key=s => s['amount']))           # → 445
    print(count_by(sales, s => s['region']))          # → {'north': 2, 'south': 2}
    print(uniq(map(sales, s => s['who'])))            # → ['ann', 'bob', 'cy']
    print(partition([1, 2, 3, 4, 5], x => x % 2 == 0))   # → ([2, 4], [1, 3, 5])
    print(chunk(range(7), 3))                         # → [[0, 1, 2], [3, 4, 5], [6]]
    print(zip(['a', 'b'], [1, 2]) |> dict)            # → {'a': 1, 'b': 2}
  `}
  expected={`
    445
    {'north': 2, 'south': 2}
    ['ann', 'bob', 'cy']
    ([2, 4], [1, 3, 5])
    [[0, 1, 2], [3, 4, 5], [6]]
    {'a': 1, 'b': 2}
  `}
/>

<h2>Results and none</h2>
<p>
  <code>ok</code>, <code>err</code>, <code>is_ok</code>, <code>is_err</code>, <code>context</code>, <code>unwrap</code>
  and <code>or_else</code> are described in <DocLink to="language/errors" />.
</p>

<h2>Nested data</h2>
<p>A path is a list of keys, indexes and field names. <code>set_in</code> and <code>update_in</code> return a new value.</p>
<Example
  code={`
    let cfg = {'server': {'host': 'nas', 'ports': [22, 80]}}
    print(get_in(cfg, ['server', 'ports', 1]))                 # → 80
    print(get_in(cfg, ['server', 'user'], default='root'))     # → root
    print(set_in(cfg, ['db', 'name'], 'app')['db'])            # → {'name': 'app'}
    print(update_in(cfg, ['server', 'ports'], ps => ps->append(443))['server']['ports'])
    print(cfg['server']['ports'])                              # → [22, 80]
  `}
  expected={`
    80
    root
    {'name': 'app'}
    [22, 80, 443]
    [22, 80]
  `}
/>
