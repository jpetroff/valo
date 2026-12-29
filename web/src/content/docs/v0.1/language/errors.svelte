<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Handling errors',
    nav: 'Errors',
    order: 8,
    description: 'Results instead of exceptions: ok and err, passing errors on, and what stops a program.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Things go wrong in two ways. Some failures are part of life: a file is missing, a user types nonsense. Others are
  mistakes in the program, such as asking an empty list for its first element. Valo treats them differently:
</p>
<ul>
  <li>expected failures are <strong>values</strong>, which your program handles;</li>
  <li>mistakes <strong>stop the program</strong> with a message that helps you find them.</li>
</ul>

<h2>Results</h2>
<p>
  A function that can fail returns a <em>result</em>: <code>ok(value)</code> if it worked, or
  <code>err(reason)</code> if not. In its type this is written with an exclamation mark:
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}')
      elif 0 < n <= 65535: ok(n)
      else: err('out of range: {n}')

    print(parse_port('8080'))                # → ok(8080)
    print(parse_port('x'))                   # → err('not a number: x')
  `}
/>
<p>
  The type is a promise and a warning. You see at once that <code>parse_port</code> can fail, and you can't use its
  result as a number without dealing with that.
</p>
<p>The reason is usually a string for people to read, but it can be any value.</p>

<h2>Looking inside</h2>
<p><code>match</code> handles both cases:</p>
<Example
  code={`
    fn divide(a: int, b: int) -> int ! err
      if b == 0 then err('division by zero') else ok(a // b)

    match divide(7, 0):
      ok(n) ~> print('it is {n}')
      err(why) ~> print('sorry, {why}')      # → sorry, division by zero
  `}
/>
<p>Some small functions cover the common cases:</p>
<table>
  <thead><tr><th>Function</th><th>What it gives you</th></tr></thead>
  <tbody>
    <tr><td><code>or_else(r, x)</code></td><td>the value of an <code>ok</code>, or <code>x</code> instead of an <code>err</code></td></tr>
    <tr><td><code>is_ok(r)</code>, <code>is_err(r)</code></td><td>a bool</td></tr>
    <tr><td><code>unwrap(r)</code></td><td>the value of an <code>ok</code>; an <code>err</code> stops the program</td></tr>
  </tbody>
</table>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}') else: ok(n)

    print(or_else(parse_port('x'), 80))      # → 80
  `}
/>

<h2>Passing errors on with ?</h2>
<p>
  Most functions in the middle of a program can't fix an error. All they can do is stop and tell their caller.
  Writing a <code>match</code> for that each time would be tiring, so there is a shortcut: a <code>?</code> after
  the call.
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}') else: ok(n)

    fn parse_address(text: str) -> (str, int) ! err
      match text:
        '{host}:{port}' ~> ok((host, parse_port(port)?))
        _ ~> err('expected host:port, got {text}')

    print(parse_address('nas:22'))           # → ok(('nas', 22))
    print(parse_address('nas:x'))            # → err('not a number: x')
    print(parse_address('nas'))              # → err('expected host:port, got nas')
  `}
/>
<p>
  <code>parse_port(port)?</code> is the number if all went well. If not, <code>parse_address</code> returns the
  <code>err</code> right there, and the rest of it doesn't run.
</p>
<p>
  A function that uses <code>?</code> can fail too, so its type needs <code>! err</code>, and its last line needs
  <code>ok(…)</code>. Forgetting the <code>ok</code> is a common mistake, and Valo reports it.
</p>

<h3>Adding context</h3>
<p>
  "not a number: x" is true, but which number? <code>context</code> adds a line that says what the program was
  trying to do:
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}') else: ok(n)

    fn load(settings: dict<str, str>) -> int ! err
      let port = parse_port(settings.port) |> context('reading the settings')?
      ok(port)

    let port = load({'port': 'http'})?       # error[R0601]
    print('using port {port}')
  `}
/>
<p>
  Run it to see what happens to an <code>err</code> that nobody handles. At the top level of a file, <code>?</code>
  stops the program and shows the reason, the context, where the error was made, and every <code>?</code> it passed
  through.
</p>
<p>
  So in a script, <code>let config = load(path)?</code> is a perfectly good way to say: without this, there is no
  point in going on.
</p>

<h2>Errors in lists</h2>
<p>
  What if you want to parse a whole list, and each element may fail? There are three good answers. You can
  <strong>keep the good ones</strong>:
</p>
<Example
  code={`
    let inputs = ['80', 'x', '443']
    let ports = map(inputs, int::parse) |> compact
    print(ports)                             # → [80, 443]
  `}
/>
<p>You can <strong>look at the failures</strong>, for example to report all of them:</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}') else: ok(n)

    let parts = partition(map(['80', 'x', 'y'], parse_port), is_ok)
    print('{len(parts[0])} good, {len(parts[1])} bad')   # → 1 good, 2 bad
    each(parts[1], print)
  `}
/>
<p>
  Or you can <strong>stop at the first failure</strong>. <code>reduce</code> does it, because its function may use
  <code>?</code> on the list so far:
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}') else: ok(n)

    fn parse_ports(xs: list<str>) -> list<int> ! err
      reduce(xs, ok([]), (done, s) => ok(done? + [parse_port(s)?]))

    print(parse_ports(['80', '443']))        # → ok([80, 443])
    print(parse_ports(['80', 'x']))          # → err('not a number: x')
  `}
/>
<Callout kind="warning" title="? leaves the nearest function">
  <p>
    Inside a lambda, <code>?</code> returns from the lambda, not from the function around it. In
    <code>each(files, f =&gt; delete(f)?)</code>, errors are lost, because <code>each</code> ignores what its
    function returns.
  </p>
</Callout>
<p>
  The same is true for a line in the middle of a function: if you write <code>fs::write(path, text)</code> without
  <code>?</code>, nobody notices when it fails. Only at the top level does Valo stop for you.
</p>

<h2>Mistakes stop the program</h2>
<p>
  A wrong index, a division by zero or a value of the wrong type is a <em>runtime error</em>. The program stops with
  a message, a code, and the list of calls that led there:
</p>
<Example
  code={`
    fn average(xs: list<int>) -> int = sum(xs) // len(xs)
    print(average([]))                       # error[R0102]
  `}
/>
<p>
  You can't catch such an error, and you shouldn't want to: fix the program instead. If the situation can really
  happen, check first (<code>if xs == []: …</code>), or use a function that returns <code>none</code>, such as
  <code>get(xs, i)</code>.
</p>

<h2>assert</h2>
<p><code>assert</code> states what you believe to be true. If it is not, the program stops and shows both sides:</p>
<Example
  code={String.raw`
    fn initials(name: str) -> str = [w[:1] for w in name->words()] \* ''

    assert initials('Ada Lovelace') == 'AL'
    assert initials('ada') == 'A'            # error[R0701]
  `}
/>
<p>
  A few lines like these at the end of a file make a simple test.
  <DocLink to="programs/testing">Testing and debugging</DocLink> has more.
</p>
