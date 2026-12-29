<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Strings and text',
    nav: 'Strings',
    order: 3,
    description: 'Interpolation, formats, slices, the text operators and regular expressions.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example, FormatPlayground } from '$lib/docs/widgets'
</script>

<p>Scripts spend most of their time with text, so Valo gives it a lot of attention.</p>

<h2>Writing strings</h2>
<p>A string stands in single quotes, on one line. A backslash starts a special character:</p>
<Example
  code={String.raw`
    print('one\ntwo')                    # → one
    print('it\'s')                       # → it's
    print('smile \u{1F600}')             # → smile 😀
  `}
/>
<p>For text over several lines, use <code>\n</code>, or join a list of lines:</p>
<Example
  code={String.raw`
    let usage = ['usage: tool [-v] FILE', '  -v  say more'] \* '\n'
    print(usage)
  `}
/>
<p>
  A string with an <code>r</code> in front is <em>raw</em>: every character stands for itself. This is good for text
  with many backslashes or braces, such as JSON:
</p>
<Example
  code={String.raw`print(r'C:\temp\{name}')             # → C:\temp\{name}`}
/>

<h2>Putting values into strings</h2>
<p>
  <code>{"{…}"}</code> inside a string puts in the value of any expression. This is called <em>interpolation</em>,
  and you never need a prefix for it:
</p>
<Example
  code={String.raw`
    let host = 'nas'
    let ports = [22, 80]
    print('{host} has {len(ports)} ports: {ports}')   # → nas has 2 ports: [22, 80]
    print('a brace: \{')                              # → a brace: {
  `}
/>

<h3>Formats</h3>
<p>After a colon you can say how the value should look. Try some:</p>
<FormatPlayground />
<p>The parts always come in the same order, and all of them are optional:</p>
<table>
  <thead><tr><th>Part</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>&lt;</code> <code>&gt;</code> <code>^</code></td><td>align left, right or in the middle; a character before it is used to fill</td></tr>
    <tr><td><code>+</code></td><td>show the sign of positive numbers too</td></tr>
    <tr><td><code>0</code></td><td>fill a number with zeros</td></tr>
    <tr><td>a number</td><td>the width, at least</td></tr>
    <tr><td><code>,</code></td><td>separate thousands</td></tr>
    <tr><td><code>.2</code></td><td>two digits after the point; for a string, at most two characters</td></tr>
    <tr><td><code>x</code> <code>b</code> <code>o</code> <code>e</code> <code>%</code></td><td>hexadecimal, binary, octal, exponent, percent</td></tr>
  </tbody>
</table>
<Example
  code={`
    print('[{'nas':<6}][{'nas':>6}][{'nas':*^7}]')    # → [nas   ][   nas][**nas**]
    print('{3.14159:.2} {1234567:,} {0.256:.0%}')     # → 3.14 1,234,567 26%
    print('{7:03} {255:x}')                           # → 007 ff
  `}
/>

<h2>Characters and slices</h2>
<p>
  <code>len</code> counts characters. <code>s[i]</code> is the character at position <code>i</code>, starting from
  0, and <code>s[a:b]</code> is a <em>slice</em>: from <code>a</code> up to, but not including, <code>b</code>.
</p>
<Example
  code={`
    let s = 'naïve'
    print(len(s))                        # → 5
    print(s[2])                          # → ï
    print(s[1:4])                        # → aïv
    print(s[2:])                         # → ïve
    print(last(s))                       # → e
  `}
/>
<p>
  There is no special type for characters: they are strings of length one. <code>+</code> joins strings, and
  <code>*</code> repeats one:
</p>
<Example
  code={`print('ab' + '-' * 5)                # → ab-----`}
/>

<h2>Methods</h2>
<p>Methods are functions that belong to a value. You call them with an arrow:</p>
<Example
  code={`
    let line = '  Disk /dev/sda1 is FULL  '
    print(line->trim())                  # → Disk /dev/sda1 is FULL
    print(line->trim()->lower())         # → disk /dev/sda1 is full
    print(line->words())                 # → ['Disk', '/dev/sda1', 'is', 'FULL']
    print('report.txt'->ends_with('.txt'))   # → true
    print('sda' in line)                 # → true
  `}
/>
<p><DocLink to="reference/methods">Methods of the built-in types</DocLink> lists them all.</p>

<h2>The text operators</h2>
<p>
  Splitting, joining and replacing are so common that they have operators. They start with a backslash, which you
  can think of as a knife:
</p>
<table>
  <thead><tr><th>Operator</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>s \ p</code></td><td>split <code>s</code> at each <code>p</code></td></tr>
    <tr><td><code>xs \* sep</code></td><td>join strings with <code>sep</code> in between</td></tr>
    <tr><td><code>s \? p</code></td><td>is there a <code>p</code> in <code>s</code>?</td></tr>
    <tr><td><code>s \?? p</code></td><td>all the parts of <code>s</code> that fit <code>p</code></td></tr>
    <tr><td><code>s \- p</code></td><td><code>s</code> without each <code>p</code></td></tr>
    <tr><td><code>s \/ (p, new)</code></td><td><code>s</code> with each <code>p</code> replaced</td></tr>
  </tbody>
</table>
<Example
  code={String.raw`
    print('a,b,c' \ ',')                 # → ['a', 'b', 'c']
    print(['a', 'b', 'c'] \* ' + ')      # → a + b + c
    print('lib/shapes.vl' \- '.vl')      # → lib/shapes
    print('to be' \/ ('be', 'do'))       # → to do
    print('abc' \ 1)                     # → ['a', 'b', 'c']
  `}
/>
<p>The last line splits into pieces of one character.</p>

<h2>Regular expressions</h2>
<p>
  The pattern on the right can also be a <em>regular expression</em>, written <code>re'…'</code>. It describes what
  the text looks like rather than what it is: <code>\d</code> is a digit, <code>+</code> means one or more, and so
  on.
</p>
<Example
  code={String.raw`
    let text = 'a1, b22;c333'
    print(text \ re'[,;]\s*')            # → ['a1', 'b22', 'c333']
    print(text \?? re'\d+')              # → ['1', '22', '333']
    print(text \/ (re'(\w)(\d+)', '$2$1'))   # → 1a, 22b;333c
    print(text \/ (re'\d+', d => '<{len(d)}>'))   # → a<1>, b<2>;c<3>
  `}
/>
<p>
  In a replacement, <code>$1</code> is what the first group in parentheses found. The replacement can also be a
  function, which gets each match.
</p>
<p><code>captures</code> gives you the groups of the first match, after the match itself:</p>
<Example
  code={String.raw`
    let m = 'port=8080'->captures(re'(\w+)=(\d+)')
    print(m)                             # → ['port=8080', 'port', '8080']
  `}
/>
<p>
  A mistake in a regular expression is found before the program runs. The syntax is that of Rust's
  <a href="https://docs.rs/regex/latest/regex/#syntax" target="_blank" rel="noreferrer">regex</a> library. It is
  fast for every input, and has no lookaround and no backreferences.
</p>
<Callout kind="tip" title="Often there is an easier way">
  <p>
    To take a line apart, a <DocLink to="./control-flow#text-patterns">text pattern</DocLink> such as
    <code>{"'{name}: {n: int}'"}</code> is usually shorter than a regular expression, and it converts the numbers
    too.
  </p>
</Callout>
