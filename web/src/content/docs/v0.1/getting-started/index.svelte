<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Getting started',
    order: 1,
    description: 'From nothing to a running valo script in a few minutes.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { ChildPages, Code, DocLink, Kbd, Step, Steps } from '$lib/docs/widgets'
</script>

<p>
  You do not need to install anything to try valo: the examples on these pages run in the browser. To write scripts
  on your own machine, follow these steps.
</p>

<Steps>
  <Step title="Install the valo command">
    <p>
      Download a prebuilt binary for Linux or macOS, or build it from source with Cargo. <DocLink to="./install"
        >Installing valo</DocLink
      > has the commands.
    </p>
  </Step>
  <Step title="Write a program">
    <p>A valo program is a text file ending in <code>.vl</code>:</p>
    <Code title="hello.vl" lang="valo" code={`print('hello, valo')`} />
  </Step>
  <Step title="Run it">
    <Code lang="bash" code="valo hello.vl" />
    <p>
      The file is compiled and run in one go; nothing is written to disk. <DocLink to="./first-program"
        >Your first program</DocLink
      > goes further.
    </p>
  </Step>
  <Step title="Set up your editor">
    <p>
      The VS Code extension highlights valo, shows errors as you type and runs the current file with <Kbd>Ctrl+F5</Kbd>.
      Other editors can use the language server <code>valo-lsp</code>.
    </p>
  </Step>
</Steps>

<h2>In this section</h2>
<ChildPages />
