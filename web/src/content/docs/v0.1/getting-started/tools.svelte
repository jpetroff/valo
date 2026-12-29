<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Tools and editors',
    nav: 'Tools',
    order: 3,
    description: 'Check, format and debug programs, from the command line and in your editor.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>One command does most of the work, and the editor tools use the same compiler, so they always agree with it.</p>

<h2>On the command line</h2>
<Code lang="bash" code={`
  valo report.vl              # run a program
  valo check report.vl        # look for errors, run nothing
  valo fmt report.vl          # tidy up indentation and blank lines
`} />
<p>
  <code>valo check</code> prints nothing when all is well. <code>valo fmt</code> only moves lines to the right
  indentation: it never changes how you broke your lines. <DocLink to="reference/cli">The valo command</DocLink>
  lists every flag.
</p>
<Callout kind="tip" title="Valo as a calculator">
  <p>
    With <code>--echo</code>, Valo prints the value of every line, not only of those with <code>print</code>. It is
    handy for trying something out: <code>valo --echo scratch.vl</code>.
  </p>
</Callout>

<h2>In your editor</h2>
<p>
  The <strong>VS Code extension</strong> highlights your code, shows errors while you type, and explains a name when
  you point at it. It also jumps to definitions, formats, runs the current file, and has a debugger with breakpoints
  and stepping.
</p>
<p>
  Other editors get the same help from the <strong>language server</strong> <code>valo-lsp</code>: Neovim, Helix,
  Zed and anything else that speaks the Language Server Protocol. A <strong>Prettier plugin</strong> formats
  <code>.vl</code> files along with the rest of a project.
</p>
<p>
  The
  <a href="https://github.com/jpetroff/valo/blob/main/tooling/README.md" target="_blank" rel="noreferrer">tooling guide</a>
  in the repository explains how to install each of them.
</p>

<h2>Comments that become documentation</h2>
<p>
  <code>#</code> starts a comment. Two of them, right above a definition, make its documentation. Editors show it
  when you point at the name:
</p>
<Example
  code={`
    ## The number of seconds in \`n\` minutes.
    fn seconds(n: int) -> int = n * 60

    print(seconds(2))   # → 120
  `}
/>
<p>Now you are ready for <DocLink to="taste">a taste of Valo</DocLink>.</p>
