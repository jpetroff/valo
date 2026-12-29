<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Files, input and arguments',
    nav: 'Files and input',
    order: 1,
    description: 'Read and write files, take input and command line arguments, and end with an exit code.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>Reading and writing files</h2>
<p>
  The module <code>fs</code> works with files and folders. Nearly everything in it can fail, so its functions return
  <DocLink to="language/errors">results</DocLink>, and in a script you will often see a <code>?</code> after them:
</p>
<Example
  code={String.raw`
    import fs

    fs::write('notes.txt', 'buy milk\ncall Ann\n')?
    fs::append('notes.txt', 'sleep\n')?

    let lines = fs::lines('notes.txt')?
    print('{len(lines)} notes, the first is "{lines[0]}"')   # → 3 notes, the first is "buy milk"

    print(fs::read('nothing.txt'))       # → err('cannot read \'nothing.txt\': file not found')
  `}
/>
<p>In the browser, the files of an example exist only while it runs.</p>
<Callout kind="warning" title="Don't forget the question mark">
  <p>
    <code>fs::write(…)</code> alone, in the middle of a function, ignores a failure. With <code>?</code> the
    function passes the error on.
  </p>
</Callout>

<h2>Looking around</h2>
<p><code>fs::list</code> gives you the names in a folder. To pick some of them, filter the list:</p>
<Example
  code={`
    import fs

    fs::mkdir('photos')?
    each(['a.jpg', 'b.png', 'c.jpg'], name => fs::write('photos/{name}', 'xxx'))

    let jpgs = [n for n in fs::list('photos')? if n->ends_with('.jpg')]
    print(jpgs)                          # → ['a.jpg', 'c.jpg']
    print(fs::stat('photos/a.jpg')?.size)   # → 3
    print(fs::ext('photos/a.jpg'))       # → jpg
    print(fs::exists('photos/z.jpg'))    # → false
  `}
/>
<p>
  With <code>recursive=true</code>, <code>fs::list</code> also goes into the folders below. There are functions to
  copy, rename and remove as well; see
  <DocLink to="reference/modules#fs-files-and-folders">the standard library</DocLink>.
</p>

<h2>Standard input</h2>
<p>
  <code>io::read_line()</code> reads one line of input, and gives <code>none</code> when there is no more. A small
  recursive function reads them all:
</p>
<Example
  stdin={`
    3 apples
    5 pears
    2 plums
  `}
  code={`
    import io

    @acc(total = 0)
    fn count_fruit() -> int
      match io::read_line():
        none ~> total
        '{n: int} {_}' ~> count_fruit(total=total + n)
        line ~>
          io::eprint('skipping: {line}')
          count_fruit()

    print(count_fruit())                 # → 10
  `}
/>
<p>
  <code>io::eprint</code> writes to <em>standard error</em>, the place for messages that should not end up in the
  output.
</p>

<h2>Arguments and exit codes</h2>
<p>
  <code>env::args()</code> returns the words after the name of the program. Here is the skeleton of a small command
  line tool:
</p>
<Example
  code={`
    import env
    import io

    fn usage() -> ()
      io::eprint('usage: count.vl [--upper] WORD…')
      env::exit(2)

    let args = env::args()
    let args = if args == [] then ['--upper', 'nas', 'pi'] else args   # only for this page

    let upper = '--upper' in args
    let words = [a for a in args if not a->starts_with('--')]

    if words == []: usage()
    else: each(words, w => print('{if upper then w->upper() else w}: {len(w)}'))
  `}
/>
<Code lang="bash" code={`valo count.vl --upper nas pi`} />
<p>
  <code>env::exit(2)</code> ends the program with that exit code. Without it, the code is 0 if the program ran to
  its end, and 1 if an error stopped it. So other programs can tell whether yours worked.
</p>
<p>
  Environment variables come from <code>env::get('HOME')</code>, which gives <code>none</code> if there is no such
  variable.
</p>
