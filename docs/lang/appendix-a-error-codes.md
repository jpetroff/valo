# Appendix A. Error codes

`E`: while compiling, exit code 2, nothing ran. `R`: while running, exit code 1. Read the message, its label and its `Help:` line first; look here for the usual fix: `grep -n E0421 docs/lang/appendix-a-error-codes.md`. "Lambda" below: `x => …`.

## Compile-time errors

| Code | Cause | Fix |
|---|---|---|
| E0001 | unexpected character, `"` | strings use `'…'` |
| E0002 | int literal over 64 bits | use a float |
| E0003 | indentation matches no open block | align with the block |
| E0004 | string not closed on its line | `\n`, or `['a', 'b'] \* '\n'` |
| E0005 | invalid escape such as `\d` | `\\d`, `r'…'`, `re'…'` |
| E0006 | tabs and spaces mixed | `valo fmt` |
| E0007 | `{` in a string without `}` | `\{` for a brace |
| E0008 | `'{}'` | `'\{\}'`, or name a value |
| E0009 | not supported yet (§8 of the grammar): tuple, list, record or `\|` patterns, destructuring | match on types and literals, index with `p[0]` |
| E0010 | bad number `007`, `12abc` | |
| E0011 | invalid regex literal | syntax of the Rust `regex` crate, no lookaround |
| E0012 | bad format spec, `{x:.2f}` | `{x:.2}` (§1.7) |
| E0013 | `$(` without `)` on its line | |
| E0014 | shell syntax in `$(…)`: `>`, `*`, `$HOME`, `&&` | `$(sh -c '…')`, `{env::get('HOME')}`, `fs::write` |
| E0015 | empty command, or `{*xs}` glued to text | |
| E0101 | any other syntax error | common: `x = 1` without `let`; `:` after a `fn` header; `->` missing; `list[int]` for `list<int>`; `match` in brackets; positional after keyword argument; `import` not first; a trailing operator at a line end outside brackets |
| E0102 | `if` without `else` | `else: ()` |
| E0103 | bracket never closed | |
| E0104 | block ends with `let` or `fn` | end with the value, or `()` |
| E0105 | nested too deeply (200) | name parts with `let` |
| E0201 | undefined name | `abs`, `round`, `type`, `Ok`, `True` do not exist (§9.12) |
| E0203 | name used before or in its own `let` | move it; recursion needs `fn` |
| E0204 | local `fn` uses a later local `fn` | top level, or reorder |
| E0205 | wrong number of arguments | |
| E0206 | `_` used as a value, `f(_ + 1)` | a lambda |
| E0207 | name defined twice | `overload fn` for other types |
| E0208 | `?` in a comprehension | `reduce` with `acc?` (§6.5) |
| E0301 | function too large for the bytecode | split it |
| E0401 | a literal does not fit its type | `1.0` for a float, `ok(…)` for a result |
| E0402 | unknown type name | `<T>` after the fn name; `none`, not `Option` |
| E0403 | wrong number of type arguments | `tree<int>`, `box<int>` |
| E0404 | a value of known type can never fit | convert: `float(n)`, `str(n)`, `ok(v)`, `d->items()` |
| E0410 | parameter, result or field without a type | `-> ()` for no result |
| E0421 | parameter with a default passed by position | by name: `sort(xs, key=f)` |
| E0422 | keyword argument, but the callee is not known | annotate: `(t: task) => t->label(mark='v')` |
| E0423 | required parameter after one with a default | reorder |
| E0424 | unknown keyword, or a required parameter or accumulator by name | by position |
| E0425 | keyword given twice | |
| E0501 | module not found | `./` for files; libraries §8.6 |
| E0502 | modules import each other | a third module |
| E0503 | no such name after `::`, or not `pub` | |
| E0504 | imported name collides | `as` |
| E0505 | module used as a value | `m::name` |
| E0506 | expression line in an imported file | move into a `fn` |
| E0507 | unknown name before `::` | the `import` is missing |
| E0508 | needs a part this target lacks | §9.14 |
| E0509 | bad line in an interface file | §10.2 |
| E0601 | overloads differ in parameter names or defaults | |
| E0602 | overloads are ambiguous | make one more specific |
| E0603 | `overload fn` without a plain `fn` above, or in a block | |
| E0604 | arm can never run | a bare name catches all: put it last, or a guard |
| E0605 | wrong number of patterns in a clause | one for each parameter without a default |
| E0606 | bad text pattern: `'{a}{b}'` | text between the holes, or a regex |
| E0701 | type contains itself endlessly | inside a `list`, `dict` or record |
| E0702 | `self` outside of a method, or declared | |
| E0703 | no such field or method | `.` for fields, `->` for methods; `map(xs, f)` is a function |
| E0704 | record constructor: positional, missing or unknown field, or used as a value | `disk(host=h)`, a lambda |
| E0705 | special method of the wrong shape | §7.5, or another name |
| E0801 | `@tail` fn with an own call that is no tail call | carry the rest in `@acc` |
| E0802 | own call that is no tail call does not name all accumulators | name them all |
| E0803 | unknown or misplaced decorator | |
| E0804 | `@acc` without start value | |
| E0901 | bad `@state`, or a field named `current`, `previous`, `stack` | |
| E0902 | `.previous` with `keep=0` | `@state(keep=1)` |
| E0903 | bad `set`: unknown or positional field, `immediate_set` outside a loop | |
| E0904 | new state dropped outside a loop | `let b = a->set(…)` |
| E0905 | `state<X>` without `@state` on `X` | |
| E0906 | `with` of something that is no state | |
| E0907 | `defer` outside a `with`, or in a fn | |
| E0908 | bad `defer` options | `after=`, `key=`, or `when=task` with `r => …` |
| E0909 | `on` not directly in the `with` body | `on s.f if cond:` |
| E0910 | `defer` directly in the body | in an `on` block |
| E0911 | `on` of no state field | `on s.f:`, not `on s.current.f:` |

E0202 is retired.

## Runtime errors

| Code | Cause | Fix |
|---|---|---|
| R0101 | int overflow | floats |
| R0102 | division or modulo by zero | check first |
| R0103 | float too large, NaN or infinite for `int(x)` | |
| R0104 | int power with a negative exponent | `2.0 ** -1.0` |
| R0105 | repetition too large | |
| R0201 | operator on wrong or mixed types: `1 + 2.0`, `'a' + 1`, `1 == '1'` | `float(n)`, `'{n}'`; `int::is(x) and x == 1` |
| R0202 | call of something that is no function | |
| R0203 | condition is not a bool | `len(xs) > 0`, `x != none` |
| R0204 | value does not fit its annotation | often a plain value where `T ! err` is declared: `ok(…)` |
| R0205 | no order (lists, tuples, bools), or functions compared | `key=` that gives a number or str |
| R0206 | built-in got a wrong kind: a dict to `map`, a tuple to `json::encode`, an int to `xs \* s` | `d->items()`, lists, `map(xs, str)` |
| R0207 | wrong number of arguments | |
| R0208 | `?` on something that is no result | for `none`: `match`, `or_else` |
| R0209 | no overload fits | |
| R0210 | no arm fits | `_ ~> …` |
| R0211 | no such method | `map`, `filter`, `sort`, `sum` are functions; `str`/`list` methods §9.3–9.4 |
| R0301 | over 200 000 nested calls, or 200 through built-ins | tail call with `@acc`; explicit work list |
| R0302 | top-level `let` read before it ran | move the call down |
| R0401 | index out of range, missing key or field | `get(xs, i)`, `last(xs)`; no negative indexes |
| R0402 | `unwrap(none)` | |
| R0403 | `unwrap(err(…))` | `?`, `or_else` |
| R0501 | input or output failed, input read in a task, `tty::read_key` outside `tty::raw` | |
| R0502 | the host lacks this part | §9.14 |
| R0601 | an `err` reached the top level (§6.6) | handle it, or let it stop the script |
| R0701 | `assert` failed | |
| R0801 | stopped by the debugger | |
| R0901 | bug in the VM: report it | |
| R1001 | `commit` rejected a value | |
| R1002 | over 100 changing frames without input | an `on` block that always sets again |
| R1003 | `set`, `defer` or `with` where the loop cannot take it: `commit`, deferred work, after the loop, on a source | |
