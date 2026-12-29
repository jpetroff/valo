<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Valo for JavaScript developers',
    nav: 'JavaScript',
    order: 2,
    description: 'Arrow functions, const and array methods will feel at home. Here is the rest.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  If you write modern JavaScript with <code>const</code>, arrow functions and <code>map</code>/<code>filter</code>,
  you already think the way Valo works. If you use TypeScript, even better. This page shows the JavaScript or
  TypeScript version first and the Valo version below it.
</p>

<h2>The short version</h2>
<p>
  What is <strong>the same</strong>: arrow functions, closures, template strings, spreading an object into a new
  one, functions as values, <code>/</code> giving fractions.
</p>
<p>What is <strong>different</strong>:</p>
<ul>
  <li>Blocks are indented. No braces, no semicolons, no parentheses around conditions.</li>
  <li>Everything is <code>const</code>, all the way down: arrays and objects never change either.</li>
  <li><code>==</code> compares contents, like a deep <code>===</code>. There is no other equality.</li>
  <li>There is one "nothing", <code>none</code>, and nothing is "truthy" or "falsy".</li>
  <li>No exceptions, no <code>async</code>, no <code>class</code> with inheritance, no <code>this</code>.</li>
  <li>Types are part of the language, and they are checked while the program runs too.</li>
</ul>

<h2>Values and strings</h2>
<Code lang="ts" code={`
  const name = 'nas'
  const used: number = 93
  console.log(\`\${name} is at \${used}%\`)
`} />
<Example
  code={`
    let name = 'nas'
    let used: int = 93
    print('{name} is at {used}%')        # → nas is at 93%
  `}
/>
<ul>
  <li><code>let</code> in Valo is JavaScript's <code>const</code>.</li>
  <li>Single quotes interpolate, with <code>{"{…}"}</code> and no dollar sign.</li>
  <li>
    Numbers are either <code>int</code> or <code>float</code>, and don't mix. An <code>int</code> is exact up to 64
    bits.
  </li>
  <li>A string never turns into a number, or the other way around. <code>'5' * 1</code> is an error.</li>
</ul>

<h2>Conditions</h2>
<Code lang="js" code={`
  const level = used > 90 ? 'crit' : used > 80 ? 'warn' : 'ok'
  if (hosts.length) { … }
  const port = config.port ?? 22
`} />
<Example
  code={`
    let used = 85
    let level = if used > 90 then 'crit' else if used > 80 then 'warn' else 'ok'
    print(level)                         # → warn

    let config: dict<str, int> = {}
    print(or_else(config->get('port'), 22))   # → 22
  `}
/>
<p>A condition must be a bool: write <code>if len(hosts) &gt; 0:</code> or <code>if hosts != []:</code>.</p>
<p>
  <code>match</code> replaces <code>switch</code>. It has no <code>break</code>, gives you a value, and can take
  strings apart. See <DocLink to="language/control-flow#match">Control structures</DocLink>.
</p>

<h2>Arrays</h2>
<Code lang="js" code={`
  hosts.filter(h => h !== 'pi').map(h => h.length)
  hosts.forEach(h => console.log(h))
  hosts.reduce((n, h) => n + h.length, 0)
  [...hosts, 'mac']
  hosts.at(-1)
`} />
<Example
  code={`
    let hosts = ['nas', 'pi']
    print(hosts |> filter(h => h != 'pi') |> map(h => len(h)))   # → [3]
    each(hosts, h => print(h))
    print(reduce(hosts, 0, (n, h) => n + len(h)))   # → 5
    print(hosts + ['mac'])               # → ['nas', 'pi', 'mac']
    print(last(hosts))                   # → pi
  `}
/>
<p>
  <code>map</code>, <code>filter</code> and friends are functions, not methods, so you chain them with the pipe
  <code>|&gt;</code>. Methods such as <code>xs-&gt;append(x)</code> use an arrow. All of them return new values.
  Even <code>sort</code> leaves the original alone.
</p>

<h2>Objects</h2>
<p>For data with keys that you don't know in advance, use a dict. For data with a known shape, use a record:</p>
<Code lang="ts" code={`
  interface Disk { host: string; used: number }
  const d: Disk = { host: 'nas', used: 93 }
  const cleaned = { ...d, used: 40 }

  const ports: Record<string, number> = { ssh: 22 }
  const more = { ...ports, http: 80 }
`} />
<Example
  code={`
    def disk as
      host: str
      used: int

    let d = disk(host='nas', used=93)
    let cleaned = disk(**d, used=40)
    print(cleaned)                       # → disk(host='nas', used=40)

    let ports = {'ssh': 22}
    let more = ports->set('http', 80)
    print(more)                          # → {'ssh': 22, 'http': 80}
  `}
/>
<p>The keys of a dict need quotes: <code>{"{ssh: 22}"}</code> would use the value of a variable <code>ssh</code>.</p>
<p>
  A union such as <code>Circle | Square</code> works as in TypeScript. You don't need a <code>kind</code> field,
  since <code>match</code> can test the type itself. See
  <DocLink to="language/records#choosing-between-types">Choosing between types</DocLink>.
</p>

<h2>Functions</h2>
<Code lang="ts" code={`
  function area(w: number, { h = w, unit = 'cm' } = {}): string {
    return \`\${w * h} \${unit}²\`
  }
  area(3, { unit: 'mm' })
`} />
<Example
  code={`
    fn area(w: int, h: int = w, unit: str = 'cm') -> str = '{w * h} {unit}²'

    print(area(3, unit='mm'))            # → 9 mm²
  `}
/>
<ul>
  <li>Named options are built in: every parameter with a default is passed by name.</li>
  <li>There is no <code>return</code>. The last line of the body is the result.</li>
  <li>There are no optional or extra arguments. A missing one is an error, not <code>undefined</code>.</li>
  <li>A lambda with several lines must be bound to a name first, because blocks can't stand inside parentheses.</li>
</ul>

<h2>Loops</h2>
<Code lang="js" code={`
  let n = 27, steps = 0
  while (n !== 1) {
    n = n % 2 ? 3 * n + 1 : n / 2
    steps++
  }
`} />
<Example
  code={`
    @acc(steps = 0)
    fn collatz(n: int) -> int
      if n == 1: steps
      elif n % 2 == 1: collatz(3 * n + 1, steps=steps + 1)
      else: collatz(n // 2, steps=steps + 1)

    print(collatz(27))                   # → 111
  `}
/>
<p>
  Calls like these don't use up the stack, so the function may go around for as long as it likes. See
  <DocLink to="language/functions/recursion#translating-a-loop">Recursion</DocLink>.
</p>

<h2>Errors and async</h2>
<Code lang="js" code={`
  async function load(path) {
    try {
      return JSON.parse(await readFile(path, 'utf8'))
    } catch (e) {
      return null
    }
  }
`} />
<Example
  code={`
    import fs
    import json

    fn load(path: str) -> any ! err
      json::parse(fs::read(path)?)

    print(is_ok(load('missing.json')))   # → false
    print(or_else(load('missing.json'), {}))   # → {}
  `}
/>
<p>
  A function that can fail returns <code>ok(value)</code> or <code>err(reason)</code>, and <code>?</code> passes an
  <code>err</code> on, much like <code>await</code> unwraps a promise and passes a rejection on. You will find it
  easy to read: <DocLink to="language/errors">Handling errors</DocLink>.
</p>
<p>
  There is no <code>async</code> because calls simply wait. When things should happen at the same time, use
  <DocLink to="programs/concurrency">tasks</DocLink>; <code>task::map(urls, fetch)</code> is
  <code>Promise.all(urls.map(fetch))</code>.
</p>

<h2>Where did it go?</h2>
<table>
  <thead><tr><th>JavaScript</th><th>Valo</th></tr></thead>
  <tbody>
    <tr><td><code>x.toString()</code>, <code>Number(s)</code></td><td><code>str(x)</code>, <code>int::parse(s)</code> or <code>float::parse(s)</code></td></tr>
    <tr><td><code>s.length</code>, <code>xs.length</code></td><td><code>len(s)</code>, <code>len(xs)</code></td></tr>
    <tr><td><code>s.split(',')</code>, <code>xs.join(',')</code></td><td><code>s \ ','</code>, <code>xs \* ','</code></td></tr>
    <tr><td><code>s.replaceAll('a', 'b')</code></td><td><code>s \/ ('a', 'b')</code></td></tr>
    <tr><td><code>s.match(/\d+/g)</code></td><td><code>s \?? re'\d+'</code></td></tr>
    <tr><td><code>xs.includes(x)</code>, <code>'k' in obj</code></td><td><code>x in xs</code>, <code>'k' in d</code></td></tr>
    <tr><td><code>xs.find(f)</code>, <code>xs.some(f)</code>, <code>xs.every(f)</code></td><td><code>find(xs, f)</code>, <code>any(xs, f)</code>, <code>all(xs, f)</code></td></tr>
    <tr><td><code>Object.entries(o)</code></td><td><code>d-&gt;items()</code></td></tr>
    <tr><td><code>Object.groupBy(xs, f)</code></td><td><code>group_by(xs, f)</code></td></tr>
    <tr><td><code>new Set(xs)</code></td><td><code>uniq(xs)</code></td></tr>
    <tr><td><code>typeof x === 'string'</code></td><td><code>str::is(x)</code>, or <code>match</code></td></tr>
    <tr><td><code>a?.b?.c</code></td><td><code>get_in(a, ['b', 'c'])</code></td></tr>
    <tr><td><code>JSON.parse(s)</code>, <code>JSON.stringify(x)</code></td><td><code>json::parse(s)?</code>, <code>json::encode(x)</code></td></tr>
    <tr><td><code>throw new Error('…')</code></td><td><code>err('…')</code></td></tr>
    <tr><td><code>process.argv.slice(2)</code>, <code>process.exit(1)</code></td><td><code>env::args()</code>, <code>env::exit(1)</code></td></tr>
    <tr><td><code>setTimeout(f, 1000)</code></td><td><code>defer(after=1.0) f()</code> in <DocLink to="programs/interactive">a loop</DocLink></td></tr>
    <tr><td><code>fetch(url)</code></td><td><code>{"$(curl -sS {url})?"}</code></td></tr>
  </tbody>
</table>
