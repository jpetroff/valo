# Appendix A. Error codes

Every error message starts with a stable code: `error[E0201]: undefined name …`.
**E** codes are found while compiling (`valo FILE` and `valo check` exit with 2, and
nothing runs); **R** codes stop a running program (exit code 1). Codes never change
meaning once used. The message itself, its labels and its `help:` lines say more than
the one-line summaries below.

## Compile-time errors

### Lexical (E00xx)

| Code | Meaning |
|------|---------|
| E0001 | an unexpected character, also the `"` of a string in double quotes |
| E0002 | an integer literal out of the 64-bit range |
| E0003 | a line indented less, to a column that matches no enclosing block |
| E0004 | an unterminated string (strings end on their line) |
| E0005 | an invalid escape sequence |
| E0006 | tabs and spaces mixed in the indentation of blocks |
| E0007 | an unterminated interpolation (missing `}`) |
| E0008 | an empty interpolation `{}` |
| E0009 | [reserved syntax](01-core-syntax.md#112-reserved-syntax) |
| E0010 | a malformed number literal (`1__0`, `007`, `12abc`) |
| E0011 | an invalid regex literal |
| E0012 | a malformed format specification (`'{x:<<}'`) |
| E0013 | an unterminated command: `$(…)` without its `)` on the same line |
| E0014 | shell syntax in a command (`>`, `*`, `$HOME`, …), which would not work: commands run without a shell ([§1.13](01-core-syntax.md#113-commands)) |
| E0015 | a malformed command: empty, an empty side of `\|`, or `{*xs}` glued to other text |

### Syntax (E01xx)

| Code | Meaning |
|------|---------|
| E0101 | an unexpected token: any other syntax error, such as an indented line where no block may open, `:` after a `fn` header, a positional argument after a keyword argument |
| E0102 | an `if` without `else` |
| E0103 | a `(`, `[` or `{` that is never closed |
| E0104 | a block that ends with a `let` or `fn` instead of an expression |
| E0105 | an expression or type nested too deeply |

### Names (E02xx)

| Code | Meaning |
|------|---------|
| E0201 | an undefined name |
| E0203 | a top-level name used before its `let`, or a `let` that uses its own name |
| E0204 | a local `fn` that uses a later local `fn` of its block |
| E0205 | the wrong number of arguments to a function known at compile time, or anything but one value to an alias ([§7.1](07-records-and-classes.md#calling-an-alias)) |
| E0206 | `_` used as a value |
| E0207 | a name defined twice: two top-level `fn`s or types, two fields, parameters, accumulators or type variables of one name, a name bound twice in a pattern |
| E0208 | `?` directly inside a comprehension |

E0202 is retired: rebinding a name in the same scope is allowed.

### Limits (E03xx)

| Code | Meaning |
|------|---------|
| E0301 | a limit of the bytecode: more than 255 captured variables, or too many registers, constants, jumps or literal elements in one function |

### Types and arguments (E04xx)

| Code | Meaning |
|------|---------|
| E0401 | a literal that does not match its annotation (`let x: int = none`, `s->split(5)`, `fn f() -> int = 'a'`), also a list, tuple or dict literal made only of literals (`let d: dict<str, bool> = {'one': 3}`) |
| E0402 | an unknown type name |
| E0403 | a malformed type: the wrong number of type arguments (`list<int, int>`, `tree` without `<T>`) |
| E0404 | a value whose type is known and can never match its annotation: an argument and its parameter, a `let` and its type, a result of a fn or lambda and its declared result, a default and its parameter; or a function that does not fit a function type. Of a list, tuple or dict literal, each entry is checked too, against the type of the elements, keys or values, also in nested literals (`{name: 3}` for a `dict<str, bool>`); an empty literal fits every list or dict. Also an argument of a generic call whose type variables the expected type fixes (`f(dict([('a', len(s))]))` where `f` takes a `dict<str, bool>`, §5.3) |
| E0410 | a `fn` parameter or result, or a field, without a type annotation |
| E0421 | a parameter with a default passed by position (defaults are keyword-only) |
| E0422 | keyword arguments to a function whose signature is not known at compile time |
| E0423 | a required parameter after one with a default |
| E0424 | an unknown keyword argument (also to an alias), or a required parameter or accumulator passed by name |
| E0425 | the same keyword argument or field given twice |

### Modules (E05xx)

| Code | Meaning |
|------|---------|
| E0501 | a module that cannot be found or read |
| E0502 | modules that import each other in a circle |
| E0503 | a name after `::` or in `from … import` that does not exist or is not `pub` |
| E0504 | an import collision: two modules of one name, a module named like a built-in type, an imported name that already exists |
| E0505 | a module used as a value |
| E0506 | an expression line (or other statement) in an imported file |
| E0507 | a name before `::` that is neither a built-in type nor an imported module |
| E0508 | a function that needs something the target of the program does not have ([§9.14](09-standard-library.md#914-what-a-build-offers)) |
| E0509 | something other than the declaration of a function in the interface file of a Rust application, or a type that cannot cross |

### Overloads and patterns (E06xx)

| Code | Meaning |
|------|---------|
| E0601 | versions of an overload whose parameters differ in name, order or defaults |
| E0602 | versions of an overload that accept the same arguments, or overlap ambiguously |
| E0603 | `overload fn` without a plain `fn` of its name above it, or inside a block |
| E0604 | a `match` arm or clause that can never run, because an earlier one takes all its values |
| E0605 | the wrong number of patterns in a clause |
| E0606 | a malformed text pattern, such as two holes without text between them |

### Types made by `def` (E07xx)

| Code | Meaning |
|------|---------|
| E0701 | a type that contains itself without end (`def a as a \| int`) |
| E0702 | `self` outside of a method, or declared as a parameter |
| E0703 | a field or method that a value of the known type does not have |
| E0704 | wrong arguments of a record constructor: positional, unknown or missing fields, a misplaced `**`, the constructor used as a value |
| E0705 | a method named like a special method (`len`, `iter`, `str`, `[]`, `<`, …) whose shape does not fit ([§7.5](07-records-and-classes.md#75-special-methods)) |

### Decorators (E08xx)

| Code | Meaning |
|------|---------|
| E0801 | an own call in a `@tail` function that is not a tail call |
| E0802 | an own call that is not a tail call and does not name every accumulator |
| E0803 | an unknown, repeated or misplaced decorator, also one on a version of an overload |
| E0804 | a malformed `@acc`: no accumulators, one without a start value, or one named `_` |

### State (E09xx)

| Code | Meaning |
|------|---------|
| E0901 | a malformed or misplaced `@state`: `keep` not an int from 0 to 1024, an unknown argument, on an alias, or on a type with a field named `current`, `previous` or `stack` ([§11.1](11-states-and-loops.md#111-state-values-state)) |
| E0902 | `.previous` of a state whose type keeps no older value (`keep=0`) |
| E0903 | a wrong `set`/`immediate_set`: an unknown field, a positional argument, a field given twice, `**` of a value of another type, `immediate_set` outside of a loop, or a binding in a loop that hides its state |
| E0904 | a new state made by `set` outside of a loop and dropped |
| E0905 | `state<X>` where `X` is not a type with `@state` |
| E0906 | `with` of a value that is not a state ([§11.2](11-states-and-loops.md#112-loops-with-and-defer)) |
| E0907 | `defer` outside of a `with` loop, or in a fn written inside one |
| E0908 | a malformed `defer`: an option other than `after=`, `key=` and `when=`, an option given twice or without a name, `after=` together with `when=`, or work for `when=` that is no function |
| E0909 | `on` that is not directly in the body of a `with` (in an `if`, `match`, fn, other `on`, or outside of a loop) |
| E0910 | `defer` directly in the body of a loop, outside of `on` blocks and deferred work: it would run every frame |
| E0911 | `on` of something that is not a field path of a state of the loop: not a state of the `with`, an unknown field, or a field of a value that is not a record |

## Runtime errors

| Code | Meaning |
|------|---------|
| R0101 | integer overflow |
| R0102 | division or modulo by zero |
| R0103 | a float that cannot become an int (`int(x)` of NaN, an infinity or a value out of range) |
| R0104 | an int power with a negative exponent |
| R0105 | a repetition (`s * n`, `xs * n`) whose result would be too large |
| R0201 | an operator on operands of the wrong types, or `.key` on a value that is no dict or record |
| R0202 | a call of a value that is not a function |
| R0203 | a condition (`if`, guard, `and`/`or`/`not` operand, `assert`) that is not a bool |
| R0204 | a value that does not match its type annotation |
| R0205 | values that have no order (`[1] < [2]`), or cannot be compared at all (functions) |
| R0206 | a built-in function, format or special method got (or returned) a value of the wrong kind |
| R0207 | the wrong number of arguments in a call the compiler could not check |
| R0208 | `?` on a value that is not a result |
| R0209 | no version of an overload accepts the arguments |
| R0210 | no arm of a `match` or clause of a function fits |
| R0211 | a method call on a value whose type has no such method |
| R0301 | calls nested too deeply: more than 200 000, or more than 200 through built-ins and special methods |
| R0302 | a top-level binding read (by a function) before its `let` has run |
| R0401 | an index out of range, a missing dict key, or an unknown field; also an unknown task or process number, or `task::first`/`next` of an empty list |
| R0402 | `unwrap` of `none` |
| R0403 | `unwrap` of an `err` |
| R0501 | reading or writing standard input/output failed, `tty::read_key` outside of `tty::raw`, input read in a task, or a task or background command that cannot start |
| R0502 | the build or the host does not offer what the program needs ([§9.14](09-standard-library.md#914-what-a-build-offers)) |
| R0601 | an `err` reached the top level ([§6.6](06-control-flow-and-errors.md#66-unhandled-errors)) |
| R0701 | a failed `assert` |
| R0801 | the run was stopped from outside (the debugger's Stop button) |
| R0901 | an internal error of the virtual machine; please report it |
| R1001 | the `commit` method of a `@state` type rejected a new value ([§11.1](11-states-and-loops.md#111-state-values-state)) |
| R1002 | a loop (`with`) changed its states for more than 100 frames in a row with no input, timer or task |
| R1003 | `set`, `immediate_set` or `defer` inside a `commit` hook or on a state whose loop has ended; a state of a loop changed outside of it; a `with` inside a running loop |
