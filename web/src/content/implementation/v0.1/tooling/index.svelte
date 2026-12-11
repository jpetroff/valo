<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Editor tooling',
    nav: 'Tooling',
    order: 4,
    description: 'The VS Code extension, the language server, the formatter and the debugger.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages } from '$lib/docs/widgets'
</script>

<p>
  All tools reuse the compiler and the VM as libraries, so an editor reports exactly the errors that
  <code>valo check</code> does and the debugger steps through the same bytecode that <code>valo</code> runs.
</p>

<ChildPages />
