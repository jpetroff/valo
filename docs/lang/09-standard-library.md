# 9. Standard functions and libraries

This chapter is the reference of everything that comes with valo: the **prelude**
(functions that need no import), the functions and methods of the **built-in types**,
the **standard modules** (`io`, `fs`, `env`, `tty`, `json`, `tree`, `task`, `time`, `proc`), and the
**libraries** in `libs/` (`term`, `layout`, `prompt`).

Signatures are written as in valo. `T`, `U`, `A`, `K`, `V` are type variables;
parameters with a default are passed by name. The editor shows the same signatures,
with their documentation, on hover.

## Contents

1. [The prelude](#91-the-prelude)
2. [Paths of the built-in types](#92-paths-of-the-built-in-types)
3. [Methods of str](#93-methods-of-str)
4. [Methods of list, tuple and dict](#94-methods-of-list-tuple-and-dict)
5. [`json`](#95-json)
6. [`tree`](#96-tree)
7. [`io` and `fs`](#97-io-and-fs)
8. [`env` and `tty`](#98-env-and-tty)
9. [`task`, `time` and `proc`](#99-task-time-and-proc)
10. [Finding the right function](#910-finding-the-right-function)
11. [The libraries `term`, `layout` and `prompt`](#911-the-libraries-term-layout-and-prompt)

---

## 9.1 The prelude

These functions are always available. Like any global name, they can be shadowed by a
`let` or `fn` of the same name. Given a record or class, many of them call its
[special methods](07-records-and-classes.md#75-special-methods).

### Output and conversion

| Function | Result |
|----------|--------|
| `print(x: any, end: str = '\n') -> ()` | writes `x`, then `end`, to standard output; a str without quotes |
| `str(x: any) -> str` | the text that `print` shows; method `str` |
| `int(x: int \| float) -> int` | a float truncated toward 0 (R0103 if it does not fit); an int as it is; method `int` |
| `float(x: int \| float) -> float` | an int as a float; a float as it is; method `float` |

`print` takes exactly one value: write `print('{a} {b}')`, or `print((a, b))` for a
tuple.

```valo
print('no newline', end='')
print(' — then one')                          # → no newline — then one
print(str(3) + str([1.5]))                    # → 3[1.5]
print((int(-3.7), float(2)))                  # → (-3, 2.0)
```

### Results and none

| Function | Result |
|----------|--------|
| `ok<T>(value: T) -> T ! err` | a successful result |
| `err(error: any) -> any ! err` | a failed result |
| `is_ok(r: any ! err) -> bool`, `is_err(r: any ! err) -> bool` | which one it is |
| `context<T>(r: T ! err, msg: str) -> T ! err` | an err with `msg` added to its context chain; an ok as it is |
| `unwrap(x: any) -> any` | the value of an ok; R0403 for an err, R0402 for `none`; any other value as it is |
| `or_else(x: any, default: any) -> any` | `default` for `none` and for an err; the value of an ok; any other value as it is |

See [§6.5](06-control-flow-and-errors.md#65-results-ok-err-and-) for `?` and examples.

### Collections

| Function | Result |
|----------|--------|
| `len(x) -> int` | the number of elements of a list, tuple or dict, or of characters of a str; method `len`, else `iter` |
| `get<T>(xs, i) -> T \| none` | `xs[i]` of a list, tuple or dict, or `none` when `i` is out of range or not a key; method `get` |
| `range(a: int, b: int = 0) -> list<int>` | `range(n)` is `[0, …, n-1]`, `range(a, b)` is `[a, …, b-1]` |
| `dict<K, V>(pairs: list<tuple<K, V>>) -> dict<K, V>` | a dict from `(key, value)` pairs; a later equal key wins |
| `head<T>(xs) -> T \| none`, `last<T>(xs) -> T \| none` | the first / last element of a list, tuple or str, or `none` when it is empty; methods `head`, `last`, else `iter` |

```valo
print((len('naïve'), len([1, 2]), len({'a': 1})))   # → (5, 2, 1)
print((get([10, 20], 1), get([10, 20], 5), get({'a': 1}, 'b')))   # → (20, none, none)
print((range(3), range(2, 5)))                     # → ([0, 1, 2], [2, 3, 4])
print(dict([('a', 1), ('b', 2), ('a', 3)]))        # → {'a': 3, 'b': 2}
print((head('abc'), last([1, 2]), head([])))       # → ('a', 2, none)
```

### List functions

The list comes first, so these read well in a pipe. They also take a tuple or a str
where it makes sense, and any value with a method `iter`.

| Function | Result |
|----------|--------|
| `map<T, U>(xs: list<T>, f: T -> U) -> list<U>` | `[f(x) for x in xs]` |
| `filter<T>(xs: list<T>, p: T -> bool) -> list<T>` | the elements for which `p` returns `true` |
| `reduce<T, A>(xs: list<T>, init: A, f: (A, T) -> A) -> A` | `f(…f(f(init, x0), x1)…)` |
| `flat_map<T, U>(xs: list<T>, f: T -> list<U>) -> list<U>` | the lists `f(x)` joined into one |
| `each<T>(xs: list<T>, f: T -> any) -> ()` | calls `f(x)` for every element, for its effects |
| `sort<T>(xs, key: (T -> any) \| none = none) -> list<T>` | the elements in ascending order of `<`, or of `key(x)`; equal ones keep their order |
| `min<T>(xs, key: … = none) -> T \| none`, `max<T>(xs, key: … = none) -> T \| none` | the first least / greatest element, or `none` for an empty list |

```valo
let words = 'the quick brown fox jumps'->words()
print(map(words, len))                             # → [3, 5, 5, 3, 5]
print(filter(words, w => 'o' in w))                # → ['brown', 'fox']
print(reduce(words, 0, (n, w) => n + len(w)))      # → 21
print(flat_map(['ab', 'c'], w => w \ 1))           # → ['a', 'b', 'c']
print(sort(words, key=len))                        # → ['the', 'fox', 'quick', 'brown', 'jumps']
print((min(words), max(words, key=len)))           # → ('brown', 'quick')
each(['a', 'b'], s => print('item {s}'))
```
```text
[3, 5, 5, 3, 5]
['brown', 'fox']
21
['a', 'b', 'c']
['the', 'fox', 'quick', 'brown', 'jumps']
('brown', 'quick')
item a
item b
```

The functions you pass may be lambdas, named functions, partials or paths such as
`int::parse`; methods need a lambda: `map(xs, s => s->trim())`. An error inside
such a function shows the built-in as `<native map>` in the stack trace.

---

## 9.2 Paths of the built-in types

Some functions belong to a type and are written as a path, `type::name`. A path is a
function like any other: `map(xs, int::parse)`, `int::parse(_)`. Names before `::` are
looked up apart from values, so no `let` can hide them. An unknown name before `::` is
E0507, after it E0503.

| Function | Result |
|----------|--------|
| `int::parse(s: str) -> int \| none` | the int written in `s` (whitespace around it is ignored), or `none` |
| `float::parse(s: str) -> float \| none` | the float written in `s`, also `inf` and `nan`, or `none` |
| `str::format(x: any, spec: str) -> str` | `x` in the format `spec`, as in `'{x:spec}'` ([§1.7](01-core-syntax.md#format-specifications)) |
| `regex::new(source: str) -> regex ! err` | a regex made at run time, or an err that says what is wrong |
| `int::is(x)`, `float::is(x)`, `bool::is(x)`, `str::is(x)`, `regex::is(x)`, `list::is(x)`, `tuple::is(x)`, `dict::is(x)` `-> bool` | whether `x` is of that type |

```valo
print(['1', ' 2 ', 'x'] |> map(int::parse))       # → [1, 2, none]
print(float::parse('2.5e3'))                      # → 2500.0
print('[' + str::format(3.14159, '>8.2') + ']')   # → [    3.14]
print(filter([1, 'a', 2.0, [3]], int::is))        # → [1]
let r = regex::new('(\\d+)-(\\d+)')?
print('10-20'->captures(r))                       # → ['10-20', '10', '20']
print(regex::new('('))                            # → err('invalid regex: unclosed group')
```

A regex has no methods of its own: it is used with the text operators, the methods of
str and `match`.

---

## 9.3 Methods of str

| Method | Result |
|--------|--------|
| `s->len() -> int` | the number of characters, as `len(s)` |
| `s->trim() -> str` | without leading and trailing whitespace |
| `s->lines() -> list<str>` | the lines, without their `\n` / `\r\n` |
| `s->words() -> list<str>` | the pieces between whitespace |
| `s->upper() -> str`, `s->lower() -> str` | in upper / lower case |
| `s->starts_with(x: str) -> bool`, `s->ends_with(x: str) -> bool` | whether `s` starts / ends with `x` |
| `s->contains(x: str) -> bool` | whether `x` is in `s`, as `x in s` |
| `s->slice(a: int \| none, b: int \| none) -> str` | `s[a:b]`; `none` is an open end |
| `s->split(sep: str \| regex \| int) -> list<str>` | `s \ sep`: the pieces between the matches, or pieces of `sep` characters |
| `s->matches(p: str \| regex) -> bool` | `s \? p`: whether `p` is found |
| `s->find_all(p: str \| regex) -> list<str>` | `s \?? p`: all matches |
| `s->remove(p: str \| regex) -> str` | `s \- p`: without the matches |
| `s->replace(p: str \| regex, to: str \| (str -> str)) -> str` | `s \/ (p, to)`: the matches replaced; with a regex, `$1` and `$name` in `to` are groups |
| `s->rewrite(rules: tuple \| dict<str, any>) -> str` | `s \/ rules`: a pair is `replace`; with a dict every key is replaced by its value in one pass, the longest key first |
| `s->captures(r: regex) -> list<str \| none> \| none` | the first match of `r` and its groups, or `none` |

```valo
let s = 'Error: disk /dev/sda1 is 91% full'
print(s->lower()->starts_with('error'))           # → true
print(s->captures(re'(\d+)%'))                    # → ['91%', '91']
print(s->replace(re'/dev/(\w+)', d => d->upper())) # → Error: disk /DEV/SDA1 is 91% full
print(s \/ {'disk': 'drive', '91': 'ninety-one'}) # → Error: drive /dev/sda1 is ninety-one% full
print('one, two,three' \ re',\s*')                # → ['one', 'two', 'three']
```

The operators and regex syntax are described in [§4.5](04-values-and-types.md#text-operators).

---

## 9.4 Methods of list, tuple and dict

| Method | Of | Result |
|--------|----|--------|
| `xs->len() -> int` | list, tuple, dict | the number of elements, as `len(xs)` |
| `xs->get(i) -> T \| none` | list, tuple, dict | as `get(xs, i)` |
| `xs->contains(x) -> bool` | list, tuple, dict (keys) | as `x in xs` |
| `xs->append(x: T) -> list<T>` | list | a new list with `x` at the end |
| `xs->reverse() -> list<T>` | list | the elements in reverse order |
| `xs->slice(a: int \| none, b: int \| none) -> list<T>` | list | `xs[a:b]` |
| `xs->join(sep: str \| list<str>) -> str` | list of strs | `xs \* sep`; a list of separators is used in turn |
| `xs->matches(p: str \| regex) -> bool` | list of strs | `xs \? p`: whether `p` is found in an element |
| `xs->find_all(p: str \| regex) -> list<str>` | list of strs | `xs \?? p`: the elements in which `p` is found |
| `d->keys() -> list<K>`, `d->values() -> list<V>` | dict | in the order the keys were added |

```valo
let xs = ['nas', 'pi', 'mac']
print(xs->append('tv')->reverse())                # → ['tv', 'mac', 'pi', 'nas']
print((xs->get(1), xs->contains('pi')))           # → ('pi', true)
print(xs \* ', ')                                 # → nas, pi, mac
print(xs \?? re'^.a')                             # → ['nas', 'mac']
let ports = {'ssh': 22, 'http': 80}
print((ports->keys(), ports->values()))           # → (['ssh', 'http'], [22, 80])
```

---

## 9.5 `json`

`import json`. The module is written in valo; it reads and writes JSON values, and has
a class `json` for JSON objects.

| Function | Result |
|----------|--------|
| `json::parse(text: str) -> any ! err` | the value of a JSON text: `none`, bool, int, float, str, list or dict |
| `json::new(text: str) -> json ! err` | a JSON object as a `json`; an err for any other value |
| `json(d: dict<str, json::value>) -> json` | a dict wrapped as a `json` |
| `json::encode(x: any, indent: int = 0, sort_keys: bool = false, ascii: bool = false) -> str` | `x` as JSON text |
| `json::minify(text: str) -> str ! err` | the JSON text on one line, without spaces |
| `json::indent(text: str, width: int = 2) -> str ! err` | the JSON text with `width` spaces per level |
| `json::escape(s: str) -> str`, `json::unescape(s: str) -> str ! err` | the body of a JSON string for `s`, and back |
| type `json::value` | any JSON value: `none \| bool \| int \| float \| str \| list<value> \| dict<str, value>` |

```valo
import json

let data: json = json::new('\{"name": "nas", "limits": \{"cpu": 4\}\}')?
print(data.limits.cpu)                      # → 4
print(data)                                 # → {"name":"nas","limits":{"cpu":4}}
print(data->prune((k, _) => k == 'cpu'))    # → {"name":"nas","limits":{}}
print(json::encode([1, none, {'a': 1.0}]))  # → [1,null,{"a":1.0}]
print(json::parse('[1, 2'))                 # → err('invalid JSON at 1:5: EOF while parsing a list')
print(json({'b': 1, 'a': [true]})->str(indent=2, sort_keys=true))
```
```text
4
{"name":"nas","limits":{"cpu":4}}
{"name":"nas","limits":{}}
[1,null,{"a":1.0}]
err('invalid JSON at 1:5: EOF while parsing a list')
{
  "a": [
    true
  ],
  "b": 1
}
```

- `{` must be escaped in a valo string (`'\{'`), as it starts an interpolation.
- Objects keep the order of the text; a later equal key wins. An integer beyond `int`
  becomes a float. A text nested more than 127 deep is an err.
- Nested objects are plain dicts; wrap one with `json(d)` to use the methods.
- `json::encode` writes a record or class with a method `fn json() -> any` as what it
  returns, also inside lists and dicts, and a class without one as the value it wraps.
  Other records, tuples, results, functions, NaN, infinities and keys that are no strs
  are R0206. `sort_keys` sorts the keys of objects, `ascii` writes every non-ASCII
  character as `\uXXXX`.

### Methods of `json`

| Method | Result |
|--------|--------|
| `j->str(indent: int = 0, sort_keys: bool = false) -> str` | the object as JSON text; also what `print` shows |
| `j->len() -> int`, `j->get(key: str) -> any` | the number of entries; the value of a key, or `none` |
| `j->prune(drop: (str, any) -> bool) -> json` | without the entries for which `drop(key, value)` is `true`, also in nested objects |
| `j->at(path: list<str \| int>) -> any` | the value at a path of keys and array indexes, or `none`; `at([])` is the object |
| `j->pointer(p: str) -> any` | the value at a JSON Pointer (RFC 6901): `''`, `'/disks/0'`, with `~1` for `/` and `~0` for `~` |
| `j->set(path: list<str \| int>, value: any) -> json ! err` | with `value` at the path: an entry replaced in its place or added at the end, an array element replaced or, one past the end, added |
| `j->remove(path: list<str \| int>) -> json` | without the value at the path; unchanged when there is none |
| `j->merge(patch: json \| dict<str, any>) -> json` | a JSON merge patch (RFC 7386): objects merged, `none` deletes an entry |
| `j->paths() -> list<list<str \| int>>` | the path of every value that is no object or array (or an empty one), in the order of the text |

```valo
import json

let doc = json::new('\{"disks": [\{"mount": "/", "used": 91\}], "a/b": 1\}')?
print(doc->at(['disks', 0, 'mount']))           # → /
print((doc->at(['disks', 3]), doc->pointer('/a~1b')))  # → (none, 1)
print(doc->set(['disks', 0, 'used'], 95)?)     # → {"disks":[{"mount":"/","used":95}],"a/b":1}
print(doc->set(['nope', 'x'], 1))              # → err('no value at /nope')
print(doc->remove(['disks', 0]))               # → {"disks":[],"a/b":1}
print(doc->merge({'a/b': none, 'new': true}))  # → {"disks":[{"mount":"/","used":91}],"new":true}
print(doc->paths())                            # → [['disks', 0, 'mount'], ['disks', 0, 'used'], ['a/b']]
```

### JSON text

`minify` and `indent` rewrite JSON text without reading it into values, so key order,
repeated keys and the spelling of numbers (`2.50`, `1e3`) stay as written:

```valo
import json

print(json::minify('\{ "a": [1, 2.50],\n "b": \{\} \}')?)  # → {"a":[1,2.50],"b":{}}
print(json::indent('[1, [2]]', width=1)?)
print(json::minify('[1,'))            # → err('invalid JSON at 1:3: EOF while parsing a value')
print(json::escape('say "hi"\n'))     # → say \"hi\"\n
print(json::unescape('caf\\u00e9')?)  # → café
```
```text
{"a":[1,2.50],"b":{}}
[
 1,
 [
  2
 ]
]
err('invalid JSON at 1:3: EOF while parsing a value')
say \"hi\"\n
café
```

---

## 9.6 `tree`

`import tree`. An immutable **rose tree**: a value with any number of kids, which are
trees too. The module is written in valo.

```text
pub def tree<T> as
  value: T
  kids: list<tree<T>> = []
```

Use the type with its argument: `t: tree<int>` (E0403 without).

```valo
import tree

let t = tree(value='a', kids=[tree(value='b', kids=[tree::leaf('d')]), tree::leaf('c')])
print(t)
print((len(t), 'd' in t, t[0][0].value, [v->upper() for v in t]))
print(([n.value for n in t->bfs()], t->paths(), t->levels()))
print(t->add([1], tree::leaf('e'))?->map(v => v + '!')->str(ascii=true))
print(tree::from_edges(1, [(1, 2), (2, 3), (1, 4)])?->fold((v, below) => v + reduce(below, 0, (a, b) => a + b)))
print(tree::from_edges(1, [(1, 2), (3, 2)]))
```
```text
a
├── b
│   └── d
└── c
(4, true, 'd', ['A', 'B', 'D', 'C'])
(['a', 'b', 'c', 'd'], [[], [0], [0, 0], [1]], [['a'], ['b', 'c'], ['d']])
a!
|-- b!
|   `-- d!
`-- c!
    `-- e!
10
err('2 has two parents, 1 and 3')
```

| Function | Result |
|----------|--------|
| `tree(value=…, kids=[…])` | a tree (the constructor) |
| `tree::leaf<T>(value: T) -> tree<T>` | a tree of one node |
| `tree::unfold<S, T>(seed: S, f: S -> (T, list<S>)) -> tree<T>` | a tree grown from `seed`: `f(seed)` gives the value and the seeds of the kids |
| `tree::from_edges<T>(root: T, edges: list<tuple<T, T>>) -> tree<T> ! err` | a tree from `(parent, kid)` pairs, kids in the order of the edges; an err for a value with two parents, a cycle, or a value that `root` does not reach. The values must be dict keys |

| Method | Result |
|--------|--------|
| special methods | `len(t)` counts the nodes; `for v in t` and the list functions see the values in pre-order (`iter`); `x in t`; `t[i]` is kid `i`; `print(t)` draws the tree; `json::encode(t)` writes `{"value": …, "kids": […]}` |
| `t->str(ascii: bool = false) -> str` | the drawing, with `ascii=true` without box-drawing characters |
| `t->is_leaf() -> bool`, `t->height() -> int` | whether it has no kids; the edges on the longest way down |
| `t->leaves() -> list<T>`, `t->levels() -> list<list<T>>` | the values of the leaves; the values level by level |
| `t->dfs()`, `t->dfs_post()`, `t->bfs()` `-> list<tree<T>>` | the nodes: each before its kids, each after them, level by level |
| `t->paths() -> list<list<int>>` | the path (kid numbers from the root) of every node, in `dfs` order |
| `t->at(path: list<int>) -> tree<T> \| none` | the node at a path |
| `t->find(p: T -> bool) -> tree<T> \| none`, `t->find_all(p)`, `t->path_of(p) -> list<int> \| none` | search by value, in `dfs` order |
| `t->map<U>(f: T -> U) -> tree<U>` | the same shape with `f` applied to every value |
| `t->fold<A>(f: (T, list<A>) -> A) -> A` | one value made from the leaves up: `f(value, results of the kids)` |
| `t->prune(drop: tree<T> -> bool) -> tree<T>` | without the nodes for which `drop(node)` is true; the root stays |
| `t->sort(key: (T -> any) \| none = none) -> tree<T>` | the kids of every node sorted by value or `key` |
| `t->set(path, sub)`, `t->update(path, f: T -> T)`, `t->add(path, kid)`, `t->remove(path)` `-> tree<T> ! err` | edits by path: replace a node, change its value, add a last kid, remove a node (not the root); an err when there is no node there |

Every walk is a loop, so a tree may be thousands of levels deep; the time is in
proportion to the number of nodes.

```valo
import tree

let sizes = tree::unfold(8, n => (n, if n > 2 then [n // 2, n // 4] else []))
print(sizes)
print(sizes->find(v => v == 2)->is_leaf())
```
```text
8
├── 4
│   ├── 2
│   └── 1
└── 2
true
```

---

## 9.7 `io` and `fs`

| Function | Result |
|----------|--------|
| `io::read_line() -> str \| none` | the next line of standard input, without its line end, or `none` at the end |
| `fs::read(path: str) -> str ! err` | the text of a file, or an err that says why it cannot be read |
| `fs::write(path: str, content: str) -> () ! err` | writes a file, replacing what it held |

Paths are relative to the current folder of the process. Files are read and written as
UTF-8 text; there is no way to list folders or append to a file yet.

```valo
import fs

print(fs::write('notes.txt', 'one\ntwo\n'))    # → ok(())
print(fs::read('notes.txt')?->lines())         # → ['one', 'two']
print(fs::read('missing.txt'))                 # → err('cannot read \'missing.txt\': file not found')
```

A program that reads standard input to its end is in
[§6.9](06-control-flow-and-errors.md#69-repetition).

---

## 9.8 `env` and `tty`

| Function | Result |
|----------|--------|
| `env::get(name: str) -> str \| none` | the environment variable `name`, or `none` when it is not set; an empty one is `''` |
| `tty::input() -> bool`, `tty::output() -> bool` | whether standard input / output is a terminal |
| `tty::size() -> tuple<int, int> \| none` | `(columns, rows)` of the terminal that standard output is, or `none` |
| `tty::width(s: str) -> int` | the terminal columns `s` takes: `日` and most emoji 2, escape sequences and control characters 0 |
| `tty::raw<T>(f: () -> T ! err) -> T ! err` | the result of `f()`, called in raw mode: keys arrive at once and are not shown. The terminal is always restored. An err without a terminal |
| `tty::read_key() -> str ! err` | the name of the next key (`a`, `enter`, `up`, `ctrl-c`, …), only inside `tty::raw` (R0501 outside) |
| `tty::wait_key(ms: int) -> str \| none ! err` | like `read_key`, but waits at most `ms` milliseconds (negative: no limit): `ok(none)` if no key came. A task that ends or a new window size does not end the wait |
| `tty::keys() -> state<tty::keyboard> ! err` | a source of keys for a `with` loop ([§7.10](07-records-and-classes.md#710-loops-with-and-defer)): `key` is the last key, `count` how many came. An err without a terminal |

```valo EDITOR=vi
import env
import tty

print(or_else(env::get('NO_SUCH_VARIABLE'), 'default'))     # → default
print(env::get('EDITOR'))                                   # → vi
print(tty::width('日本') + tty::width('ab'))                 # → 6
print(tty::raw(() => tty::read_key()))                      # → err('no raw mode: standard input is not a terminal')
```

The last line ran without a terminal; in one, it waits for a key and prints, for
example, `ok('a')` or `ok('enter')`. Variables cannot be set or listed. In raw mode
Ctrl+C is a key like any other: a loop that reads keys must handle `'ctrl-c'`. The
names of all keys, the errors and the limits are in
[libs/README.md](../../libs/README.md#tty-the-terminal).

---

## 9.9 `task`, `time` and `proc`

### `task`: work on several things at once

A **task** runs a function on another thread, beside the rest of the program
(decision S37). The function and every value it captured are **copied** into the
task, and its result is copied back: tasks share nothing, so they cannot disturb
each other or the program, and they really run at the same time on a computer with
several cores. Their effects go through the same output, a line at a time; only the
main program can read input (R0501 in a task).

| Function | Result |
|----------|--------|
| `task::spawn<T>(f: () -> T) -> task<T>` | starts `f()` in a task and returns at once |
| `task::wait<T>(t: task<T>) -> T` | the result of `t`, after waiting for it; the same task may be waited for many times |
| `task::done<T>(t: task<T>) -> bool` | whether `t` has ended; never waits |
| `task::all<T>(ts: list<task<T>>) -> list<T>` | every result, in the order of the list |
| `task::first<T>(ts: list<task<T>>) -> T` | the result of the task that ends first; the others go on |
| `task::next<T>(ts: list<task<T>>) -> (T, list<task<T>>)` | the result of the task that ends first, and the tasks still left: results in the order they come |
| `task::map<T, U>(xs: list<T>, f: T -> U, limit: int = 0) -> list<U>` | `f(x)` for every `x`, each in a task, results in the order of `xs`; with `limit` above 0, at most that many tasks |

There are no special words: `wait` is an ordinary call, which may stand anywhere,
also in a callback of `map` or inside another task.

```valo
import task
import time

fn slow(name: str, seconds: float) -> str
    time::sleep(seconds)
    name

let ts = [task::spawn(() => slow('c', 0.6)), task::spawn(() => slow('a', 0.0)), task::spawn(() => slow('b', 0.3))]
print(task::first(ts))                                  # → a
print(task::all(ts))                                    # → ['c', 'a', 'b']
print(task::map(range(1, 6), n => n * n, limit=2))      # → [1, 4, 9, 16, 25]
```

`task::next` gives results as they come: a function that calls it again on the
tasks still left shows each one when it ends
(`compiler/tests/golden/concurrency/tasks/order.vl`).

The program ends only when every task has ended. A runtime error in a task stops
nothing at first: it is raised again at the `wait` for that task, with the task's
stack below a `<task>` line. A task that nobody waits for and fails, or returns an
`err` that nobody looks at, ends the program with that error (R0601 for the `err`)
when it ends. A task for each of many files, writing what it finds, needs no `wait`:

```valo
import fs
import task

let _ = [task::spawn(() => fs::write('{n}.txt', '{n * n}\n')) for n in range(3)]
print('started')                                        # → started
```

### `time`

| Function | Result |
|----------|--------|
| `time::sleep(seconds: float) -> ()` | waits `seconds` seconds |
| `time::now() -> float` | the seconds since 1970-01-01 UTC, with fractions |
| `time::every(seconds: float) -> state<time::ticks>` | a source for a `with` loop ([§7.10](07-records-and-classes.md#710-loops-with-and-defer)): `count` goes up every `seconds` (above 0, R0206), the first time `seconds` after the loop opens |

### `proc`: programs

`$(…)` and `$&(…)` ([§1.13](01-core-syntax.md#113-commands)) are the short forms of
this module and need no import; import `proc` for the options, the types and the
function forms.

| Function | Result |
|----------|--------|
| `proc::run(argv: list<str>, timeout: int = 30, allow_fail: bool = false, stdin: str \| none = none, env: dict<str, str> = {}, cwd: str \| none = none) -> out ! err` | runs `argv[0]` with the other elements as its arguments and waits for it; `err` if it cannot start, runs longer than `timeout` seconds (0: no limit) or ends with an exit code other than 0 (unless `allow_fail`). `stdin` is its input (else none), `env` adds variables, `cwd` is where it runs |
| `proc::pipe(cmds: list<list<str>>, …) -> out ! err` | programs connected by pipes, like `$(a \| b)`, with the options of `run`; the exit code is that of the last program that failed |
| `proc::start(argv: list<str>) -> proc` | starts a program in the background, like `$&(…)` |
| `proc::start_pipe(cmds: list<list<str>>) -> proc` | starts a pipeline in the background |

| Type | Fields and methods |
|------|--------------------|
| `proc::out` | `code: int`, `stdout: str`, `stderr: str`, `duration: float` (seconds) |
| `proc::proc` | `id: int`, `pid: int`, `command: str`; `p->status() -> state` (never waits), `p->wait() -> out ! err`, `p->kill() -> () ! err` (SIGTERM, SIGKILL a second later) |
| `proc::state` | `pid: int`, `stdout: str`, `stderr: str` (all written so far), `is_running: bool`, `code: int \| none` (`none` while it runs) |

```valo
import proc

print(proc::run(['sh', '-c', 'exit 5'], allow_fail=true)?.code)     # → 5
print(proc::run(['cat'], stdin='hi')?.stdout)                       # → hi
print(proc::run(['sleep', '5'], timeout=1))                         # → err('`sleep` did not end within 1 s')

let p = $&(sh -c 'echo started; sleep 0.2; echo done')
print(p->status().is_running)                                      # → true
print(p->wait()?.stdout->lines())                                  # → ['started', 'done']
print(p->status().code)                                            # → 0
```

A background command that is still running when the program ends gets SIGTERM, and
SIGKILL a second later. Commands run on Unix only.

---

## 9.10 Finding the right function

| To… | Use |
|-----|-----|
| turn text into a number | `int::parse`, `float::parse` |
| turn anything into text | `str(x)`, `'{x}'`, `'{x:.2}'`, `str::format` |
| split / join text | `s \ sep`, `s->lines()`, `s->words()`, `xs \* sep` |
| search text | `x in s`, `s \? p`, `s \?? p`, `s->captures(r)`, a `match` with a text pattern |
| change text | `s \/ (p, to)`, `s \/ {…}`, `s \- p`, `s->trim()`, `upper`, `lower` |
| the n-th element, safely | `get(xs, i)`, `head(xs)`, `last(xs)` |
| go through a list | a comprehension, `map`, `filter`, `reduce`, `each` |
| go through a dict | `d->keys()`, `d->values()`, `[(k, d[k]) for k in d->keys()]` |
| sort, smallest, largest | `sort`, `min`, `max`, with `key=` |
| count from a to b | `range(a, b)` |
| a missing value | `none`, `T \| none`, `or_else` |
| a failure | `err(…)`, `T ! err`, `?`, `context` |
| read input, files, variables | `io::read_line`, `fs::read`, `fs::write`, `env::get` |
| JSON | `json::parse`, `json::encode`, `json::new` |
| work on several things at once | `task::spawn`, `task::map`, `task::all`, `task::next` |
| run a program | `$(…)`, `$&(…)`, `proc::run` |
| wait, measure time | `time::sleep`, `time::now` |
| colours, tables, boxes, menus | the libraries `term`, `layout`, `prompt` |

---

## 9.11 The libraries `term`, `layout` and `prompt`

These are libraries in `libs/` of the repository, written in valo
([§8.6](08-modules-and-libraries.md#86-libraries-and-the-search-path) says how they are
found). Their full guide, with every option and limit, is
[libs/README.md](../../libs/README.md); this is a summary.

### `term`: colours and what the terminal shows

| Function | Result |
|----------|--------|
| `term::NAME(s: str) -> str` | `s` in a style: `black red green yellow blue magenta cyan white gray`, `on_black` … `on_gray`, `bold dim italic underline inverse strike` |
| `term::rgb(s, r, g, b)`, `term::on_rgb(…)`, `term::color256(s, n)`, `term::on_color256(…)` | `s` in / on any colour |
| `term::style(name: str) -> term::brush`, `b->paint(s)`, `b + other` | styles as values, combined with `+` |
| `term::strip(s)`, `term::pieces(s)`, `term::lines(s)`, `term::open_codes(s)`, `term::close_codes(s)` | text with escape sequences |
| `term::ask(question: str, default: str = '') -> str \| none` | a line typed by the user |
| `term::out: term` | what standard output supports: `color` (0–3), `unicode`, `width`, `height`, `interactive` |
| `term::detect()`, `term::plain()`, `term(…)` | a new look at the terminal, plain text, one made by hand |

Every style function returns its text unchanged where colours are not supported (no
terminal, `NO_COLOR`, `TERM=dumb`, …), so programs never need to ask first.

```valo
import term

print(term::red('failed') + ' ' + term::bold('3 of 9'))     # → failed 3 of 9
let t = term(color=1)
print(term::strip(t->red('x')) == 'x')                       # → true
print(len(t->red('x')))                                      # → 11
```

### `layout`: boxes, tables and columns

| Function | Result |
|----------|--------|
| `layout::box(text, title='', border=…, pad=1, width=0) -> str` | `text` in a border |
| `layout::table(rows, head=[], align=[], border=…, max=0) -> str` | a table; cells of any type |
| `layout::columns(rows, widths, gap=2, overflow='wrap', max=0) -> str` | columns without a border |
| `layout::rule(title='', width=0, border=…) -> str` | a horizontal line |
| `layout::pad(s, n, align='<')`, `layout::cut(s, n, mark=…)`, `layout::wrap(s, n)` | every line filled, shortened or wrapped to `n` columns |

Widths are terminal columns, so colours, `日本` and emoji line up. Borders: `round`,
`square`, `double`, `heavy`, `ascii`, `none`.

```valo
import layout

print(layout::box('3 of 9 disks\nare full', title='Disks'))
print(layout::table([['nas', 91], ['pi', 3]], head=['host', 'used'], align=['<', '>']))
```
```text
╭─ Disks ──────╮
│ 3 of 9 disks │
│ are full     │
╰──────────────╯
┌──────┬──────┐
│ host │ used │
├──────┼──────┤
│ nas  │   91 │
│ pi   │    3 │
└──────┴──────┘
```

### `prompt`: choosing from a list

| Function | Result |
|----------|--------|
| `prompt::select<T>(question, items: list<T>, show: T -> str = …, height=10, start=0) -> T \| none ! err` | the item chosen with the arrow keys and Enter; `ok(none)` for Esc, `err('interrupted')` for Ctrl+C |
| `prompt::multiselect<T>(question, items, show=…, height=10, start=0, marked=[]) -> list<T> \| none ! err` | the items marked with Space |
| `prompt::new`, `prompt::step`, `prompt::view`, `prompt::fit` | a prompt as a value, to test or draw it yourself |

Without a terminal (or with `TERM=dumb`), the items are numbered and a line is read:

```stdin
2
```

```valo
import prompt

print(prompt::select('Host?', ['nas', 'pi']))
```
```text
Host?
  1) nas
  2) pi
Number (empty: none): ok('pi')
```
