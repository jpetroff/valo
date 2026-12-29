<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'A taste of Valo',
    order: 2,
    description: 'The whole language in half an hour: one short page per idea, with examples to play with.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, DocLink } from '$lib/docs/widgets'
</script>

<p>
  This part of the book is a whirlwind tour. Each page shows one part of the language with a few examples and very
  little theory, so that you know what is there and what it looks like. The chapters of
  <DocLink to="language">The language</DocLink> cover the same ground in the same order, with all the details, so
  don't stop when something is not clear yet.
</p>
<p>Read the pages in order, press <strong>Run</strong> often, and change the examples to see what happens.</p>
<ChildPages />
