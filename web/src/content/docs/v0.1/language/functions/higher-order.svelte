<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Functions that take functions',
    nav: 'Higher-order functions',
    order: 1,
    description: 'Passing functions along, the types of functions, and small patterns built from them.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Example } from '$lib/docs/widgets'
</script>

<p>
  A function that takes or returns another function is called a <em>higher-order function</em>. You have used some
  already: <code>map</code> takes a function and applies it to a whole list. Writing your own is just as easy.
</p>

<h2>Taking a function</h2>
<p>
  The type of a function is written with an arrow: <code>int -&gt; str</code> takes an int and returns a string.
  With several parameters, put them in parentheses: <code>(int, int) -&gt; int</code>.
</p>
<Example
  code={`
    fn twice(f: int -> int, x: int) -> int = f(f(x))

    print(twice(n => n * 10, 7))         # → 700
  `}
/>
<p>
  Such a function captures a <em>way of doing something</em> and leaves the details to the caller. This one tries
  something several times:
</p>
<Example
  code={`
    @acc(attempt = 1)
    fn retry(times: int, action: int -> str ! err) -> str ! err
      let r = action(attempt)
      if is_ok(r) or attempt == times: r
      else: retry(times, action, attempt=attempt + 1)

    fn flaky(attempt: int) -> str ! err
      print('attempt {attempt}')
      if attempt < 3 then err('busy') else ok('done')

    print(retry(5, flaky))
  `}
/>

<h2>Returning a function</h2>
<p>A function can also make functions. Here is one that combines two steps into one:</p>
<Example
  code={`
    fn then_do<A, B, C>(f: A -> B, g: B -> C) -> A -> C = x => g(f(x))

    let shout = then_do(s => s->upper(), s => s + '!')
    print(shout('hello'))                # → HELLO!
  `}
/>

<h2>Functions as data</h2>
<p>Since functions are values, a dict of functions replaces a long chain of <code>if</code>s:</p>
<Example
  code={String.raw`
    let commands: dict<str, list<float> -> float> = {
      'sum': xs => sum(xs),
      'mean': xs => sum(xs) / len(xs),
      'biggest': xs => max(xs),
    }

    fn run(name: str, xs: list<float>) -> str
      match commands->get(name):
        none ~> 'unknown command {name}, try {commands->keys() \* ', '}'
        f ~> '{name} = {f(xs)}'

    print(run('mean', [1.0, 2.0, 6.0]))  # → mean = 3.0
    print(run('mode', [1.0]))            # → unknown command mode, try sum, mean, biggest
  `}
/>

<h2>When a lambda needs a type</h2>
<p>
  Valo knows the type of a lambda when it is written right where it is needed, as in
  <code>twice(n =&gt; n * 10, 7)</code>. If you give it a name first, there is nothing to tell its types, so write
  them on the <code>let</code>:
</p>
<Example
  code={`
    fn twice(f: int -> int, x: int) -> int = f(f(x))

    let inc: int -> int = n => n + 1
    print(twice(inc, 5))                 # → 7

    let untyped = n => n + 1
    print(twice(untyped, 5))             # error[R0204]
  `}
/>
<p>A <code>fn</code> never has this problem, since it always declares its types.</p>
<Callout kind="note" title="Methods and constructors">
  <p>
    A method is not a function value. Where you need one, wrap it: <code>map(lines, s =&gt; s-&gt;trim())</code>.
    The same goes for the constructor of a record: <code>map(names, n =&gt; disk(host=n, used=0))</code>.
  </p>
</Callout>
