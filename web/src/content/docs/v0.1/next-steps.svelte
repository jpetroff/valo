<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Where to go next',
    order: 7,
    description: 'The book ends here. Some suggestions for what to do now.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink } from '$lib/docs/widgets'
</script>

<p>You have reached the end of the book. Thank you for reading! Here are some ideas for what to do next.</p>

<h2>Write something small</h2>
<p>
  Nothing teaches a language like using it. Pick a task from your own life: rename a folder of photos, sum up a list
  of expenses, check whether your servers are up. If you would like a starting point, the
  <a href="https://github.com/jpetroff/valo/tree/main/examples" target="_blank" rel="noreferrer">examples</a> in the
  repository are complete programs of one or two pages:
</p>
<ul>
  <li>
    <a href="https://github.com/jpetroff/valo/blob/main/examples/downloads.vl" target="_blank" rel="noreferrer">downloads.vl</a>
    downloads several files at once, and
    <a href="https://github.com/jpetroff/valo/blob/main/examples/parallel_files.vl" target="_blank" rel="noreferrer">parallel_files.vl</a>
    counts words with a task per file;
  </li>
  <li>
    <a href="https://github.com/jpetroff/valo/blob/main/examples/stopwatch.vl" target="_blank" rel="noreferrer">stopwatch.vl</a>
    and
    <a href="https://github.com/jpetroff/valo/blob/main/examples/search.vl" target="_blank" rel="noreferrer">search.vl</a>
    react to keys;
  </li>
  <li>
    <a href="https://github.com/jpetroff/valo/blob/main/examples/chat.vl" target="_blank" rel="noreferrer">chat.vl</a>
    is a chat in the browser with a Valo server.
  </li>
</ul>

<h2>Look things up</h2>
<ul>
  <li>The <DocLink to="reference">reference</DocLink> lists the command, the standard functions and the modules.</li>
  <li>
    The
    <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer">language manual</a>
    states every rule, including the formal grammar and all error codes. It is short and dense, and works well as
    context for an AI assistant too.
  </li>
</ul>

<h2>Look inside</h2>
<p>
  How does the compiler turn indentation into blocks? How can a function call itself for ever? The
  <DocLink to="implementation:">implementation guide</DocLink> explains how Valo is built, step by step. Valo is
  free software, written in Rust, and
  <a href="https://github.com/jpetroff/valo" target="_blank" rel="noreferrer">contributions</a> are welcome. To use
  Valo inside a Rust program of your own, read the
  <a href="https://github.com/jpetroff/valo/blob/main/embed/README.md" target="_blank" rel="noreferrer">embedding guide</a>.
</p>
