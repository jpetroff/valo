<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The compiler pipeline',
    nav: 'Pipeline',
    order: 2,
    description: 'One program, from source text to a running virtual machine: §2 to §9.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, DocLink } from '$lib/docs/widgets'
</script>

<p>
  These chapters follow a program through valo in the order it travels: positions in the source, tokens, the syntax
  tree, bytecode, code generation, execution, errors and, last, the driver that ties the stages together. The
  <DocLink to="overview#01-pipeline">pipeline diagram</DocLink> in the overview shows how they connect.
</p>

<ChildPages />
