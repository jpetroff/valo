<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'More about types',
    order: 10,
    description: 'What Valo knows before a program runs, what it checks while it runs, and how to make the most of it.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  You can write good Valo knowing only the basic
  <DocLink to="./values-and-types#type-annotations">annotations</DocLink>. This chapter is for when you want to know
  what exactly happens with them.
</p>

<h2>Two moments of checking</h2>
<p>
  Valo checks types twice. <strong>Before the program runs</strong>, the compiler follows the types it knows: those
  of literals, of your annotations, of fields and of function results. If something can't fit, you hear about it at
  once:
</p>
<Example
  code={`
    fn repeat(s: str, n: int) -> str = s * n

    let width = 3
    print(repeat(width, 3))                  # error[E0404]
  `}
/>
<p>
  <strong>While the program runs</strong>, every annotation is checked against the value that arrives. This catches
  what the compiler could not know, for example data from a file:
</p>
<Example
  code={`
    import json

    fn total(prices: list<int>) -> int = sum(prices)

    let order = json::parse('[3, 4, "5"]')?
    print(total(order))                      # error[R0204]
  `}
/>
<p>
  The compiler says nothing when it isn't sure, so a program without type errors may still stop with one. But it
  stops at the border, where the wrong value came in.
</p>

<h2>Unions</h2>
<p>
  <code>A | B</code> is a value of one type or the other. The most common union is <code>T | none</code>, for
  something that may be missing. There is no need to unpack such a value. Check for <code>none</code>, and then use
  it:
</p>
<Example
  code={`
    fn greeting(name: str | none) -> str
      if name == none: 'hello, whoever you are'
      else: 'hello, {name->upper()}'

    print(greeting('ann'))                   # → hello, ANN
    print(greeting(none))                    # → hello, whoever you are
  `}
/>
<p>For a union of several types, use <DocLink to="./control-flow#matching-types"><code>match</code></DocLink>.</p>

<h2>Names for types</h2>
<p>A type that gets long deserves a name. An <em>alias</em> is only another way to write the same type:</p>
<Example
  code={`
    def endpoint as (str, int)
    def handler as (str, dict<str, str>) -> str

    let home: endpoint = ('localhost', 8080)
    let hello: handler = (path, query) => 'hello from {path}'
    print(hello('/', {}))                    # → hello from /
  `}
/>
<p>An alias may contain itself, which describes nested data of any depth:</p>
<Example
  code={`
    def nested as int | list<nested>

    fn depth(x: nested) -> int
      match x:
        _: int ~> 0
        xs: list<nested> ~> 1 + or_else(max(map(xs, depth)), 0)

    print(depth([1, [2, [3]], []]))          # → 3
  `}
/>

<h2>Type variables</h2>
<p>
  A generic function names the types that it does not care about. They show how the types of a call belong together:
</p>
<Example
  code={`
    fn pairs<A, B>(xs: list<A>, f: A -> B) -> list<(A, B)> = [(x, f(x)) for x in xs]

    print(pairs(['nas', 'pi'], len))         # → [('nas', 3), ('pi', 2)]
  `}
/>
<p>
  You read this as: whatever <code>A</code> is, <code>f</code> must accept it. Valo uses type variables where it can
  to find mistakes before running, but it does not check them while the program runs.
</p>
<Callout kind="tip" title="any or T?">
  <p>
    Use <code>any</code> when you really accept everything, such as in a function that prints a value. When you pass
    a value on unchanged, or pass it to a function that was given to you, use a type variable. It says more, and it
    accepts functions that <code>any</code> would not.
  </p>
</Callout>

<h2>How to get the most from types</h2>
<ul>
  <li>
    <strong>Make records</strong> out of dicts from outside as early as you can. From then on, a typo in a field
    name is found before the program runs.
  </li>
  <li>
    <strong>Annotate parameters of lambdas</strong> when they contain records:
    <code>(d: disk) =&gt; d-&gt;label()</code>. Then the compiler can check the method call.
  </li>
  <li>
    <strong>Avoid <code>any</code> in the middle</strong> of a program. It is fine at the edges, where data comes
    in.
  </li>
</ul>
