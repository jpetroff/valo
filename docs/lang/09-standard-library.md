# 9. Standard functions and libraries

Everything that exists: what is not here does not exist. One signature per line, so grep works: `grep -n 'chunk\|->pick' docs/lang/09-standard-library.md`.
Parameters with a default are passed **by name** (`sort(xs, key=f)`), the others by position. Functions take the collection first; `map`, `filter`, … are functions, not methods.

Sections: 9.1 prelude · 9.2 `int::parse` … · 9.3 str methods · 9.4 list, dict methods · 9.5 json · 9.6 tree · 9.7 io, fs · 9.8 env, tty · 9.9 task, time, random, proc · 9.10 http · 9.11 js, dom · 9.12 which function · 9.13 term, layout, prompt · 9.14 parts of a build.

## 9.1 The prelude

No import needed. `xs` is a list; also a tuple, a str (characters), or a type with `fn iter()`. Not a dict: use `d->items()`.

```text
print(x: any, end: str = '\n') -> ()           one value; several: '{a} {b}'
str(x: any) -> str                             the text print shows
int(x: int | float) -> int                     truncates toward 0; for text int::parse
float(x: int | float) -> float
len(x) -> int                                  list tuple dict str
get(xs, i) -> T | none                         xs[i] or none; list tuple dict
range(a, b = 0, step: int = 1) -> list<int>    range(3) = [0,1,2]; range(2, 5) = [2,3,4]; range(10, 0, step=-3)
dict(pairs: list<(K, V)>) -> dict<K, V>        a later equal key wins
head(xs) -> T | none    last(xs) -> T | none
map(xs, f: T -> U) -> list<U>
filter(xs, p: T -> bool) -> list<T>
reduce(xs, init: A, f: (A, T) -> A) -> A
flat_map(xs, f: T -> list<U>) -> list<U>
each(xs, f: T -> any) -> ()                    for effects; drops results, also an err
sort(xs, key = none) -> list<T>                ascending, stable; key: T -> int, float or str
min(xs, key = none) -> T | none    max(xs, key = none) -> T | none
sum(xs, key = none)                            all ints or all floats; 0 for []
zip(a, b) -> list<(A, B)>                      as long as the shorter
enumerate(xs) -> list<(int, T)>
find(xs, p) -> T | none    find_index(xs, p) -> int | none
any(xs, p) -> bool    all(xs, p) -> bool       p is required
count(xs, p) -> int
uniq(xs, key = none) -> list<T>                keeps the first
group_by(xs, key: T -> K) -> dict<K, list<T>>
count_by(xs, key: T -> K) -> dict<K, int>
index_by(xs, key: T -> K) -> dict<K, T>        the last wins
partition(xs, p) -> (list<T>, list<T>)         (true, false)
chunk(xs, n: int) -> list<list<T>>
take(xs, n)    drop(xs, n)    take_while(xs, p)    drop_while(xs, p)
flatten(xs) -> list<any>                       one level
compact(xs) -> list<T>                         without none
get_in(x, path: list, default: any = none) -> any        path: dict keys, indexes, record fields
set_in(x, path, value) -> any                  makes missing dicts; a list index must exist
update_in(x, path, f) -> any                   f(none) if there is none
ok(v) -> T ! err    err(e) -> any ! err
is_ok(r) -> bool    is_err(r) -> bool
or_else(x, default) -> any                     default for none and err; the value of an ok; else x
unwrap(x) -> any                               R0403 for err, R0402 for none
context(r: T ! err, msg: str) -> T ! err
```

```valo
let sales = [
  {'who': 'ann', 'region': 'north', 'n': 120},
  {'who': 'bob', 'region': 'south', 'n': 80},
  {'who': 'ann', 'region': 'south', 'n': 45},
]
print(sum(sales, key=s => s.n))                # → 245
print(count_by(sales, s => s.region))          # → {'north': 1, 'south': 2}
print(group_by(sales, s => s.who)->map_values(xs => sum(xs, key=s => s.n)))   # → {'ann': 165, 'bob': 80}
print(sort(sales, key=s => -s.n)[:2] |> map(s => s.who))   # → ['ann', 'bob']
print(partition([1, 2, 3], x => x > 1))        # → ([2, 3], [1])
print(chunk(range(5), 2))                      # → [[0, 1], [2, 3], [4]]
print(zip(['a', 'b'], [1, 2]) |> dict)         # → {'a': 1, 'b': 2}
print(max(['fig', 'banana'], key=len))         # → banana
let cfg = {'server': {'ports': [22, 80]}}
print(get_in(cfg, ['server', 'ports', 1]))     # → 80
print(update_in(cfg, ['server', 'ports'], p => p->append(443)))   # → {'server': {'ports': [22, 80, 443]}}
print(set_in(cfg, ['db', 'name'], 'app').db)   # → {'name': 'app'}
```

## 9.2 Paths of the built-in types

```text
int::parse(s: str) -> int | none               spaces around are fine
float::parse(s: str) -> float | none           also of '3', 'inf', 'nan'
str::format(x: any, spec: str) -> str          as '{x:spec}'
regex::new(source: str) -> regex ! err
int::is(x) float::is(x) bool::is(x) str::is(x) regex::is(x) list::is(x) tuple::is(x) dict::is(x) -> bool
```

## 9.3 Methods of str

```text
s->len() -> int
s->trim() -> str                               no trim_start, trim_end: s \- re'^\s+'
s->lines() -> list<str>    s->words() -> list<str>
s->upper() -> str    s->lower() -> str
s->starts_with(x: str) -> bool    s->ends_with(x: str) -> bool
s->contains(x: str) -> bool                    x in s
s->slice(a: int | none, b: int | none) -> str  s[a:b]
s->split(sep: str | regex | int) -> list<str>  s \ sep
s->matches(p: str | regex) -> bool             s \? p
s->find_all(p: str | regex) -> list<str>       s \?? p; whole matches
s->captures(r: regex) -> list<str | none> | none    first match: [whole, group 1, …]
s->remove(p: str | regex) -> str               s \- p
s->replace(p: str | regex, to: str | (str -> str)) -> str    s \/ (p, to); all matches; $1, $name
s->rewrite(rules: dict | (p, to)) -> str       s \/ rules; all keys in one pass
s->to_base64() -> str    s->from_base64() -> str ! err
s->to_hex() -> str    s->from_hex() -> str ! err    UTF-8 bytes
s->url_encode() -> str    s->url_decode() -> str
```

No `find`/`index`, `capitalize`, `pad`, `isdigit`, `ord`/`chr`. Instead: `s \ x |> (p => len(p[0]))`, `s[:1]->upper() + s[1:]`, `'{s:>8}'`, `s \? re'^\d+$'`.

## 9.4 Methods of list, tuple and dict

```text
xs->len()    xs->get(i) -> T | none    xs->contains(x) -> bool      list tuple dict (keys)
xs->append(x) -> list<T>                       two lists: xs + ys
xs->reverse() -> list<T>    xs->slice(a, b)
xs->set(i, x)    xs->insert(i, x)    xs->remove_at(i)               list; R0401 out of range
xs->index_of(x) -> int | none
xs->union(ys)    xs->intersect(ys)    xs->difference(ys)            in order; the first two without repeats
xs->join(sep: str | list<str>) -> str          list<str> only: map(xs, str) \* ', '
xs->matches(p) -> bool    xs->find_all(p) -> list<str>              list<str>: elements that match
d->keys() -> list<K>    d->values() -> list<V>    d->items() -> list<(K, V)>
d->set(k, v)    d->remove(k)                   a missing k is fine
d->merge(other, deep: bool = false)            other wins
d->pick(keys)    d->omit(keys)
d->map_values(f: V -> U)    d->filter(p: (K, V) -> bool)            two arguments, unlike filter(xs, p)
d->invert() -> dict<V, K>
```

## 9.5 `json`

`import json`. A JSON value is `json::value` = `none | bool | int | float | str | list<…> | dict<str, …>`.

```text
json::parse(text: str) -> any ! err            objects become dicts
json::encode(x: any, indent: int = 0, sort_keys: bool = false, ascii: bool = false) -> str
json::new(text: str) -> json ! err             an object as the class `json`; json(d) wraps a dict
json::minify(text) -> str ! err    json::indent(text, width: int = 2) -> str ! err    text to text, numbers and order kept
json::escape(s) -> str    json::unescape(s) -> str ! err
```

Methods of the class `json` (paths are lists of keys and indexes):

```text
j->str(indent: int = 0, sort_keys: bool = false) -> str    also print(j)
j->len()    j->get(key)    j.key
j->at(path) -> any    j->pointer('/disks/0') -> any        none if missing
j->set(path, value) -> json ! err    j->remove(path) -> json
j->merge(patch) -> json                        merge patch: none deletes
j->prune(drop: (str, any) -> bool) -> json     nested too
j->paths() -> list<list<str | int>>
```

- `{` in a valo string must be `\{`; for JSON text use `r'{"a": 1}'`.
- Encoding a tuple, a function, NaN, or a record without `fn json() -> any` is R0206.
- `parse` checks syntax only. To get records, check and build them:

```valo
import json

def host as
  name: str
  port: int

fn to_host(v: any) -> host ! err
  let port = if dict::is(v) then get(v, 'port') else none
  if not int::is(port): err('no port')
  else: ok(host(name=str(get(v, 'name')), port=port))

let v = json::parse(r'{"hosts": [{"name": "nas", "port": 22}]}')?
print(v.hosts[0].name)                         # → nas
print(to_host(v.hosts[0]))                     # → ok(host(name='nas', port=22))
print(to_host({'name': 'pi'}))                 # → err('no port')
print(json::encode({'a': [1.0, none]}))        # → {"a":[1.0,null]}
print(json(v)->set(['hosts', 0, 'port'], 23)?)   # → {"hosts":[{"name":"nas","port":23}]}
print(json::parse('[1, 2'))                    # → err('invalid JSON at 1:5: EOF while parsing a list')
```

## 9.6 `tree`

`import tree`. Record `tree<T>`: `value: T`, `kids: list<tree<T>> = []`. The type needs its argument: `t: tree<int>`.

```text
tree(value=v, kids=[…])    tree::leaf(v) -> tree<T>
tree::unfold(seed: S, f: S -> (T, list<S>)) -> tree<T>
tree::from_edges(root: T, edges: list<(T, T)>) -> tree<T> ! err     (parent, kid)
len(t)  x in t  t[i] = kid i  [… for v in t] = values, parents first (t->iter())  print(t) draws it  json::encode(t) (t->json())
t->str(ascii: bool = false) -> str
t->is_leaf() -> bool    t->height() -> int
t->leaves() -> list<T>    t->levels() -> list<list<T>>
t->dfs()    t->dfs_post()    t->bfs()          -> list<tree<T>>
t->paths() -> list<list<int>>    t->at(path) -> tree<T> | none
t->find(p: T -> bool) -> tree<T> | none    t->find_all(p) -> list<tree<T>>    t->path_of(p) -> list<int> | none
t->map(f: T -> U) -> tree<U>
t->fold(f: (T, list<A>) -> A) -> A             from the leaves up
t->prune(drop: tree<T> -> bool) -> tree<T>
t->sort(key = none) -> tree<T>
t->set(path, sub)    t->update(path, f: T -> T)    t->add(path, kid: tree<T>)    t->remove(path)     -> tree<T> ! err
```

```valo
import tree

let t = tree::from_edges('a', [('a', 'b'), ('a', 'c'), ('b', 'd')])?
print(t)
print(t->fold((v, sizes) => 1 + sum(sizes)))
print(t->add([1], tree::leaf('e'))?->at([1])->leaves())
```
```text
a
├── b
│   └── d
└── c
4
['e']
```

## 9.7 `io` and `fs`

UTF-8 text only. Paths are relative to `env::cwd()`.

```text
io::read_line() -> str | none                  none at the end of the input
io::eprint(x: any, end: str = '\n') -> ()      to standard error
fs::read(path) -> str ! err    fs::lines(path) -> list<str> ! err
fs::write(path, content: str) -> () ! err      replaces
fs::append(path, text: str) -> () ! err
fs::exists(path) -> bool
fs::stat(path) -> fs::info ! err               kind: 'file' 'dir' 'link' 'other'; size, modified: float, mode: int, readonly
fs::list(dir, recursive: bool = false) -> list<str> ! err    sorted names or relative paths; no glob: filter it
fs::mkdir(path, parents: bool = true) -> () ! err
fs::remove(path, recursive: bool = false) -> () ! err
fs::rename(src, dest) -> () ! err    fs::copy(src, dest) -> () ! err
fs::chmod(path, mode: int) -> () ! err    fs::touch(path) -> () ! err
fs::open(path, mode: str = 'r') -> fs::file ! err            'r' 'w' 'a'
f->read_line() -> str | none ! err    f->write(text) -> () ! err    f->close() -> () ! err
fs::name(p) 'a/b.png' → 'b.png'    fs::stem(p) → 'b'    fs::ext(p) → 'png'    fs::parent(p) → 'a'
fs::join(parts: list<str>) -> str    fs::absolute(path) -> str ! err    fs::temp_dir() -> str
```

```valo
import fs

fs::write('notes.txt', 'one\ntwo\n')?          # without `?` in a fn body a failure is lost
fs::append('notes.txt', 'three\n')?
print(fs::read('notes.txt')?->lines())         # → ['one', 'two', 'three']
print(fs::read('missing.txt'))                 # → err('cannot read \'missing.txt\': file not found')

@acc(n = 0)
fn count_lines(f: fs::file) -> int ! err       # a large file, line by line
  if f->read_line()? == none: ok(n)
  else: count_lines(f, n=n + 1)
print(count_lines(fs::open('notes.txt')?))     # → ok(3)
```

## 9.8 `env` and `tty`

```text
env::args() -> list<str>                       after the file name
env::get(name) -> str | none    env::vars() -> dict<str, str>
env::set(name, value: str | none) -> () ! err  for this program and its commands
env::exit(code: int = 0) -> ()                 0–255
env::cwd() -> str ! err    env::script() -> str    env::pid() -> int
env::platform() -> str                         'linux' 'macos' 'windows' 'wasi' 'browser'
tty::input() -> bool    tty::output() -> bool  is it a terminal?
tty::size() -> (int, int) | none               (columns, rows)
tty::width(s) -> int                           columns; 日 is 2, escape codes 0
tty::keys(ctrl_c: bool = false) -> state<tty::keyboard> ! err       source for `with`, §11.5
tty::raw(f: () -> T ! err) -> T ! err          raw mode without `with`; Ctrl+C is then the key 'ctrl-c'
tty::read_key() -> str ! err                   only inside tty::raw (R0501)
tty::wait_key(ms: int) -> str | none ! err     ok(none) after ms
```

Key names: `a`, `A`, `space`, `enter`, `esc`, `tab`, `backspace`, `up`, `down`, `left`, `right`, `ctrl-c`, …: [libs/README](../../libs/README.md#tty-the-terminal).

## 9.9 `task`, `time` and `proc`

### task: threads

A task gets copies and returns a copy: nothing is shared. No async/await; only the main program reads input.

```text
task::spawn(f: () -> T) -> task<T>
task::wait(t) -> T    task::all(ts) -> list<T>    task::done(t) -> bool
task::first(ts) -> T    task::next(ts) -> (T, list<task<T>>)        the first to end (and the others)
task::map(xs, f: T -> U, limit: int = 0) -> list<U>                 in order; at most `limit` at once
```

The program ends when every task has. A runtime error, or the `err` of a task nobody waits for, stops the program then.

```valo
import task
import time

fn slow(n: int) -> int ! err
  time::sleep(0.05)
  if n == 3 then err('no {n}') else ok(n * n)
print(task::map([1, 2, 3], slow, limit=2))     # → [ok(1), ok(4), err('no 3')]
```

### time

```text
time::now() -> float                           seconds since 1970, UTC
time::sleep(seconds: float) -> ()              time::sleep(1.0), not 1
time::iso(t: int | float) -> str               '1970-01-01T00:00:00Z'
time::parse_iso(text) -> float ! err           '2026-12-07', '2026-12-07T10:20:30+01:00'
time::every(seconds: float) -> state<time::ticks>    source for `with`
```

No calendar functions: take `time::iso(t)` apart (`[:10]` is the date); days are `86400.0` seconds.

### random

```text
random::int(a, b) -> int                       both included
random::float() -> float                       0 ≤ x < 1
random::choice(xs) -> T | none    random::shuffle(xs) -> list<T>
random::seed(n: int) -> ()                     repeatable; not for secrets
```

### proc: commands

`$(cmd args | cmd)` waits, `$&(…)` runs in the background; no import, no shell (§1.13). `proc` is for options.

```text
proc::run(argv: list<str>, timeout: int = 30, allow_fail: bool = false, stdin: str | none = none, env: dict<str, str> = {}, cwd: str | none = none) -> proc::out ! err
proc::pipe(cmds: list<list<str>>, …) -> proc::out ! err             same options
proc::start(argv) -> proc::proc    proc::start_pipe(cmds) -> proc::proc
proc::out     code: int, stdout: str, stderr: str, duration: float
proc::proc    id, pid, command; p->wait() -> proc::out ! err; p->status() -> proc::state; p->kill() -> () ! err
proc::state   pid, stdout, stderr (so far), is_running: bool, code: int | none
```

A non-zero exit code is an `err` unless `allow_fail`; `$(…)` has a limit of 30 s, `timeout=0` none.

```valo
import proc

print(proc::run(['sh', '-c', 'exit 5'], allow_fail=true)?.code)   # → 5
print(proc::run(['cat'], stdin='hi')?.stdout)  # → hi
let p = $&(sh -c 'echo done')
print(p->wait()?.stdout->trim())               # → done
```

## 9.10 `http`

`import http`. A server only (HTTP/1.1, WebSockets, no TLS, bodies up to 8 MiB); there is **no client**: use `$(curl -sS {url})`.

```text
http::serve(port: int, handler: http::request -> any, host: str = '127.0.0.1') -> () ! err     for ever; a handler's err is 500
http::route(req, 'GET /users/:id') -> dict<str, str> | none         a last part * takes the rest
http::text(body, status: int = 200)    http::html(body, status = 200)    http::json(x, status = 200)    http::file(path)   -> http::response
http::listen(port, host = '127.0.0.1') -> http::server ! err        port 0: a free one, srv.port
srv->next(timeout = -1) -> http::event | none ! err    srv->close() -> () ! err
http::incoming(port, host = '127.0.0.1') -> state<http::listener> ! err                        source for `with`, below
http::reply(req, body: any, status: int = 200, headers: dict<str, str> = {}) -> () ! err       a response, a str, or anything as JSON
http::wants_socket(req) -> bool    http::upgrade(req) -> http::socket ! err
http::decode_form(text) -> dict<str, str>
http::request   method, path, query: dict, headers: dict (lower case), body: str, peer; req->header(name) -> str | none; req->data() -> any ! err, parsed by Content-Type
http::response  status, headers, body
http::event     kind: 'request' 'message' 'close'; request, socket, text
http::socket    id; s->send(text) -> () ! err; s->close()
http::listener  request, message (socket, text), closed: socket, port, count
```

```valo check
import http

fn handler(req: http::request) -> any ! err
  let user = http::route(req, 'GET /users/:id')
  if user != none: ok({'id': user['id'], 'full': req.query->get('full') == 'yes'})
  elif req.method == 'POST' and req.path == '/echo': req->data()
  else: ok(http::text('no such page', status=404))

http::serve(8080, handler)?
```

State between requests (`serve` has none) lives in a `with` loop. Each event is one frame; answer each request once.

```valo check
import http

@state
def room as
  people: list<http::socket> = []

with http::incoming(8080)? as srv, room() as r:
  on srv.request:
    let req = srv.current.request
    if http::wants_socket(req):
      r->set(people = r.current.people + [http::upgrade(req)?])
    else: http::reply(req, http::file('chat.html'))?
  on srv.message:
    each(r.current.people, p => p->send(srv.current.message.text))
  on srv.closed:
    r->set(people = filter(r.current.people, p => p.id != srv.current.closed.id))
```

Test without a network: `valo --events FILE` (§3.6).

## 9.11 `js` and `dom`

In a web page only ([tooling/web](../../tooling/web/README.md)); elsewhere R0502. No network, processes, tasks or keys there; files are in memory. Values cross as JSON.

```text
js::available() -> bool
js::get('location.href') -> any ! err    js::set(path, value) -> () ! err
js::call('Math.max', [1, 3]) -> any ! err      promises are not awaited
js::eval(code) -> any ! err
dom::text(selector, s)    dom::html(selector, s)    dom::attr(selector, name, value)   -> () ! err   first match
dom::get_text(selector) -> str ! err    dom::value(selector) -> str ! err
```

## 9.12 Finding the right function

| From other languages | valo |
|---|---|
| `int('5')`, `parseInt` | `int::parse(s)` → `int \| none` |
| `x.toString()`, f-string | `str(x)`, `'{x:.2}'` |
| `len(s)`, `.length` | `len(x)` |
| `xs.map(f).filter(p)` | `xs \|> map(f) \|> filter(p)` |
| `sep.join(xs)`, `s.split(sep)` | `xs \* sep`, `s \ sep` |
| `s.replace(a, b)`, `re.sub` | `s \/ (a, b)`, `s \/ (re'…', '$1')` |
| `re.search`, `re.findall` | `s->captures(re'…')`, `s \?? re'…'` |
| `d.get(k, 0)` | `or_else(d->get(k), 0)` |
| `d[k] = v`, `{**d, k: v}`, `del d[k]` | `d->set(k, v)`, `d->merge(e)`, `d->remove(k)` |
| `Counter`, `defaultdict(list)` | `count_by`, `group_by` |
| `sorted(xs, key=f, reverse=True)` | `sort(xs, key=f)->reverse()`, or `key=x => -n(x)` |
| `reversed(xs)`, `xs[-1]`, `xs[1:]` | `xs->reverse()`, `last(xs)`, `xs[1:]` |
| `abs`, `round`, `math.*` | none: §4.3 |
| `set(xs)`, `a & b`, `a - b` | `uniq(xs)`, `a->intersect(b)`, `a->difference(b)` |
| `isinstance(x, int)`, `typeof` | `int::is(x)`, `match` on `n: int` |
| `x ?? d`, `x?.y` | `or_else(x, d)`, `get_in(x, ['y'])` |
| `try/except`, `raise` | `T ! err`, `?`, `err('…')` |
| `open(p).read()`, `sys.argv[1:]`, `os.environ` | `fs::read(p)?`, `env::args()`, `env::get(k)` |
| `subprocess.run`, `sys.exit`, `print(file=stderr)` | `$(…)`, `env::exit(n)`, `io::eprint` |
| `requests.get`, `fetch` | `$(curl -sS {url})` |
| threads, `Promise.all` | `task::spawn`, `task::map` |

## 9.13 The libraries `term`, `layout` and `prompt`

In `libs/` of the repository, found by name (§8.6). All options: [libs/README](../../libs/README.md).

```text
term::red(s) -> str                            black red green yellow blue magenta cyan white gray, on_red …, bold dim italic underline inverse strike; plain text without colour support
term::rgb(s, r, g, b)    term::on_rgb(…)    term::color256(s, n)    term::on_color256(s, n)
term::style('bold') + term::style('red')       a brush: b->paint(s)
term::strip(s) -> str    term::ask(question, default: str = '') -> str | none
term::out                                      color: int, unicode: bool, width, height, interactive
layout::table(rows: list<list<any>>, head: list = [], align: list = [], border = 'square', max: int = 0) -> str      align '<' '>' '^'
layout::box(text, title = '', border = 'round', pad: int = 1, width: int = 0) -> str
layout::columns(rows, widths, gap = 2, overflow = 'wrap', max = 0) -> str    layout::rule(title = '', width = 0) -> str
layout::pad(s, n, align = '<')    layout::cut(s, n)    layout::wrap(s, n) -> str                 by terminal columns
prompt::select(question, items, show = str, height = 10, start = 0) -> T | none ! err           none for Esc
prompt::multiselect(question, items, …, marked = []) -> list<T> | none ! err
```

Borders: `round square double heavy ascii none`.

```valo
import layout
print(layout::table([['nas', 91], ['pi', 3]], head=['host', 'used'], align=['<', '>'], border='ascii'))
```
```text
+------+------+
| host | used |
+------+------+
| nas  |   91 |
| pi   |    3 |
+------+------+
```

## 9.14 What a build offers

Parts: `stdin fs env tty proc task net js time random json`. A build, `--deny net,proc`, a browser or an embedding application may lack some. Using one is E0508 if any code that can be reached uses it, even in `if false`. Optional parts are R0502 when called (`js` in the command: ask `js::available()`). `valo --version` lists them; `valo check --target browser|embedded FILE` checks for another host.
