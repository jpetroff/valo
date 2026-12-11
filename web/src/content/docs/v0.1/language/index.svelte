<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Language tour',
    order: 2,
    description: 'valo one idea at a time: syntax, values, functions, control flow, errors, types and modules.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, Example } from '$lib/docs/widgets'
</script>

<p>
  Read the pages in order the first time; each builds on the ones before it. Every example is a complete program. A
  comment <code># → text</code> shows what that line prints.
</p>

<Example
  code={`
    fn grade(pct: int) -> str
      if pct > 90: 'crit'
      elif pct > 80: 'warn'
      else: 'ok'

    let usages = [40, 85, 97]
    each(usages, pct => print('{pct}% is {grade(pct)}'))
  `}
  expected={`
    40% is ok
    85% is warn
    97% is crit
  `}
/>

<ChildPages />
