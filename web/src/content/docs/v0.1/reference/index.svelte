<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Reference',
    order: 3,
    description: 'The valo command, its flags and exit codes, and the functions every program has.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, DocLink } from '$lib/docs/widgets'
</script>

<ChildPages />

<h2>The language manual</h2>
<p>
  These pages cover what you need most. The <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer">language manual</a> in the repository describes every rule, the
  complete standard library (<code>fs</code>, <code>json</code>, <code>proc</code>, <code>http</code>, …) and the formal
  grammar; it always matches the newest code in the repository. The <DocLink to="implementation:">implementation</DocLink> pages explain
  how the compiler and the virtual machine are built.
</p>
