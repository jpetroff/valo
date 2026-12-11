<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'valo 0.1',
    nav: 'Introduction',
    description:
      'A small, functional scripting language: indentation-based, expression-oriented, with immutable values, checked type annotations and errors as values.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { BookOpen, Library, Rocket } from '@lucide/svelte'
  import { Callout, Card, Cards, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  valo is for the scripts you would otherwise write in shell or Python: read some input, take it apart, decide,
  print a report. Programs are compiled to bytecode and run on a register-based virtual machine written in Rust, and
  every example on these pages runs right here, in your browser. Edit one and press <strong>Run</strong>.
</p>

<Example
  code={String.raw`
    import json

    def disk as
      host: str
      used: int
      fn level() -> str
        if self.used > 90: 'crit'
        elif self.used > 80: 'warn'
        else: 'ok'

    fn parse_line(line: str) -> disk ! err
      match line:
        '{host} {used: int}%' ~> ok(disk(host=host, used=used))
        _ ~> err('cannot read: {line}')

    @acc(i = 0, out = [])
    fn parse_all(lines: list<str>) -> list<disk> ! err
      if i == len(lines): ok(out)
      else: parse_all(lines, i=i + 1, out=out->append(parse_line(lines[i])?))

    let disks = parse_all('nas 93%\npi 41%\nmac 85%'->lines())?
    each(disks, d => print('{d.host:<4} {d.used:>3}% {d->level()}'))
    let worst = max(disks, key=d => d.used)
    print(json::encode({'worst': worst.host, 'count': len(disks)}))
  `}
  expected={`
    nas   93% crit
    pi    41% ok
    mac   85% warn
    {"worst":"nas","count":3}
  `}
/>

<h2>The language in ten lines</h2>
<ul>
  <li>Blocks are marked by indentation. There is no <code>;</code> and there are no braces.</li>
  <li>Everything is an expression: <code>if</code> and <code>match</code> have values, and there is no <code>return</code>.</li>
  <li><code>let</code> bindings and all values are immutable. Binding a name again shadows it.</li>
  <li>Parameters and results of <code>fn</code> carry type annotations, checked strictly when the program runs; many mistakes are reported before it runs.</li>
  <li>No loop statements: list functions, comprehensions and proper tail calls take their place.</li>
  <li>Lambdas <code>x =&gt; …</code>, partials <code>f(a, _)</code> and the pipe <code>x |&gt; f(a)</code>.</li>
  <li>Errors are values, <code>ok(v)</code> or <code>err(e)</code>, passed on with <code>?</code>.</li>
  <li><code>match</code> takes values apart by literal, type, result and text patterns.</li>
  <li>Records, classes and methods with <code>def … as</code>.</li>
  <li>Modules with <code>import</code> and <code>pub</code>; libraries by name.</li>
</ul>

<h2>Where to go next</h2>
<Cards cols={3}>
  <Card to="getting-started" icon={Rocket}>Install valo, write a first program, run and check it.</Card>
  <Card to="language" icon={BookOpen}>A tour of the language, one idea per page, with examples to edit.</Card>
  <Card to="reference" icon={Library}>The <code>valo</code> command and the functions that are always there.</Card>
</Cards>

<h2>What 0.1 is</h2>
<p>
  0.1 is the first release. The language described here is complete enough for real scripts: text processing,
  files, JSON, running other programs. It is also young, and some planned parts are missing.
</p>

<Callout kind="planned">
  <p>
    Tagged unions, destructuring in patterns, test files and <code>valo test</code>, compiled bytecode files
    (<code>valo build</code>), a REPL, and modules written in Rust. Their syntax is reserved, so using it gives error
    E0009 instead of a surprise.
  </p>
</Callout>

<p>
  These pages are a guided introduction. The complete, normative description of every rule is the
  <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer">language manual</a> in the repository; see <DocLink to="reference">the reference</DocLink> for how the two fit
  together.
</p>
