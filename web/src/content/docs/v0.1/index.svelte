<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The Valo book',
    nav: 'Introduction',
    description:
      'Welcome! This book teaches you Valo, a small functional language for scripts, step by step and with examples you can run.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import IconRocket from '@tabler/icons-svelte-runes/icons/rocket'
  import IconCup from '@tabler/icons-svelte-runes/icons/cup'
  import IconBook from '@tabler/icons-svelte-runes/icons/book'
  import IconTerminal2 from '@tabler/icons-svelte-runes/icons/terminal-2'
  import IconArrowsExchange from '@tabler/icons-svelte-runes/icons/arrows-exchange'
  import IconListDetails from '@tabler/icons-svelte-runes/icons/list-details'
  import { Card, Cards, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Valo is a scripting language for the jobs you would otherwise give to a shell script or a page of Python: read
  some input, take it apart, decide something, print a report. It is small enough to learn in an afternoon, and
  strict enough that the script still makes sense a year later.
</p>
<p>
  Here is a taste. It reads lines about disks, turns each into a record, and prints a report. Press
  <strong>Run</strong>, then change something and run it again: every example in this book works this way, right in
  your browser.
</p>
<Example
  code={`
    def disk as
      host: str
      used: int
      fn level() -> str
        if self.used > 90: 'crit'
        elif self.used > 80: 'warn'
        else: 'ok'

    fn parse(line: str) -> disk ! err
      match line:
        '{host} {used: int}%' ~> ok(disk(host=host, used=used))
        _ ~> err('cannot read: {line}')

    fn report(line: str) -> ()
      match parse(line):
        ok(d) ~> print('{d.host:<4} {d.used:>3}% {d->level()}')
        err(why) ~> print(why)

    each(['nas 93%', 'pi 41%', 'mac 85%', 'oops'], report)
  `}
/>

<h2>What kind of language is it?</h2>
<ul>
  <li><strong>Blocks are indented</strong>, as in Python. There are no braces and no semicolons.</li>
  <li>
    <strong>Everything is an expression.</strong> An <code>if</code> has a value, and so does a function body: its
    last line.
  </li>
  <li>
    <strong>Values never change.</strong> You make new values from old ones, so nothing changes behind your back.
  </li>
  <li>
    <strong>There are no loop statements.</strong> You say what to do with a list, and recursion covers the rest.
  </li>
  <li>
    <strong>Errors are values.</strong> A function that can fail says so in its type, and you decide what happens.
  </li>
  <li>
    <strong>Types are written on functions and checked strictly.</strong> Many mistakes are found before the program
    starts.
  </li>
</ul>
<p>
  If some of these are new to you, don't worry. The book assumes that you have programmed before, in any language,
  and nothing more.
</p>

<h2>How this book is organized</h2>
<Cards cols={2}>
  <Card to="getting-started" icon={IconRocket} />
  <Card to="taste" icon={IconCup} />
  <Card to="language" icon={IconBook} />
  <Card to="programs" icon={IconTerminal2} />
  <Card to="coming-from" icon={IconArrowsExchange} />
  <Card to="reference" icon={IconListDetails} />
</Cards>
<p>
  <DocLink to="taste">A taste of Valo</DocLink> and <DocLink to="language">the language</DocLink> follow the same
  path. The first shows each idea once, in about half an hour; the second takes its time and explains the details.
  If you like to see the whole picture first, start with the taste. If you know Python or JavaScript well, the
  <DocLink to="coming-from">comparison pages</DocLink> may be the fastest way in.
</p>

<h2>About this version</h2>
<p>
  Valo 0.1 is the first release. It is good for processing text and files, working with JSON, running other
  programs, and for small tools with a terminal or web interface. The
  <a href="https://github.com/jpetroff/valo/blob/main/docs/impl/11-roadmap.md#112-planned-work" target="_blank" rel="noreferrer">roadmap</a>
  lists what is planned.
</p>
<p>
  This book is a guided introduction. When you need the exact rule for something, the
  <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/README.md" target="_blank" rel="noreferrer">language manual</a>
  in the repository has it, in a much drier form.
</p>
