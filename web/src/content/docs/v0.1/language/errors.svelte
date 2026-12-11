<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Errors',
    order: 5,
    description: 'Errors as values: ok and err, passing them on with ?, context, and what stops a program.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  valo has two kinds of failure. Things a program should expect, such as a missing file or bad input, are
  <strong>values</strong>: results that hold either <code>ok(value)</code> or <code>err(e)</code>. Mistakes in the
  program, such as dividing by zero, are <strong>runtime errors</strong> that stop it.
</p>

<h2>Results</h2>
<p>A function that can fail returns <code>T ! err</code>:</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}')
      elif 0 < n <= 65535: ok(n)
      else: err('out of range: {n}')

    print(parse_port('8080'))              # → ok(8080)
    print(parse_port('x'))                 # → err('not a number: x')
    print(is_ok(parse_port('99999')))      # → false
    print(or_else(parse_port('x'), 80))    # → 80
  `}
  expected={`
    ok(8080)
    err('not a number: x')
    false
    80
  `}
/>
<table>
  <thead><tr><th>Function</th><th>Result</th></tr></thead>
  <tbody>
    <tr><td><code>is_ok(r)</code>, <code>is_err(r)</code></td><td>which one it is</td></tr>
    <tr><td><code>or_else(x, default)</code></td><td>the value of an <code>ok</code>; <code>default</code> for an <code>err</code> or <code>none</code></td></tr>
    <tr><td><code>unwrap(x)</code></td><td>the value of an <code>ok</code>; stops the program for an <code>err</code></td></tr>
    <tr><td><code>context(r, msg)</code></td><td>an <code>err</code> with <code>msg</code> added; an <code>ok</code> as it is</td></tr>
  </tbody>
</table>

<h2>Passing errors on with ?</h2>
<p>
  Postfix <code>?</code> unwraps an <code>ok</code>, or makes the enclosing function return the <code>err</code> at
  once. A function that uses <code>?</code> returns a result itself, and ends with <code>ok(…)</code>: plain values are
  not wrapped for you.
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      match int::parse(s):
        none ~> err('not a number: {s}')
        n ~> ok(n)

    fn load(raw: str) -> int ! err
      let port = parse_port(raw) |> context('reading the port')?
      ok(port + 1)

    print(load('8080'))                    # → ok(8081)
    print(load('http'))                    # → err('not a number: http')
  `}
  expected={`
    ok(8081)
    err('not a number: http')
  `}
/>

<h2>Unhandled errors</h2>
<p>
  An <code>err</code> that reaches the top level stops the program with exit code 1, and shows where it was made, its
  context and every <code>?</code> that passed it on. Run this one:
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      match int::parse(s):
        none ~> err('not a number: {s}')
        n ~> ok(n)

    fn load(raw: str) -> int ! err
      let port = parse_port(raw) |> context('reading the port')?
      ok(port + 1)

    load('http')?
    print('never')
  `}
/>
<Callout kind="tip">
  <p>
    So <code>let cfg = load(path)?</code> at the top of a script is the simplest way to stop when something it needs is
    missing. A command such as <code>$(make)?</code> that fails is an <code>err</code> like any other.
  </p>
</Callout>

<h2>assert</h2>
<p><code>assert</code> stops the program when a condition is false, and shows both sides of a comparison:</p>
<Example
  code={`
    fn fact(n: int) -> int = if n <= 1 then 1 else n * fact(n - 1)
    assert fact(5) == 120
    print('ok')                            # → ok
    assert fact(3) == 7
  `}
/>

<h2>Runtime errors</h2>
<p>
  Everything else that goes wrong (a wrong type, an index out of range, division by zero, overflow) stops the
  program at once, with a code such as R0102, the place, and a stack trace. Runtime errors cannot be caught: check
  the input first, or use the functions that return <code>none</code> or an <code>err</code> (<code>get</code>,
  <code>int::parse</code>, <code>fs::read</code>). Every code is listed in the
  <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/appendix-a-error-codes.md" target="_blank" rel="noreferrer">appendix of the language manual</a>, and how they are produced in <DocLink to="implementation:pipeline/errors-and-diagnostics">Errors and diagnostics</DocLink>.
</p>
