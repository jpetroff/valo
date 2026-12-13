<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Records, classes and methods',
    nav: 'Records and classes',
    order: 6,
    description: 'Your own types with def: records with fields, methods, classes around a value, and special methods.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Example } from '$lib/docs/widgets'
</script>

<h2>Records</h2>
<p>
  Indented fields below <code>def name as</code> make a <strong>record</strong>: a new type with a constructor of the
  same name. Fields are passed by name; those with a default may be left out.
</p>
<Example
  code={`
    def disk as
      host: str
      mount: str = '/'
      used: int

    let d = disk(host='nas', used=91)
    print(d)                            # → disk(host='nas', mount='/', used=91)
    print(d.used)                       # → 91
    print(disk(**d, used=95))           # → disk(host='nas', mount='/', used=95)
  `}
  expected={`
    disk(host='nas', mount='/', used=91)
    91
    disk(host='nas', mount='/', used=95)
  `}
/>
<p>
  Records are immutable. <code>**d</code> copies the fields of another record of the same type, and the fields after it
  replace some: that is how a record is "updated". Wrong or missing fields are found when the program is compiled.
</p>

<h2>Methods</h2>
<p><code>fn</code> lines in a <code>def</code> are methods, called with <code>-&gt;</code>. Inside, <code>self</code> is the value before the arrow.</p>
<Example
  code={`
    def task as
      name: str
      done: bool = false
      fn finish() -> task = task(**self, done=true)
      fn label(mark: str = 'x') -> str =
        if self.done then '[{mark}] {self.name}' else '[ ] {self.name}'

    let t = task(name='ship')
    print(t->label())                   # → [ ] ship
    print(t->finish()->label(mark='v')) # → [v] ship
  `}
  expected={`
    [ ] ship
    [v] ship
  `}
/>
<p><code>.</code> reads data, <code>-&gt;</code> calls methods. There is no inheritance and there are no static methods: put a plain <code>fn</code> next to the type.</p>

<h2>Classes</h2>
<p>With methods below it, <code>def name as T</code> makes a <strong>class</strong>: a new type that wraps a value of type <code>T</code>.</p>
<Example
  code={`
    def scores as dict<str, int>
      fn best() -> int = reduce(self->values(), 0, (a, b) => if a > b then a else b)

    let s = scores({'ann': 3, 'bob': 5})
    print(s)                            # → scores({'ann': 3, 'bob': 5})
    print(s->best())                    # → 5
    print(s.ann + s['bob'] + len(s))    # → 10
  `}
  expected={`
    scores({'ann': 3, 'bob': 5})
    5
    10
  `}
/>
<p>Indexes, <code>in</code> and the built-in functions reach the wrapped value. A class is still a distinct type: a <code>scores</code> is not a <code>dict&lt;str, int&gt;</code>.</p>

<h2>Special methods</h2>
<p>
  Some method names are also called by the language: <code>str</code> by <code>print</code>, <code>len</code> by
  <code>len</code>, <code>iter</code> by comprehensions and list functions, <code>[]</code> by indexing, operators such
  as <code>+</code> and <code>&lt;</code> by the operators.
</p>
<Example
  code={`
    def vec as
      xs: list<float>
      fn +(other: vec) -> vec = vec(xs=[self.xs[i] + other.xs[i] for i in range(len(self.xs))])
      fn *(k: float) -> vec = vec(xs=[x * k for x in self.xs])
      fn <(other: vec) -> bool = self->norm2() < other->norm2()
      fn norm2() -> float = reduce(self.xs, 0.0, (a, x) => a + x * x)
      fn iter() -> list<float> = self.xs
      fn str() -> str = '<{[str(x) for x in self.xs] \\* ' '}>'

    let v = vec(xs=[1.0, 2.0])
    print(v + v * 2.0)                  # → <3.0 6.0>
    print(v * 3.0 > v)                  # → true
    print(max([v, v * 3.0]))            # → <3.0 6.0>
    print(len(v))                       # → 2
  `}
  expected={`
    <3.0 6.0>
    true
    <3.0 6.0>
    2
  `}
/>
<Callout>
  <p>
    The operator calls the method of its <strong>left</strong> operand, so <code>2.0 * v</code> fails: write your type on
    the left. <code>==</code> always compares fields and cannot be defined.
  </p>
</Callout>

<h2>Generic types and patterns</h2>
<Example
  code={`
    def box<T> as
      value: T
      fn map<U>(f: T -> U) -> box<U> = box(value=f(self.value))

    def circle as
      r: float

    fn describe(x: any) -> str
      match x:
        c: circle ~> 'circle of radius {c.r}'
        b: box<int> ~> 'a box of {b.value}'
        _ ~> 'something else'

    let b: box<int> = box(value=20)
    print(b->map(x => x + 1).value)     # → 21
    print(describe(circle(r=1.5)))      # → circle of radius 1.5
    print(describe(b))                  # → a box of 20
  `}
  expected={`
    21
    circle of radius 1.5
    a box of 20
  `}
/>
