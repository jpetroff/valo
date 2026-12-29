<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Writing programs',
    order: 4,
    description: 'Files, commands, JSON, parallel work, interactive tools and web servers: what scripts are made of.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages } from '$lib/docs/widgets'
</script>

<p>
  You know the language; now put it to work. Each page of this part takes one kind of task and shows how to do it in
  Valo. They don't depend on each other, so start with what you need.
</p>
<p>
  Some of these programs start other programs, wait for keys or open a network port, which a browser doesn't allow.
  You can recognize them by the missing <strong>Run</strong> button. Copy them into a file and run them with
  <code>valo</code>.
</p>
<ChildPages />
