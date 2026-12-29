<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Values and types',
    order: 2,
    description: 'Numbers, booleans, none and unit; names; type annotations and when they are checked.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Everything in Valo is a value, and every value has a type. This chapter covers the simple ones;
  <DocLink to="./strings">strings</DocLink> and <DocLink to="./collections">collections</DocLink> have chapters of
  their own.
</p>

<h2>Names for values</h2>
<p><code>let</code> gives a value a name. You may add a type after a colon:</p>
<Example
  code={`
    let host = 'nas'
    let port: int = 22
    print('{host}:{port}')       # → nas:22
  `}
/>
<p>
  Values never change, and neither does what a name stands for. What you can do is use the name again for a new
  value. This is called <em>shadowing</em>, and it is handy when you prepare a value in steps:
</p>
<Example
  code={`
    let input = ' 42 '
    let input = input->trim()
    let input = int::parse(input)
    print(input)                 # → 42
  `}
/>
<p>
  Each <code>let</code> makes a new name that hides the old one. Code that already used the old one, such as a
  function defined before, still sees the old value.
</p>

<h2>Numbers</h2>
<p>
  There are two types of numbers: <code>int</code> for whole numbers and <code>float</code> for numbers with a
  fraction.
</p>
<Example
  code={`
    print(1_000_000)             # → 1000000
    print(0xff)                  # → 255
    print(7 + 3 * 2)             # → 13
    print(2 ** 10)               # → 1024
    print(2.5e3)                 # → 2500.0
  `}
/>
<p>
  Division comes in two kinds. <code>/</code> always gives a float. <code>//</code> rounds down to a whole number,
  and <code>%</code> is what remains:
</p>
<Example
  code={`
    print(7 / 2)                 # → 3.5
    print(7 // 2)                # → 3
    print(7 % 2)                 # → 1
    print(-7 // 2)               # → -4
  `}
/>
<p>
  <code>//</code> rounds <em>down</em>, not toward zero, as in Python. That makes <code>%</code> useful for things
  that go around in circles, since <code>-1 % 7</code> is <code>6</code>.
</p>
<p>
  An <code>int</code> has 64 bits. If a result does not fit, the program stops, instead of going on with a wrong
  number:
</p>
<Example
  code={`print(9_223_372_036_854_775_807 + 1)   # error[R0101]`}
/>

<h3>Converting numbers</h3>
<p>
  Ints and floats don't mix. <code>1 + 0.5</code> is an error, and so is comparing <code>1 == 1.0</code>. This may
  look fussy, but it means that a float never sneaks into a calculation with whole numbers. Convert with
  <code>float</code> and <code>int</code>:
</p>
<Example
  code={`
    let count = 3
    print(float(count) * 1.5)    # → 4.5
    print(int(4.9))              # → 4
    print(int(4.9 + 0.5))        # → 5
    print(int::parse('42'))      # → 42
    print(int::parse('4x2'))     # → none
  `}
/>
<p>
  <code>int(x)</code> cuts off the fraction; add 0.5 first to round a positive number. For text use
  <code>int::parse</code> and <code>float::parse</code>, which give <code>none</code> when the text is not a number.
</p>

<h2>True and false</h2>
<p>
  Comparisons give a <code>bool</code>, and <code>and</code>, <code>or</code> and <code>not</code> combine them.
  Comparisons can be chained as in mathematics:
</p>
<Example
  code={`
    let port = 8080
    print(1024 <= port < 65536)              # → true
    print(port == 80 or port == 8080)        # → true
    print(not (port > 9000))                 # → true
  `}
/>
<p>A condition must be a bool. An empty list or a zero is not "false", so say what you want to know:</p>
<Example
  code={`
    let hosts = []
    print(if len(hosts) == 0 then 'nobody' else 'somebody')   # → nobody
    print(if hosts then 'somebody' else 'nobody')             # error[R0203]
  `}
/>

<h2>No value: none</h2>
<p>
  <code>none</code> stands for a value that is not there. Functions that may find nothing return it.
  <code>or_else</code> puts something in its place:
</p>
<Example
  code={`
    let age = int::parse('unknown')
    print(age)                   # → none
    print(age == none)           # → true
    print(or_else(age, 0))       # → 0
  `}
/>
<p>
  You may also meet <code>()</code>, called <em>unit</em>. It is the result of a function that has nothing useful to
  return, such as <code>print</code>.
</p>

<h2>Type annotations</h2>
<p>
  You write types after <code>:</code>, and after <code>-&gt;</code> for the result of a function. Functions need
  them; for a <code>let</code> they are optional. This is the whole vocabulary:
</p>
<table>
  <thead><tr><th>Type</th><th>Meaning</th></tr></thead>
  <tbody>
    <tr><td><code>int</code>, <code>float</code>, <code>bool</code>, <code>str</code></td><td>a simple value</td></tr>
    <tr><td><code>list&lt;int&gt;</code>, <code>dict&lt;str, int&gt;</code></td><td>a list of ints; a dict with string keys and int values</td></tr>
    <tr><td><code>(str, int)</code></td><td>a tuple of a string and an int</td></tr>
    <tr><td><code>int | none</code></td><td>an int, or no value</td></tr>
    <tr><td><code>int | str</code></td><td>one or the other</td></tr>
    <tr><td><code>int ! err</code></td><td>the <em>result</em> of something that can fail; see <DocLink to="./errors">Handling errors</DocLink></td></tr>
    <tr><td><code>int -&gt; str</code></td><td>a function from int to string</td></tr>
    <tr><td><code>any</code></td><td>any value at all</td></tr>
  </tbody>
</table>
<p>
  Annotations are checked, always and strictly. Where the compiler knows the value already, it reports a mistake
  before the program starts. Otherwise the check happens when the value arrives:
</p>
<Example
  code={`
    fn mean(xs: list<float>) -> float = sum(xs) / len(xs)

    print(mean([1.0, 2.0]))      # → 1.5

    let data: any = [1.0, 'two']
    print(mean(data))            # error[R0204]
  `}
/>
<p>
  The message says that element 1 is the problem, not just that "something" was wrong. This is why annotations pay
  off even in small scripts: a wrong value is caught where it enters a function, not ten calls later.
</p>
<p>
  To ask for the type of a value yourself, use <code>int::is(x)</code>, <code>str::is(x)</code> and so on, or
  <DocLink to="./control-flow"><code>match</code></DocLink>.
</p>

<h2>Comparing values</h2>
<p>
  <code>==</code> compares the contents of values, however deeply nested. Both sides must have the same type, except
  that everything can be compared with <code>none</code>:
</p>
<Example
  code={`
    print([1, [2, 3]] == [1, [2, 3]])            # → true
    print({'a': 1, 'b': 2} == {'b': 2, 'a': 1})  # → true
    print('5' == 5)                              # error[R0201]
  `}
/>
<p>
  <code>&lt;</code>, <code>&gt;</code> and friends work for ints, floats and strings. Lists and tuples have no
  order.
</p>
