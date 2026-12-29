# 12. Recipes

Complete programs for things that look different without loops, mutation and exceptions. All are run by the tests of the repository.

12.1 loop with state · 12.2 BFS and visited sets · 12.3 memo, dynamic programming · 12.4 binary search · 12.5 parser and evaluator · 12.6 state machine · 12.7 validating input · 12.8 command line tool · 12.9 stack, queue, generic container · 12.10 grids · 12.11 parallel work · 12.12 functions as data · 12.13 tests

## 12.1 A loop with state

Every loop variable becomes an accumulator, `break` a branch that returns, `continue` a call that changes only the index.

```valo
# while n != 1: n = n/2 or 3n+1; steps += 1
@acc(steps = 0)
fn collatz(n: int) -> int
  if n == 1: steps
  elif n % 2 == 0: collatz(n // 2, steps=steps + 1)
  else: collatz(3 * n + 1, steps=steps + 1)

print(collatz(27))                             # → 111

# running total, keeping every step
fn running(xs: list<int>) -> list<int>
  reduce(xs, [], (out, x) => out->append(or_else(last(out), 0) + x))

print(running([1, 2, 3, 4]))                   # → [1, 3, 6, 10]
```

## 12.2 Graphs: BFS with a queue and a visited set

A set is a `dict<T, bool>`; a queue a list with an index, or `rest[1:] + new`.

```valo
@acc(seen = {start: true}, queue = [start], order = [])
fn bfs(graph: dict<str, list<str>>, start: str) -> list<str>
  if queue == []: order
  else:
    let node = queue[0]
    let next = [n for n in or_else(graph->get(node), []) if n not in seen] |> uniq
    bfs(graph, start,
      seen=reduce(next, seen, (s, n) => s->set(n, true)),
      queue=queue[1:] + next,
      order=order->append(node))

print(bfs({'a': ['b', 'c'], 'b': ['d'], 'c': ['d'], 'd': ['a']}, 'a'))   # → ['a', 'b', 'c', 'd']
```

## 12.3 Dynamic programming, memo

Fill a table with `reduce`; a cache is a dict passed along.

```valo
# fewest coins for each amount up to `total`
fn coins(total: int, kinds: list<int>) -> int | none
  let best = reduce(range(1, total + 1), {0: 0}, (table, amount) => (table->set(amount,
    [table[amount - k] + 1 for k in kinds if or_else(table->get(amount - k), none) != none] |> min)))
  best[total]

print((coins(63, [1, 5, 10, 21, 25]), coins(3, [2])))   # → (3, none)

# longest common subsequence, row by row
fn lcs(a: str, b: str) -> int
  let row0 = [0] * (len(b) + 1)
  let cell = (above, left, i, j) =>
    if a[i] == b[j] then above[j] + 1 else max([above[j + 1], left])
  let next_row = (above, i) =>
    reduce(range(len(b)), [0], (row, j) => row->append(cell(above, last(row), i, j)))
  last(reduce(range(len(a)), row0, next_row))

print(lcs('the quick', 'thick'))               # → 5
```

## 12.4 Binary search

```valo
@acc(lo = 0, hi = len(xs))
fn lower_bound(xs: list<int>, x: int) -> int
  let mid = (lo + hi) // 2
  if lo >= hi: lo
  elif xs[mid] < x: lower_bound(xs, x, lo=mid + 1)
  else: lower_bound(xs, x, hi=mid)

print(map([1, 4, 10], x => lower_bound([1, 3, 5, 7], x)))   # → [0, 2, 4]
```

## 12.5 A parser and evaluator

Tokenize with a regex; each parser takes a position and returns `(value, next position) ! err`.

```valo
def num as
  v: int
def bin as
  op: str
  l: expr
  r: expr
def expr as num | bin
def parsed as (expr, int)

def parser as
  toks: list<str>

  fn peek(i: int) -> str = or_else(get(self.toks, i), 'end')

  fn atom(i: int) -> parsed ! err
    let t = self->peek(i)
    let n = int::parse(t)
    if n != none: ok((num(v=n), i + 1))
    elif t == '(':
      let r = self->sum(i + 1)?
      if self->peek(r[1]) == ')': ok((r[0], r[1] + 1))
      else: err('expected ) but found {self->peek(r[1])}')
    else: err('unexpected {t}')

  # left associative: one operand, then a loop over (operator, operand)
  fn chain(ops: list<str>, left: parsed, operand: int -> parsed ! err) -> parsed ! err
    let op = self->peek(left[1])
    if op not in ops: ok(left)
    else:
      let right = operand(left[1] + 1)?
      self->chain(ops, (bin(op=op, l=left[0], r=right[0]), right[1]), operand)

  fn product(i: int) -> parsed ! err = self->chain(['*', '/'], self->atom(i)?, j => self->atom(j))
  fn sum(i: int) -> parsed ! err = self->chain(['+', '-'], self->product(i)?, j => self->product(j))

fn parse(text: str) -> expr ! err
  let p = parser(toks=text \?? re'\d+|\S')
  let r = p->sum(0)?
  if r[1] == len(p.toks): ok(r[0])
  else: err('unexpected {p->peek(r[1])}')

fn eval(e: expr) -> int ! err
  match e:
    n: num ~> ok(n.v)
    b: bin ~>
      let l = eval(b.l)?
      let r = eval(b.r)?
      match b.op:
        '+' ~> ok(l + r)
        '-' ~> ok(l - r)
        '*' ~> ok(l * r)
        _ if r == 0 ~> err('division by zero')
        _ ~> ok(l // r)

fn calc(text: str) -> int ! err = eval(parse(text)?)

print(map(['2 + 3 * (4 - 1)', '8 / (2 - 2)', '2 +'], calc))   # → [ok(11), err('division by zero'), err('unexpected end')]
```

## 12.6 A state machine

States are strs or records, a transition is a fn with clauses, a run is a `reduce`.

```valo
def door as
  at: str = 'closed'
  opened: int = 0

fn step(d: door, event: str) -> door
  match '{d.at} {event}':
    'closed open' ~> door(**d, at='open', opened=d.opened + 1)
    'open close' ~> door(**d, at='closed')
    'closed lock' ~> door(**d, at='locked')
    'locked unlock' ~> door(**d, at='closed')
    _ ~> d

print(reduce(['open', 'lock', 'close', 'lock', 'open'], door(), step))   # → door(at='locked', opened=1)
```

## 12.7 Validating untyped input

`any` in, records out, all problems collected.

```valo
import json

def user as
  name: str
  age: int

fn problems(v: any) -> list<str>
  if not dict::is(v): ['not an object']
  else: compact([
    if str::is(v->get('name')) then none else 'name: expected a str',
    if int::is(v->get('age')) then none else 'age: expected an int',
  ])

fn to_user(v: any) -> user ! err
  let found = problems(v)
  if found == []: ok(user(name=v['name'], age=v['age']))
  else: err(found \* '; ')

let raw = json::parse(r'[{"name": "ann", "age": 30}, {"name": 5}]')?
let results = map(raw, to_user)
print([unwrap(r) for r in results if is_ok(r)])   # → [user(name='ann', age=30)]
print(results[1])                              # → err('name: expected a str; age: expected an int')
```

## 12.8 A command line tool

```valo
import env
import fs
import io

fn usage(why: str) -> ()
  io::eprint('{why}\nusage: top.vl [--n=N] FILE')
  env::exit(2)

fn option(args: list<str>, name: str, default: int) -> int ! err
  match find(args, a => a->starts_with('--{name}=')):
    none ~> ok(default)
    a ~>
      let n = int::parse((a \ '=')[1])
      if n == none: err('--{name}: not a number')
      else: ok(n)

fn report(path: str, n: int) -> () ! err
  let words = fs::read(path)?->lower()->words()
  let counts = count_by(words, w => w)->items()
  counts
    |> sort(key=p => p[0])
    |> sort(key=p => -p[1])
    |> take(n)
    |> each(p => print('{p[1]:>5}  {p[0]}'))
  ok(())

fs::write('sample.txt', 'to be or not to be')?
let args = if env::args() == [] then ['--n=2', 'sample.txt'] else env::args()
let files = [a for a in args if not a->starts_with('--')]
if len(files) != 1: usage('expected one file')
else: report(files[0], option(args, 'n', 10)?)
```
```text
    2  be
    2  to
```

## 12.9 A generic container: a priority queue

```valo
def heap<T> as
  items: list<(int, T)> = []                   # sorted by priority
  fn push(priority: int, x: T) -> heap<T>
    let low = [p for p in self.items if p[0] <= priority]
    heap(items=low + [(priority, x)] + self.items[len(low):])
  fn pop() -> (T, heap<T>) | none
    if self.items == []: none
    else: (self.items[0][1], heap(items=self.items[1:]))
  fn len() -> int = len(self.items)

let h: heap<str> = heap()->push(5, 'later')->push(1, 'now')->push(3, 'soon')
match h->pop():
  none ~> print('empty')
  r ~> print('{r[0]}, {len(r[1])} left')       # → now, 2 left
```

## 12.10 Grids

A list of lists, or a dict keyed by `(row, column)`, which is better when most cells change.

```valo
let grid = [row \ 1 for row in '.#.\n.#.\n.#.'->lines()]
let live = {(y, x): true for y in range(len(grid)) for x in range(len(grid[y])) if grid[y][x] == '#'}

fn around(c: (int, int)) -> list<(int, int)>
  [(c[0] + dy, c[1] + dx) for dy in [-1, 0, 1] for dx in [-1, 0, 1] if (dy, dx) != (0, 0)]

fn life(live: dict<(int, int), bool>) -> dict<(int, int), bool>
  let seen = flat_map(live->keys(), around) |> count_by(c => c)
  {c: true for c in seen->keys() if seen[c] == 3 or (seen[c] == 2 and c in live)}

let after = life(live)
each(range(3), y => print([if (y, x) in after then '#' else '.' for x in range(3)] \* ''))
```
```text
...
###
...
```

Transpose: `[[row[i] for row in m] for i in range(len(m[0]))]`.

## 12.11 Parallel work with errors

```valo
import task

fn size(host: str) -> (str, int) ! err
  let out = $(sh -c 'echo $0 | wc -c' {host}) |> context('asking {host}')?
  match int::parse(out.stdout):
    none ~> err('odd answer from {host}')
    n ~> ok((host, n - 1))

let results = task::map(['nas', 'laptop'], size, limit=4)
print(dict([unwrap(r) for r in results if is_ok(r)]))   # → {'nas': 3, 'laptop': 6}
print(count(results, is_err))                  # → 0
```

## 12.12 Functions as data

```valo
let ops: dict<str, (float, float) -> float> = {
  'add': (a, b) => a + b,
  'pow': (a, b) => a ** b,
}
fn compose<A, B, C>(f: A -> B, g: B -> C) -> A -> C = x => g(f(x))
fn pipeline<T>(fs: list<T -> T>) -> T -> T = x => reduce(fs, x, (v, f) => f(v))

print(ops['pow'](2.0, 3.0))                    # → 8.0
print(compose(int::parse, n => n + 1)('41'))   # → 42
print(pipeline([s => s->trim(), s => s->upper()])('  hi '))   # → HI
```

## 12.13 Tests

A test is a program of `assert`s next to the code: `valo test_math.vl`, exit code 0 when all hold.

```valo
# math.vl
pub fn clamp(x: int, low: int, high: int) -> int = max([low, min([x, high])])
```

```valo
# main.vl
import ./math

let cases = [((5, 0, 3), 3), ((-1, 0, 3), 0), ((2, 0, 3), 2)]
each(cases, c => assert math::clamp(c[0][0], c[0][1], c[0][2]) == c[1])
print('{len(cases)} cases hold')               # → 3 cases hold
```
