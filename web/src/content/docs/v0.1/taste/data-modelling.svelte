<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Data modelling',
    order: 3,
    description: 'Your own types: records with fields and methods.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  A <em>record</em> groups values that belong together. <code>def</code> defines its type, with one line for each
  field:
</p>
<Example
  code={`
    def disk as
      host: str
      used: int
      mount: str = '/'

    let d = disk(host='nas', used=93)
    print(d)                   # → disk(host='nas', used=93, mount='/')
    print(d.host)              # → nas
  `}
/>
<p>You make a record by calling its type with the name of each field. Fields with a default can be left out.</p>
<p>Records don't change either. To "change" a field, make a copy with a different value for it:</p>
<Example
  code={`
    def disk as
      host: str
      used: int

    let d = disk(host='nas', used=93)
    let cleaned = disk(**d, used=40)
    print(cleaned)             # → disk(host='nas', used=40)
    print(d.used)              # → 93
  `}
/>

<h2>Methods</h2>
<p>
  Functions inside a <code>def</code> are <em>methods</em>. They find their record in <code>self</code>, and you
  call them with an arrow:
</p>
<Example
  code={`
    def disk as
      host: str
      used: int
      fn free() -> int = 100 - self.used
      fn str() -> str = '{self.host} ({self->free()}% free)'

    let d = disk(host='nas', used=93)
    print(d->free())           # → 7
    print(d)                   # → nas (7% free)
  `}
/>
<p>A method named <code>str</code> is special: <code>print</code> uses it to show the record.</p>

<h2>One of several things</h2>
<p>A type can also be a choice. <code>match</code> finds out which one it is:</p>
<Example
  code={`
    def circle as
      r: float
    def rect as
      w: float
      h: float
    def shape as circle | rect

    fn area(s: shape) -> float
      match s:
        c: circle ~> 3.14159 * c.r * c.r
        r: rect ~> r.w * r.h

    print(area(rect(w=2.0, h=4.5)))    # → 9.0
    print('{area(circle(r=1.0)):.2}')  # → 3.14
  `}
/>
<p>You'll learn more in <DocLink to="language/records">Domain modelling</DocLink>.</p>
