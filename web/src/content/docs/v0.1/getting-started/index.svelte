<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Getting started',
    order: 1,
    description: 'Install Valo, write and run a first program, and set up your editor.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, Code, DocLink, Step, Steps } from '$lib/docs/widgets'
</script>

<p>
  You don't have to install anything to follow this book: the examples run in the browser, and the
  <em>Playground</em> in the header of this site runs programs of your own. But scripts want to live next to your
  files, so sooner or later you will want <code>valo</code> on your machine. It takes three steps.
</p>
<Steps>
  <Step title="Install the valo command">
    <p>Download one file, or build it from source. See <DocLink to="./install" />.</p>
  </Step>
  <Step title="Write a program">
    <p>A program is a text file whose name ends in <code>.vl</code>:</p>
    <Code title="hello.vl" lang="valo" code={`print('hello, valo')`} />
  </Step>
  <Step title="Run it">
    <Code lang="bash" code="valo hello.vl" />
    <p>There is no separate build step: the file is compiled and run in one go.</p>
  </Step>
</Steps>
<p>The pages of this section go through these steps in more detail.</p>
<ChildPages />
