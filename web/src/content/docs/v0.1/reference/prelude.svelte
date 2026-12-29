<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Standard functions',
    order: 2,
    description: 'The functions that every program has without an import.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  These functions are always there. Those for lists take the list first, so they work well in a
  <DocLink to="language/functions#the-pipe">pipe</DocLink>. Parameters shown with <code>=</code> are optional and
  passed by name, as in <code>sort(xs, key=len)</code>.
</p>
<p>
  Where a function takes a list, it also takes a tuple, a string (its characters) and your own types with a method
  <code>iter</code>.
</p>

<h2>Output and conversion</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>print(x, end='\n')</code></td><td>writes a value and a line break</td></tr>
    <tr><td><code>str(x)</code></td><td>the text that <code>print</code> shows</td></tr>
    <tr><td><code>int(x)</code></td><td>a float without its fraction</td></tr>
    <tr><td><code>float(x)</code></td><td>an int as a float</td></tr>
    <tr><td><code>int::parse(s)</code>, <code>float::parse(s)</code></td><td>the number in a text, or <code>none</code></td></tr>
    <tr><td><code>str::format(x, spec)</code></td><td>a value in a <DocLink to="language/strings#formats">format</DocLink> that is made at run time</td></tr>
    <tr><td><code>regex::new(s)</code></td><td>a regular expression from a text; a result</td></tr>
    <tr><td><code>int::is(x)</code>, <code>str::is(x)</code>, …</td><td>whether <code>x</code> has this type; also for <code>float</code>, <code>bool</code>, <code>list</code>, <code>tuple</code>, <code>dict</code>, <code>regex</code></td></tr>
  </tbody>
</table>
<Example
  code={`
    print('no line break', end='; ')
    print(str(1.5) + '!')                # → no line break; 1.5!
    print((int(-2.9), float(3)))         # → (-2, 3.0)
    print((int::parse(' 42 '), float::parse('1.5'), int::parse('?')))   # → (42, 1.5, none)
    print(str::format(3.14159, '.2'))    # → 3.14
    print((int::is(3), list::is('x')))   # → (true, false)
  `}
/>

<h2>Making and reading collections</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>range(n)</code>, <code>range(a, b, step=1)</code></td><td>the ints from 0 or <code>a</code> up to, not including, the end</td></tr>
    <tr><td><code>dict(pairs)</code></td><td>a dict from a list of <code>(key, value)</code></td></tr>
    <tr><td><code>len(x)</code></td><td>the number of elements, keys or characters</td></tr>
    <tr><td><code>get(xs, i)</code></td><td>the element at <code>i</code>, or <code>none</code></td></tr>
    <tr><td><code>head(xs)</code>, <code>last(xs)</code></td><td>the first or last element, or <code>none</code></td></tr>
  </tbody>
</table>
<Example
  code={`
    print(range(10, 0, step=-3))         # → [10, 7, 4, 1]
    print(dict([('a', 1), ('b', 2)]))    # → {'a': 1, 'b': 2}
    print((len('naïve'), len({'a': 1})))   # → (5, 1)
    print((get([5, 6], 1), get([5, 6], 2)))   # → (6, none)
  `}
/>

<h2>Transforming lists</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>map(xs, f)</code></td><td><code>f(x)</code> for every element</td></tr>
    <tr><td><code>filter(xs, p)</code></td><td>the elements for which <code>p</code> is true</td></tr>
    <tr><td><code>flat_map(xs, f)</code></td><td>the lists that <code>f</code> returns, joined into one</td></tr>
    <tr><td><code>each(xs, f)</code></td><td>calls <code>f</code> for every element and drops the results</td></tr>
    <tr><td><code>reduce(xs, start, f)</code></td><td>goes through the list with a running value: <code>f(value, x)</code></td></tr>
    <tr><td><code>sort(xs, key=none)</code></td><td>the elements in ascending order, compared by <code>key(x)</code></td></tr>
    <tr><td><code>zip(a, b)</code></td><td>pairs of elements at the same position</td></tr>
    <tr><td><code>enumerate(xs)</code></td><td>pairs of position and element</td></tr>
    <tr><td><code>flatten(xs)</code></td><td>a list of lists as one list</td></tr>
    <tr><td><code>compact(xs)</code></td><td>the elements that are not <code>none</code></td></tr>
    <tr><td><code>uniq(xs, key=none)</code></td><td>without repeats</td></tr>
  </tbody>
</table>
<Example
  code={`
    print(flat_map(['a b', 'c'], s => s->words()))   # → ['a', 'b', 'c']
    print(reduce([1, 2, 3], '', (s, n) => s + str(n)))   # → 123
    print(zip(['a', 'b'], [1, 2]))       # → [('a', 1), ('b', 2)]
    print(enumerate(['a', 'b']))         # → [(0, 'a'), (1, 'b')]
    print(compact([1, none, 2]))         # → [1, 2]
    print(uniq(['nas', 'pi', 'nas']))    # → ['nas', 'pi']
  `}
/>

<h2>Questions about lists</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>sum(xs, key=none)</code></td><td>the sum of the elements, or of <code>key(x)</code></td></tr>
    <tr><td><code>min(xs, key=none)</code>, <code>max(xs, key=none)</code></td><td>the smallest or greatest element, or <code>none</code></td></tr>
    <tr><td><code>count(xs, p)</code></td><td>for how many elements <code>p</code> is true</td></tr>
    <tr><td><code>any(xs, p)</code>, <code>all(xs, p)</code></td><td>whether <code>p</code> is true for one, or for all</td></tr>
    <tr><td><code>find(xs, p)</code>, <code>find_index(xs, p)</code></td><td>the first element for which <code>p</code> is true, or its position; else <code>none</code></td></tr>
  </tbody>
</table>
<Example
  code={`
    let words = ['the', 'quick', 'fox']
    print(sum(words, key=len))           # → 11
    print(max(words, key=len))           # → quick
    print(find_index(words, w => 'x' in w))   # → 2
  `}
/>

<h2>Taking lists apart</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>take(xs, n)</code>, <code>drop(xs, n)</code></td><td>the first <code>n</code> elements, or all others</td></tr>
    <tr><td><code>take_while(xs, p)</code>, <code>drop_while(xs, p)</code></td><td>the front of the list as long as <code>p</code> is true, or the rest</td></tr>
    <tr><td><code>partition(xs, p)</code></td><td>a tuple of the elements for which <code>p</code> is true and the others</td></tr>
    <tr><td><code>chunk(xs, n)</code></td><td>lists of <code>n</code> elements</td></tr>
    <tr><td><code>group_by(xs, key)</code></td><td>a dict from <code>key(x)</code> to the elements with that key</td></tr>
    <tr><td><code>count_by(xs, key)</code></td><td>a dict from <code>key(x)</code> to their number</td></tr>
    <tr><td><code>index_by(xs, key)</code></td><td>a dict from <code>key(x)</code> to the last element with that key</td></tr>
  </tbody>
</table>
<Example
  code={`
    print(take_while([1, 2, 9, 1], x => x < 5))   # → [1, 2]
    print(partition(range(6), x => x > 3))   # → ([4, 5], [0, 1, 2, 3])
    print(chunk(range(5), 2))            # → [[0, 1], [2, 3], [4]]
    print(group_by(['nas', 'pi', 'no'], w => w[0]))   # → {'n': ['nas', 'no'], 'p': ['pi']}
    print(index_by([('a', 1), ('b', 2)], p => p[0])['b'])   # → ('b', 2)
  `}
/>

<h2>Nested data</h2>
<p>A <em>path</em> is a list of keys, positions and field names.</p>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>get_in(x, path, default=none)</code></td><td>the value at the path</td></tr>
    <tr><td><code>set_in(x, path, value)</code></td><td><code>x</code> with another value there; missing dicts are made</td></tr>
    <tr><td><code>update_in(x, path, f)</code></td><td><code>x</code> with <code>f(old)</code> there</td></tr>
  </tbody>
</table>
<Example
  code={`
    let config = {'server': {'ports': [22, 80]}}
    print(get_in(config, ['server', 'ports', 1]))   # → 80
    print(set_in(config, ['db', 'name'], 'app').db)   # → {'name': 'app'}
    print(update_in(config, ['server', 'ports', 0], p => p + 1))   # → {'server': {'ports': [23, 80]}}
  `}
/>

<h2>Results and none</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>ok(x)</code>, <code>err(reason)</code></td><td>make a <DocLink to="language/errors">result</DocLink></td></tr>
    <tr><td><code>is_ok(r)</code>, <code>is_err(r)</code></td><td>which of the two it is</td></tr>
    <tr><td><code>or_else(x, default)</code></td><td>the value of an <code>ok</code>; <code>default</code> for an <code>err</code> or <code>none</code>; else <code>x</code> itself</td></tr>
    <tr><td><code>unwrap(x)</code></td><td>the value of an <code>ok</code>; stops the program for an <code>err</code> or <code>none</code></td></tr>
    <tr><td><code>context(r, text)</code></td><td>an <code>err</code> with a line about what was being done; an <code>ok</code> stays as it is</td></tr>
  </tbody>
</table>
