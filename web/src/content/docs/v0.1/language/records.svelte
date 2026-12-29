<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Domain modelling',
    nav: 'Records and classes',
    order: 5,
    description: 'Your own types: records, methods, choices between types, and types with special behaviour.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Example } from '$lib/docs/widgets'
</script>

<p>
  A script gets easier to read when its data has names. Compare <code>d[2] &gt; 90</code> with
  <code>d.used &gt; 90</code>. In this chapter you will make your own types with <code>def</code>.
</p>

<h2>Records</h2>
<p>A <em>record</em> has named fields. Each has a type, and may have a default:</p>
<Example
  code={`
    def disk as
      host: str
      used: int
      mount: str = '/'

    let d = disk(host='nas', used=93)
    print(d)                             # → disk(host='nas', used=93, mount='/')
    print('{d.host}{d.mount}')           # → nas/
  `}
/>
<p>
  Calling the type makes a record. You always name the fields, so nobody has to remember their order, and you can
  add a field with a default later without breaking old code.
</p>
<p>Valo checks names and types for you:</p>
<Example
  code={`
    def disk as
      host: str
      used: int

    print(disk(host='nas', usde=93))     # error[E0704]
  `}
/>

<h3>Copies with changes</h3>
<p>
  Records don't change. When a field should have another value, make a new record from the old one with
  <code>**</code>:
</p>
<Example
  code={`
    def disk as
      host: str
      used: int

    let before = disk(host='nas', used=93)
    let after = disk(**before, used=41)
    print(after)                         # → disk(host='nas', used=41)
    print(before.used - after.used)      # → 52
  `}
/>
<p>
  This is less work for the computer than it sounds, and it saves you from a whole family of bugs: nobody can change
  a record while you are looking at it.
</p>

<h2>Methods</h2>
<p>
  A function that belongs to a type is a <em>method</em>. Write it inside the <code>def</code>, below the fields.
  The value it was called on is <code>self</code>:
</p>
<Example
  code={`
    def disk as
      host: str
      used: int
      fn free() -> int = 100 - self.used
      fn grown(by: int) -> disk = disk(**self, used=min([100, self.used + by]))
      fn is_full(limit: int = 90) -> bool = self.used > limit

    let d = disk(host='nas', used=88)
    print(d->free())                     # → 12
    print(d->grown(5)->is_full())        # → true
    print(d->is_full(limit=80))          # → true
  `}
/>
<p>Fields use a dot and methods an arrow, so you can always tell which is which.</p>

<h2>Choosing between types</h2>
<p>
  Often a thing is <em>one of several kinds</em>, each with its own data. Define a record for each kind, and a type
  that is one or the other:
</p>
<Example
  code={`
    def card as
      number: str
    def cash as
      given: float
    def payment as card | cash

    fn receipt(p: payment, price: float) -> str
      match p:
        c: card ~> 'card ending in {c.number[len(c.number) - 4:]}'
        c: cash ~> 'cash, change {c.given - price:.2}'

    print(receipt(card(number='1234 5678 9876'), 8.5))   # → card ending in 9876
    print(receipt(cash(given=10.0), 8.5))                # → cash, change 1.50
  `}
/>
<p>
  <code>def payment as card | cash</code> is an <em>alias</em>: another name for a type. Such types may refer to
  themselves, which is how you describe trees:
</p>
<Example
  code={`
    def num as
      value: float
    def add as
      left: expr
      right: expr
    def expr as num | add

    fn eval(e: expr) -> float
      match e:
        n: num ~> n.value
        a: add ~> eval(a.left) + eval(a.right)

    let e = add(left=num(value=1.0), right=add(left=num(value=2.0), right=num(value=0.5)))
    print(eval(e))                       # → 3.5
  `}
/>

<h2>Special methods</h2>
<p>
  Some method names have a meaning for the language. If your type has a method <code>str</code>, then
  <code>print</code> uses it; if it has <code>&lt;</code>, then <code>sort</code> knows how to order your values:
</p>
<Example
  code={`
    def version as
      major: int
      minor: int
      fn str() -> str = 'v{self.major}.{self.minor}'
      fn <(other: version) -> bool
        if self.major == other.major: self.minor < other.minor
        else: self.major < other.major

    let versions = [version(major=1, minor=10), version(major=1, minor=9), version(major=0, minor=30)]
    print(sort(versions))                # → [v0.30, v1.9, v1.10]
    print(max(versions))                 # → v1.10
  `}
/>
<p>Operators work the same way. The method of the <em>left</em> value is called:</p>
<Example
  code={`
    def vec as
      x: int
      y: int
      fn +(other: vec) -> vec = vec(x=self.x + other.x, y=self.y + other.y)
      fn *(k: int) -> vec = vec(x=self.x * k, y=self.y * k)

    print(vec(x=1, y=2) + vec(x=10, y=0) * 2)   # → vec(x=21, y=2)
  `}
/>
<p>These are the special methods:</p>
<table>
  <thead><tr><th>Method</th><th>Used by</th></tr></thead>
  <tbody>
    <tr><td><code>str</code></td><td><code>print</code>, <code>str(x)</code>, <code>{"'{x}'"}</code></td></tr>
    <tr><td><code>len</code></td><td><code>len(x)</code></td></tr>
    <tr><td><code>iter</code></td><td><code>map</code>, <code>filter</code>, <code>sort</code>, comprehensions and other list functions</td></tr>
    <tr><td><code>contains</code></td><td><code>x in v</code></td></tr>
    <tr><td><code>[]</code>, <code>slice</code>, <code>get</code></td><td><code>v[k]</code>, <code>v[a:b]</code>, <code>get(v, k)</code></td></tr>
    <tr><td><code>int</code>, <code>float</code>, <code>head</code>, <code>last</code></td><td>the functions with these names</td></tr>
    <tr><td><code>json</code></td><td><code>json::encode(v)</code></td></tr>
    <tr><td><code>&lt;</code>, <code>&lt;=</code></td><td>comparisons, <code>sort</code>, <code>min</code>, <code>max</code></td></tr>
    <tr><td><code>+</code> <code>-</code> <code>*</code> <code>/</code> <code>//</code> <code>%</code> <code>**</code></td><td>the operators</td></tr>
  </tbody>
</table>
<p><code>==</code> needs no method: two records are equal if all their fields are.</p>

<h2>Classes: a type around a value</h2>
<p>
  Sometimes you want a new type for something that is just a list or a dict inside. A <em>class</em> wraps one value
  and gives it methods. In its methods, <code>self</code> works like the wrapped value:
</p>
<Example
  code={`
    def scores as dict<str, int>
      fn winner() -> str | none = max(self->keys(), key=name => self[name])
      fn add(name: str, points: int) -> scores
        scores(self->set(name, or_else(self->get(name), 0) + points))

    let s = scores({'ann': 3, 'bob': 5})
    let s = s->add('ann', 4)
    print(s)                             # → scores({'ann': 7, 'bob': 5})
    print(s->winner())                   # → ann
    print(len(s))                        # → 2
  `}
/>
<p>
  The functions and methods of the wrapped value still work, as <code>len(s)</code> shows. They return plain values,
  so wrap the result again when you want to keep the type, as <code>add</code> does.
</p>

<h2>Types with parameters</h2>
<p>
  A type can leave open what it contains. <code>box&lt;T&gt;</code> below is a box of <em>something</em>, and
  <code>T</code> stands for the type of the something:
</p>
<Example
  code={`
    def box<T> as
      value: T
      fn map<U>(f: T -> U) -> box<U> = box(value=f(self.value))

    let b: box<int> = box(value=20)
    print(b->map(n => 'n = {n}'))        # → box(value='n = 20')
  `}
/>

<h2>What about inheritance?</h2>
<p>
  There is none. If two types share data, put the common part into a record and make it a field of both. If they
  share behaviour, write a function that accepts either: <code>fn cost(x: card | cash) -&gt; float</code>.
</p>
