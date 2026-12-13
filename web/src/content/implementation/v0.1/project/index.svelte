<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The project',
    nav: 'Project',
    order: 5,
    description: 'How valo is verified, and what was built when and what comes next.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages } from '$lib/docs/widgets'
</script>

<p>How the implementation is tested, and the milestones it went through.</p>

<ChildPages />
