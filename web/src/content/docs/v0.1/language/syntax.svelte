<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Syntax',
    order: 1,
    description: 'Lines and indentation, comments, names, literals, strings with interpolation and formats, operators.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example, FormatPlayground } from '$lib/docs/widgets'
</script>

<h2>Lines and blocks</h2>
<p>
  A program is a sequence of lines, run from top to bottom. Each line is a <code>let</code> binding, a
  <code>fn</code>, a type definition, an import or an expression. <strong>Indentation</strong> marks blocks, as in
  Python; the value of a block is the value of its last line.
</p>
<Example
  code={`
    fn classify(n: int) -> str
      if n < 0:
        'negative'
      else:
        if n == 0: 'zero'
        else: 'positive'

    print(classify(-3))                     # → negative
  `}
  expected="negative"
/>
<ul>
  <li>Indent with spaces or with tabs, never both in one file. Two spaces per level is the house style and what <code>valo fmt</code> writes.</li>
  <li>
    A line continues on the next one only <strong>inside brackets</strong>, or when the next line
    <strong>starts with <code>|&gt;</code></strong>. There is no <code>\</code> continuation.
  </li>
  <li>A block cannot end with a <code>let</code> or a <code>fn</code>: its last line is its value.</li>
</ul>
<Example
  code={`
    fn add3(a: int, b: int, c: int) -> int = a + b + c
    print(add3(
      1,
      2,
      3,
    ))                                      # → 6

    fn double(x: int) -> int = x * 2
    let n = 5
      |> double
      |> double
    print(n)                                # → 20
  `}
  expected={`
    6
    20
  `}
/>

<h2>Comments</h2>
<p>
  <code>#</code> starts a comment to the end of the line, so a first line <code>#!/usr/bin/env valo</code> is a
  comment too. <code>##</code> lines directly above a <code>fn</code>, <code>let</code>, <code>def</code> or field are
  its documentation, which editors show on hover.
</p>
<Example
  code={`
    #!/usr/bin/env valo
    # a whole-line comment

    ## The number of seconds in \`n\` minutes.
    fn seconds(n: int) -> int = n * 60

    print(seconds(2))   # → 120
  `}
  expected="120"
/>

<h2>Names</h2>
<p>
  Names are made of letters (any Unicode letters), digits and <code>_</code>, and are written in lower case by
  convention, types included. The single <code>_</code> discards a value and can never be read.
</p>
<p>Reserved words:</p>
<p class="font-mono text-spark-body leading-7">
  and as assert def defer elif else false fn for from if import in let match mock none not on or overload pub self test then true with
</p>

<h2>Numbers, bool, none and unit</h2>
<Example
  code={`
    print(1_000_000)        # → 1000000
    print(0xff)             # → 255
    print(0b1010)           # → 10
    print(2e3)              # → 2000.0
    print(1.25e-2)          # → 0.0125
    print((true, none, ())) # → (true, none, ())
  `}
  expected={`
    1000000
    255
    10
    2000.0
    0.0125
    (true, none, ())
  `}
/>
<p>
  <code>none</code> is "no value"; <code>()</code> is the <strong>unit</strong> value, the result of something that has
  nothing to return, such as <code>print</code>.
</p>

<h2>Strings</h2>
<p>
  Strings are written in <strong>single quotes</strong>. Every string interpolates: <code>{'{…}'}</code> holds any
  expression. Escapes are <code>\n</code>, <code>\t</code>, <code>\'</code>, <code>\\</code>, <code>\{'{'}</code>,
  <code>\u{'{1F600}'}</code> and a few more.
</p>
<Example
  code={String.raw`
    let a = 2
    let b = 3
    print('{a} + {b} = {a + b}')            # → 2 + 3 = 5
    print('nested: {'inner {a * 10}'}')     # → nested: inner 20
    print('braces: \{x} and }')             # → braces: {x} and }
    print(r'C:\temp\{name}')                # → C:\temp\{name}
  `}
  expected={String.raw`
    2 + 3 = 5
    nested: inner 20
    braces: {x} and }
    C:\temp\{name}
  `}
/>
<p>
  <code>r'…'</code> is a <strong>raw</strong> string, without escapes and interpolation. <code>re'…'</code> is a regular
  expression, checked when the program is compiled; see <DocLink to="language/values-and-types#strings" />.
</p>

<h3>Formats</h3>
<p>
  A <code>:</code> before the closing <code>{'}'}</code> starts a format: fill and alignment, sign, zero padding, width,
  thousands, digits and kind, written <code>[[fill] align] [+] [0] [width] [,] [.digits] [kind]</code>. Try some:
</p>
<FormatPlayground />
<table>
  <thead><tr><th>Part</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>&lt;</code> <code>&gt;</code> <code>^</code></td><td>align left, right or centred, after an optional fill character. Numbers stand on the right by default, everything else on the left</td></tr>
    <tr><td><code>+</code></td><td>show the sign of positive numbers</td></tr>
    <tr><td><code>0</code></td><td>fill a number with zeros after its sign</td></tr>
    <tr><td>width</td><td>at least so many characters</td></tr>
    <tr><td><code>,</code></td><td>separate thousands</td></tr>
    <tr><td><code>.digits</code></td><td>round a float to so many digits; cut a string to so many characters</td></tr>
    <tr><td>kind</td><td><code>x</code> <code>X</code> <code>b</code> <code>o</code> for ints; <code>e</code> (exponent) and <code>%</code> (times 100) for numbers</td></tr>
  </tbody>
</table>

<h2>Collections</h2>
<Example
  code={`
    print([1, 2, 3])                        # → [1, 2, 3]
    print((1, 'a'))                         # → (1, 'a')
    print((1,))                             # → (1,)
    print({'host': 'nas', 'port': 22})      # → {'host': 'nas', 'port': 22}
    print([x * x for x in range(4)])        # → [0, 1, 4, 9]
  `}
  expected={`
    [1, 2, 3]
    (1, 'a')
    (1,)
    {'host': 'nas', 'port': 22}
    [0, 1, 4, 9]
  `}
/>
<p>A tuple needs a comma: <code>(1)</code> is just <code>1</code>. A trailing comma is allowed everywhere.</p>

<h2>Operators</h2>
<table>
  <thead><tr><th>Operator</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>+ - * / // % **</code></td><td>arithmetic; <code>/</code> always gives a float; <code>+</code> joins strings and lists</td></tr>
    <tr><td><code>== != &lt; &lt;= &gt; &gt;=</code></td><td>comparison; chains like <code>a &lt; b &lt;= c</code></td></tr>
    <tr><td><code>in</code>, <code>not in</code></td><td>membership</td></tr>
    <tr><td><code>and or not</code></td><td>logic, on bools only</td></tr>
    <tr><td><code>\ \* \? \?? \- \/</code></td><td>text: split, join, matches, find all, remove, replace</td></tr>
    <tr><td><code>|&gt;</code></td><td>pipe: <code>x |&gt; f(a)</code> is <code>f(x, a)</code></td></tr>
    <tr><td><code>x-&gt;m()</code></td><td>method call</td></tr>
    <tr><td><code>x?</code></td><td>unwrap a result, or return its error</td></tr>
    <tr><td><code>x =&gt; …</code></td><td>lambda</td></tr>
    <tr><td><code>t::name</code></td><td>a name of a module or a built-in type</td></tr>
  </tbody>
</table>
<Example
  code={`
    print(2 ** 3 ** 2)                      # → 512
    print(-2 ** 2)                          # → -4
    print(1 + 2 * 3 == 7 and not false)     # → true
    print(0 < 5 <= 10)                      # → true
    fn inc(x: int) -> int = x + 1
    print(1 + 2 |> inc)                     # → 4
  `}
  expected={`
    512
    -4
    true
    true
    4
  `}
/>
<Callout>
  <p>
    <code>|&gt;</code> binds loosest of the binary operators, so <code>1 + 2 |&gt; inc</code> is
    <code>inc(1 + 2)</code>. A lambda takes everything to its right: <code>x =&gt; x + 1 |&gt; f</code> is
    <code>x =&gt; ((x + 1) |&gt; f)</code>.
  </p>
</Callout>
