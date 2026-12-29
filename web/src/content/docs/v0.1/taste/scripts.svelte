<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Modules and scripts',
    order: 7,
    description: 'Using the standard library, other files and other programs.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>Modules</h2>
<p>Each file is a <em>module</em>. What it marks with <code>pub</code> can be used by others:</p>
<Example
  files={{
    'lib/units.vl': `pub fn km(meters: int) -> str = '{meters / 1000:.1} km'`,
  }}
  code={`
    import ./lib/units
    print(units::km(42195))              # → 42.2 km
  `}
/>
<p>Names from a module are written with <code>::</code>.</p>

<h2>The standard library</h2>
<p>Valo brings modules for files, JSON, time, HTTP and more. Import them by name:</p>
<Example
  code={`
    import fs
    import json

    fs::write('hosts.json', r'[{"name": "nas", "up": true}, {"name": "pi", "up": false}]')?

    let hosts = json::parse(fs::read('hosts.json')?)?
    let down = [h.name for h in hosts if not h.up]
    print(down)                          # → ['pi']
    print(json::encode({'down': down}))  # → {"down":["pi"]}
  `}
/>

<h2>Running other programs</h2>
<p>
  <code>$(…)</code> runs a program and gives you its result. A browser cannot do that, so try this one on your
  machine:
</p>
<Code lang="valo" title="changes.vl" code={`
  let log = $(git log --oneline -5)?
  each(log.stdout->lines(), line => print('* {line}'))
`} />
<p>
  It looks like the shell, but no shell is involved: a value you put in with <code>{"{…}"}</code> is always exactly
  one argument, whatever characters it contains.
</p>
<p>
  You'll learn more in <DocLink to="language/modules">Modules and libraries</DocLink> and in the part about
  <DocLink to="programs">writing programs</DocLink>.
</p>

<h2>That was the tour</h2>
<p>You have now seen most of the language. From here you can</p>
<ul>
  <li>read <DocLink to="language">the language</DocLink> chapter by chapter, to learn the details;</li>
  <li>
    look at the <DocLink to="coming-from">comparison with Python or JavaScript</DocLink>, if you know one of them;
  </li>
  <li>jump to <DocLink to="programs">writing programs</DocLink> and build something.</li>
</ul>
