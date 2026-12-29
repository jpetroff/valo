<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The language',
    order: 3,
    description: 'The chapters of the book: every part of Valo, explained step by step.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages } from '$lib/docs/widgets'
</script>

<p>
  These chapters explain the language in detail. Each one builds on those before it, so read them in order the first
  time. Later, the contents on the left and the headings on the right help you find your way back.
</p>
<p>
  Every example is a complete program. A comment <code># → …</code> shows what is printed, and
  <code># error[…]</code> marks an example that fails on purpose; run those too, because the messages are worth
  seeing.
</p>
<ChildPages />
