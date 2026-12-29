<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Valo for Python developers',
    nav: 'Python',
    order: 1,
    description: 'What feels familiar, what is different, and how to say it in Valo.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Valo looks a lot like Python, and much of what you know carries over. The differences are few but deep. This page
  shows the Python version first and the Valo version below it.
</p>

<h2>The short version</h2>
<p>
  What is <strong>the same</strong>: indentation, <code>#</code> comments, <code>elif</code>,
  <code>and</code>/<code>or</code>/<code>not</code>, <code>//</code> and <code>%</code>, slices, comprehensions, and
  f-strings, which don't need the f.
</p>
<p>What is <strong>different</strong>:</p>
<ul>
  <li>
    Values never change. No <code>x += 1</code>, no <code>d['k'] = v</code>, no <code>list.append</code> in place.
  </li>
  <li>
    No <code>for</code> and <code>while</code> statements, no <code>return</code>, <code>break</code> or
    <code>continue</code>.
  </li>
  <li>No exceptions. Failures are values.</li>
  <li>Types on functions are required, and they are checked.</li>
  <li>No classes with inheritance; records with methods instead.</li>
  <li>Methods are called with <code>-&gt;</code>. The dot is for fields.</li>
</ul>

<h2>Variables and strings</h2>
<Code lang="python" code={`
  name = "nas"
  used: int = 93
  print(f"{name} is at {used}%, {used / 100:.1%}")
  name = name.upper()
`} />
<Example
  code={`
    let name = 'nas'
    let used: int = 93
    print('{name} is at {used}%, {used / 100:.1%}')   # → nas is at 93%, 93.0%
    let name = name->upper()
    print(name)                          # → NAS
  `}
/>
<ul>
  <li>Strings use single quotes only, and always interpolate. For a literal brace, write <code>{"\\{"}</code>.</li>
  <li>The second <code>let</code> makes a new <code>name</code>. It does not change the old one.</li>
  <li><code>int</code> and <code>float</code> don't mix: <code>1 + 0.5</code> is an error in Valo.</li>
  <li>An empty list or string is not "false". Write <code>if xs != []:</code>.</li>
</ul>

<h2>Text</h2>
<Code lang="python" code={String.raw`
  "a,b".split(",")
  ", ".join(["a", "b"])
  re.findall(r"\d+", text)
  re.sub(r"\d+", "#", text)
`} />
<Example
  code={String.raw`
    let text = 'a1b22'
    print('a,b' \ ',')                   # → ['a', 'b']
    print(['a', 'b'] \* ', ')            # → a, b
    print(text \?? re'\d+')              # → ['1', '22']
    print(text \/ (re'\d+', '#'))        # → a#b#
  `}
/>

<h2>Loops over a list</h2>
<Code lang="python" code={`
  for host in hosts:
      print(host)

  lengths = [len(h) for h in hosts if h != "pi"]

  total = 0
  for h in hosts:
      total += len(h)
`} />
<Example
  code={`
    let hosts = ['nas', 'pi', 'mac']
    each(hosts, print)

    let lengths = [len(h) for h in hosts if h != 'pi']
    print(lengths)                       # → [3, 3]

    let total = sum(hosts, key=len)
    print(total)                         # → 8
  `}
/>
<p>
  Ask yourself what the loop is <em>for</em>. There is nearly always a function with that name: <code>sum</code>,
  <code>count</code>, <code>find</code>, <code>any</code>, <code>group_by</code>. See
  <DocLink to="language/collections#functions-for-lists">Collections</DocLink>.
</p>

<h2>while loops</h2>
<Code lang="python" code={`
  def digits(n):
      count = 1
      while n >= 10:
          n //= 10
          count += 1
      return count
`} />
<Example
  code={`
    @acc(count = 1)
    fn digits(n: int) -> int
      if n < 10: count
      else: digits(n // 10, count=count + 1)

    print(digits(2026))                  # → 4
  `}
/>
<p>
  The variables of the loop become parameters and accumulators, and <code>break</code> becomes the branch that
  doesn't go around again. It uses no stack, so it can run for ever.
  <DocLink to="language/functions/recursion#translating-a-loop">Recursion</DocLink> has the full recipe.
</p>

<h2>Functions</h2>
<Code lang="python" code={`
  def greet(name: str, polite: bool = False) -> str:
      hello = "good day" if polite else "hi"
      return f"{hello}, {name}"

  greet("Ann", polite=True)
  sorted(names, key=lambda n: len(n))
`} />
<Example
  code={`
    fn greet(name: str, polite: bool = false) -> str
      let hello = if polite then 'good day' else 'hi'
      '{hello}, {name}'

    print(greet('Ann', polite=true))     # → good day, Ann
    print(sort(['nas', 'pi'], key=n => len(n)))   # → ['pi', 'nas']
  `}
/>
<ul>
  <li>There is no colon after the header, and the last line is the result.</li>
  <li>Parameters with a default can <em>only</em> be passed by name, the others only by position.</li>
  <li>There is no <code>*args</code> and no <code>**kwargs</code>. Pass a list or a record.</li>
  <li>Defaults are evaluated at each call, so there is no trap with <code>[]</code> as a default.</li>
</ul>

<h2>Data classes</h2>
<Code lang="python" code={`
  @dataclass(frozen=True)
  class Disk:
      host: str
      used: int = 0

      def is_full(self) -> bool:
          return self.used > 90

  d = Disk("nas", 93)
  d2 = dataclasses.replace(d, used=40)
`} />
<Example
  code={`
    def disk as
      host: str
      used: int = 0
      fn is_full() -> bool = self.used > 90

    let d = disk(host='nas', used=93)
    let d2 = disk(**d, used=40)
    print((d->is_full(), d2->is_full()))   # → (true, false)
  `}
/>
<p>
  <code>self</code> is not listed as a parameter. Instead of <code>__str__</code>, <code>__lt__</code> or
  <code>__add__</code> you define methods named <code>str</code>, <code>&lt;</code> and <code>+</code>. See
  <DocLink to="language/records#special-methods">special methods</DocLink>.
</p>

<h2>Dicts</h2>
<Code lang="python" code={`
  ports["dns"] = 53
  ports.get("ftp", 21)
  for name, port in ports.items():
      print(name, port)
  Counter(w[0] for w in words)
`} />
<Example
  code={`
    let ports = {'ssh': 22}
    let ports = ports->set('dns', 53)
    print(or_else(ports->get('ftp'), 21))   # → 21
    each(ports->items(), kv => print('{kv[0]} {kv[1]}'))
    print(count_by(['nas', 'no', 'pi'], w => w[0]))   # → {'n': 2, 'p': 1}
  `}
/>
<p>Tuples can't be unpacked in Valo, so you write <code>kv[0]</code> and <code>kv[1]</code>.</p>

<h2>Exceptions</h2>
<Code lang="python" code={`
  def load(path):
      try:
          return json.loads(open(path).read())
      except (OSError, ValueError) as e:
          raise SystemExit(f"cannot load {path}: {e}")
`} />
<Example
  code={`
    import fs
    import json

    fn load(path: str) -> any ! err
      let text = fs::read(path)?
      json::parse(text)

    match load('config.json'):
      ok(config) ~> print(config)
      err(why) ~> print('no config: {why}')
  `}
/>
<p>
  A <code>?</code> is where Python would silently pass an exception on. The difference is that you can see it.
  <DocLink to="language/errors">Handling errors</DocLink> explains the rest.
</p>

<h2>Where did it go?</h2>
<table>
  <thead><tr><th>Python</th><th>Valo</th></tr></thead>
  <tbody>
    <tr><td><code>int("5")</code></td><td><code>int::parse('5')</code>, which gives <code>none</code> if it is no number</td></tr>
    <tr><td><code>str(x)</code>, <code>len(x)</code>, <code>print(x)</code></td><td>the same</td></tr>
    <tr><td><code>print(a, b)</code></td><td><code>{"print('{a} {b}')"}</code></td></tr>
    <tr><td><code>xs[-1]</code></td><td><code>last(xs)</code></td></tr>
    <tr><td><code>sorted(xs, reverse=True)</code></td><td><code>sort(xs)-&gt;reverse()</code></td></tr>
    <tr><td><code>reversed(xs)</code></td><td><code>xs-&gt;reverse()</code></td></tr>
    <tr><td><code>set(xs)</code></td><td><code>uniq(xs)</code></td></tr>
    <tr><td><code>abs(x)</code>, <code>round(x)</code></td><td>write <code>if x &lt; 0 then -x else x</code>, <code>int(x + 0.5)</code></td></tr>
    <tr><td><code>isinstance(x, int)</code></td><td><code>int::is(x)</code>, or <code>match</code></td></tr>
    <tr><td><code>x is None</code></td><td><code>x == none</code></td></tr>
    <tr><td><code>lambda x: x + 1</code></td><td><code>x =&gt; x + 1</code></td></tr>
    <tr><td><code>functools.partial(f, 1)</code></td><td><code>f(1, _)</code></td></tr>
    <tr><td><code>open(p).read()</code></td><td><code>fs::read(p)?</code></td></tr>
    <tr><td><code>sys.argv[1:]</code>, <code>os.environ</code></td><td><code>env::args()</code>, <code>env::get('HOME')</code></td></tr>
    <tr><td><code>subprocess.run([...])</code></td><td><code>$(…)</code></td></tr>
    <tr><td><code>ThreadPoolExecutor().map</code></td><td><code>task::map</code></td></tr>
    <tr><td><code>requests.get(url)</code></td><td><code>{"$(curl -sS {url})?"}</code></td></tr>
  </tbody>
</table>
