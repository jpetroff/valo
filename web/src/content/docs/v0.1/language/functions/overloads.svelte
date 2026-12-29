<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Overloads',
    order: 3,
    description: 'One name for several functions, chosen by the types of the arguments.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Sometimes the same idea needs different code for different types. With <code>overload</code> you give several
  functions the same name, and Valo picks the one that fits the arguments:
</p>
<Example
  code={`
    fn size(x: int) -> str = '{x} bytes'
    overload fn size(x: str) -> str = '{len(x)} characters'
    overload fn size(x: list<any>) -> str = '{len(x)} elements'

    print(size(512))                     # → 512 bytes
    print(size('hello'))                 # → 5 characters
    print(size([1, 2]))                  # → 2 elements
  `}
/>
<p>
  The first version is a plain <code>fn</code>, the others have <code>overload</code> in front. All of them stand at
  the top level of the same file and have parameters with the same names.
</p>

<h2>The most specific version wins</h2>
<p>
  If several versions fit, the one with the most specific type is chosen. The order in the file does not matter, so
  a version for <code>any</code> makes a good fallback:
</p>
<Example
  code={`
    fn show(x: any) -> str = 'something: {x}'
    overload fn show(x: none) -> str = 'nothing'
    overload fn show(x: int | float) -> str = 'a number: {x}'

    print(map([none, 1.5, 'hi'], show))  # → ['nothing', 'a number: 1.5', 'something: hi']
  `}
/>
<p>
  The choice looks at the outer type only: a <code>list&lt;int&gt;</code> and a <code>list&lt;str&gt;</code> are
  both lists. If it is unclear which of two versions should win, Valo tells you before the program runs.
</p>

<h2>Overload, match or method?</h2>
<ul>
  <li>
    For <strong>your own types</strong>, a <DocLink to="language/records#methods">method</DocLink> is usually the
    best place.
  </li>
  <li>
    To handle a few cases <strong>in one place</strong>, use
    <DocLink to="language/control-flow#match"><code>match</code></DocLink>.
  </li>
  <li>Use an overload when one name should work for several types, and each version deserves its own function.</li>
</ul>
