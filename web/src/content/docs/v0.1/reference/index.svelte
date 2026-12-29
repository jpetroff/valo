<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Reference',
    order: 6,
    description: 'The valo command, the standard functions, methods and modules, for looking things up.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, DocLink } from '$lib/docs/widgets'
</script>

<p>
  These pages are for looking things up. If you are new to Valo, start with
  <DocLink to="taste">a taste of Valo</DocLink>.
</p>
<ChildPages />

<h2>The language manual</h2>
<p>
  These pages cover what you need most of the time. The
  <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer">language manual</a>
  in the repository has every rule, the formal grammar, and a
  <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/appendix-a-error-codes.md" target="_blank" rel="noreferrer">list of all error codes</a>
  with their causes. It always matches the newest code in the repository. How the compiler and the virtual machine
  work is explained in the <DocLink to="implementation:">implementation guide</DocLink>.
</p>
