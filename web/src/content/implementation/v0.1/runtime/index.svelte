<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Concurrency and state loops',
    nav: 'Concurrency and loops',
    order: 3,
    description: 'Running several things at once: worker VMs, processes, and programs built around state loops.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages } from '$lib/docs/widgets'
</script>

<p>
  Two features reach beyond one VM running one program to its end: tasks and processes run work beside the main
  program, and state loops let a program wait for keys, clocks and tasks while it redraws frames.
</p>

<ChildPages />
