<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Modules and libraries',
    nav: 'Modules',
    order: 7,
    description: 'Splitting a program into files with import and pub, the standard modules, and libraries found by name.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, Example } from '$lib/docs/widgets'
</script>

<h2>Files are modules</h2>
<p>
  Every file is a module. Names are private unless marked <code>pub</code>; another file reaches them through the
  module's name and <code>::</code>. In this example the files <code>lib/shapes.vl</code> and <code>lib/units.vl</code>
  come along with the program:
</p>
<Example
  files={{
    'lib/units.vl': `
      pub fn cm2(n: int) -> str = '{n} cm²'
    `,
    'lib/shapes.vl': `
      import ./units                          # relative to this file: lib/units.vl

      let scale = 2                           # private
      pub let sides = 4
      pub fn area(a: int) -> str = units::cm2(a * a * scale)
    `,
  }}
  code={`
    import ./lib/shapes

    print(shapes::sides)                    # → 4
    print(shapes::area(3))                  # → 18 cm²
    print([1, 2] |> map(shapes::area))      # → ['2 cm²', '8 cm²']
  `}
  expected={`
    4
    18 cm²
    ['2 cm²', '8 cm²']
  `}
/>

<h2>import</h2>
<table>
  <thead><tr><th>Form</th><th>Makes visible</th></tr></thead>
  <tbody>
    <tr><td><code>import ./lib/shapes</code></td><td><code>shapes::…</code></td></tr>
    <tr><td><code>import ./lib/shapes as s</code></td><td><code>s::…</code></td></tr>
    <tr><td><code>from ./lib/shapes import area</code></td><td><code>area</code></td></tr>
    <tr><td><code>from ./lib/shapes import area as a, sides</code></td><td><code>a</code> and <code>sides</code></td></tr>
    <tr><td><code>import json</code></td><td>a standard module</td></tr>
    <tr><td><code>import term</code></td><td>a library</td></tr>
  </tbody>
</table>
<ul>
  <li>A path starts with <code>./</code> or <code>../</code>, is relative to the importing file, and leaves out <code>.vl</code>. A bare name is a standard module or a library.</li>
  <li>Imports come first in a file. There is no <code>import *</code>.</li>
  <li><code>pub def</code> exports a type with its constructor and methods.</li>
</ul>

<h2>Standard modules</h2>
<table>
  <thead><tr><th>Module</th><th>For</th></tr></thead>
  <tbody>
    <tr><td><code>io</code></td><td>reading standard input line by line</td></tr>
    <tr><td><code>fs</code></td><td>reading and writing files and folders</td></tr>
    <tr><td><code>env</code></td><td>arguments, environment variables, the exit code</td></tr>
    <tr><td><code>tty</code></td><td>the terminal: size, raw mode, keys</td></tr>
    <tr><td><code>json</code></td><td>JSON values and text</td></tr>
    <tr><td><code>tree</code></td><td>an immutable tree type</td></tr>
  </tbody>
</table>
<Example
  code={`
    import json

    let text = json::encode({'host': 'nas', 'ports': [22, 80]})
    print(text)                             # → {"host":"nas","ports":[22,80]}
  `}
  expected={`{"host":"nas","ports":[22,80]}`}
/>

<h2 id="libraries">Libraries</h2>
<p>A <strong>library</strong> is a module imported by a bare name. <code>import term</code> takes the first of:</p>
<ol>
  <li>a standard module of that name;</li>
  <li><code>term.vl</code> in a folder given with <code>--lib DIR</code>;</li>
  <li><code>term.vl</code> in a folder of the environment variable <code>VALO_PATH</code>;</li>
  <li><code>libs/term.vl</code> next to the main file, or in any folder above it.</li>
</ol>
<p>
  valo comes with three libraries in <code>libs/</code>: <code>term</code> (colours and terminal support),
  <code>layout</code> (boxes, tables, columns) and <code>prompt</code> (choosing from a list with the keys). They are built
  into the browser version too:
</p>
<Example
  code={`
    import layout

    let rows = [['nas', 'full'], ['pi', 'ok']]
    print(layout::table(rows, head=['host', 'state'], border='ascii'))
  `}
  expected={`
    +------+-------+
    | host | state |
    +------+-------+
    | nas  | full  |
    | pi   | ok    |
    +------+-------+
  `}
/>
<Callout kind="tip" title="Sharing libraries">
  <p>Put your libraries in one folder and add it to <code>VALO_PATH</code>, as you would with <code>PATH</code>:</p>
  <Code lang="bash" code="export VALO_PATH=$HOME/valo-libs:/opt/valo/libs" />
</Callout>
