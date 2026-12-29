<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Web servers',
    order: 6,
    description: 'Answer HTTP requests, from a one-page status display to a small JSON API.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, DocLink } from '$lib/docs/widgets'
</script>

<p>
  The module <code>http</code> turns a function into a web server. That is enough for a status page, a small API or
  a tool with a browser as its interface.
</p>

<h2>A first server</h2>
<Code lang="valo" title="hello.vl" code={`
  import http

  fn handler(req: http::request) -> any
    http::text('hello, you asked for {req.path}')

  print('open http://localhost:8080')
  http::serve(8080, handler)?
`} />
<p>
  <code>http::serve</code> calls your function for every request, and sends what it returns. It runs until you stop
  the program with Ctrl+C. Only your own machine can reach the server; pass <code>host='0.0.0.0'</code> to open it
  for others.
</p>

<h2>Choosing what to answer</h2>
<p>
  The request has a <code>method</code>, a <code>path</code>, a dict <code>query</code> and the
  <code>headers</code>. <code>http::route</code> compares it with a pattern. A part that starts with a colon fits
  anything, and you get it by name:
</p>
<Code lang="valo" title="api.vl" code={`
  import http

  let hosts = {'nas': 93, 'pi': 41}

  fn handler(req: http::request) -> any ! err
    let one = http::route(req, 'GET /hosts/:name')
    if one != none:
      match hosts->get(one.name):
        none ~> ok(http::json({'error': 'no such host'}, status=404))
        used ~> ok({'name': one.name, 'used': used})
    elif req.method == 'GET' and req.path == '/hosts': ok(hosts)
    elif req.method == 'POST' and req.path == '/echo': req->data()
    else: ok(http::text('not found', status=404))

  http::serve(8080, handler)?
`} />
<Code lang="bash" code={`curl localhost:8080/hosts/nas`} />
<p>What you return decides the kind of answer:</p>
<table>
  <thead><tr><th>Return</th><th>The browser gets</th></tr></thead>
  <tbody>
    <tr><td>a dict, a list, a record with a <code>json</code> method</td><td>JSON</td></tr>
    <tr><td><code>http::json(x, status=404)</code></td><td>JSON with a status code</td></tr>
    <tr><td><code>http::text(s)</code>, <code>http::html(s)</code></td><td>plain text, or a page</td></tr>
    <tr><td><code>http::file(path)</code></td><td>the content of a file</td></tr>
    <tr><td>an <code>err</code></td><td>an error page with status 500</td></tr>
  </tbody>
</table>
<p>
  <code>req-&gt;data()</code> reads the body of the request, whether it is JSON or a form. A body can be malformed,
  so this gives a result.
</p>

<h2>Servers that remember</h2>
<p>
  <code>http::serve</code> treats every request on its own. If the server has to remember something, use a loop with
  <DocLink to="./interactive">state</DocLink>. Requests are a source, just like keys:
</p>
<Code lang="valo" title="visits.vl" code={`
  import http

  @state
  def site as
    visits: int = 0

  with http::incoming(8080)? as srv, site() as s:
    on srv.request:
      s->set(visits = s.current.visits + 1)
      http::reply(srv.current.request, 'you are visitor {s.current.visits + 1}')?
`} />
<p>
  This is also the way to use WebSockets, which keep a connection open in both directions. The
  <a href="https://github.com/jpetroff/valo/blob/main/examples/chat.vl" target="_blank" rel="noreferrer">chat example</a>
  in the repository shows a complete one.
</p>
<Callout kind="note" title="Asking other servers">
  <p>There is no HTTP client in Valo 0.1. Let <code>curl</code> do it: <code>{"$(curl -sS {url})?.stdout"}</code>.</p>
</Callout>
