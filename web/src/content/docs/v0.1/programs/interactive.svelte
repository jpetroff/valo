<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Interactive programs',
    nav: 'Interactive programs',
    order: 5,
    description: 'Programs that react to keys and time: state, loops with “with”, and what happens in a frame.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Most scripts run from top to bottom and end. Some have to <em>wait</em>: for a key, for the next second, for a
  request. Such a program needs two things we have avoided so far: something that changes over time, and a loop.
  Valo has a construct that brings both together.
</p>

<h2>State</h2>
<p>
  A value never changes, but we can keep track of <em>which</em> value is the current one. That is what
  <code>@state</code> makes of a record:
</p>
<Example
  code={`
    @state
    def counter as
      n: int = 0

    with counter() as c while c.current.n < 3:
      print('n is {c.current.n}')
      c->set(n = c.current.n + 1)
  `}
/>
<p>
  <code>with … as c</code> starts a loop and calls its state <code>c</code>. The loop goes around while the
  condition after <code>while</code> holds. Each round is called a <em>frame</em>:
</p>
<ol>
  <li>The body runs. <code>c.current</code> is the current value, and it stays the same during the whole frame.</li>
  <li><code>c-&gt;set(…)</code> asks for a new value. It does not change anything yet.</li>
  <li>When the body is done, the changes are applied, and the next frame sees them.</li>
</ol>
<p>
  This order has a nice consequence: within a frame, everything fits together. You never see a state that is half
  updated.
</p>

<h2>Reacting to changes</h2>
<p>
  Usually you don't want to do everything in each frame. An <code>on</code> block runs only if something has changed
  since the last one:
</p>
<Example
  code={`
    @state
    def game as
      score: int = 0
      lives: int = 3

    with game() as g while g.current.lives > 1:
      on g.score:
        print('score: {g.current.score}')
      on g.lives:
        print('lives: {g.current.lives}')
      on g.score if g.current.score < 20:
        g->set(score = g.current.score + 10)
      on g.score if g.current.score == 20:
        g->set(lives = g.current.lives - 2)
  `}
/>
<p>
  In the first frame, everything counts as changed. So each <code>on</code> block runs at least once, which is a
  good moment to draw the first picture. When nothing changes any more and there is nothing to wait for, the loop
  ends by itself.
</p>

<h2>Keys</h2>
<p>
  <code>tty::keys()</code> is a state that changes when somebody presses a key. Put it into the same
  <code>with</code>, and react to it:
</p>
<Code lang="valo" title="counter.vl" code={`
  import tty

  @state
  def counter as
    n: int = 0

  with tty::keys()? as keys, counter() as c while keys.current.key != 'q':
    on keys.key if keys.current.key == 'up':
      c->set(n = c.current.n + 1)
    on keys.key if keys.current.key == 'down':
      c->set(n = c.current.n - 1)
    on c.n:
      print('{c.current.n}   (up, down, q to quit)')
`} />
<p>
  Letters are called by their name, as in <code>'a'</code>; other keys have names such as <code>'enter'</code>,
  <code>'esc'</code>, <code>'space'</code>, <code>'left'</code> or <code>'ctrl-c'</code>.
</p>

<h2>Time</h2>
<p>
  <code>time::every(1.0)</code> is a state that changes once a second. This is a kitchen timer that you can stop
  with any key:
</p>
<Code lang="valo" title="timer.vl" code={`
  import time
  import tty

  @state
  def timer as
    left: int = 10

  with tty::keys()? as keys, time::every(1.0) as clock, timer() as t while t.current.left > 0 and keys.current.count == 0:
    on clock.count if clock.current.count > 0:
      t->set(left = t.current.left - 1)
    on t.left:
      print('{t.current.left} seconds left')

  print('done')
`} />
<p>
  <code>defer(after=…)</code> does a single thing later. With a <code>key</code>, a new request replaces the one
  before it, which is how you wait until somebody has stopped typing:
</p>
<Code code={`defer(after=0.3, key='search') s->set(query = text)`} />

<h2>Slow work</h2>
<p>
  While the body runs, the program can't react to keys. So give slow work to a
  <DocLink to="./concurrency">task</DocLink>, and let the loop tell you when it is done:
</p>
<Code code={`defer(when=task::spawn(() => find_files(query)), key='search') hits => s->set(hits = hits)`} />
<p>
  When the task has ended, the function gets its result. If a newer search with the same <code>key</code> has been
  started in the meantime, the old result is thrown away.
</p>

<h2>Menus without a loop</h2>
<p>
  For a simple question you don't need any of this. The library <code>prompt</code> shows a menu and returns the
  choice:
</p>
<Code lang="valo" code={`
  import prompt

  let host = prompt::select('Which host?', ['nas', 'pi', 'mac'])?
  print(or_else(host, 'nothing chosen'))
`} />
<Callout kind="tip" title="Bigger examples">
  <p>
    The repository has complete programs to learn from:
    <a href="https://github.com/jpetroff/valo/blob/main/examples/stopwatch.vl" target="_blank" rel="noreferrer">a stopwatch</a>
    and
    <a href="https://github.com/jpetroff/valo/blob/main/examples/search.vl" target="_blank" rel="noreferrer">a search box</a>
    that looks up words while you type. The
    <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/11-states-and-loops.md" target="_blank" rel="noreferrer">manual</a>
    has all the rules.
  </p>
</Callout>
