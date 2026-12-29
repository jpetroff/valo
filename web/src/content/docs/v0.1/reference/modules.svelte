<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'The standard library',
    nav: 'Standard library',
    order: 4,
    description: 'The modules that come with Valo, and the functions in each.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<p>
  Import a module by its name, and use its functions with <code>::</code>. Functions marked with <strong>?</strong>
  can fail and return a <DocLink to="language/errors">result</DocLink>.
</p>
<p>
  The tables list what you will need most.
  <a href="https://github.com/jpetroff/valo/blob/main/docs/lang/09-standard-library.md" target="_blank" rel="noreferrer">The manual</a>
  has every signature.
</p>

<h2>io: input and messages</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>io::read_line()</code></td><td>a line of standard input, or <code>none</code> at the end</td></tr>
    <tr><td><code>io::eprint(x)</code></td><td>like <code>print</code>, but to standard error</td></tr>
  </tbody>
</table>

<h2 id="fs-files-and-folders">fs: files and folders</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>fs::read(path)</code> <strong>?</strong></td><td>the text of a file</td></tr>
    <tr><td><code>fs::lines(path)</code> <strong>?</strong></td><td>its lines</td></tr>
    <tr><td><code>fs::write(path, text)</code> <strong>?</strong>, <code>fs::append(path, text)</code> <strong>?</strong></td><td>write a file, or add to its end</td></tr>
    <tr><td><code>fs::list(dir, recursive=false)</code> <strong>?</strong></td><td>the names in a folder, sorted</td></tr>
    <tr><td><code>fs::exists(path)</code></td><td>a bool</td></tr>
    <tr><td><code>fs::stat(path)</code> <strong>?</strong></td><td>a record with <code>kind</code>, <code>size</code>, <code>modified</code>, <code>mode</code> and <code>readonly</code></td></tr>
    <tr><td><code>fs::mkdir(path)</code> <strong>?</strong></td><td>make a folder, and those above it</td></tr>
    <tr><td><code>fs::copy(a, b)</code> <strong>?</strong>, <code>fs::rename(a, b)</code> <strong>?</strong></td><td>copy or move</td></tr>
    <tr><td><code>fs::remove(path, recursive=false)</code> <strong>?</strong></td><td>delete</td></tr>
    <tr><td><code>fs::chmod(path, mode)</code> <strong>?</strong>, <code>fs::touch(path)</code> <strong>?</strong></td><td>change permissions, or the time</td></tr>
    <tr><td><code>fs::open(path, mode='r')</code> <strong>?</strong></td><td>a file to read or write in pieces: <code>f-&gt;read_line()</code>, <code>f-&gt;write(s)</code>, <code>f-&gt;close()</code></td></tr>
    <tr><td><code>fs::name(p)</code>, <code>fs::stem(p)</code>, <code>fs::ext(p)</code>, <code>fs::parent(p)</code></td><td>the parts of a path</td></tr>
    <tr><td><code>fs::join(parts)</code>, <code>fs::absolute(p)</code> <strong>?</strong>, <code>fs::temp_dir()</code></td><td>other paths</td></tr>
  </tbody>
</table>
<p>See <DocLink to="programs/files">Files, input and arguments</DocLink>.</p>

<h2>env: the surroundings</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>env::args()</code></td><td>the arguments of the program</td></tr>
    <tr><td><code>env::get(name)</code>, <code>env::vars()</code></td><td>one environment variable or <code>none</code>; all of them</td></tr>
    <tr><td><code>env::set(name, value)</code> <strong>?</strong></td><td>set one, for this program and those it starts</td></tr>
    <tr><td><code>env::exit(code=0)</code></td><td>end the program</td></tr>
    <tr><td><code>env::cwd()</code> <strong>?</strong>, <code>env::script()</code></td><td>the current folder; the path of the program</td></tr>
    <tr><td><code>env::platform()</code>, <code>env::pid()</code></td><td>such as <code>'linux'</code>; the number of the process</td></tr>
  </tbody>
</table>

<h2>proc: other programs</h2>
<p><code>$(…)</code> and <code>$&amp;(…)</code> need no import. The module is for options.</p>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>proc::run(argv, …)</code> <strong>?</strong></td><td>run a program; options <code>timeout</code>, <code>allow_fail</code>, <code>stdin</code>, <code>env</code>, <code>cwd</code></td></tr>
    <tr><td><code>proc::pipe(commands, …)</code> <strong>?</strong></td><td>several programs, each reading what the one before prints</td></tr>
    <tr><td><code>proc::start(argv)</code></td><td>start one in the background: <code>p-&gt;wait()</code>, <code>p-&gt;status()</code>, <code>p-&gt;kill()</code></td></tr>
  </tbody>
</table>
<p>See <DocLink to="programs/commands">Running commands</DocLink>.</p>

<h2>json</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>json::parse(text)</code> <strong>?</strong></td><td>text to dicts, lists and simple values</td></tr>
    <tr><td><code>json::encode(x, indent=0, sort_keys=false)</code></td><td>the other way</td></tr>
    <tr><td><code>json(x)</code></td><td>a document with the methods <code>at</code>, <code>set</code>, <code>remove</code>, <code>merge</code>, <code>prune</code>, <code>paths</code></td></tr>
    <tr><td><code>json::indent(text)</code> <strong>?</strong>, <code>json::minify(text)</code> <strong>?</strong></td><td>change the layout of JSON text only</td></tr>
  </tbody>
</table>
<p>See <DocLink to="programs/json">Working with JSON</DocLink>.</p>

<h2>time</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>time::now()</code></td><td>the seconds since 1970, as a float</td></tr>
    <tr><td><code>time::sleep(seconds)</code></td><td>wait; takes a float</td></tr>
    <tr><td><code>time::iso(t)</code></td><td>a time as text, in UTC</td></tr>
    <tr><td><code>time::parse_iso(text)</code> <strong>?</strong></td><td>the other way</td></tr>
    <tr><td><code>time::every(seconds)</code></td><td>a clock for <DocLink to="programs/interactive">interactive programs</DocLink></td></tr>
  </tbody>
</table>
<Example
  code={`
    import time

    let release = time::parse_iso('2026-12-10')?
    print(time::iso(release))            # → 2026-12-10T00:00:00Z
    print(time::iso(release + 30.0 * 86400.0)[:10])   # → 2027-01-09
  `}
/>

<h2>random</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>random::int(a, b)</code></td><td>a whole number from <code>a</code> to <code>b</code>, both included</td></tr>
    <tr><td><code>random::float()</code></td><td>from 0 up to, not including, 1</td></tr>
    <tr><td><code>random::choice(xs)</code>, <code>random::shuffle(xs)</code></td><td>one element; all of them in a random order</td></tr>
    <tr><td><code>random::seed(n)</code></td><td>the same "random" numbers in every run; good for tests</td></tr>
  </tbody>
</table>

<h2>task: parallel work</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>task::map(xs, f, limit=0)</code></td><td>like <code>map</code>, with all calls at the same time</td></tr>
    <tr><td><code>task::spawn(f)</code></td><td>start a function without parameters</td></tr>
    <tr><td><code>task::wait(t)</code>, <code>task::all(ts)</code></td><td>wait for one task, or for a list of them</td></tr>
    <tr><td><code>task::first(ts)</code>, <code>task::done(t)</code></td><td>the first result; whether a task has ended</td></tr>
  </tbody>
</table>
<p>See <DocLink to="programs/concurrency">Doing things in parallel</DocLink>.</p>

<h2>tty: the terminal</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>tty::keys()</code> <strong>?</strong></td><td>the keys, for <DocLink to="programs/interactive">interactive programs</DocLink></td></tr>
    <tr><td><code>tty::input()</code>, <code>tty::output()</code></td><td>whether input or output is a terminal</td></tr>
    <tr><td><code>tty::size()</code></td><td><code>(columns, rows)</code>, or <code>none</code></td></tr>
    <tr><td><code>tty::width(s)</code></td><td>how many columns a text takes</td></tr>
  </tbody>
</table>

<h2>http: a web server</h2>
<table>
  <thead><tr><th>Function</th><th>What it does</th></tr></thead>
  <tbody>
    <tr><td><code>http::serve(port, handler)</code> <strong>?</strong></td><td>answer every request with <code>handler(req)</code></td></tr>
    <tr><td><code>http::route(req, 'GET /users/:id')</code></td><td>the named parts of the path, or <code>none</code></td></tr>
    <tr><td><code>http::text(s)</code>, <code>http::html(s)</code>, <code>http::json(x)</code>, <code>http::file(path)</code></td><td>answers; most take <code>status=</code></td></tr>
    <tr><td><code>http::incoming(port)</code> <strong>?</strong></td><td>requests as a source for a loop; <code>http::reply(req, body)</code> <strong>?</strong> answers</td></tr>
  </tbody>
</table>
<p>See <DocLink to="programs/web-servers">Web servers</DocLink>.</p>

<h2>tree</h2>
<p>
  A <code>tree</code> has a <code>value</code> and a list <code>kids</code>. It can be searched, changed and folded,
  and <code>print</code> draws it:
</p>
<Example
  code={`
    import tree

    let t = tree::from_edges('app', [('app', 'web'), ('app', 'db'), ('web', 'css')])?
    print(t)
    print(t->height())                   # → 2
    print([v for v in t if len(v) == 3])   # → ['app', 'web', 'css']
  `}
/>

<h2>js and dom: the browser</h2>
<p>
  When Valo runs in a web page, <code>dom</code> changes the page and <code>js</code> calls JavaScript. The
  <a href="https://github.com/jpetroff/valo/blob/main/tooling/web/README.md" target="_blank" rel="noreferrer">guide</a>
  shows how to put Valo into a page of your own.
</p>
