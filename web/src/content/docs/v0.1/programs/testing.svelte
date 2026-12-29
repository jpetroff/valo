<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Testing and debugging',
    order: 7,
    description: 'Read error messages, test with assert, and follow a program step by step.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Example } from '$lib/docs/widgets'
</script>

<h2>Reading an error</h2>
<p>Run this program. It has a mistake that only shows when it runs:</p>
<Example
  code={`
    def disk as
      host: str
      used: int

    fn fullest(disks: list<disk>) -> disk = sort(disks, key=d => -d.used)[0]

    fn report(disks: list<disk>) -> str
      let d = fullest(disks)
      '{d.host} is at {d.used}%'

    print(report([disk(host='nas', used=93)]))   # → nas is at 93%
    print(report([]))                            # error[R0401]
  `}
/>
<p>The message has four parts:</p>
<ol>
  <li>
    <strong>What</strong> happened, with a code. The
    <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/appendix-a-error-codes.md" target="_blank" rel="noreferrer">list of codes</a>
    says more about each.
  </li>
  <li><strong>Where</strong> it happened: the file, the line, and the exact piece of code.</li>
  <li><strong>Details</strong>, such as the length of the list.</li>
  <li>
    <strong>How it got there</strong>: the calls that led to this place, the innermost first. Here,
    <code>report</code> called <code>fullest</code> with an empty list. So the thing to fix may well be in
    <code>report</code>.
  </li>
</ol>
<p>
  Codes that start with <code>E</code> come from the compiler, before anything runs. Codes with <code>R</code> come
  from the running program.
</p>

<h2>Tests with assert</h2>
<p>Valo has no test framework, and you will rarely miss one. A test is a program with some <code>assert</code>s:</p>
<Example
  files={{
    'slug.vl': String.raw`
      pub fn slug(title: str) -> str
        title->lower() \/ (re'[^a-z0-9]+', '-') \- re'^-|-$'
    `,
  }}
  code={`
    import ./slug as s

    assert s::slug('Hello, World!') == 'hello-world'
    assert s::slug('  2 + 2 = 4 ') == '2-2-4'
    print('all fine')                    # → all fine
  `}
/>
<p>
  If an <code>assert</code> fails, the program stops, shows both sides, and ends with exit code 1. So any build
  system can run it:
</p>
<Code lang="bash" code={`valo test_slug.vl`} />
<p>
  This works best for functions that only compute something. It is a good habit to keep reading and printing at the
  edges of a program, and to put the interesting part into functions that take values and return values.
</p>

<h3>Programs that wait</h3>
<p>
  Keys, timers and requests can be tested too. Write what should happen into a file, one event per line, with its
  time in milliseconds:
</p>
<Code code={`
  0 key up
  100 key up
  200 key q
`} />
<Code lang="bash" code={`valo --events keys.txt counter.vl`} />
<p>
  Valo plays the events, and doesn't actually wait. The clock is part of the game, so a test for an hour takes no
  time.
</p>

<h2>Looking inside a running program</h2>
<p>
  The quickest way is still <code>print</code>. In the middle of a pipe, use a small function that prints a value
  and hands it on:
</p>
<Example
  code={`
    fn show<T>(x: T) -> T
      print('  now: {x}')
      x

    [5, 3, 8, 1]
      |> filter(x => x > 2)
      |> show
      |> sort
      |> print
  `}
/>
<p>
  For more, use the debugger in VS Code. Click next to a line number to set a <em>breakpoint</em>, start the program
  with F5, and it stops there. You can look at all variables, go on line by line, and step into functions. When a
  program stops with an error, the debugger shows you the state at that moment.
</p>
