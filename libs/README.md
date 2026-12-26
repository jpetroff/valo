# Extension libraries

Modules written in valo that are not part of the language. Each file `NAME.vl`
in this folder is one library. This guide also describes the standard modules
`env` and `tty`, which the libraries build on.

| Module | For |
|---|---|
| [`env`](#env-environment-variables) | environment variables (standard module) |
| [`tty`](#tty-the-terminal) | keys, raw mode, the size of the terminal, the width of a text (standard module) |
| [`term`](#term-colours-and-what-the-terminal-shows) | colours, and what the terminal shows |
| [`layout`](#layout-boxes-tables-and-columns) | boxes, tables, columns, wrapped and cut text |
| [`prompt`](#prompt-choosing-from-a-list) | choosing from a list with the keys |

## Contents

- [Importing a library](#importing-a-library)
- [`env`: environment variables](#env-environment-variables)
- [`tty`: the terminal](#tty-the-terminal):
  [`tty::width`](#ttywidth),
  [`tty::raw` and `tty::read_key`](#ttyraw-and-ttyread_key),
  [names of keys](#names-of-keys),
  [limits](#limits-of-tty)
- [`term`: colours and what the terminal shows](#term-colours-and-what-the-terminal-shows):
  [styles](#styles),
  [what is supported](#what-is-supported),
  [text with escape sequences](#text-with-escape-sequences),
  [asking](#asking),
  [limits](#limits-of-term)
- [`layout`: boxes, tables and columns](#layout-boxes-tables-and-columns):
  [`box`](#box), [`table`](#table), [`columns`](#columns), [`rule`](#rule),
  [`pad`, `cut`, `wrap`](#pad-cut-wrap),
  [limits](#limits-of-layout)
- [`prompt`: choosing from a list](#prompt-choosing-from-a-list):
  [keys](#keys),
  [what is drawn](#what-is-drawn),
  [without a terminal](#without-a-terminal),
  [a prompt without drawing it](#a-prompt-without-drawing-it),
  [limits](#limits-of-prompt)
- [Limits of all programs](#limits-of-all-programs)

A block of output below a program is all that it prints, without colours and in a
terminal that shows Unicode; `# →` is what a line prints. All programs are run by
`compiler/tests/guide.rs`. A longer one is `examples/rich.vl`.

## Importing a library

```valo
import term
import term as t
from term import red

print(term::red('a') + t::red('b') + red('c'))      # → abc
```

A bare name is searched in this order; the first hit wins:

1. standard modules (`fs`, `io`, `json`, `env`, `tty`, `tree`, `task`, `time`, `proc`). They and the names of
   built-in types (`str`, `list`, …) always win;
2. the folders of `--lib DIR`, in the order given:
   `valo main.vl --lib vendor --lib ../shared` (also `valo check`);
3. the folders of the environment variable `VALO_PATH`, a list like `PATH`
   (separated by `:`, on Windows by `;`);
4. `libs/` in the folder of the **main file** and in every folder above it.
   If the main file is a symlink, its target counts.

- In each folder the file is `NAME.vl`. Subfolders are not searched.
- The search starts at the main file also for imports inside of libraries and
  other modules. `import ./NAME` in a library is the file next to it.
- A file is one module, whether it is imported by name or by path: it runs once,
  and its types are the same.
- Not found: E0501, which lists the places.
- The language server and the debugger search the same way; they take `VALO_PATH`
  from their own environment and have no `--lib`.

Example, with `libs/greet.vl` next to `main.vl`:

```valo
# libs/greet.vl
pub fn hello(name: str) -> str = 'Hello {name}'
```
```valo
# main.vl
import greet

print(greet::hello('nas'))      # → Hello nas
```

## `env`: environment variables

| Function | Result |
|---|---|
| `env::get(name: str) -> str \| none` | the variable `name`; `none` if it is not set |
| `env::vars() -> dict<str, str>` | all variables |
| `env::set(name: str, value: str \| none) -> () ! err` | sets a variable for the program and the commands it starts; `none` removes it |

A variable that is set but empty is `''`. Bytes that are not UTF-8 become `�`. The
program's arguments, its pid, the working folder and `env::exit` are in
[§9.8 of the standard library](../docs/lang/09-standard-library.md#98-env-and-tty).
With `EDITOR=vi`:

```valo EDITOR=vi
import env

print(or_else(env::get('NO_SUCH_VARIABLE'), 'default'))     # → default
match env::get('EDITOR'):
    none ~> print('no editor')
    editor ~> print('the editor is {editor}')               # → the editor is vi
```

## `tty`: the terminal

| Function | Result |
|---|---|
| `tty::input() -> bool` | whether standard input is a terminal |
| `tty::output() -> bool` | whether standard output is a terminal |
| `tty::size() -> tuple<int, int> \| none` | (columns, rows) of the terminal that standard output is; `none` if it is none, or does not know its size |
| `tty::width(s: str) -> int` | terminal columns that `s` takes |
| `tty::raw<T>(f: () -> T ! err) -> T ! err` | calls `f` in raw mode and returns its result |
| `tty::read_key() -> str ! err` | waits for a key and returns its name; only inside of `tty::raw` |

`tty::size` asks the terminal at each call, so it sees a changed window.

### `tty::width`

Counts as a terminal shows the text: `日` and `😀` take 2 columns, combining
characters 0. Escape sequences and control characters take 0, also `\n` and `\t`:
split a text into lines first, and do not use tabs. `len(s)` counts characters
instead.

```valo
import tty

print(tty::width('日本'))                      # → 4
print(tty::width('\u{1b}[31mred\u{1b}[0m'))    # → 3
```

The width of an emoji made of several characters is the width of the whole
(`👨‍👩‍👧` is 2), so it can be less than the sum of its characters' widths. Terminals
do not agree on all of these.

### `tty::raw` and `tty::read_key`

```valo terminal
import tty

@tail
fn read(text: str) -> str | none ! err
    let key = tty::read_key()?
    match key:
        'enter' ~> ok(text)
        'esc' ~> ok(none)
        'ctrl-c' ~> err('interrupted')
        'space' ~> read(text + ' ')
        _ if len(key) == 1 ~> read(text + key)
        _ ~> read(text)

fn ask() -> str | none ! err
    print('Type, then Enter: ', end='')
    read('')

print(tty::raw(ask))        # after `a`, `b`, Enter
```
```text
Type, then Enter: ok('ab')
```

In raw mode keys arrive at once and are not shown. Ctrl+C, Ctrl+Z, Ctrl+S, … are
keys like any other: **code that calls `read_key` must handle `ctrl-c`**, or the user
cannot end the program. (A `with` loop over `tty::keys()` ends the program at Ctrl+C
by itself, unless it is opened with `tty::keys(ctrl_c=true)`.) Long work without reading keys cannot be interrupted.
`print` works as usual (`\n` starts a new line).

- `f` takes no arguments and returns `ok(…)` or `err(…)`. Pass a function by its
  name; a lambda can only hold one expression: `tty::raw(() => tty::read_key())`.
- The terminal is restored when `f` returns, with an ok, an err or a runtime
  error. Then the cursor is shown and colours are ended (`ESC[?25h ESC[0m`), if
  standard output is a terminal.
- `tty::raw` inside of `tty::raw` just calls its function.
- `io::read_line` and `tty::read_key` share one buffer: what the user types ahead
  is not lost. Keys that were not read are left to the next program.

| Error | When |
|---|---|
| `err('no raw mode: standard input is not a terminal')` | `tty::raw` without a terminal; `f` is not called. Standard *output* may be redirected |
| `err('input ended')` | `tty::read_key`, when the terminal was closed |
| `err('cannot read a key: …')`, `err('cannot restore the terminal: …')` | the system refused. An err that `f` returns is kept |
| runtime error R0501 | `tty::read_key` outside of `tty::raw` |
| runtime error R0206 | `f` did not return an ok or err |

### Names of keys

| Key | Name |
|---|---|
| a character (any UTF-8 character but space) | itself: `a`, `A`, `é`, `日`, `/` |
| space | `space` |
| Enter | `enter` |
| Tab, Shift+Tab | `tab`, `shift-tab` |
| Backspace, Delete | `backspace`, `delete` |
| arrows | `up`, `down`, `left`, `right` |
| Home, End, Page Up, Page Down | `home`, `end`, `pgup`, `pgdn` |
| Esc | `esc` |
| Ctrl and a letter | `ctrl-a` … `ctrl-z` |
| anything else: F1, Alt+x, Ctrl+Up, an answer of the terminal | `unknown` |

### Limits of `tty`

- Ctrl+I is `tab`, Ctrl+H is `backspace`, Ctrl+J and Ctrl+M are `enter`: terminals
  send the same bytes.
- Esc is recognised by a pause of a tenth of a second, so it arrives that much
  later. Esc and another key within that time are one `unknown` (it is Alt+key).
- Pasted text arrives as keys, one per character.
- `tty::read_key` has no timeout, and a changed window size is not a key.
- Raw mode needs Linux, macOS or another Unix.

## `term`: colours and what the terminal shows

```valo
import term

print(term::red('failed') + ' ' + term::bold('3 of 9'))
print((term::style('red') + term::style('bold'))->paint('both'))
print(term::on_blue(' {term::out.width} columns '))
```
```text
failed 3 of 9
both
 80 columns 
```

Every function returns a str. Where colours are not supported it returns its text
unchanged, so `print(term::red(x))` is `print(x)`, and no program needs to ask first.

### Styles

| Function | Result |
|---|---|
| `term::NAME(s: str) -> str` | `s` in a style; the names are in the next table |
| `term::rgb(s: str, r: int, g: int, b: int) -> str`, `term::on_rgb(…)` | `s` in / on a colour, each part 0–255 |
| `term::color256(s: str, n: int) -> str`, `term::on_color256(…)` | `s` in / on number `n` (0–255) of the 256 colours |
| `term::style(name: str) -> term::brush` | the style of that `NAME` |
| `b->paint(s: str) -> str` | `s` in the style `b` |
| `b + other -> term::brush` | both styles; of two colours the right one wins |

| Names | |
|---|---|
| colours | `black` `red` `green` `yellow` `blue` `magenta` `cyan` `white` `gray` |
| behind the text | `on_black` … `on_white` `on_gray` |
| other | `bold` `dim` `italic` `underline` `inverse` `strike` |

```valo
import term

let warn = term::style('black') + term::style('on_yellow') + term::style('bold')
print(warn->paint(' disk full '))
print(term::bold(term::rgb('orange', 255, 128, 0)))       # rgb and a style: nest them
print(['a', 'b'] |> map(term::red) |> map(s => '<{s}>'))
```
```text
 disk full 
orange
['<a>', '<b>']
```

- A name that `style` does not know is a runtime error, also without colours
  (`styles['rde']: missing key 'rde'`, `help: did you mean 'red'?`). So is a colour
  number outside 0–255.
- The text must be a str: `term::red('{n}')`. `''` stays `''`.
- **Nesting:** where a style inside of the text ends the outer one, the outer one
  starts again: in `red('a' + green('b') + 'c')` the `c` is red. This holds for the
  same colour, for bold and dim (which end together), and for text with escape codes
  from elsewhere, such as `ESC[0m` or `ESC[1;31m`.
- **Lines:** a style ends before each `\n` and starts again after it, so the lines of
  a styled text can be split, cut off or put into a box. An empty line gets no codes.
- With 256 or 16 colours, `rgb` and `color256` take the nearest colour. The 16 are
  compared as xterm shows them; a terminal's theme may differ. `color256` 0–15 are the
  16 colours themselves.

### What is supported

`term::out: term` is the terminal of standard output, as found when the program
starts. A `term` is a record:

| Field | Default | |
|---|---|---|
| `color: int` | `0` | 0 none, 1 = 16 colours, 2 = 256, 3 = RGB. 0 is also without bold, underline, … |
| `unicode: bool` | `false` | whether characters beyond ASCII (`─`, `✓`) can be shown |
| `width: int`, `height: int` | `80`, `24` | columns and rows |
| `interactive: bool` | `false` | whether standard input and output are both a terminal |

| Function | Result |
|---|---|
| `term(color=…, unicode=…, …) -> term` | one made by hand |
| `term::plain() -> term` | `term()`: plain text only |
| `term::detect() -> term` | a new look, e.g. after the window changed its size |
| `t->red(s)`, `t->style(name)`, … | the styles, `style`, `rgb`, `on_rgb`, `color256`, `on_color256`, `ask` and `strip` for this terminal, as methods |

Colours: the first rule that fits.

| Rule | `color` |
|---|---|
| `NO_COLOR` is not empty | 0 |
| `FORCE_COLOR` is `0` or `false` | 0 |
| `FORCE_COLOR` is `1`, `2` or `3` | that |
| `FORCE_COLOR` is anything else, not empty (`abc`, `true`, `4`), or `CLICOLOR_FORCE` is not empty and not `0` | what the last four rules give, but at least 1 |
| standard output is not a terminal | 0 |
| `TERM` is `dumb`, empty or not set | 0 |
| `COLORTERM` is `truecolor` or `24bit` | 3 |
| `TERM` contains `256color` | 2 |
| else | 1 |

- `unicode`: the first of `LC_ALL`, `LC_CTYPE`, `LANG` that is not empty names UTF-8, and
  `TERM` is not `linux`. It does not depend on a terminal.
- Size: `tty::size()`, else `COLUMNS` and `LINES` (each if it is a number above 0), else
  80 × 24.

```valo
import term

if term::out.unicode: print('──')
else: print('--')

fn report(t: term) -> str = t->bold('3 of 9') + ' ' + t->red('failed')
print(report(term::out))
print(report(term::plain()))
```
```text
──
3 of 9 failed
3 of 9 failed
```

**To force support**, for a test: outside of the program `FORCE_COLOR=1` (and
`NO_COLOR` not set, `LANG=en_US.UTF-8`, `COLUMNS=40`), which acts on `term::out` and all
`term::…` functions. Inside of it make a `term`, which acts on its methods only:

```valo
import term

let t = term(color=1, unicode=true, width=40)
assert t->red('x') == '\u{1b}[31mx\u{1b}[39m'
assert term::strip(t->red('x')) == 'x'
let x = term::detect(input=false, output=true, size=(20, 5), var=k => get({'TERM': 'xterm'}, k))
print(x)      # → term(color=1, unicode=false, width=20, height=5, interactive=false)
```

`term::detect(input: bool, output: bool, size: (int, int) | none, var: str -> str | none)`
takes each source by name; the defaults are `tty::input()`, `tty::output()`,
`tty::size()` and `env::get`.

### Text with escape sequences

These do not depend on the terminal.

| Function | Result |
|---|---|
| `term::strip(s: str) -> str` | `s` without escape sequences (those that `tty::width` does not count) |
| `term::pieces(s: str) -> list<str>` | the escape sequences and the text between them, in order; a sequence starts with `\u{1b}`. Joined they are `s` |
| `term::lines(s: str) -> list<str>` | `s` split at `\n`; styles that are open at the end of a line are closed there, and opened again in the next one |
| `term::open_codes(s: str) -> str` | what opens the styles again that are open at the end of `s` |
| `term::close_codes(s: str) -> str` | what closes them |

To break a text in two, at a place that is not inside of an escape sequence:

```valo
import term

fn v(s: str) -> str = s \/ ('\u{1b}', '^')

let a = '\u{1b}[1mone \u{1b}[31mt'
let b = 'wo\u{1b}[0m three'
print(v(a + term::close_codes(a)))        # → ^[1mone ^[31mt^[39m^[22m
print(v(term::open_codes(a) + b))         # → ^[1m^[31mwo^[0m three
print(map(term::lines(a + '\n' + b), v))  # → ['^[1mone ^[31mt^[39m^[22m', '^[1m^[31mwo^[0m three']
print(map(term::pieces(a), v))            # → ['^[1m', 'one ', '^[31m', 't']
```

`close_codes` ends each style by its own code, never by `ESC[0m`.

### Asking

`term::ask(question: str, default: str = '') -> str | none` prints the question and reads
a line: the line as it was typed, `default` if it is empty, `none` at the end of the
input (Ctrl+D). It works without a terminal too.

```valo terminal
import term

match term::ask('Name?', default='nas'):
    none ~> print('no answer')
    name ~> print('hello {name}')
```
```text
Name? [nas] pi
hello pi
```

### Limits of `term`

- `term::out` does not change when the window does; use `term::detect()`.
- Only styles are followed over line ends, not links (`ESC]8;…`). `ESC[4:0m` (no
  underline) is not understood as an end.
- `strip` keeps control characters that are not escape sequences, such as `\r`.
- On Windows `TERM` is usually not set, so there are no colours without `FORCE_COLOR`.
- `TERM=dumb` switches off colours, not `interactive`.

## `layout`: boxes, tables and columns

```valo
import layout
import term

let rows = [['nas', '91%', term::red('full')], ['pi', '3%', '日本']]
print(layout::table(rows, head=['host', 'used', 'note'], align=['<', '>']))
```
```text
┌──────┬──────┬──────┐
│ host │ used │ note │
├──────┼──────┼──────┤
│ nas  │  91% │ full │
│ pi   │   3% │ 日本 │
└──────┴──────┴──────┘
```

Every function returns a str, lines with `\n` between them and none at the end, and
does nothing else. Optional parameters are passed by name.

| Function | Result |
|---|---|
| `box(text: str, title: str = '', border: str = …, pad: int = 1, width: int = 0)` | `text` in a border |
| `table(rows: list<list<any>>, head: list<any> = [], align: list<str> = [], border: str = …, max: int = 0)` | a table |
| `columns(rows: list<list<any>>, widths: list<int>, gap: int = 2, overflow: str = 'wrap', max: int = 0)` | columns without a border |
| `rule(title: str = '', width: int = 0, border: str = …)` | a line, with a title in it |
| `pad(s: str, n: int, align: str = '<')` | every line filled with spaces to `n` columns |
| `cut(s: str, n: int, mark: str = …)` | every line shortened to `n` columns |
| `wrap(s: str, n: int)` | the text in lines of at most `n` columns |

For all of them:

- **Widths** are terminal columns, as `tty::width` counts them: styles, `日本` and emoji
  line up. Nothing is split inside of an escape sequence, or of a character with its
  accents, or of an emoji made of several characters.
- **Styles** that are open at the end of a line are closed there, and opened again in the
  next one, also in `pad` and in titles.
- **Width 0** (`width`, `max`, and an entry of `widths`) means as wide as needed; for
  `rule` the width of the terminal, `term::out.width`. A width that is too small or
  negative is no error: a text gets at least one column, so the result is then wider
  than asked for.
- **Cells** are of any type, and shown as `print` shows them (`none` is `none`). Texts and
  titles must be strs. A `\n` starts a new line, also in a cell; in a title it is a space.
  Tabs become four spaces, and `\r` is removed.
- **Borders:** `round` `square` `double` `heavy` `ascii` `none`. Without `border=` it is
  `round` for `box` and `square` for `table` and `rule`, but `ascii` if `term::out.unicode`
  is false. A border that is named is always used.
- What is cut off ends with `…`, or `~` if `term::out.unicode` is false; `mark=` sets it for
  `cut`. A character of two columns that has only one becomes this mark.
- An unknown border, alignment or overflow is a runtime error (`borders['rund']: missing
  key 'rund'`, `help: did you mean 'round'?`).

### `box`

```valo
import layout

print(layout::box('3 of 9 disks\nare full', title='Disks'))
print(layout::box('the quick brown fox', width=15, border='double', pad=2))
```
```text
╭─ Disks ──────╮
│ 3 of 9 disks │
│ are full     │
╰──────────────╯
╔═════════════╗
║  the quick  ║
║  brown fox  ║
╚═════════════╝
```

- All lines have the same width. With `width` it is that (at least the border, `pad` and
  one column), and the text is wrapped. Without, the box is as wide as its longest line or
  its title, also if that is wider than the terminal: `width=term::out.width` prevents it.
- A title that is too long for `width` is cut; below 5 columns between the corners it is
  left out.
- `border='none'` draws nothing: `pad` is on both sides, and the title is the first line.

### `table`

```valo
import layout

let rows = [[1, 'the quick brown fox'], [20, 'a']]
print(layout::table(rows, head=['n', 'text'], align=['>'], max=20))
print(layout::table(rows, border='none'))
```
```text
┌────┬─────────────┐
│  n │ text        │
├────┼─────────────┤
│  1 │ the quick   │
│    │ brown fox   │
│ 20 │ a           │
└────┴─────────────┘
1   the quick brown fox
20  a                  
```

- `align` has `<`, `^` or `>` for each column, also for its head; a missing one is `<`.
- Rows may have different lengths; missing cells are empty. The longest row (or `head`)
  decides how many columns there are. Without any the table is `''`.
- With `max` the widest columns give way until the table fits, down to one column each, and
  their text is wrapped.
- All lines have the same width: with `border='none'` the last column is filled with
  spaces too. There are no lines between rows.

### `columns`

```valo
import layout

let rows = [['nas', 'raid of two disks', 'ok'], ['printer', 'no paper', 'needs a new tray']]
print(layout::columns(rows, [0, 10]))
print(layout::columns(rows, [5, 10], gap=1, overflow='cut', max=28))
```
```text
nas      raid of     ok
         two disks
printer  no paper    needs a new tray
nas   raid of t… ok
prin… no paper   needs a ne…
```

- `widths` are those of all columns but the last one, which is free: its text is written as
  it is, and never filled. A row ends at its last text, so there are no spaces at the end
  of a line (but those of a text).
- With `max` the last column ends there (it has at least one column).
- `overflow='wrap'` continues a text that is too wide in further lines of its column, `'cut'`
  shortens each of its lines. Both leave `\n` alone.
- A row may have fewer cells, but more than `len(widths) + 1` are a runtime error
  (`assertion failed: len(row) <= len(widths) + 1`).

### `rule`

```valo
import layout

print(layout::rule(title='Disks', width=20))
print(layout::rule(width=20, border='double'))
```
```text
─ Disks ────────────
════════════════════
```

A title that is too long is cut; below 5 columns it is left out. A negative width is `''`,
`border='none'` draws spaces.

### `pad`, `cut`, `wrap`

```valo
import layout

print('[' + layout::pad('日本', 6, align='^') + ']')
print(layout::cut('the quick brown fox', 10))
print(layout::cut('the quick brown fox', 10, mark='...'))
print(layout::wrap('the quick brown fox', 10))
```
```text
[ 日本 ]
the quick…
the qui...
the quick
brown fox
```

- `pad` leaves a wider line as it is. With `^` an odd space is on the right.
- `cut` gives an empty line if `n` is below 1, and no mark if the mark does not fit.
- `wrap` breaks at spaces, which go at the break; other spaces stay, also in front of the
  first word. A word wider than `n` is broken. `n` below 1 counts as 1.

### Limits of `layout`

- `border` and the mark follow `term::out`, not a `term` made by hand; pass `border=`
  and `mark=` for that.
- Only spaces are places to break: not `-`, `/` or a no-break space, and `日本語` is one word.
- Links (`ESC]8;…`) are not closed at the end of a line, and stay open when `cut` removes
  their end. Escape sequences that move the cursor, or that are not complete, break the
  layout.
- Terminals do not agree on the width of all emoji ([`tty::width`](#ttywidth)).
- Speed: a table of 1000 rows and 5 columns takes about 20 ms.

## `prompt`: choosing from a list

```valo terminal
import prompt

def host as
    name: str
    port: int = 22

let hosts = [host(name='nas'), host(name='pi', port=2222), host(name='mac')]
match prompt::select('Host?', hosts, show=h => h.name)?:
    none ~> print('nothing chosen')
    h ~> print('{h.name}:{h.port}')
let disks = prompt::multiselect('Disks?', ['a', 'b', 'c', 'd'], marked=[0, 2])?
print(disks)
```

The first prompt, after `down`:

```text
Host?
  nas
❯ pi
  mac
↑↓ move · enter choose · esc cancel
```

The second one:

```text
Disks?
❯ ◉ a
  ◯ b
  ◉ c
  ◯ d
↑↓ move · space mark · a all · enter accept · esc cancel
```

At the end the frame is replaced by one line, as `Host? pi` or `Host? (cancelled)`:

```text
Host? pi
pi:2222
Disks? a, c
['a', 'c']
```

| Function | Result |
|---|---|
| `select<T>(question: str, items: list<T>, show: T -> str = …, height: int = 10, start: int = 0) -> T \| none ! err` | the chosen item |
| `multiselect<T>(question: str, items: list<T>, show: T -> str = …, height: int = 10, start: int = 0, marked: list<int> = []) -> list<T> \| none ! err` | the marked items, in the order of `items` |

| Result | When |
|---|---|
| `ok(item)`, `ok([item, …])` | Enter; `ok([])` if nothing is marked |
| `ok(none)` | Esc; at once and without any output if there are no items |
| `err('interrupted')` | Ctrl+C. With `?` the program ends (exit code 1) |
| `err('input ended')` | the input ended |
| another err | from [`tty::raw`](#ttyraw-and-ttyread_key): the system refused |

- `show` makes the text of an item; without it that is `str(x)`. It is called once for each
  item, before anything is drawn, so an error in it leaves nothing behind.
- `height` is how many items are shown at most, `start` the index of the item the cursor is
  on at first. A `height` below 1 is 1, a `start` outside is the nearest item, and indices in
  `marked` that are outside are ignored.
- A text is shown in one line: a `\n` becomes a space, and what is too long is cut. Styles
  stay. Other escape sequences and control characters are left out.
- If an item can be `none`, `select` gives `ok(none)` for it and for Esc. Choose an index
  instead: `select(q, range(len(xs)), show=i => str(xs[i]))`.

### Keys

| Key | |
|---|---|
| `up` or `k`, `down` or `j` | move by one |
| `pgup`, `pgdn` | move by as many as are shown |
| `home`, `end` | move to the first, the last |
| `enter` | choose; in a multiselect accept what is marked |
| `space` | multiselect: mark or unmark |
| `a` | multiselect: mark all; if all are marked, none |
| `esc` | `ok(none)` |
| `ctrl-c` | `err('interrupted')` |

The cursor stops at the ends. Other keys do nothing.

### What is drawn

| | Unicode | else |
|---|---|---|
| cursor | `❯` | `>` |
| marked, not marked | `◉` `◯` | `[x]` `[ ]` |
| more items above, below | `↑ 3 more` `↓ 3 more` | `^ 3 more` `v 3 more` |

- The question, at most `min(height, rows - 3)` items (at least one), and the keys. A window
  of 2 rows does not show the keys, one of 1 row only an item.
- Every line is cut to the columns of the terminal less one. The number of items above
  stands after the question and is left out if there is no room for it.
- The frame is drawn at each key, for the size that the window then has.

The escape sequences, all that a prompt writes:

| Sequence | Meaning | Written |
|---|---|---|
| `ESC[?25l` | hide the cursor | at the start |
| as many spaces as columns, `\r` | to the next line, if the cursor is not at the start of one | at the start |
| `ESC[nA` | `n` lines up, to the first line of the frame; not written for 0 | before each frame but the first |
| `ESC[2K` | erase the line | before each line |
| `\n` | to the next line (it scrolls the window in its last row) | between lines, and after the last frame |
| `ESC[J` | erase all below | after the last line of a frame |
| `\r` | to the start of the line: between keys the cursor is at the start of the last line | after each frame but the last |
| `ESC[1m` `ESC[2m` `ESC[36m`, `ESC[22m` `ESC[39m` | bold question, dim keys, cyan item; their ends (`term`) | if there are colours |
| `ESC[?25h` | show the cursor | at the end |
| `ESC[0m` | end all styles (`tty::raw`) | at the end |

A frame is one `print`. Which keys there are: [Names of keys](#names-of-keys).

### Without a terminal

If standard input or output is not a terminal, or `TERM` is `dumb`, empty or not set, the
items are numbered and a line is read:

```valo TERM=dumb terminal
import prompt

print(prompt::select('Host?', ['nas', 'pi']))
```
```text
Host?
  1) nas
  2) pi
Number (empty: none): 2
ok('pi')
```

| Line | `select` | `multiselect` |
|---|---|---|
| `2` | that item | that item |
| `1,3` or `3 1` | asks again | these items |
| empty, or only spaces | `ok(none)` | those in `marked`; `ok([])` without |
| anything else, a number outside | asks again | asks again |
| end of the input | `err('input ended')` | `err('input ended')` |

Ctrl+C ends the program there, as always. A multiselect cannot be left with `ok(none)`, nor
with nothing marked if `marked` is not empty.

### A prompt without drawing it

What a key does and what is shown are functions without effects, to test a prompt or to draw
it in another way:

| Function | Result |
|---|---|
| `new(question: str, labels: list<str>, multi: bool = false, height: int = 10, start: int = 0, marked: list<int> = []) -> state` | a prompt |
| `step(s: state, key: str) -> state` | after a key, named as by `tty::read_key` |
| `view(s: state, t: term) -> list<str>` | its lines in a terminal |
| `fit(s: state, t: term) -> state` | with `page` and `top` for the size of a terminal |

```valo
import prompt
import term

let t = term(width=40, height=6)
let s = prompt::new('Host?', ['nas', 'pi', 'mac', 'tv', 'hub'])
let s = reduce(['down', 'down', 'pgdn'], prompt::fit(s, t), prompt::step)
each(prompt::view(s, t), print)
print(prompt::step(s, 'enter').done)
print(prompt::view(prompt::step(s, 'enter'), t))
```
```text
Host?  ^ 2 more
  mac
  tv
> hub
up/down move, enter choose, esc cancel
chosen
['Host? hub']
```

A `state` is a record: `question`, `labels`, `multi`, `cursor` (an index), `marked` (a bool
for each item), `height`, `page` (how many are shown), `top` (the first of them) and `done`:
`''`, `'chosen'`, `'cancelled'`, `'interrupted'` or `'input ended'`. A prompt that is done
ignores keys, and its view is one line. `view` fits the prompt itself; call `fit` before
`step` so that `pgup`, `pgdn` and scrolling know the size.

### Limits of `prompt`

- A window that changes its size is drawn again at the next key only.
- If it becomes narrower, lines of the frame may be wrapped by the terminal. The next frame
  counts these rows, as most terminals do it (VTE, kitty, iTerm2, Windows Terminal, tmux).
  Those that cut lines off instead (xterm, the Linux console) do not have these rows: the
  frame is then drawn too high, over lines above it.
- Lines of the frame that a smaller window has scrolled out stay there.
- Text in front of the prompt on its line (`print('a', end='')`) stays, but only if the width
  of the terminal is known, and the window keeps its size.
- If the program is suspended from outside (SIGTSTP, SIGSTOP), the cursor stays hidden.
- `◉` and `◯` take two columns in some terminals with East Asian fonts.
- No search, no disabled items, no colours of its own choice.
- In `x=$(valo …)` the list of numbers and the question go into `x`, and nothing is seen.

## Limits of all programs

- **Output appears late.** What `print` writes is collected, and written out when it is
  about 8 KB, when a line or a key is read, at the end of `tty::raw`, and at the end of the
  program. So the message `checking …` in front of a long step is not seen before that step
  is done.
- All of it goes to standard output. `io::eprint(text)` writes to standard error.
- If SIGTERM, SIGINT, SIGHUP or SIGQUIT ends `valo` in raw mode or in a prompt, the terminal
  is restored first. After SIGKILL, which no program can notice, it stays raw and the cursor
  hidden: the command `reset` helps. So it does after a signal that ends an application that
  embeds Valo.
- Under the debugger there is no terminal and no input.
