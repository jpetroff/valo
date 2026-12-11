<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Overloads',
    order: 2,
    description: 'One name, several versions for different types, chosen when the call runs.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  <code>overload fn</code> gives a function another version for other types. Which one runs is decided by the values
  of the arguments when the call runs:
</p>
<Example
  code={`
    fn add(a: int, b: int) -> int = a + b
    overload fn add(a: float, b: float) -> float = a + b
    overload fn add(a: any, b: any) -> str = '{a}{b}'

    print(add(1, 2))                       # → 3
    print(add(1.5, 2.0))                   # → 3.5
    print(add('x', 2))                     # → x2
    print(map([1, 2], add(10, _)))         # → [11, 12]
  `}
  expected={`
    3
    3.5
    x2
    [11, 12]
  `}
/>

<h2>Rules</h2>
<ul>
  <li>The first version is a plain <code>fn</code>, above the others, at the top level of one file. <code>pub</code> on it exports them all.</li>
  <li>All versions have the same parameter names, in the same order, with defaults in the same places.</li>
  <li>
    The <strong>most specific</strong> version wins, whatever the order: <code>int</code> before
    <code>int | none</code>, before <code>any</code>. Versions that overlap without one being more specific are a compile
    error, so a call is never ambiguous.
  </li>
  <li>Only the outer type counts: <code>list&lt;int&gt;</code> stands for every list.</li>
  <li>If no version fits, the program stops with R0209 and lists the arguments.</li>
</ul>
<p>Record and class types tell versions apart too; see <DocLink to="../records" />.</p>
