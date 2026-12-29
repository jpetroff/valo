<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Collections',
    order: 7,
    description: 'Lists, tuples and dicts: which to use, how to work with them, and the functions you will need most.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>Valo has three collections:</p>
<table>
  <thead><tr><th>Type</th><th>Use it for</th></tr></thead>
  <tbody>
    <tr><td><strong>list</strong> <code>[1, 2, 3]</code></td><td>any number of things of the same kind, in order</td></tr>
    <tr><td><strong>tuple</strong> <code>('nas', 22)</code></td><td>a few things that belong together; often the result of a function</td></tr>
    <tr><td><strong>dict</strong> <code>{"{'a': 1}"}</code></td><td>finding a value by its key</td></tr>
  </tbody>
</table>
<p>
  If you are about to use a dict with a fixed set of keys, think about a <DocLink to="./records">record</DocLink>
  instead. It checks the names and types of its fields.
</p>
<p>
  All of them are values that never change. A function like <code>append</code> returns a new list and leaves the
  old one alone.
</p>

<h2>Lists</h2>
<Example
  code={`
    let xs = [10, 20, 30]
    print(xs[0])                         # → 10
    print(xs[1:])                        # → [20, 30]
    print(xs + [40])                     # → [10, 20, 30, 40]
    print(xs->append(40)->reverse())     # → [40, 30, 20, 10]
    print(20 in xs)                      # → true
    print(xs)                            # → [10, 20, 30]
  `}
/>
<p>
  Positions start at 0. Asking for one that does not exist is an error; <code>get</code>, <code>head</code> and
  <code>last</code> are forgiving and return <code>none</code>:
</p>
<Example
  code={`
    let xs = [10, 20, 30]
    print(last(xs))                      # → 30
    print(get(xs, 9))                    # → none
    print(head([]))                      # → none
    print(xs[9])                         # error[R0401]
  `}
/>
<p><code>range</code> makes a list of numbers. The end is not included:</p>
<Example
  code={`
    print(range(5))                      # → [0, 1, 2, 3, 4]
    print(range(2, 5))                   # → [2, 3, 4]
    print(range(10, 0, step=-3))         # → [10, 7, 4, 1]
  `}
/>

<h2>Tuples</h2>
<p>A tuple has a fixed size, and each position has its own meaning and type. You read its parts by position:</p>
<Example
  code={`
    fn min_max(xs: list<int>) -> (int, int) = (min(xs), max(xs))

    let range = min_max([3, 9, 4])
    print('from {range[0]} to {range[1]}')   # → from 3 to 9
  `}
/>

<h2>Dicts</h2>
<p>A dict connects keys with values. It remembers the order in which you put them in:</p>
<Example
  code={`
    let ports = {'ssh': 22, 'http': 80}
    print(ports['ssh'])                  # → 22
    print(ports.http)                    # → 80
    print(ports->get('ftp'))             # → none
    print('ftp' in ports)                # → false
    print(ports->set('dns', 53)->remove('ssh'))   # → {'http': 80, 'dns': 53}
  `}
/>
<p>
  <code>ports.http</code> is short for <code>ports['http']</code>. In both cases a missing key is an error, so use
  <code>get</code> when you are not sure.
</p>
<p>
  Keys are strings, ints, bools or tuples of these. In a literal, a key is an expression like any other, so put
  quotes around names: <code>{"{name: 1}"}</code> uses the <em>value</em> of <code>name</code>.
</p>
<p>A dict is not a list. To go through one, choose what you want to see:</p>
<Example
  code={`
    let ports = {'ssh': 22, 'http': 80}
    print(ports->keys())                 # → ['ssh', 'http']
    print(ports->values())               # → [22, 80]
    each(ports->items(), kv => print('{kv[0]} uses port {kv[1]}'))
    print(ports->map_values(p => p + 8000))   # → {'ssh': 8022, 'http': 8080}
  `}
/>
<Callout kind="note" title="Where are the sets?">
  <p>
    There is no set type. <code>uniq(xs)</code> removes repeats from a list, and lists have <code>union</code>,
    <code>intersect</code> and <code>difference</code>. For fast lookups, use a dict with <code>true</code> as
    value.
  </p>
</Callout>

<h2>Comprehensions</h2>
<p>
  A <em>comprehension</em> describes a new list by its elements. Read it from the middle: <em>for</em> each
  <code>n</code> in a list, <em>if</em> a condition holds, take this value.
</p>
<Example
  code={`
    print([n * n for n in range(6) if n % 2 == 1])       # → [1, 9, 25]
    print(['{x}{y}' for x in ['a', 'b'] for y in [1, 2]])   # → ['a1', 'a2', 'b1', 'b2']
    print({h: len(h) for h in ['nas', 'pi']})            # → {'nas': 3, 'pi': 2}
  `}
/>

<h2>Functions for lists</h2>
<p>
  These functions need no import. They take the list first, which makes them a good fit for
  <DocLink to="./functions#the-pipe">pipes</DocLink>.
</p>

<h3>Changing every element</h3>
<Example
  code={`
    let words = ['the', 'quick', 'brown', 'fox']
    print(map(words, len))                         # → [3, 5, 5, 3]
    print(filter(words, w => 'o' in w))            # → ['brown', 'fox']
    print(flat_map(words, w => [w, w->upper()]) |> take(4))   # → ['the', 'THE', 'quick', 'QUICK']
  `}
/>

<h3>Asking questions</h3>
<Example
  code={`
    let ages = [34, 7, 51, 16]
    print(any(ages, a => a >= 50))                 # → true
    print(all(ages, a => a >= 18))                 # → false
    print(count(ages, a => a >= 18))               # → 2
    print(find(ages, a => a < 18))                 # → 7
    print((sum(ages), min(ages), max(ages)))       # → (108, 7, 51)
  `}
/>

<h3>Sorting</h3>
<p>
  <code>sort</code> puts the smallest first. With <code>key=</code> you say what to compare; for numbers, a minus
  sign turns the order around:
</p>
<Example
  code={`
    let people = [('ann', 34), ('bob', 7), ('cy', 34)]
    print(sort(people, key=p => p[1]))             # → [('bob', 7), ('ann', 34), ('cy', 34)]
    print(sort(people, key=p => -p[1]))            # → [('ann', 34), ('cy', 34), ('bob', 7)]
    print(sort(['pi', 'nas'])->reverse())          # → ['pi', 'nas']
  `}
/>
<p>
  People of the same age stay in the order in which they were. So to sort by age <em>and then</em> by name, sort by
  name first and by age afterwards.
</p>

<h3>Grouping</h3>
<p>This is where scripts often get long in other languages:</p>
<Example
  code={`
    let sales = [
      {'who': 'ann', 'region': 'north', 'n': 120},
      {'who': 'bob', 'region': 'south', 'n': 80},
      {'who': 'ann', 'region': 'south', 'n': 45},
    ]
    print(count_by(sales, s => s.region))          # → {'north': 1, 'south': 2}

    let by_person = group_by(sales, s => s.who)
    print(by_person->map_values(list => sum(list, key=s => s.n)))   # → {'ann': 165, 'bob': 80}
  `}
/>

<h3>Reducing</h3>
<p>
  <code>reduce</code> goes through a list and keeps one value up to date. Everything above could be written with it,
  so reach for it when nothing else fits:
</p>
<Example
  code={`
    let moves = ['up', 'up', 'down', 'up']
    let floor = reduce(moves, 0, (floor, m) => if m == 'up' then floor + 1 else floor - 1)
    print(floor)                                   # → 2
  `}
/>
<p>
  <DocLink to="reference/prelude">Standard functions</DocLink> and
  <DocLink to="reference/methods">Methods of the built-in types</DocLink> list everything there is.
</p>

<h2>Nested data</h2>
<p>
  Data from JSON files is often several levels deep. A <em>path</em>, which is a list of keys and positions, reaches
  into it:
</p>
<Example
  code={`
    let config = {'server': {'host': 'nas', 'ports': [22, 80]}}

    print(config.server.ports[1])                              # → 80
    print(get_in(config, ['server', 'user'], default='root'))  # → root

    let updated = update_in(config, ['server', 'ports'], ports => ports->append(443))
    print(updated.server.ports)                                # → [22, 80, 443]
    print(set_in(config, ['server', 'host'], 'pi').server.host)   # → pi
  `}
/>
