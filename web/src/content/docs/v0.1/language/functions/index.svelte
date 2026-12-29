<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Functions',
    order: 6,
    description: 'Defining and calling functions, functions as values, closures and the pipe.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>Defining a function</h2>
<p><code>fn</code> starts a function, with the types of its parameters and of its result:</p>
<Example
  code={`
    fn area(w: int, h: int) -> int = w * h

    fn label(host: str, used: int) -> str
      let bar = '#' * (used // 10)
      '{host:<5}{bar} {used}%'

    print(area(3, 4))                    # → 12
    print(label('nas', 40))              # → nas  #### 40%
  `}
/>
<p>
  A body that is a single expression goes after <code>=</code>. A longer body goes on indented lines, without the
  <code>=</code>, and its last line is the result.
</p>
<p>
  The types are required. They tell the reader what the function expects, and Valo checks that callers keep to it. A
  function that returns nothing useful has the result type <code>()</code>:
</p>
<Example
  code={`
    fn log(message: str) -> () = print('[log] {message}')
    log('started')                       # → [log] started
  `}
/>
<p>You can define functions in any order. A function may call another that comes further down in the file.</p>

<h2>Default values</h2>
<p>A parameter can have a default. Such a parameter is optional, and you pass it <em>by name</em>:</p>
<Example
  code={`
    fn box(w: int, h: int = w, unit: str = 'cm') -> str = '{w}x{h} {unit}'

    print(box(3))                        # → 3x3 cm
    print(box(3, h=5))                   # → 3x5 cm
    print(box(3, unit='mm', h=5))        # → 3x5 mm
  `}
/>
<p>
  The rule is simple: parameters without a default go by position, those with one go by name. You will see it in the
  standard functions too, such as <code>sort(xs, key=f)</code> or <code>print(x, end='')</code>. A call like
  <code>box(3, 5, 'mm')</code>, where you have to look up what the <code>5</code> means, can't happen.
</p>
<p>A default may use the parameters before it, as <code>h = w</code> does.</p>

<h2>Functions as values</h2>
<p>
  A function is a value like any other. You can store it, put it into a list, and pass it to another function. To
  write a small one on the spot, use an arrow <code>=&gt;</code>. This is called a <em>lambda</em>:
</p>
<Example
  code={`
    let double = x => x * 2
    print(double(21))                    # → 42

    let steps = [x => x + 1, double, str]
    print(map(steps, f => f(5)))         # → [6, 10, '5']
  `}
/>
<p>
  With several parameters, or none, write parentheses: <code>(a, b) =&gt; a + b</code>, <code>() =&gt; 1</code>. The
  <DocLink to="./higher-order">next page</DocLink> is all about functions that take functions.
</p>

<h2>Closures</h2>
<p>A function can use the names around it. It remembers their values, even after the code around it has finished:</p>
<Example
  code={`
    fn multiplier(k: int) -> int -> int = x => x * k

    let triple = multiplier(3)
    print(triple(14))                    # → 42
  `}
/>
<p>
  <code>multiplier</code> returns a function; <code>int -&gt; int</code> is its type. The lambda carries its own
  <code>k</code> along.
</p>
<p>A function can also be defined inside another one, where only its neighbours see it:</p>
<Example
  code={String.raw`
    fn report(sizes: list<int>) -> str
      let total = sum(sizes)
      fn share(n: int) -> str = '{n / total:.0%}'
      map(sizes, share) \* ' '

    print(report([1, 1, 2]))             # → 25% 25% 50%
  `}
/>

<h2>Filling in some arguments</h2>
<p><code>_</code> in a call leaves an argument open. The result is a function that waits for it:</p>
<Example
  code={`
    fn power(base: int, exp: int) -> int = base ** exp

    let square = power(_, 2)
    print(square(9))                     # → 81
    print(map([1, 2, 3], power(2, _)))   # → [2, 4, 8]
  `}
/>
<p><code>power(_, 2)</code> is a shorter way to write <code>x =&gt; power(x, 2)</code>.</p>

<h2>The pipe</h2>
<p>
  When one step feeds the next, nested calls have to be read from the inside out. The <em>pipe</em>
  <code>|&gt;</code> puts them in the order in which they happen. <code>x |&gt; f(a)</code> means
  <code>f(x, a)</code>:
</p>
<Example
  code={`
    let line = 'the quick brown fox jumps'

    print(take(sort(line->words(), key=len), 2))     # → ['the', 'fox']

    line->words()
      |> sort(key=len)
      |> take(2)
      |> print                           # → ['the', 'fox']
  `}
/>
<p>If the value should not go first, mark its place with <code>_</code>: <code>x |&gt; f(a, _)</code>.</p>

<h2>Generic functions</h2>
<p>
  Some functions don't care about the type of a value. Give the type a name in angle brackets, by convention a
  capital letter, and use it wherever that type appears:
</p>
<Example
  code={`
    fn swap<A, B>(pair: (A, B)) -> (B, A) = (pair[1], pair[0])

    print(swap((1, 'one')))              # → ('one', 1)
  `}
/>

<h2>More about functions</h2>
<ChildPages />
