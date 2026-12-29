<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Working with JSON',
    nav: 'JSON',
    order: 3,
    description: 'Read JSON, turn it into records of your own, change it and write it back.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { DocLink, Example } from '$lib/docs/widgets'
</script>

<h2>Reading</h2>
<p>
  <code>json::parse</code> turns text into Valo values: objects become dicts, arrays become lists, and
  <code>null</code> becomes <code>none</code>.
</p>
<Example
  code={`
    import json

    let text = r'{"hosts": [{"name": "nas", "port": 22}, {"name": "pi", "port": null}]}'
    let data = json::parse(text)?

    print(data.hosts[0].name)            # → nas
    print([h.name for h in data.hosts if h.port == none])   # → ['pi']
    print(json::parse('[1, 2'))
  `}
/>
<p>
  Note the <code>r</code> before the string. In an ordinary string, <code>{"{"}</code> starts an interpolation. Text
  from a file needs no such care.
</p>

<h2>Writing</h2>
<p><code>json::encode</code> goes the other way. <code>indent=</code> makes it easier to read:</p>
<Example
  code={`
    import json

    let report = {'host': 'nas', 'used': 0.93, 'tags': ['big', 'old'], 'owner': none}
    print(json::encode(report))   # → {"host":"nas","used":0.93,"tags":["big","old"],"owner":null}
    print(json::encode({'a': [1, 2]}, indent=2))
  `}
/>

<h2>From JSON to records</h2>
<p>
  For a few values, dicts are fine. For more than that, turn the data into
  <DocLink to="language/records">records</DocLink> as soon as you have it. Then a missing field is reported once, in
  one place, and the rest of the program can rely on what it gets:
</p>
<Example
  code={`
    import json

    def host as
      name: str
      port: int
      fn json() -> any = {'name': self.name, 'port': self.port}

    fn to_host(v: any) -> host ! err
      let name = get_in(v, ['name'])
      let port = get_in(v, ['port'], default=22)
      if not str::is(name): err('a host needs a name: {json::encode(v)}')
      elif not int::is(port): err('{name}: the port is not a number')
      else: ok(host(name=name, port=port))

    let data = json::parse(r'[{"name": "nas"}, {"name": "pi", "port": 2222}, {"port": "x"}]')?
    let results = map(data, to_host)

    let hosts = [unwrap(r) for r in results if is_ok(r)]
    print(json::encode(hosts))           # → [{"name":"nas","port":22},{"name":"pi","port":2222}]
    each(results, r => if is_err(r) then print(r) else ())
  `}
/>
<p>
  The method <code>json</code> says how a record looks as JSON. Without it, <code>json::encode</code> refuses the
  record, because Valo doesn't want to guess.
</p>

<h2>Changing a document</h2>
<p>
  To change something inside a larger document, wrap it with <code>json(…)</code>. The result has methods that take
  a <em>path</em>, a list of keys and positions:
</p>
<Example
  code={`
    import json

    let doc = json(json::parse(r'{"name": "app", "server": {"port": 80, "debug": true}}')?)

    print(doc->at(['server', 'port']))   # → 80
    let doc = doc->set(['server', 'port'], 8080)?->remove(['server', 'debug'])
    print(doc)                           # → {"name":"app","server":{"port":8080}}
  `}
/>
<p>
  As always, <code>doc</code> itself does not change; <code>set</code> and <code>remove</code> return a new
  document. To update a file, write that back with <code>fs::write(path, doc-&gt;str(indent=2))?</code>.
</p>
