<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Collections',
    order: 5,
    description: 'Lists, tuples and dicts, and the functions that work on them.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  A <em>list</em> holds any number of values, a <em>tuple</em> a fixed number, and a <em>dict</em> finds values by a
  key:
</p>
<Example
  code={`
    let hosts = ['nas', 'pi', 'mac']
    let pair = ('nas', 22)
    let ports = {'ssh': 22, 'http': 80}

    print(hosts[0])                      # → nas
    print(hosts[1:])                     # → ['pi', 'mac']
    print(pair[1])                       # → 22
    print(ports.http)                    # → 80
    print('ftp' in ports)                # → false
  `}
/>
<p>Like all values, they never change. "Adding" something gives you a new collection:</p>
<Example
  code={`
    let ports = {'ssh': 22}
    let more = ports->set('http', 80)
    print(more)                          # → {'ssh': 22, 'http': 80}
    print(ports)                         # → {'ssh': 22}
  `}
/>

<h2>Working on whole lists</h2>
<p>Valo comes with many functions that take a list and give you something new. A few of them do most of the work:</p>
<Example
  code={`
    let sales = [
      {'who': 'ann', 'amount': 120},
      {'who': 'bob', 'amount': 80},
      {'who': 'ann', 'amount': 45},
    ]
    print(map(sales, s => s.amount))               # → [120, 80, 45]
    print(filter(sales, s => s.amount > 100))      # → [{'who': 'ann', 'amount': 120}]
    print(sum(sales, key=s => s.amount))           # → 245
    print(count_by(sales, s => s.who))             # → {'ann': 2, 'bob': 1}
    print(max(sales, key=s => s.amount).who)       # → ann
  `}
/>
<p>You'll learn more in <DocLink to="language/collections">Collections</DocLink>.</p>
