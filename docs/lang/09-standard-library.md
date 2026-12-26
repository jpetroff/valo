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
10. [`http`: a server and WebSockets](#910-http-a-server-and-websockets)
11. [`js` and `dom`: in a browser](#911-js-and-dom-in-a-browser)
12. [Finding the right function](#912-finding-the-right-function)
13. [The libraries `term`, `layout` and `prompt`](#913-the-libraries-term-layout-and-prompt)
14. [What a build offers](#914-what-a-build-offers)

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
| `range(a: int, b: int = 0, step: int = 1) -> list<int>` | `range(n)` is `[0, …, n-1]`, `range(a, b)` is `[a, …, b-1]`; `range(a, b, step=s)` every `s`-th number, counting down when `s` is negative |
| `dict<K, V>(pairs: list<tuple<K, V>>) -> dict<K, V>` | a dict from `(key, value)` pairs; a later equal key wins |
| `head<T>(xs) -> T \| none`, `last<T>(xs) -> T \| none` | the first / last element of a list, tuple or str, or `none` when it is empty; methods `head`, `last`, else `iter` |

```valo
print((len('naïve'), len([1, 2]), len({'a': 1})))   # → (5, 2, 1)
print((get([10, 20], 1), get([10, 20], 5), get({'a': 1}, 'b')))   # → (20, none, none)
print((range(3), range(2, 5)))                     # → ([0, 1, 2], [2, 3, 4])
print(range(10, 0, step=-3))                       # → [10, 7, 4, 1]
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

### More list helpers

Also list first, also for tuples, strs and values with a method `iter`. A predicate
`p` must return a bool (R0206 otherwise); `key` is any function of an element.

| Function | Result |
|----------|--------|
| `zip<A, B>(a, b) -> list<tuple<A, B>>` | pairs of the elements at the same index, as many as the shorter has |
| `enumerate<T>(xs) -> list<tuple<int, T>>` | `(index, element)` pairs |
| `find<T>(xs, p) -> T \| none`, `find_index<T>(xs, p) -> int \| none` | the first element for which `p` is true / its index, or `none` |
| `any<T>(xs, p) -> bool`, `all<T>(xs, p) -> bool` | whether `p` is true for some / every element; they stop as soon as they know |
| `count<T>(xs, p) -> int` | how many elements `p` is true for |
| `sum<T>(xs, key: … = none)` | the sum of the elements, or of `key(x)`: all ints (an int) or all floats (a float), `0` for none |
| `uniq<T>(xs, key: … = none) -> list<T>` | the elements without repeats, the first of equal ones kept |
| `group_by<T, K>(xs, key: T -> K) -> dict<K, list<T>>` | the elements in lists by `key(x)`, keys in the order they first come |
| `count_by<T, K>(xs, key) -> dict<K, int>` | how many elements have each `key(x)` |
| `index_by<T, K>(xs, key) -> dict<K, T>` | each element under its `key(x)`; of equal keys the last element wins |
| `partition<T>(xs, p) -> tuple<list<T>, list<T>>` | `(those p is true for, the others)` |
| `chunk<T>(xs, n: int) -> list<list<T>>` | lists of `n` elements (`n` ≥ 1); the last may be shorter |
| `take<T>(xs, n: int)`, `drop<T>(xs, n: int)` | the first `n` elements / those after them (`n` ≥ 0) |
| `take_while<T>(xs, p)`, `drop_while<T>(xs, p)` | the elements before the first for which `p` is false / from it on |
| `flatten(xs) -> list<any>` | the elements of the lists in `xs` in one list (one level); other elements stay |
| `compact<T>(xs) -> list<T>` | the elements that are not `none` |

Equal means `==` of values of the same type: `1`, `1.0` and `'1'` are three values
for `uniq`. Keys of `group_by`, `count_by` and `index_by` must be dict keys (str,
int, bool or tuples of them; R0206 otherwise).

```valo
let sales = [
    {'who': 'ann', 'region': 'north', 'amount': 120},
    {'who': 'bob', 'region': 'south', 'amount': 80},
    {'who': 'ann', 'region': 'south', 'amount': 45},
    {'who': 'cy', 'region': 'north', 'amount': 200},
]
print(sum(sales, key=s => s['amount']))           # → 445
print(find(sales, s => s['amount'] > 100)['who'])  # → ann
print((any(sales, s => s['amount'] > 150), all(sales, s => s['amount'] > 50)))   # → (true, false)
print(count_by(sales, s => s['region']))          # → {'north': 2, 'south': 2}
print(group_by(sales, s => s['region'])->map_values(xs => sum(xs, key=s => s['amount'])))
# → {'north': 320, 'south': 125}
print(uniq(map(sales, s => s['who'])))            # → ['ann', 'bob', 'cy']
print(partition([1, 2, 3, 4, 5], x => x % 2 == 0))   # → ([2, 4], [1, 3, 5])
print(chunk(range(7), 3))                         # → [[0, 1, 2], [3, 4, 5], [6]]
print(zip(['a', 'b'], [1, 2]) |> dict)            # → {'a': 1, 'b': 2}
print(take_while([1, 2, 5, 1], x => x < 3))       # → [1, 2]
print((flatten([[1, 2], [3], 4]), compact([1, none, 3])))   # → ([1, 2, 3, 4], [1, 3])
```

### Nested data

For dicts and lists inside each other (a config, a parsed JSON file). A path is a
list of steps: a key of a dict, an index of a list or tuple, a field name of a
record. Nothing is changed in place: `set_in` and `update_in` return a new value
and copy only what lies along the path.

| Function | Result |
|----------|--------|
| `get_in(x, path, default: any = none) -> any` | the value at the end of `path`, or `default` when a step finds nothing |
| `set_in(x, path, value) -> any` | `x` with `value` at the end of `path`; a missing key (or `none`) along the path becomes a dict; a list index must exist (R0401) |
| `update_in(x, path, f) -> any` | `x` with the value `v` at the end of `path` replaced by `f(v)` (`f(none)` when there is none) |

```valo
let cfg = {'server': {'host': 'nas', 'ports': [22, 80]}}
print(get_in(cfg, ['server', 'ports', 1]))                 # → 80
print(get_in(cfg, ['server', 'user'], default='root'))     # → root
print(set_in(cfg, ['server', 'ports', 0], 2222)['server']['ports'])   # → [2222, 80]
print(set_in(cfg, ['db', 'name'], 'app')['db'])            # → {'name': 'app'}
print(update_in(cfg, ['server', 'ports'], ps => ps->append(443))['server']['ports'])
# → [22, 80, 443]
print(cfg['server']['ports'])                              # → [22, 80]
```

A `json` value has its own methods with the same kind of path:
`j->at(['server', 'ports', 1])`, `j->set(path, v)`, `j->remove(path)`, `j->merge(patch)`
(§9.5).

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
| `s->to_base64() -> str`, `s->from_base64() -> str ! err` | the UTF-8 bytes in base64 (`'hi'` ↔ `'aGk='`); decoding takes the standard and the URL alphabet, padding optional |
| `s->to_hex() -> str`, `s->from_hex() -> str ! err` | the UTF-8 bytes as lower-case hex (`'hi'` ↔ `'6869'`) |
| `s->url_encode() -> str`, `s->url_decode() -> str` | every byte but `A-Z a-z 0-9 - _ . ~` as `%XX`, and back (a `+` stays; `http::decode_form` reads forms) |

`from_base64` and `from_hex` return `err` if the input is malformed or the decoded bytes are invalid UTF-8.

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
| `xs->index_of(x) -> int \| none` | list | the index of the first element equal to `x` |
| `xs->union(ys)`, `xs->intersect(ys)` | list | the elements of both / of `xs` also in `ys`, without repeats, in order |
| `xs->difference(ys)` | list | the elements of `xs` not in `ys` (repeats kept) |
| `xs->set(i, x)`, `xs->insert(i, x)`, `xs->remove_at(i)` | list | a new list with element `i` replaced / `x` put before element `i` (`i` may be the length) / element `i` left out; R0401 out of range |
| `d->items() -> list<tuple<K, V>>` | dict | the `(key, value)` pairs, in order |
| `d->merge(other, deep: bool = false)` | dict | the entries of both, those of `other` winning; with `deep`, dicts under the same key are merged too |
| `d->pick(keys)`, `d->omit(keys)` | dict | only the entries of `keys` (in their order) / the entries without them |
| `d->map_values(f)`, `d->filter(p: (K, V) -> bool)` | dict | the same keys with `f(value)` / the entries for which `p(key, value)` is true |
| `d->invert() -> dict<V, K>` | dict | values as keys and keys as values (values must be dict keys) |
| `d->set(k, v)`, `d->remove(k)` | dict | a new dict with `k` set (a new key goes at the end) / without `k` |

All of them return a new list or dict; the old one is unchanged.

```valo
let xs = ['nas', 'pi', 'mac']
print(xs->append('tv')->reverse())                # → ['tv', 'mac', 'pi', 'nas']
print((xs->get(1), xs->contains('pi')))           # → ('pi', true)
print(xs \* ', ')                                 # → nas, pi, mac
print(xs \?? re'^.a')                             # → ['nas', 'mac']
let ports = {'ssh': 22, 'http': 80}
print((ports->keys(), ports->values()))           # → (['ssh', 'http'], [22, 80])
print(ports->items())                             # → [('ssh', 22), ('http', 80)]
print(ports->merge({'http': 8080, 'dns': 53}))    # → {'ssh': 22, 'http': 8080, 'dns': 53}
print(ports->filter((name, port) => port < 60))   # → {'ssh': 22}
print(ports->set('ftp', 21)->remove('ssh'))       # → {'http': 80, 'ftp': 21}
print(xs->union(['tv', 'pi']))                    # → ['nas', 'pi', 'mac', 'tv']
print(xs->set(1, 'pc')->insert(0, 'tv'))          # → ['tv', 'nas', 'pc', 'mac']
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
| `io::eprint(x: any, end: str = '\n') -> ()` | like `print`, to standard error: messages that are not the program's output |
| `fs::read(path: str) -> str ! err` | the text of a file, or an err that says why it cannot be read |
| `fs::write(path: str, content: str) -> () ! err` | writes a file, replacing what it held |
| `fs::append(path: str, text: str) -> () ! err` | adds `text` at the end of a file, creating it |
| `fs::lines(path: str) -> list<str> ! err` | the lines of a file, without their line ends |
| `fs::exists(path: str) -> bool` | whether a file or folder is there |
| `fs::stat(path: str) -> fs::info ! err` | what is there: `kind` (`file`, `dir`, `link`, `other`), `size` in bytes, `modified` (seconds, as `time::now`), `mode` (`0o644`), `readonly`. A link is not followed |
| `fs::list(dir: str, recursive: bool = false) -> list<str> ! err` | the names in a folder, sorted; with `recursive` also the paths below it, relative to `dir` (`'sub/a.txt'`) |
| `fs::mkdir(path: str, parents: bool = true) -> () ! err` | creates a folder and the folders above it; `parents=false` creates only the last one and fails if it exists |
| `fs::remove(path: str, recursive: bool = false) -> () ! err` | removes a file or an empty folder; with `recursive` a folder and everything in it |
| `fs::rename(src: str, dest: str) -> () ! err` | moves or renames a file or folder |
| `fs::copy(src: str, dest: str) -> () ! err` | copies a file |
| `fs::chmod(path: str, mode: int) -> () ! err` | sets the permission bits (`0o755`); without Unix only whether it can be written |
| `fs::touch(path: str) -> () ! err` | creates an empty file, or marks one as changed now |
| `fs::open(path: str, mode: str = 'r') -> fs::file ! err` | opens a file: `'r'` reads, `'w'` writes (replacing), `'a'` writes at its end |
| `f->read_line() -> str \| none ! err` | the next line of an open file, `none` at the end |
| `f->write(text: str) -> () ! err` | writes to an open file (add `'\n'` for a line) |
| `f->close() -> () ! err` | closes it; what was written goes out (at the latest when the program ends) |

Paths are relative to the working directory of the process (`env::cwd()`). Files are
read and written as UTF-8 text. Every failure is an err that says what and why, such as
`err('cannot remove \'out\': the folder is not empty')`.

```valo
import fs

print(fs::write('notes.txt', 'one\ntwo\n'))    # → ok(())
print(fs::read('notes.txt')?->lines())         # → ['one', 'two']
print(fs::read('missing.txt'))                 # → err('cannot read \'missing.txt\': file not found')
fs::append('notes.txt', 'three\n')?
print(fs::lines('notes.txt'))                  # → ok(['one', 'two', 'three'])
fs::mkdir('backup/2026')?
fs::copy('notes.txt', 'backup/2026/notes.txt')?
print(fs::list('backup', recursive=true))      # → ok(['2026', '2026/notes.txt'])
print(fs::stat('notes.txt')?.size)             # → 14
fs::remove('backup', recursive=true)?
```

An open file reads a line at a time, so a big file need not fit in memory:

```valo
import fs

@acc(n = 0)
fn count(f: fs::file) -> int ! err
    if f->read_line()? == none: ok(n)
    else: count(f, n=n + 1)

let f = fs::open('notes.txt')?
print(count(f))                                # → ok(3)
f->close()?
```

The functions on paths only look at the text:

| Function | Of `'site/img/logo.png'` |
|----------|--------------------------|
| `fs::name(path)` | `'logo.png'` |
| `fs::stem(path)` | `'logo'` |
| `fs::ext(path)` | `'png'` (`''` when there is none) |
| `fs::parent(path)` | `'site/img'` (`''` when there is none) |
| `fs::join(['site', 'img', 'logo.png'])` | `'site/img/logo.png'`; a part from the root starts over |

`fs::absolute(path) -> str ! err` is the path from the root, and `fs::temp_dir()` the
folder for temporary files.

A program that reads standard input to its end is in
[§6.9](06-control-flow-and-errors.md#69-repetition).

---

## 9.8 `env` and `tty`

| Function | Result |
|----------|--------|
| `env::get(name: str) -> str \| none` | the environment variable `name`, or `none` when it is not set; an empty one is `''` |
| `env::vars() -> dict<str, str>` | every environment variable, sorted by name |
| `env::set(name: str, value: str \| none) -> () ! err` | sets a variable, or removes it with `none`, for the program and every command it runs (`$(…)`, `proc::run`, `$&(…)`) and its tasks. The process's own environment does not change. An err for a name that is empty or holds `=` |
| `env::args() -> list<str>` | the program's arguments: what follows the file in `valo file.vl a b` ([§3.2](03-running-and-tooling.md#32-valo-file)) |
| `env::script() -> str` | the file the program runs, as it was named to `valo FILE` |
| `env::pid() -> int` | the id of the program's process (0 under WASM) |
| `env::cwd() -> str ! err` | the working directory |
| `env::platform() -> str` | the operating system: `linux`, `macos`, `windows`, `wasi`, … |
| `env::exit(code: int = 0) -> ()` | ends the program with the exit code `code` (0 to 255): what it printed goes out, tasks still running are waited for. In a task it ends the program where the task is waited for |
| `tty::input() -> bool`, `tty::output() -> bool` | whether standard input / output is a terminal |
| `tty::size() -> tuple<int, int> \| none` | `(columns, rows)` of the terminal that standard output is, or `none` |
| `tty::width(s: str) -> int` | the terminal columns `s` takes: `日` and most emoji 2, escape sequences and control characters 0 |
| `tty::raw<T>(f: () -> T ! err) -> T ! err` | the result of `f()`, called in raw mode: keys arrive at once and are not shown. The terminal is always restored. An err without a terminal |
| `tty::read_key() -> str ! err` | the name of the next key (`a`, `enter`, `up`, `ctrl-c`, …), only inside `tty::raw` (R0501 outside) |
| `tty::wait_key(ms: int) -> str \| none ! err` | like `read_key`, but waits at most `ms` milliseconds (negative: no limit): `ok(none)` if no key came. A task that ends or a new window size does not end the wait |
| `tty::keys(ctrl_c: bool = false) -> state<tty::keyboard> ! err` | a source of keys for a `with` loop ([§11.5](11-states-and-loops.md#115-sources-and-tasks)): `key` is the last key, `count` how many came. Ctrl+C ends the program with exit code 130; with `ctrl_c=true` it is the key `ctrl-c`. An err without a terminal |

```valo EDITOR=vi
import env
import tty

print(or_else(env::get('NO_SUCH_VARIABLE'), 'default'))     # → default
print(env::get('EDITOR'))                                   # → vi
env::set('EDITOR', 'nano')?
print($(sh -c 'echo $EDITOR')?.stdout->trim())              # → nano
print(tty::width('日本') + tty::width('ab'))                 # → 6
print(tty::raw(() => tty::read_key()))                      # → err('no raw mode: standard input is not a terminal')
```

The last line ran without a terminal; in one, it waits for a key and prints, for
example, `ok('a')` or `ok('enter')`. Inside `tty::raw`
Ctrl+C is a key like any other: code that calls `tty::read_key` must handle
`'ctrl-c'`. A `with` loop over `tty::keys()` needs no such care: there Ctrl+C ends
the program. The names of all keys, the errors and the limits are in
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
| `time::iso(t: int \| float) -> str` | a time as ISO 8601 in UTC: `time::iso(0)` is `'1970-01-01T00:00:00Z'`, with milliseconds when there are any |
| `time::parse_iso(text: str) -> float ! err` | the seconds of `2026-12-07`, `2026-12-07T10:20`, `2026-12-07 10:20:30.5`, with `Z` or an offset like `+01:00` (none: UTC); an `err` for other text and for days that do not exist |
| `time::every(seconds: float) -> state<time::ticks>` | a source for a `with` loop ([§11.5](11-states-and-loops.md#115-sources-and-tasks)): `count` goes up every `seconds` (above 0, R0206), the first time `seconds` after the loop opens |

### `random`: random numbers

`import random`. Each run starts from another seed; `random::seed(n)` gives
the same numbers every time (tests, games that replay). Tasks start from
seeds of their own. Not for secrets: the generator (wyrand) is fast, not
cryptographic.

| Function | Result |
|----------|--------|
| `random::int(a: int, b: int) -> int` | a whole number from `a` to `b`, both included (R0206 if `b < a`) |
| `random::float() -> float` | a number from 0 up to 1, 1 not included |
| `random::choice<T>(xs: list<T>) -> T \| none` | one element, each as likely; `none` for an empty list |
| `random::shuffle<T>(xs: list<T>) -> list<T>` | the elements in a random order, as a new list |
| `random::seed(n: int) -> ()` | starts the numbers again from `n` |

```valo
import random
random::seed(7)
let dice = [random::int(1, 6) for _ in range(3)]   # the same three every run
print(random::choice(['rock', 'paper', 'scissors']))
```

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

## 9.10 `http`: a server and WebSockets

`import http`. A server listens on a port and gives the program what happens
on it, one thing at a time: the program asks for the next event
(`srv->next()`), answers a request with `http::reply`, or turns it into a
WebSocket with `http::upgrade`. `http::serve` is that loop for a function
that answers requests. Plain HTTP/1.1 with keep-alive; no TLS (put a proxy
such as Caddy or nginx in front for `https://`), bodies up to 8 MiB with a
`Content-Length` (chunked uploads get 411).

| Function | Result |
|----------|--------|
| `http::serve(port: int, handler: request -> any, host: str = '127.0.0.1') -> () ! err` | listens and answers every request with `handler(req)`, until the program ends; a handler's `err` answers 500 and is written to standard error |
| `http::listen(port: int, host: str = '127.0.0.1') -> server ! err` | a server; port `0` takes a free one (`srv.port`); host `'0.0.0.0'` takes connections from other machines |
| `srv->next(timeout: int \| float = -1) -> event \| none ! err` | the next event, waiting up to `timeout` seconds (below 0: as long as it takes); `none` when the time is up |
| `srv->close() -> () ! err` | stops listening: requests not answered get 503, WebSockets close |
| `http::reply(req, body: any, status: int = 200, headers: dict<str, str> = {}) -> () ! err` | answers: a `response` as it is, a str as text, anything else as JSON |
| `http::text(body, status=200)`, `http::html(…)`, `http::json(x, status=200)` | a `response` with its Content-Type |
| `http::file(path) -> response` | a text file, its Content-Type by its extension; 404 when it cannot be read |
| `http::route(req, pattern: str) -> dict<str, str> \| none` | the parameters of `req` if it matches: `'GET /users/:id'` matches `GET /users/7` with `{'id': '7'}`; a last part `*` takes the rest |
| `http::wants_socket(req) -> bool`, `http::upgrade(req) -> socket ! err` | whether a request asks to become a WebSocket; make it one |
| `http::decode_form(text: str) -> dict<str, str>` | `a=1&b=x+y` decoded |

The records:

| Record | Fields and methods |
|--------|--------------------|
| `event` | `kind` (`'request'`, `'message'`, `'close'`), `request: request \| none`, `socket: socket \| none`, `text` (of a message) |
| `request` | `method`, `path` (decoded, without the query), `query: dict<str, str>`, `headers: dict<str, str>` (names in lower case), `body: str`, `peer` (`ip:port`); `req->header(name)` (any case, or `none`); `req->data()`: the body by its Content-Type, JSON as a `json` value, a form as a dict, else the text; `json::encode(req)` works |
| `socket` | `s->send(text) -> () ! err`, `s->close()`; a `'close'` event follows when either side closes |
| `response` | `status`, `headers`, `body`: what a `serve` handler may return |

```valo
# hello.vl — then: curl localhost:8080/users/7?full=yes
import http

fn handler(req: http::request) -> any ! err
    match http::route(req, 'GET /users/:id'):
        none ~> if req.path == '/' then ok(http::html('<h1>hi</h1>')) else ok(http::text('no such page', status=404))
        p ~> ok({'id': p['id'], 'full': req.query->get('full') == 'yes'})

http::serve(8080, handler)?
```
```text
listening on http://127.0.0.1:8080        (standard error)
$ curl localhost:8080/users/7?full=yes
{"id":"7","full":true}
```

A WebSocket echo, with the loop written out:

```valo
import http
let srv = http::listen(8080)?

@tail
fn run() -> () ! err
    let e = srv->next()?
    match e.kind:
        'request' ~>
            if http::wants_socket(e.request):
                http::upgrade(e.request)?->send('welcome')?
            else:
                http::reply(e.request, http::file('index.html'))?
        'message' ~> e.socket->send('echo: {e.text}')?
        _ ~> print('socket {e.socket.id} closed')
    run()

run()?
```

The program handles one event at a time; each connection has a thread of its
own in the host, so slow clients do not hold up the others. A request that is
never answered keeps its client waiting. Where there is no network, a program
that listens is refused ([§9.14](#914-what-a-build-offers)).

### A server as the source of a loop (11.5)

`http::incoming(port: int, host: str = '127.0.0.1') -> state<listener> ! err`
listens like `listen` and gives a state for `with` (§11.5): each request,
WebSocket message and closed WebSocket is one input event, in a frame of its
own, and changes `count` and the field of its kind, even to an equal value.
The server stops when its loop ends (or its child loop closes).

| `listener` field | changed by |
|------------------|-----------|
| `request: request \| none` | a request: `on srv.request:`; answer it with `reply` or `upgrade`, in that frame or later |
| `message: message \| none` | a WebSocket message: `on srv.message:`; `message` has `socket` and `text` |
| `closed: socket \| none` | a WebSocket that closed: `on srv.closed:` |
| `port: int` | set when the loop opens (the chosen port for port `0`) |
| `count: int` | every event |

In frame 0 only `port` and `count` count as changed: `on srv.request` waits
for the first request. A chat room, `examples/chat.vl` (its page is
`examples/chat.html`):

```valo
import http

@state
def room as
    people: list<http::socket> = []

fn tell(people: list<http::socket>, text: str) -> ()
    each(people, p => p->send(text))

with http::incoming(8080)? as srv, room() as r:
    on srv.request:
        let req = srv.current.request
        if http::wants_socket(req):
            let me = http::upgrade(req)?
            tell(r.current.people, 'guest {me.id} came in')
            r->set(people = r.current.people + [me])
        else:
            http::reply(req, http::file('chat.html'))?
    on srv.message:
        tell(r.current.people, 'guest {srv.current.message.socket.id}: {srv.current.message.text}')
    on srv.closed:
        r->set(people = filter(r.current.people, p => p.id != srv.current.closed.id))
```

**Testing without a network.** Under `valo --events FILE` (and in golden
tests) the network is the script's: lines `<ms> request GET /path?q=1 [body]`,
`<ms> socket /path` (a request that asks for a WebSocket), `<ms> message <n>
<text>` and `<ms> close <n>` (`n`: the number of the request that became the
socket; requests count from 1) come at their time on the virtual clock, and
what the program answers is printed as `[http] …` lines. A body that starts
with `{` or `[` is sent as JSON, one with `=` as form fields. `listen` takes
any port (`0` becomes `49152`); `srv->next()` without a time limit is an err
once the script has no more lines, and a `with` loop's server ends then.

---

## 9.11 `js` and `dom`: in a browser

valo also runs in a web page: the crate `tooling/web` builds the compiler and
the VM to WebAssembly, with a JavaScript function `run(source, options)`
(`tooling/web/README.md`). There `env::platform()` is `'browser'`, files are
in memory (given and returned by the page), output goes to callbacks, and
there is no network, no processes, no tasks and no keys. The libraries
`term`, `layout` and `prompt` are built in, so `import layout` works there too
([§8.6](08-modules-and-libraries.md#86-libraries-and-the-search-path)). A program runs to
its end before the page repaints; `time::sleep` and `with time::every`
wait by spinning.

`import js` reaches JavaScript. Values go both ways as JSON (`none`, bool,
numbers, str, list, dict, records with `json()`); a JavaScript value with no
JSON form (a function, a DOM node, `undefined`) comes back as `none`. A path
is property names from `globalThis`, with dots. Outside a browser,
`available()` is `false` and the rest are R0502: ask first.

| Function | Result |
|----------|--------|
| `js::available() -> bool` | whether there is JavaScript |
| `js::get(path: str) -> any ! err` | the value at a path: `js::get('location.href')` |
| `js::set(path: str, value: any) -> () ! err` | `js::set('document.title', 'hi')` |
| `js::call(path: str, args: list<any>) -> any ! err` | calls a function with its object as `this`: `js::call('Math.max', [1, 3])` is `ok(3)`; a Promise is not waited for |
| `js::eval(code: str) -> any ! err` | runs code: the value of its last expression; an exception is an `err` with its message |

`import dom` changes the page; each function takes a CSS selector and works
on the first element that matches (an `err` when none does). It is valo code
over `js::eval`.

| Function | Result |
|----------|--------|
| `dom::text(selector, s) -> () ! err` | sets the element's text |
| `dom::html(selector, s) -> () ! err` | sets the HTML inside it |
| `dom::get_text(selector) -> str ! err` | its text |
| `dom::value(selector) -> str ! err` | the value of a form field |
| `dom::attr(selector, name, value) -> () ! err` | sets an attribute |

```valo
import dom
import js

dom::text('#title', 'Hello from valo')?
print('the biggest of 4, 9, 2: {js::call('Math.max', [4, 9, 2])?}')
```

---

## 9.12 Finding the right function

| To… | Use |
|-----|-----|
| turn text into a number | `int::parse`, `float::parse` |
| turn anything into text | `str(x)`, `'{x}'`, `'{x:.2}'`, `str::format` |
| split / join text | `s \ sep`, `s->lines()`, `s->words()`, `xs \* sep` |
| search text | `x in s`, `s \? p`, `s \?? p`, `s->captures(r)`, a `match` with a text pattern |
| change text | `s \/ (p, to)`, `s \/ {…}`, `s \- p`, `s->trim()`, `upper`, `lower` |
| the n-th element, safely | `get(xs, i)`, `head(xs)`, `last(xs)` |
| go through a list | a comprehension, `map`, `filter`, `reduce`, `each` |
| go through a dict | `d->items()`, `d->keys()`, `d->values()` |
| sort, smallest, largest | `sort`, `min`, `max`, with `key=` |
| find, test, count elements | `find`, `find_index`, `any`, `all`, `count`, `xs->index_of` |
| add up | `sum`, `sum(xs, key=…)` |
| group, count by, without repeats | `group_by`, `count_by`, `index_by`, `uniq` |
| pieces of a list | `take`, `drop`, `take_while`, `drop_while`, `chunk`, `partition`, `xs[a:b]` |
| pair lists up, number elements | `zip`, `enumerate` |
| change one element | `xs->set`, `xs->insert`, `xs->remove_at`, `d->set`, `d->remove` |
| combine, cut down dicts | `d->merge`, `d->pick`, `d->omit`, `d->filter`, `d->map_values`, `d->invert` |
| lists as sets | `uniq`, `xs->union`, `xs->intersect`, `xs->difference`, `x in xs` |
| nested dicts and lists | `get_in`, `set_in`, `update_in`; for `json`: `j->at`, `j->set` |
| count from a to b | `range(a, b)`, `range(a, b, step=…)` |
| a missing value | `none`, `T \| none`, `or_else` |
| a failure | `err(…)`, `T ! err`, `?`, `context` |
| read input, files, variables | `io::read_line`, `fs::read`, `fs::write`, `env::get`, `env::vars` |
| files and folders | `fs::exists`, `fs::list`, `fs::stat`, `fs::mkdir`, `fs::remove`, `fs::rename`, `fs::copy`, `fs::open` |
| parts of a path | `fs::name`, `fs::stem`, `fs::ext`, `fs::parent`, `fs::join` |
| program arguments, exit code | `env::args`, `env::exit` |
| JSON | `json::parse`, `json::encode`, `json::new` |
| work on several things at once | `task::spawn`, `task::map`, `task::all`, `task::next` |
| run a program | `$(…)`, `$&(…)`, `proc::run` |
| a web server, WebSockets | `http::serve`, `http::listen`, `srv->next`, `http::reply`, `http::route`, `http::upgrade`, `with http::incoming(p)` |
| messages on standard error | `io::eprint` |
| wait, measure time | `time::sleep`, `time::now` |
| dates as text | `time::iso`, `time::parse_iso` |
| random numbers | `random::int`, `random::float`, `random::choice`, `random::shuffle`, `random::seed` |
| base64, hex, URLs | `s->to_base64`, `s->from_base64`, `s->to_hex`, `s->from_hex`, `s->url_encode`, `s->url_decode` |
| in a browser: JavaScript, the page | `js::get`, `js::call`, `js::eval`, `dom::text`, `dom::value` |
| colours, tables, boxes, menus | the libraries `term`, `layout`, `prompt` |

---

## 9.13 The libraries `term`, `layout` and `prompt`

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

---

## 9.14 What a build offers

Not every valo can do everything: a web page has no processes, an application
that embeds valo may allow no files, and a custom build may leave parts out.
Each part has a name:

| Name | Part |
|------|------|
| `stdin` | `io::read_line` |
| `fs` | files and folders: `fs`, except the functions on path texts (`fs::join`, `fs::name`, …) |
| `env` | variables, arguments, `env::cwd`, …; not `env::exit` and `env::platform` |
| `tty` | raw mode and keys; not `tty::size`, `tty::width` and `tty::output` |
| `proc` | `$(…)`, `$&(…)`, `proc` |
| `task` | `task` |
| `net` | servers and WebSockets in `http`; not `http::json`, `http::decode_form`, … |
| `js` | `js` and `dom`, except `js::available` |
| `time` | the clock and waiting, also in `with` loops; not `time::iso` and `time::parse_iso` |
| `random` | `random` |
| `json` | `json` |

Printing and everything that only computes always works.

A program that **uses** a missing part is refused before it runs: an error
(E0508) at each line that uses it. Only what the program can reach counts, so
importing a module is free, and so is a function nobody calls. A condition does
not help: `if false: fs::read('x')` still uses `fs`. An application can declare
a part optional; then the program runs, and a call that needs the part stops it
with R0502. `js` is optional in the `valo` command, so that a program can ask
`js::available()` and run in both places.

```sh
valo --version                      # the last line lists the parts
valo --deny net,proc FILE           # run without them
valo check --target browser FILE    # would it run in a web page?
```
