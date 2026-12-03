# Rich print and terminal support (S35, milestones L0–L6)

Marks: **U** = chosen by the user, **D** = agent default, open to change at approval.

## Notes from the implementation (L0–L6 done 2026-12-01)
- Guide and limits: `libs/README.md`. Its programs run as tests (`compiler/tests/guide.rs`) instead of copied goldens.
- `DiskLoader` holds a `Libraries`, shared with the LSP. Libraries named like built-in types are never searched.
- `tty::read_key` outside `tty::raw` is R0501. `tty::raw` keeps its callback's err if restoring fails.
- `term`: unknown style name = runtime error; a style ends and restarts at each line break; type `term::brush`; helpers `lines`, `pieces`, `open_codes`, `close_codes`.
- `layout`: extra `max` on `columns`, `border` on `rule`, `mark` on `cut`; `~` instead of `…` without unicode.
- `prompt`: "n more" stands on the question and hint lines; the fallback is also used if `TERM` is `dumb`, empty or unset.
- Release binary: 3740848 → 3794096 bytes. Table of 1000 x 5 cells: 0.02 s.
- Open: `R0501 cannot read standard input: Broken pipe` is in fact the output flush before a read; MSRV 1.85 not tested; macOS, Windows not tested.

## Context
Valo programs can only `print` plain text and read whole lines. `libs/` is empty. We add an extension library, written in Valo, for colours, boxes/tables/columns and list selectors. `print` and `io::read_line` stay as they are.
Live output is **research only**, logged in `.memory`.

Three things block a pure-Valo library (checked on `target/release/valo`, 1cac238): no test for a terminal, no environment variables, no single-key input. So there is a small Rust part (**U**: `env` and `tty` with `rustix`), and the rest is Valo.

User decisions: library search path · `rustix` · Esc gives `ok(none)`, Ctrl+C gives `err('interrupted')`.

## How it is executed: one subagent per task, in sequence
L1 → L2 → L3 → L4 → L5 → L6. Each is a fresh `general-purpose` subagent started by the main session, never two at once.
L5 only reads code and writes one note, but needs L4's results, so it stays in sequence.

Every brief contains: this plan's section for the task, "Language limits" below, and the **syntax documentation so far** (`libs/README.md`, verbatim). Every task ends with
1. its part of `libs/README.md` (signatures, one runnable example each, limits), which is the input of the next task;
2. tests, written before the code; `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` clean;
3. a report: what was built, deviations, what the next task must know.

The main session reads the diff and re-runs the tests before it starts the next subagent. Commits: one per milestone on a branch `rich-print`, only if the user says so; no push.

## Language limits (tested; for all subagents)
Works: `\u{1b}`, `'─' * n`, `'{x:<10}'` (constant width, counts **characters**), `T | none ! err` with `ok(none)` patterns, generic fns with a lambda as keyword default, operators as methods (`bold + red`), `def` with methods + module fns of the same name, `@tail`/`@acc`, module-level `let` with effects, `a(**self, x=1)`, `(80, 24)` with `t[0]`.
Does not exist: tagged unions, or-patterns, tuple patterns, `let (a, b) =`, inline `elif` after `then`, a variable width in `{x:<{w}}`, block lambdas as call arguments (use a local `fn`), ~~`max`/`min`, `sort`~~, re-export of imports.
Resolved since by S36 (stage 7, `plan-stage-7.md`, X1–X5, 2026-12-03): prelude `head last sort min max` (`sort(xs, key=…)`); generic `def name<T, …> as` (records, classes, aliases; was E0009); built-ins and operators call special methods of records/classes (`str len iter contains get slice int float head last json`, `fn [](k)`, unary `fn -()`; wrong shape = E0705); std `tree` (rose tree) and fuller std `json` (`encode(…, sort_keys, ascii)`, `minify`, `indent`, path tools).
A module holds only `import`, `fn`, `def`, `let`. Optional parameters are keyword-only. A `pub fn print` in a module would hide the prelude's inside it: do not name one so.

## L0 Record (main session)
`.memory/decisions-syntax.md` Round 12 / **S35** (rules of L1–L4); this plan → `.memory/plan-stage-6.md`.

## L1 Runtime: library path, `env`, `tty`
**Library path (U).** `import term` searches: std module → `--lib DIR` (repeatable, `run` and `check`) → `VALO_PATH` (OS path list) → `libs/term.vl` in the folder of the main file and its parents. The first hit wins; std always wins. Same file by `./` and by name = same module (`Located::key`).
- `compiler/src/modules.rs`: new `Loader::library(&self, main: &Located, name) -> Option<Located>` (default `None`), called in `Walk::import` between the std lookup and `unknown_std`; `DiskLoader` gets `paths: Vec<PathBuf>`; E0501 lists the places searched.
- Callers of `DiskLoader`: `compiler/src/main.rs`, `compiler/src/diagnostic.rs` (test), `tooling/dap/src/session.rs`; `EditorLoader` in `tooling/lsp/src/server.rs`.

**Natives** (append to `NATIVES` in `vm/src/builtins.rs`; headers `compiler/src/std/env.vl`, `tty.vl`; `FILES` in `headers.rs`; all `effect: true` except `width`):

| Native | Meaning |
|---|---|
| `env::get(name) -> str \| none` | environment variable |
| `tty::input() -> bool`, `tty::output() -> bool` | is stdin / stdout a terminal (`std::io::IsTerminal`) |
| `tty::size() -> (int, int) \| none` | columns, rows (`tcgetwinsize`) |
| `tty::width(s) -> int` | terminal columns of `s`, escape sequences not counted (`unicode-width`, already in `Cargo.lock`) |
| `tty::raw(f: () -> T ! err) -> T ! err` | raw mode, `vm.call_value(f)`, **always** restored; err if not a terminal; nested = just calls `f` |
| `tty::read_key() -> str ! err` | next key; only inside `raw`; err at end of input |

- `vm/src/host.rs`: new `Host` methods `env`, `is_terminal`, `size`, `enter_raw`, `leave_raw`, `read_key`, with "no terminal" defaults. `StdHost`: real. `TestHost`: scripted `keys`, `env`, `size`. `DapHost`: no terminal, real `env`.
- `vm/src/tty.rs` (new): the key decoder, pure (`bytes -> key`), unit-tested; termios behind `#[cfg(unix)]`. Elsewhere: not a terminal.
- Raw mode: clear `ICANON ECHO ISIG IEXTEN IXON ICRNL`, **keep `OPOST`** (so `\n` still works). `ISIG` off: Ctrl+C is a key, so nothing dies with a broken terminal. A lone Esc is told from a sequence by a second read with `VMIN=0 VTIME=1` (no `poll`: it fails on macOS ttys).
- `leave_raw` also writes `ESC[?25h ESC[0m` and flushes. `Drop for StdHost` calls it (panics). `read_key` flushes output first.
- `StdHost` reads stdin through one own `BufReader<File>` (dup of fd 0), so `read_line` and `read_key` share a buffer.
- `Cargo.toml`: `rustix` 1.1 (`termios`, `stdio`) and `unicode-width` 0.2 for `vm`. MSRV 1.65 / 1.66, ours is 1.85. `unsafe_code = forbid` stays. Record the release binary size before and after.
- Tests: `golden.rs` learns `<name>.env` and sets `VALO_PATH` to `libs/`; goldens in `compiler/tests/golden/l1`; `compiler/tests/tty.rs` (Linux): real pty (`rustix` dev feature `pty`: `openpt`, `ioctl_tiocgptpeer`). It checks that termios is identical after success, err, runtime error and Ctrl+C.

Keys (the "command symbols" for input):

| Bytes | Name | Bytes | Name |
|---|---|---|---|
| `ESC[A` / `ESCOA` … `B C D` | `up down right left` | `\r`, `\n` | `enter` |
| `ESC[H`, `ESC[1~`, `ESCOH` / `ESC[F`, `ESC[4~`, `ESCOF` | `home` / `end` | `0x20` | `space` |
| `ESC[5~` / `ESC[6~` | `pgup` / `pgdn` | `\t`, `ESC[Z` | `tab`, `shift-tab` |
| `ESC[3~` | `delete` | `0x7f`, `0x08` | `backspace` |
| `ESC` alone | `esc` | `0x01`–`0x1a` | `ctrl-a` … `ctrl-z` |
| any UTF-8 character | itself | unknown sequence | `unknown` (swallowed whole) |

## L2 `libs/term.vl`: colour and support
```
import term
print(term::red('failed') + ' ' + term::bold('3 of 9'))
print((term::style('red') + term::style('bold'))->paint('x'))
let name = term::ask('Name?', default='nas')          # str | none, plain io::read_line inside
let off = term::plain()                               # every method returns its text unchanged
```
- `pub def term` with `color: int` (0 none, 1 = 16, 2 = 256, 3 = RGB), `unicode: bool`, `width: int`, `height: int`, `interactive: bool`. Methods and module fns of the same names; module fns use `pub let out = detect()`.
- Shortcuts: 8 colours + `gray`, `bold dim italic underline inverse strike`, `on_*`, `rgb`, `color256` (reduced to what the level allows), `style` with `+`, `strip`, `ask`.
- Nesting: an inner close code is replaced by close + open (tested), so `red('a' + green('b') + 'c')` keeps `c` red. Bold and dim share close code 22.
- Support, first match: `NO_COLOR` not empty → 0; `FORCE_COLOR` (0–3) / `CLICOLOR_FORCE`; stdout not a terminal → 0; `TERM` `dumb` or unset → 0; `COLORTERM` `truecolor|24bit` → 3; `TERM` has `256color` → 2; else 1. `unicode`: `LC_ALL`/`LC_CTYPE`/`LANG` has utf-8 and `TERM` is not `linux`. Size: `tty::size()`, then `COLUMNS`/`LINES`, then 80 × 24.
- Without support every shortcut returns plain text, so `print(term::red(x))` equals `print(x)`.
- Goldens: one per rule, via `.env`; nesting; `strip`; `ask` with input, empty line and end of input.

## L3 `libs/layout.vl`: boxes, tables, columns
All pure, returning `str` (lines joined by `\n`), so callers `print` them. Widths use `tty::width`, so colour codes, CJK and emoji line up.

| Function | Result |
|---|---|
| `box(text, title='', border='round', pad=1, width=0)` | borders `round square double heavy ascii none`; `ascii` when not `unicode` |
| `table(rows, head=[], align=[], border='square', max=0)` | columns as wide as their content; `align` per column `'<' '^' '>'` |
| `columns(rows, widths, gap=2, overflow='wrap')` | `widths` has n−1 entries; the rightmost column is free, its text is never padded |
| `rule(title='', width=0)`, `pad(s, n, align='<')`, `cut(s, n)`, `wrap(s, n)` | helpers; `cut` ends with `…` |

`overflow`: `'wrap'` continues on further lines in the same column, `'cut'` shortens. `cut` and `wrap` never split an escape sequence and close open styles at each line end. Colour reset codes come from `term`.
Goldens: empty input, rows of different lengths, text wider than its column, coloured cells, `日本`, emoji, newline in a cell, `ascii`, width 0 and 1.

## L4 `libs/prompt.vl`: selectors
```
import prompt
match prompt::select('Host?', hosts, show=h => h.name, height=8)?:
    none ~> print('nothing chosen')
    h ~> print(h.name)
let picked = prompt::multiselect('Disks?', disks, marked=[0, 2])?     # list<disk> | none
```
- `select<T>(question, items: list<T>, show=x => str(x), height=10, start=0) -> T | none ! err`; `multiselect` the same with `marked: list<int>`, result `list<T> | none ! err`.
- Keys: `↑ ↓` (also `k j`), `home end`, `pgup pgdn` move (no wrap-around); `enter` confirms. Multiselect: `space` toggles, `a` all/none. `esc` → `ok(none)`, `ctrl-c` → `err('interrupted')` (**U**). No items: `ok(none)` at once.
- Scrolling: at most `min(height, rows - 3)` items, the cursor stays inside (`top = clamp(top, cursor - height + 1, cursor)`, tested); `↑ n more` / `↓ n more` at the edges. The size is read again at each key.
- Pure core, also the base for live output later: `step(state, key) -> state` and `view(state, term) -> list<str>`; only `run` does io: `tty::raw` + a `@tail` loop.
- Drawing: `ESC[?25l`; then per frame `ESC[{n-1}A \r`, each line `ESC[2K` + text cut to `width - 1`, rest `ESC[J`. At the end the frame is replaced by one line `Host? nas`, then `ESC[?25h`. No alternate screen. One `print` per frame.
- Not interactive (`tty::input()` and `tty::output()` not both true): numbered list, `io::read_line`: `2` or `1,3`. Wrong input asks again; empty line = `ok(none)` / the marked ones; end of input = `err('input ended')`. Known limit: no prompts in `$(…)`, as Valo cannot print to stderr.
- Goldens: `step`/`view` fed with key lists, fallback via `.stdin`. Pty tests: ↓ ↓ enter, space, scroll past the cap, resize, esc, ctrl-c, long labels, terminal restored.

## L5 Live output: research only → `.memory/considerations-live-output.md`
No code. Connects to S33 and `considerations-reactive-state.md` (`with … on`, `screen->draw()`, `tui::script`); must not contradict its locked points L1–L7. Questions to answer, each with options, a recommendation and evidence (run / web source / design only):
1. **Event sources**: keys, timer, resize, child process, file. What `Host` needs (`wait(sources, timeout)`, clock); threads + channel or `poll`/`mio`. `Value` is `Rc`, so values cannot cross threads.
2. **Futures/streams**: coroutine = saved frames. `call_value` nests `execute`, so a wait inside a `map` callback cannot be suspended. Which natives must become resumable or be rejected?
3. **Async methods**: coloured (`async`) or by position (S33 point 5); cancellation, `?`, restoring the terminal.
4. **Context**: how `term`/`screen` reaches nested fns (`@needs`) without a global.
5. **Drawing**: line diff, synchronized output `ESC[?2026h/l`, inline or alternate screen, output from `print` while a frame is up, frame rate, output that is not a terminal.
6. **Valo code**: spinner, progress bar, two parallel bars, log tail + selector, each written with S33 blocks and with a plain callback `live(f)`. What works today with a blocking loop (`read_key` with a timeout)?
7. What of L1–L4 is reused; order of milestones; open decisions for the user.

Prior art: Rich `Live`, Textual, Ink, Bubble Tea, Ratatui, indicatif, Mosaic (parts already in `.memory/research-reactive-state/web/`).

## L6 Documentation and tooling
`libs/README.md` final pass (one page per module, examples run as goldens), `examples/rich.vl`, `docs/lang/syntax.md` + `grammar.md` (imports, `env`, `tty`), `docs/04` (*Modules*), `docs/07` (*The host*), `docs/09` (`--lib`, `VALO_PATH`), `docs/10` (`.env`, pty tests), root `README.md`, `tooling/vscode/samples/showcase.vl`. LSP: hover and go-to-definition through a library import.

## Risks
- A `libs/` folder in some parent is found by accident: `--lib` and `VALO_PATH` come first; E0501 and traces show the full file name.
- SIGTERM/SIGKILL during raw mode leave the terminal raw (no signal handler without `unsafe` or another crate): documented, `reset` helps.
- New natives shift global slots in snapshots; only numbers may change.
- Speed of layout in pure Valo: measure a 1 000-row table in L3; a native only if it takes over 1 s.

## Verification
1. Per task: `cargo test --workspace`, clippy, fmt; every row of the tables above has a golden or pty test.
2. By hand at the end (`cargo run --bin valo -- run examples/rich.vl`): in a terminal, `| cat`, `NO_COLOR=1`, `TERM=dumb`, 20 columns wide; then `stty -a` before = after, also after Ctrl+C and a runtime error.
3. `import term` from another folder with `--lib`, `VALO_PATH` and parent search; LSP shows no error for it.
4. `print` and `io::read_line` goldens are unchanged.
