<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Coming from another language',
    nav: 'Coming from …',
    order: 5,
    description: 'Valo next to Python and JavaScript, for people who know one of them well.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages } from '$lib/docs/widgets'
</script>

<p>
  If you know another language well, the fastest way to learn Valo is to see what is the same and what isn't. These
  pages put both side by side, in the order of the book's chapters.
</p>
<ChildPages />
