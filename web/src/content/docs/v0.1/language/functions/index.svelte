<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Bindings and functions',
    nav: 'Functions',
    order: 3,
    description: 'let, fn, keyword arguments, lambdas, closures, partial application and the pipe.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, ChildPages, Example } from '$lib/docs/widgets'
</script>

<h2>let</h2>
<p>
  <code>let</code> binds a name to a value, once. To "change" a name, bind it again: the new binding
  <strong>shadows</strong> the old one, and its right side still sees the old value.
</p>
<Example
  code={`
    let port = 8080
    let host: str = 'nas'                  # an optional type annotation
    print('{host}:{port}')                 # → nas:8080

    let text = '  hello  '
    let text = text->trim()                # the right side reads the old \`text\`
    print('[{text}]')                      # → [hello]
  `}
  expected={`
    nas:8080
    [hello]
  `}
/>

<h2>fn</h2>
<p>
  A function's parameters and result are annotated, always. The body is one expression after <code>=</code>, or an
  indented block whose last line is the result. There is no <code>return</code>.
</p>
<Example
  code={`
    fn add(x: int, y: int) -> int = x + y

    fn hyp2(a: int, b: int) -> int
      let aa = a * a
      let bb = b * b
      aa + bb

    ## Writes a line with a prefix.
    fn log(msg: str) -> ()
      print('[log] {msg}')

    print(add(1, 2))                       # → 3
    print(hyp2(3, 4))                      # → 25
    log('started')                         # → [log] started
  `}
  expected={`
    3
    25
    [log] started
  `}
/>
<p>
  Top-level functions are visible in the whole file, so they can be used before the line that defines them and can
  call each other in any order. A function that returns nothing useful declares <code>-&gt; ()</code>.
</p>

<h3>Generic functions</h3>
<Example
  code={`
    fn first_or<T>(xs: list<T>, default: T) -> T =
      if len(xs) == 0 then default else xs[0]

    print(first_or([], 7))                 # → 7
    print(first_or(['a', 'b'], 'z'))       # → a
  `}
  expected={`
    7
    a
  `}
/>

<h2>Keyword arguments and defaults</h2>
<p>
  Parameters with a default come last and are passed <strong>by name</strong>; required ones are passed by position. A
  default is evaluated at each call and may use the parameters before it.
</p>
<Example
  code={`
    fn area(w: int, h: int = 2, scale: int = 1) -> int = w * h * scale
    fn span(start: int, stop: int = start + 10) -> int = stop - start

    print(area(3))                         # → 6
    print(area(3, scale=10, h=5))          # → 150
    print(span(5))                         # → 10
    print('no newline', end='')
    print('!')                             # → no newline!
  `}
  expected={`
    6
    150
    10
    no newline!
  `}
/>

<h2>Lambdas and closures</h2>
<p>
  <code>x =&gt; x + 1</code> is a function without a name. Lambdas and local <code>fn</code>s capture the values of the
  names they use when they are made; since values never change, a later <code>let</code> does not affect them.
</p>
<Example
  code={`
    let mul = (a: int, b: int) => a * b
    print(mul(6, 7))                       # → 42
    print(map([1, 2, 3], x => x * 10))     # → [10, 20, 30]

    fn make_adder(n: int) -> int -> int
      fn add(x: int) -> int = x + n
      add

    let add2 = make_adder(2)
    print(add2(40))                        # → 42
  `}
  expected={`
    42
    [10, 20, 30]
    42
  `}
/>

<h2>Partial application with _</h2>
<p><code>_</code> in place of an argument makes the call wait for that argument: <code>sub(10, _)</code> is <code>x =&gt; sub(10, x)</code>.</p>
<Example
  code={`
    fn sub(a: int, b: int) -> int = a - b
    let ten_minus = sub(10, _)
    let minus_ten = sub(_, 10)
    print(ten_minus(3))                    # → 7
    print(minus_ten(3))                    # → -7
    print(map([1, 2], sub(10, _)))         # → [9, 8]
  `}
  expected={`
    7
    -7
    [9, 8]
  `}
/>

<h2>The pipe |&gt;</h2>
<p>
  <code>x |&gt; f(a, b)</code> is <code>f(x, a, b)</code>: the value on the left becomes the first argument, or fills the
  first <code>_</code>. A line that starts with <code>|&gt;</code> continues the one before, so pipelines read top to
  bottom.
</p>
<Example
  code={`
    let total = range(1, 11)
      |> filter(x => x % 2 == 0)
      |> map(x => x ** 2)
      |> reduce(0, (acc, x) => acc + x)
    print(total)                           # → 220

    fn sub(a: int, b: int) -> int = a - b
    print(1 |> sub(10, _))                 # → 9
  `}
  expected={`
    220
    9
  `}
/>
<Callout>
  <p>
    Keyword arguments stay where they are: <code>x |&gt; scale(by=10)</code> is <code>scale(x, by=10)</code>. A
    <code>?</code> at the end of a stage applies to the whole stage.
  </p>
</Callout>

<h2>More on functions</h2>
<ChildPages />
