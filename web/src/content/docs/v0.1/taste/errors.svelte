<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Handling errors',
    order: 6,
    description: 'Failures are ordinary values, and ? passes them on.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Things go wrong: a file is missing, a number is not a number. In Valo, a function that can fail returns either
  <code>ok(value)</code> or <code>err(reason)</code>, and its type says so with <code>! err</code>:
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}')
      elif 0 < n <= 65535: ok(n)
      else: err('out of range: {n}')

    print(parse_port('8080'))            # → ok(8080)
    print(parse_port('http'))            # → err('not a number: http')

    match parse_port('99999'):
      ok(port) ~> print('using {port}')
      err(why) ~> print('no luck: {why}')   # → no luck: out of range: 99999
  `}
/>
<p>There are no exceptions, so nothing jumps out of a function without telling you.</p>

<h2>Passing errors on</h2>
<p>
  Often a function can't do anything about an error, except give up and tell its caller. That is what <code>?</code>
  does. After an <code>ok</code> it gives you the value, and after an <code>err</code> the function returns that
  <code>err</code> at once:
</p>
<Example
  code={`
    fn parse_port(s: str) -> int ! err
      let n = int::parse(s)
      if n == none: err('not a number: {s}')
      else: ok(n)

    fn address(host: str, port: str) -> str ! err
      let p = parse_port(port)?
      ok('{host}:{p}')

    print(address('nas', '22'))          # → ok('nas:22')
    print(address('nas', 'x'))           # → err('not a number: x')
  `}
/>
<p>
  At the top of a script, <code>?</code> means "stop the program if this failed". Valo then prints the reason and
  the way the error took. That is often all the error handling a script needs:
</p>
<Example
  code={`
    import fs
    let text = fs::read('no-such-file.txt')?    # error[R0601]
    print(text)
  `}
/>
<p>You'll learn more in <DocLink to="language/errors">Handling errors</DocLink>.</p>
