<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Doing things in parallel',
    nav: 'Parallel work',
    order: 4,
    description: 'Tasks that run at the same time, and how to wait for them.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code } from '$lib/docs/widgets'
</script>

<p>
  If a script checks fifty servers one after another, it spends most of its time waiting. <em>Tasks</em> do several
  things at the same time.
</p>

<h2>Mapping in parallel</h2>
<p>
  <code>task::map</code> works like <code>map</code>, except that it runs the function for all elements at once.
  <code>limit</code> says how many may run at a time:
</p>
<Code lang="valo" title="ping.vl" code={`
  import task

  fn check(host: str) -> str
    match $(ping -c 1 {host}):
      ok(_) ~> '{host} is up'
      err(_) ~> '{host} is down'

  let hosts = ['nas.local', 'pi.local', 'example.com']
  task::map(hosts, check, limit=10) |> each(print)
`} />
<p>
  The answers come back in the order of the list, no matter which one was ready first. Most of the time, this is all
  you need.
</p>

<h2>Single tasks</h2>
<p>
  <code>task::spawn</code> starts one function in the background and returns a task. <code>task::wait</code> waits
  for it and gives you its result:
</p>
<Code lang="valo" code={`
  import task
  import time

  fn slow_square(n: int) -> int
    time::sleep(0.2)
    n * n

  let a = task::spawn(() => slow_square(3))
  let b = task::spawn(() => slow_square(4))
  print('both are running')            # → both are running
  print(task::wait(a) + task::wait(b))   # → 25
`} />
<p>
  <code>spawn</code> takes a function without parameters, so put your call into a lambda: <code>() =&gt; …</code>.
  Both tasks sleep at the same time, so this takes 0.2 seconds, not 0.4.
</p>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>task::all(ts)</code></td><td>waits for a list of tasks and gives the list of results</td></tr>
    <tr><td><code>task::first(ts)</code></td><td>gives the result of the one that ends first</td></tr>
    <tr><td><code>task::done(t)</code></td><td>tells whether a task has ended, without waiting</td></tr>
  </tbody>
</table>

<h2>Nothing is shared</h2>
<p>
  Each task works with its own copy of the values it needs, and gives back a copy of its result. Since values never
  change, you won't notice a difference, except that a whole class of problems can't occur: two tasks can never get
  into each other's way by changing the same thing.
</p>
<p>Tasks talk to each other only through their results.</p>

<h2>When a task fails</h2>
<p>
  An <code>err</code> is a result like any other, and <code>wait</code> returns it. If something <em>stops</em> a
  task, such as a wrong index, that error appears where you wait for the task.
</p>
<p>
  Valo doesn't let failures disappear. If a task ends with an <code>err</code> and nobody waited for it, the program
  reports it at its end. And it does wait for every task before it ends.
</p>
