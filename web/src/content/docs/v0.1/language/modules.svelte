<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Modules and libraries',
    nav: 'Modules',
    order: 9,
    description: 'Splitting a program into files, using the standard library, and sharing code between programs.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>A file is a module</h2>
<p>
  When a script grows, move parts of it into other files. Each file is a <em>module</em>. Names marked with
  <code>pub</code> are public; the others can only be used inside the file:
</p>
<Example
  files={{
    'lib/shapes.vl': `
      let pi = 3.14159

      ## The area of a circle with radius \`r\`.
      pub fn area(r: float) -> float = pi * r * r

      pub def square as
        side: float
    `,
  }}
  code={`
    import ./lib/shapes

    print('{shapes::area(2.0):.2}')          # → 12.57
    print(shapes::square(side=1.5).side)     # → 1.5
  `}
/>
<ul>
  <li>
    <code>./lib/shapes</code> is the path of the file, seen from the file that imports it, without <code>.vl</code>.
  </li>
  <li>The module gets the name of the file, and you reach its public names with <code>::</code>.</li>
  <li>Imports stand at the top of a file.</li>
</ul>
<p>If a module name gets in the way, choose another. You can also pick single names:</p>
<Example
  files={{
    'lib/shapes.vl': `
      let pi = 3.14159
      pub fn area(r: float) -> float = pi * r * r
      pub fn edge(r: float) -> float = 2.0 * pi * r
    `,
  }}
  code={`
    import ./lib/shapes as s
    from ./lib/shapes import area, edge as circumference

    print('{s::area(1.0):.2} {area(1.0):.2} {circumference(1.0):.2}')   # → 3.14 3.14 6.28
  `}
/>

<h2>What runs when</h2>
<p>
  An imported module runs once, before the file that imports it, however often it is imported. It should
  <em>offer</em> things, not <em>do</em> them, so a module may contain definitions but no lines such as
  <code>print(…)</code>.
</p>
<p>Two modules can't import each other. If you feel the need, there is usually a third module hiding in them.</p>

<h2>The standard library</h2>
<p>Some modules come with Valo. You import them by name, without a path:</p>
<table>
  <thead><tr><th>Module</th><th>What it is for</th><th>Read more</th></tr></thead>
  <tbody>
    <tr><td><code>io</code>, <code>fs</code>, <code>env</code></td><td>input, files, arguments and environment</td><td><DocLink to="programs/files">Files, input and arguments</DocLink></td></tr>
    <tr><td><code>proc</code></td><td>running other programs with options</td><td><DocLink to="programs/commands">Running commands</DocLink></td></tr>
    <tr><td><code>json</code></td><td>reading and writing JSON</td><td><DocLink to="programs/json">Working with JSON</DocLink></td></tr>
    <tr><td><code>task</code>, <code>time</code></td><td>doing several things at once; clocks</td><td><DocLink to="programs/concurrency">Doing things in parallel</DocLink></td></tr>
    <tr><td><code>tty</code></td><td>keys and the size of the terminal</td><td><DocLink to="programs/interactive">Interactive programs</DocLink></td></tr>
    <tr><td><code>http</code></td><td>a small web server</td><td><DocLink to="programs/web-servers">Web servers</DocLink></td></tr>
    <tr><td><code>random</code>, <code>tree</code></td><td>random numbers; trees that draw themselves</td><td><DocLink to="reference/modules">The standard library</DocLink></td></tr>
    <tr><td><code>dom</code>, <code>js</code></td><td>the page, when Valo runs in a browser</td><td><DocLink to="reference/modules">The standard library</DocLink></td></tr>
  </tbody>
</table>
<Example
  code={`
    import random
    import tree

    random::seed(7)
    print(random::choice(['heads', 'tails']) in ['heads', 'tails'])   # → true
    print(tree::from_edges('home', [('home', 'music'), ('home', 'work'), ('work', 'old')])?)
  `}
/>

<h2>Libraries</h2>
<p>
  A <em>library</em> is a module you want to use from many programs. Put its file into a folder named
  <code>libs</code> next to your program, or in any folder above it, and import it by name:
</p>
<Code code={`
  scripts/
  ├── libs/
  │   └── money.vl
  ├── invoice.vl         import money
  └── reports/
      └── yearly.vl      import money
`} />
<p>
  Libraries for all your projects can live anywhere. List their folders in the environment variable
  <code>VALO_PATH</code>, separated by colons, or pass one with <code>valo --lib DIR</code>. There is no package
  manager: a library is one file, and you copy it.
</p>
<p>
  Valo's repository has three libraries ready to use: <code>term</code> for colours, <code>layout</code> for tables
  and boxes, and <code>prompt</code> for menus. They also work in this book:
</p>
<Example
  code={`
    import layout

    print(layout::table(
      [['nas', 91], ['pi', 3]],
      head=['host', 'used'],
      align=['<', '>'],
    ))
  `}
/>
<p>
  Their
  <a href="https://github.com/jpetroff/valo/blob/main/libs/README.md" target="_blank" rel="noreferrer">guide</a>
  shows everything they can do.
</p>
