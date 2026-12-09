# 8. Modules and libraries

Every `.vl` file is a **module**. A program is a main file and the modules it imports,
directly or through others. Modules are found by a relative path (`./lib/shapes`) or
by a bare name: a **standard module** that comes with valo (`json`, `tree`, `fs`, …)
or a **library** found on a search path (`term`, `layout`, …). This chapter also shows
how a library extends the language with types that the built-in functions understand.

## Contents

1. [Files and modules](#81-files-and-modules)
2. [`import`](#82-import)
3. [`pub` and what a module exports](#83-pub-and-what-a-module-exports)
4. [Name collisions](#84-name-collisions)
5. [What runs when](#85-what-runs-when)
6. [Libraries and the search path](#86-libraries-and-the-search-path)
7. [Writing a library](#87-writing-a-library)
8. [Standard modules](#88-standard-modules)

---

## 8.1 Files and modules

A module is one file. Another file reaches the names it marks with `pub`, through
the module's name and `::`:

```valo
# lib/units.vl
pub fn cm2(n: int) -> str = '{n} cm²'
```

```valo
# lib/shapes.vl
import ./units                          # relative to this file: lib/units.vl

let scale = 2                           # private
pub let sides = 4
pub fn area(a: int) -> str = units::cm2(a * a * scale)
```

```valo
# main.vl
import ./lib/shapes

print(shapes::sides)                    # → 4
print(shapes::area(3))                  # → 18 cm²
print([1, 2] |> map(shapes::area))      # → ['2 cm²', '8 cm²']
```

- `shapes::area` is an ordinary function, found at compile time: calling it costs the
  same as calling a function of the same file.
- A module is not a value: `print(shapes)` is E0505.
- Names before `::` are looked up apart from values: after `let shapes = 1`,
  `shapes::area` still works.

---

## 8.2 `import`

| Form                                 | Makes visible                                   |
|--------------------------------------|-------------------------------------------------|
| `import ./lib/shapes`                | `shapes::…`                                     |
| `import ./lib/shapes as s`           | `s::…`                                          |
| `from ./lib/shapes import area`      | `area`                                          |
| `from ./lib/shapes import area as a, sides` | `a` and `sides`                          |
| `import json`                        | `json::…`, a standard module ([§8.8](#88-standard-modules)) |
| `import term`, `from term import red` | a library ([§8.6](#86-libraries-and-the-search-path)) |

- A **path** starts with `./` or `../`, is relative to the importing file, and leaves
  out `.vl`. Its parts touch each other: `./lib/shapes`, no spaces. A **bare name**
  is a standard module or a library.
- Imports come first in the file, before any other line (E0101 later). There is no
  `import *`.
- A name that does not exist or is not `pub` is E0503; a module that cannot be found
  is E0501, which lists where it was looked for.
- The names of built-in types (`int`, `str`, `list`, …) are paths too:
  `int::parse`, `str::format`, `list::is`. They need no import
  ([§9.2](09-standard-library.md#92-paths-of-the-built-in-types)).

---

## 8.3 `pub` and what a module exports

Names are private unless they are marked `pub`: top-level `let`, `fn`, `def`, and the
first version of an overload family (which exports the family).

- **Types** are exported with `pub def` and used as `shapes::circle`, or imported by
  name. A record brings its constructor along: `shapes::circle(r=1.0)`. Methods come
  with their type.
- An imported name is not exported again. To pass one on, bind it:
  `pub let area = shapes::area`.
- **The short form.** If a module exports something with its own name, the repetition
  can be left out: when `json.vl` has `pub def json` and `pub fn …`, then after
  `import json` the type is `json` and `json(d)` is `json::json(d)`. With
  `import json as j` it is `j`.

```valo
# lib/money.vl
## An amount in cents.
pub def money as
  cents: int
  fn str() -> str = '{self.cents // 100}.{self.cents % 100:02}'
  fn +(other: money) -> money = money(cents=self.cents + other.cents)

pub fn parse(s: str) -> money ! err
  match s:
    '{a: int}.{b: int}' ~> ok(money(cents=a * 100 + b))
    _ ~> err('not an amount: {s}')
```

```valo
# main.vl
import ./lib/money

let a: money = money::parse('12.50')?
let b = money(cents=75)
print(a + b)                            # → 13.25
print(money::parse('12'))               # → err('not an amount: 12')
```

---

## 8.4 Name collisions

These are compile errors (E0504); `as` resolves them:

- two imported modules of the same name;
- a module named like a built-in type;
- an imported name, also through the short form, that is already a built-in function,
  a `fn` or type of the file, or another import.

A `let` may shadow an imported name, as it may shadow any other.

---

## 8.5 What runs when

- Each file runs **once**, however many files import it, and **before** the files that
  import it. A file is one module, whether it is imported by name or by path: its
  types are the same everywhere.
- An imported file holds only imports, `fn`, `def` and `let` (E0506 for an expression
  line such as `print(…)`); only the main file has top-level expressions.
- Files cannot import each other in a circle (E0502).
- An `err` that reaches the top level of a module (`pub let cfg = load()?`) stops the
  program, as it does in the main file.
- In messages and stack traces a module's functions carry its name, and the code of a
  standard module is shown as `<std>/json.vl`:

```valo
# lib/ratio.vl
pub fn percent(part: int, whole: int) -> int = part * 100 // whole
```

```valo
# main.vl
import ./lib/ratio

print(ratio::percent(1, 4))
print(ratio::percent(1, 0))
```
```text
25
error[R0102]: division by zero: 100 // 0
   ╭─[ lib/ratio.vl:2:48 ]
   │
 2 │ pub fn percent(part: int, whole: int) -> int = part * 100 // whole
   │                                                ─────────┬─────────  
   │                                                         ╰─────────── divisor is zero
───╯
stack trace (most recent call first):
  0: ratio::percent at lib/ratio.vl:2:48
  1: <main>         at main.vl:5:7
```

---

## 8.6 Libraries and the search path

A **library** is a module imported by a bare name. `import term` takes the first of:

1. a standard module of that name; standard modules and the names of built-in types
   always win;
2. `term.vl` in a folder given with `--lib DIR`, in the order given
   (`valo run --lib vendor --lib ../shared main.vl`, also `valo check`);
3. `term.vl` in a folder of the environment variable `VALO_PATH`, a list like `PATH`
   (separated by `:`, on Windows by `;`);
4. `libs/term.vl` in the folder of the **main file**, or in any folder above it. If the
   main file is a symlink, its target counts.

- Subfolders are not searched: a library is one file, `NAME.vl`.
- The search starts at the main file also for imports inside libraries. Inside a
  library, `import ./helper` is the file next to it.
- The language server and the debugger search the same way, with `VALO_PATH` from their
  own environment and without `--lib`.
- In a browser ([§9.11](09-standard-library.md#911-js-and-dom-in-a-browser)) there are
  no folders to search: rule 4 looks among the files the page gives the program, and
  after it come `term`, `layout` and `prompt`, built into the WebAssembly build.

The libraries that come with valo are in `libs/` of the repository: `term` (colours and
terminal support), `layout` (boxes, tables, columns) and `prompt` (choosing from a list
with the keys); see [§9.13](09-standard-library.md#913-the-libraries-term-layout-and-prompt).
A program inside the repository finds them through rule 4; elsewhere, add the folder to
`VALO_PATH`.

```valo
import layout
import term

let rows = [['nas', term::red('full')], ['pi', 'ok']]
print(layout::table(rows, head=['host', 'state'], border='ascii'))
```
```text
+------+-------+
| host | state |
+------+-------+
| nas  | full  |
| pi   | ok    |
+------+-------+
```

---

## 8.7 Writing a library

A library is an ordinary `.vl` file: put it in a `libs/` folder next to (or above) your
programs, or in a folder on `VALO_PATH`.

- Export the API with `pub`; keep helpers private.
- Write `##` documentation above every `pub` item; the editor shows it on hover.
- Return `T ! err` from functions that can fail, so callers can use `?` and `context`.
- A library has no top-level expressions; to check it, write a small program that
  imports it and `assert`s what it should do.
- Give types the **special methods** of [§7.5](07-records-and-classes.md#75-special-methods),
  so that they work with the built-in functions. This is how valo is extended: the
  standard modules `json` and `tree` are written exactly like this, in valo.

A small library with a type that behaves like a built-in collection:

```valo
# libs/bag.vl
## Values with a count each: a multiset.
pub def bag as dict<str, int>
  ## The bag with one more `x`.
  fn add(x: str) -> bag
    if x in self: bag({k: (if k == x then self[k] + 1 else self[k]) for k in self->keys()})
    else: bag(dict([(k, self[k]) for k in self->keys()] + [(x, 1)]))
  fn len() -> int = reduce(self->values(), 0, (a, n) => a + n)
  fn iter() -> list<str> = [k for k in self->keys() for _ in range(self[k])]
  fn str() -> str = '\{' + ['{k}×{self[k]}' for k in self->keys()] \* ', ' + '}'
  fn json() -> any = {k: self[k] for k in self->keys()}

## A bag of the words of a text.
pub fn of_words(text: str) -> bag = reduce(text->words(), bag({}), (b, w) => b->add(w))
```

```valo
# main.vl
import bag
import json

let b = bag::of_words('to be or not to be')
print(b)                                # → {to×2, be×2, or×1, not×1}
print(len(b))                           # → 6
print('or' in b)                        # → true
print(sort(b))                          # → ['be', 'be', 'not', 'or', 'to', 'to']
print(json::encode(b))                  # → {"to":2,"be":2,"or":1,"not":1}
```

Because `bag` is a class over a dict, `b['to']` and `b->keys()` reach the dict; its own
`len`, `iter`, `str` and `json` make `len`, `in`, `sort`, `print` and `json::encode`
treat it as a collection of words.

Libraries are found by name, so choose one that no standard module has. There is no
package manager and no versioning yet: copy the file, or point `VALO_PATH` at a shared
folder.

---

## 8.8 Standard modules

Standard modules come with valo and need an `import`. Their reference is in
[chapter 9](09-standard-library.md).

| Module | For |
|--------|-----|
| `io` | reading standard input line by line |
| `fs` | reading and writing files |
| `env` | environment variables |
| `tty` | the terminal: size, text width, raw mode, keys |
| `json` | JSON values and text, the class `json` |
| `tree` | an immutable tree type, `tree<T>` |

`json` and `tree` are written in valo (their source is in the compiler,
`compiler/src/std/`); the others are thin layers over functions of the runtime. The
functions that need no import are the **prelude** ([§9.1](09-standard-library.md#91-the-prelude)).
