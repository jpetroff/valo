<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Recursion and accumulators',
    nav: 'Recursion',
    order: 1,
    description: 'Loops without loop statements: proper tail calls, @acc accumulators and @tail checks.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  valo has no <code>for</code> or <code>while</code>. The list functions (<code>map</code>, <code>filter</code>,
  <code>reduce</code>, <code>each</code>) and comprehensions cover most loops over lists; everything else is a function
  that calls itself.
</p>

<h2>Tail calls</h2>
<p>
  A call whose result is the result of the function is a <strong>tail call</strong>. It reuses the caller's place on
  the stack, so such recursion can run any number of times:
</p>
<Example
  code={`
    fn count_down(n: int) -> ()
      if n == 0: print('lift-off')
      else: count_down(n - 1)

    count_down(1000000)                    # → lift-off

    fn is_even(n: int) -> bool = if n == 0 then true else is_odd(n - 1)
    fn is_odd(n: int) -> bool = if n == 0 then false else is_even(n - 1)
    print(is_even(100001))                 # → false
  `}
  expected={`
    lift-off
    false
  `}
/>
<p>
  In tail position are the body of a function, the branches of an <code>if</code>, the arms of a <code>match</code>,
  and the last line of a block there. Arguments, operands and the right side of a <code>let</code> are not. Calls that
  are not tail calls nest, at most 200 000 deep:
</p>
<Example
  code={`
    fn depth(n: int) -> int = if n == 0 then 0 else 1 + depth(n - 1)
    print(depth(100000))                   # → 100000
    print(depth(1000000))                  # stops with R0301: stack overflow
  `}
/>

<h2>Accumulators: @acc</h2>
<p>
  A tail-recursive function usually needs extra parameters that carry the result so far. <code>@acc(…)</code> declares
  them as <strong>accumulators</strong>: private values with a start value, which only the function's own calls set by
  keyword. Callers see a function without them.
</p>
<Example
  code={`
    @acc(sum = 0)
    fn sum_to(n: int) -> int =
      if n == 0 then sum else sum_to(n - 1, sum=sum + n)

    @acc(a = 0, b = 1)
    fn fib(n: int) -> int
      | 0 ~> a
      | n ~> fib(n - 1, a=b, b=a + b)

    print(sum_to(100000))                  # → 5000050000
    print(fib(10))                         # → 55
    print(map([1, 2, 3], sum_to))          # → [1, 3, 6]
  `}
  expected={`
    5000050000
    55
    [1, 3, 6]
  `}
/>
<ul>
  <li>The start value is evaluated on every call from outside, and may use the parameters.</li>
  <li>A tail own call keeps every accumulator it does not name. All arguments see the old values, so <code>a=b, b=a + b</code> means the same in either order.</li>
  <li>Calls from outside always start over; passing an accumulator from outside is an error.</li>
  <li>Nothing is returned for you: for several results return a tuple or a record.</li>
</ul>

<h2>Checked tail calls: @tail</h2>
<p><code>@tail</code> makes the compiler check that every call of the function to itself is a tail call (E0801). It changes nothing when the program runs.</p>
<Example
  code={`
    @tail
    @acc(r = 1)
    fn fact(n: int) -> int = if n <= 1 then r else fact(n - 1, r=r * n)

    print(fact(20))                        # → 2432902008176640000
  `}
  expected="2432902008176640000"
/>

<Callout kind="warning" title="Growing lists and text">
  <p>
    <code>out=out-&gt;append(x)</code> in a tail call takes constant time per element, as long as the accumulator has no
    type annotation. Text grown with <code>s=s + c</code> is copied every time: collect a list and join it with
    <code>\*</code> instead.
  </p>
</Callout>

<p>The clauses <code>| 0 ~&gt; a</code> in <code>fib</code> are explained in <DocLink to="language/control-flow#clauses" />.</p>
