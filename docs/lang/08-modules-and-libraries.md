# 8. Modules and libraries

One file is one module. Sections: 8.2 import · 8.3 pub · 8.4 collisions · 8.5 what runs when · 8.6 libraries and search path · 8.7 writing a library.

```valo
# lib/units.vl
pub let sides = 4
pub fn cm2(n: int) -> str = '{n} cm²'
## An amount in cents.
pub def money as
  cents: int
  fn str() -> str = '{self.cents // 100}.{self.cents % 100:02}'
```

```valo
# main.vl
import ./lib/units
from ./lib/units import money, cm2 as area

print(units::cm2(units::sides))                # → 4 cm²
print(map([1, 2], area))                       # → ['1 cm²', '2 cm²']
let m: units::money = money(cents=1250)
print(m)                                       # → 12.50
```

## 8.2 `import`

| Form | Use |
|---|---|
| `import ./lib/shapes`, `import ../x` | `shapes::area` |
| `import ./lib/shapes as s` | `s::area` |
| `from ./lib/shapes import area as a, sides` | `a`, `sides` |
| `import json` | standard module |
| `import term` | library (§8.6) |

- Relative to the importing file, without `.vl`, no spaces around `/`. Imports come before everything else (E0101). No `import *`.
- `::` for modules and built-in types, `->` for methods, `.` for fields. A module is not a value (E0505).
- Not found: E0501; not `pub` or missing: E0503; forgot the import: E0507.

## 8.3 `pub` and what a module exports

`pub` on top-level `let`, `fn`, `def`, and the first version of an overload. Everything else is private. An imported name is not exported again: `pub let area = shapes::area`. If a module exports its own name, it can be shortened: `json::json` is `json`.

## 8.4 Name collisions

E0504, solved with `as`: two modules with one name, a module named like a built-in type, an imported name that is already a built-in, a `fn` or a type here. A `let` may shadow an import.

## 8.5 What runs when

Each file runs once, before those that import it. An imported file holds only imports, `fn`, `def`, `let` (E0506 for `print(…)` lines). No cycles (E0502). An `err` at the top level of a module stops the program.

## 8.6 Libraries and the search path

A bare name is the first of: standard module; `NAME.vl` in a `--lib DIR`; in a folder of `VALO_PATH` (`:`-separated); in `libs/` of the main file's folder or any folder above it. One file each, no subfolders, no package manager. Libraries of the repository: `term`, `layout`, `prompt` ([§9.13](09-standard-library.md#913-the-libraries-term-layout-and-prompt)).

## 8.7 Writing a library

`pub` API with `##` docs; `T ! err` for what can fail; special methods (§7.5) so that `print`, `len`, `in`, `sort` and `json::encode` work.

```valo
# libs/bag.vl
## Values with a count each.
pub def bag as dict<str, int>
  ## The bag with one more `x`.
  fn add(x: str) -> bag = bag(self->set(x, or_else(self->get(x), 0) + 1))
  fn len() -> int = sum(self->values())
  fn iter() -> list<str> = [k for k in self->keys() for _ in range(self[k])]

## A bag of the words of a text.
pub fn of_words(text: str) -> bag = reduce(text->words(), bag({}), (b, w) => b->add(w))
```

```valo
# main.vl
import bag
let b = bag::of_words('to be or not to be')
print((b['to'], len(b), 'or' in b))            # → (2, 6, true)
print(sort(b))                                 # → ['be', 'be', 'not', 'or', 'to', 'to']
```

## 8.8 Standard modules

`io fs env proc task time random http tty json tree js dom`: [chapter 9](09-standard-library.md). `json` and `tree` are written in valo: `compiler/src/std/`.
