<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Values and types',
    order: 2,
    description: 'The built-in types, how they print and compare, text operators, collections, comprehensions and annotations.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Every value in valo is <strong>immutable</strong>: a list, a dict or a record never changes after it is made, and
  operations return new values. There is no implicit conversion: <code>1 + 2.0</code>, <code>'n = ' + 3</code> and
  <code>if 1:</code> are errors.
</p>

<h2>The built-in types</h2>
<table>
  <thead><tr><th>Type</th><th>Values</th><th>Literal</th></tr></thead>
  <tbody>
    <tr><td><code>int</code></td><td>64-bit signed integers; overflow is an error, never a wrap</td><td><code>42</code>, <code>0xff</code></td></tr>
    <tr><td><code>float</code></td><td>64-bit IEEE 754 numbers</td><td><code>1.5</code>, <code>2e3</code></td></tr>
    <tr><td><code>bool</code></td><td><code>true</code>, <code>false</code></td><td><code>true</code></td></tr>
    <tr><td><code>none</code></td><td>"no value"</td><td><code>none</code></td></tr>
    <tr><td><code>()</code></td><td>the unit value</td><td><code>()</code></td></tr>
    <tr><td><code>str</code></td><td>Unicode text</td><td><code>'text'</code></td></tr>
    <tr><td><code>regex</code></td><td>a compiled regular expression</td><td><code>re'\d+'</code></td></tr>
    <tr><td><code>list&lt;T&gt;</code></td><td>a sequence of values</td><td><code>[1, 2]</code></td></tr>
    <tr><td><code>(A, B)</code></td><td>a tuple: a fixed number of values</td><td><code>(1, 'a')</code></td></tr>
    <tr><td><code>dict&lt;K, V&gt;</code></td><td>keys and values, in insertion order</td><td><code>{"{'a': 1}"}</code></td></tr>
    <tr><td><code>T ! err</code></td><td>a result: <code>ok(v)</code> or <code>err(e)</code></td><td><code>ok(1)</code></td></tr>
    <tr><td><code>A -&gt; R</code></td><td>a function</td><td><code>x =&gt; x + 1</code></td></tr>
  </tbody>
</table>
<p>
  <code>str(x)</code> gives the text that <code>print(x)</code> shows. Inside collections, strings are quoted, so
  <code>['1']</code> and <code>[1]</code> look different:
</p>
<Example
  code={`
    print([1, 'a', none, (1.5, true), {'k': ['x']}])
    print('{ok('x')} {err(404)}')
  `}
  expected={`
    [1, 'a', none, (1.5, true), {'k': ['x']}]
    ok('x') err(404)
  `}
/>

<h2>Numbers</h2>
<p>
  <code>/</code> is true division and always gives a float; <code>//</code> and <code>%</code> round toward negative
  infinity. <code>int</code> and <code>float</code> <strong>never mix</strong>, not even in <code>==</code>: convert with
  <code>float(i)</code> and <code>int(f)</code>.
</p>
<Example
  code={`
    print(7 / 2)                # → 3.5
    print(-7 // 2)              # → -4
    print(-7 % 3)               # → 2
    print(0.1 + 0.2)            # → 0.30000000000000004
    print(float(3) / 2.0)       # → 1.5
    print(int(-2.9))            # → -2
    print(int::parse(' 42 '))   # → 42
    print(int::parse('4.2'))    # → none
  `}
  expected={`
    3.5
    -4
    2
    0.30000000000000004
    1.5
    -2
    42
    none
  `}
/>

<h2>bool and none</h2>
<p>
  Conditions must be bools: there is no "truthiness". <code>none</code> stands for a missing value; a value of type
  <code>T | none</code> is a <code>T</code> or <code>none</code>, without a wrapper. <code>or_else</code> replaces it.
</p>
<Example
  code={`
    let n = int::parse('forty-two')
    print(n == none)            # → true
    print(or_else(n, 0))        # → 0
  `}
  expected={`
    true
    0
  `}
/>

<h2 id="strings">Strings</h2>
<p>
  <code>s[i]</code> is a character, <code>s[a:b]</code> a slice; <code>+</code> joins and <code>*</code> repeats. Methods
  are called with <code>-&gt;</code>:
</p>
<Example
  code={String.raw`
    let s = 'naïve'
    print((len(s), s[2], s[1:4]))           # → (5, 'ï', 'aïv')
    print('ab' + '.' * 3)                   # → ab...
    let line = '  Disk /dev/sda1 is FULL  '
    print(line->trim()->lower())            # → disk /dev/sda1 is full
    print(line->words())                    # → ['Disk', '/dev/sda1', 'is', 'FULL']
    print('a\nb\r\nc'->lines())             # → ['a', 'b', 'c']
  `}
  expected={`
    (5, 'ï', 'aïv')
    ab...
    disk /dev/sda1 is full
    ['Disk', '/dev/sda1', 'is', 'FULL']
    ['a', 'b', 'c']
  `}
/>

<h3>Text operators</h3>
<p>The operators that start with <code>\</code> work on text. Each is also a method.</p>
<table>
  <thead><tr><th>Operator</th><th>Method</th><th>Result</th></tr></thead>
  <tbody>
    <tr><td><code>s \ p</code></td><td><code>split</code></td><td>the pieces between the matches of <code>p</code>; for an int <code>n</code>, pieces of <code>n</code> characters</td></tr>
    <tr><td><code>xs \* sep</code></td><td><code>join</code></td><td>the strings of <code>xs</code> with <code>sep</code> between them</td></tr>
    <tr><td><code>s \? p</code></td><td><code>matches</code></td><td>whether <code>p</code> is found</td></tr>
    <tr><td><code>s \?? p</code></td><td><code>find_all</code></td><td>all matches</td></tr>
    <tr><td><code>s \- p</code></td><td><code>remove</code></td><td><code>s</code> without the matches</td></tr>
    <tr><td><code>s \/ (p, to)</code></td><td><code>replace</code></td><td>the matches replaced by a string, or by what a function makes of each</td></tr>
  </tbody>
</table>
<Example
  code={String.raw`
    print('a,b' \ ',' \* ';')                    # → a;b
    let xs = ['one', 'two', '2']
    print(xs \?? 'o')                            # → ['one', 'two']
    print('lib.vl' \- '.vl' + '.txt')            # → lib.txt
    let text = 'a1, b22;c333'
    print(text \ re'[,;]\s*')                    # → ['a1', 'b22', 'c333']
    print(text \?? re'\d+' |> map(int::parse))   # → [1, 22, 333]
    print('a1b2' \/ (re'\d', d => '<{d}>'))      # → a<1>b<2>
  `}
  expected={`
    a;b
    ['one', 'two']
    lib.txt
    ['a1', 'b22', 'c333']
    [1, 22, 333]
    a<1>b<2>
  `}
/>
<p>
  A pattern is a string or a regex. <code>re'…'</code> uses the syntax of Rust's <code>regex</code> crate: searches take
  linear time, and there are no backreferences or lookaround. Flags go inside: <code>re'(?i)error'</code>.
</p>

<h2>Lists, tuples and dicts</h2>
<Example
  code={`
    let xs = [10, 20, 30]
    print(xs + [40])                    # → [10, 20, 30, 40]
    print(xs[1:])                       # → [20, 30]
    print(xs->append(40)->reverse())    # → [40, 30, 20, 10]
    print(get(xs, 7))                   # → none

    let cfg = {'name': 'nas', 'server': {'port': 22}}
    print(cfg.server.port)              # → 22
    print('name' in cfg)                # → true
    print(cfg->keys())                  # → ['name', 'server']
  `}
  expected={`
    [10, 20, 30, 40]
    [20, 30]
    [40, 30, 20, 10]
    none
    22
    true
    ['name', 'server']
  `}
/>
<ul>
  <li><code>xs[i]</code> outside the list is an error that names the access path; <code>get</code>, <code>head</code> and <code>last</code> return <code>none</code> instead. There are no negative indexes.</li>
  <li><code>xs-&gt;append(x)</code> returns a new list; <code>xs</code> stays as it was.</li>
  <li><code>d.key</code> is short for <code>d['key']</code>. A missing key is an error with a suggestion for a typo.</li>
  <li>Dict keys are strings, ints, bools or tuples of these. There are no sets.</li>
</ul>

<h2>Comprehensions</h2>
<Example
  code={`
    print([x ** 2 for x in range(10) if x % 2 == 0])   # → [0, 4, 16, 36, 64]
    print([x + y for x in [10, 20] for y in [1, 2]])   # → [11, 12, 21, 22]
    print({h: len(h) for h in ['nas', 'pi']})          # → {'nas': 3, 'pi': 2}
  `}
  expected={`
    [0, 4, 16, 36, 64]
    [11, 12, 21, 22]
    {'nas': 3, 'pi': 2}
  `}
/>

<h2>Type annotations</h2>
<p>
  Annotations follow <code>:</code> on bindings, parameters and fields, and <code>-&gt;</code> for results. They are
  <strong>checked when the program runs</strong>, strictly, and nothing is converted. Where the compiler can see that a
  value never fits, it says so before the program runs.
</p>
<table>
  <thead><tr><th>Syntax</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>any</code></td><td>any value</td></tr>
    <tr><td><code>list&lt;int&gt;</code>, <code>dict&lt;str, int&gt;</code>, <code>(int, str)</code></td><td>collections, checked element by element</td></tr>
    <tr><td><code>T | none</code></td><td>a <code>T</code> or <code>none</code></td></tr>
    <tr><td><code>T ! err</code></td><td>a result</td></tr>
    <tr><td><code>(int, int) -&gt; int</code></td><td>a function of two ints</td></tr>
  </tbody>
</table>
<Example
  code={`
    fn mean(xs: list<float>) -> float = reduce(xs, 0.0, (a, x) => a + x) / float(len(xs))
    print(mean([1.0, 2.0]))       # → 1.5
    print(mean([1, 2]))
  `}
/>
<Callout kind="tip">
  <p>
    Run the example above. The compiler sees that <code>[1, 2]</code> can never be a <code>list&lt;float&gt;</code> and
    reports E0401 before anything runs; a value known only at run time is checked the same way and stops the program
    with R0204. Your own types are the subject of <DocLink to="language/records" />.
  </p>
</Callout>
