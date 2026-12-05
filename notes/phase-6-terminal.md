# Phase 6 — Extension libraries and terminal support

Status: **done** 2026-12-01 (commits `f4d07dc`, `1b9eeb9`). Source: `plan-stage-6.md`. Rules: `decisions.md` S35 (Round 12). Live output (L5) was research only → `considerations/live-output.md`, `phase-8-backlog.md` 8.7.
Marks: **U** user, **D** agent default. Library guide and limits: `libs/README.md` (its programs run as tests in `compiler/tests/guide.rs`).

## Context and decisions
- Blockers for a pure-valo library: no terminal test, no env vars, no single-key input → small Rust part (**U** std `env`, `tty` via `rustix`), rest in valo. `print`/`io::read_line` unchanged (**U**).
- **U** `libs/` = extension libraries in valo, separate from std modules. **U** bare `import name` also searches a library path; **D** order: std module → `--lib DIR` (repeatable, `run`/`check`) → `VALO_PATH` (OS path list) → `libs/<name>.vl` beside the main file and in its parents; first hit wins, std always wins; same file by `./` and by name = same module (`Located::key`). Libraries named like built-in types never searched.
- **D** raw mode is a callback `tty::raw(f)` that always restores (`with`, S33, may replace it); `ISIG` off, `OPOST` on.
- **U** `prompt::select`/`multiselect`: Esc → `ok(none)`, Ctrl+C → `err('interrupted')`; multiselect Space toggles, Enter confirms, arrows move.
- Execution model: one fresh subagent per step in sequence; each step ends with its part of `libs/README.md`, tests written first, `make ci`, report; main session reviews diff before the next. Commits only on user request; no push.
- Language limits at the time (for library authors): works — `\u{1b}`, `'─' * n`, `'{x:<10}'` (constant width, counts characters), `T | none ! err` with `ok(none)` patterns, generic fns with a lambda keyword default, operators as methods, `def` + same-name module fns, `@tail`/`@acc`, module-level `let` with effects, `a(**self, x=1)`, tuples `t[0]`. Missing — tagged unions, or-patterns, tuple patterns, `let (a, b) =`, inline `elif` after `then`, variable width `{x:<{w}}`, block lambdas as call args (use local `fn`), re-export of imports (`max/min/sort` added in 7.1). A module holds only `import fn def let`; optional params keyword-only; a `pub fn print` in a module hides the prelude's there.
- Risks: accidental `libs/` in a parent (mitigated: `--lib`/`VALO_PATH` first, full file names in E0501/traces); SIGTERM/SIGKILL in raw mode leave the terminal raw (no handler without `unsafe`/crate; documented, `reset`; see live-output decision 8: `signal-hook`); new natives shift snapshot slots; layout speed (native only if a 1000-row table > 1 s; measured 0.02 s for 1000×5).

## 6.1 runtime-env-tty (L0, L1) — done
Goldens: `modules/library-path`, `std/env-tty`.
- L0: S35 recorded.
- `Loader::library(main, name)` called in `Walk::import` between std lookup and `unknown_std`; `DiskLoader` holds `Libraries` (shared with LSP); E0501 lists places searched.
- Natives (headers `std/env.vl`, `std/tty.vl`; `effect: true` except `width`):

| native | meaning |
|---|---|
| `env::get(name) -> str \| none` | environment variable |
| `tty::input()`, `tty::output() -> bool` | stdin/stdout is a terminal (`IsTerminal`) |
| `tty::size() -> (int, int) \| none` | columns, rows (`tcgetwinsize`) |
| `tty::width(s) -> int` | terminal columns, escapes not counted (`unicode-width`) |
| `tty::raw(f: () -> T ! err) -> T ! err` | raw mode around `call_value(f)`, always restored; err if not a terminal; nested = just calls `f`; keeps `f`'s err if restoring fails |
| `tty::read_key() -> str ! err` | next key; only inside `raw` (else R0501); err at end of input |

- Host methods `env is_terminal size enter_raw leave_raw read_key` with "no terminal" defaults; `StdHost` real, `TestHost` scripted (`keys`, `env`, `size`), `DapHost` no terminal + real env. `vm/src/tty.rs`: pure key decoder (unit-tested); termios `#[cfg(unix)]`, elsewhere not a terminal.
- Raw mode clears `ICANON ECHO ISIG IEXTEN IXON ICRNL`, keeps `OPOST`; lone Esc vs sequence by a second read `VMIN=0 VTIME=1` (no `poll`: fails on macOS ttys). `leave_raw` writes `ESC[?25h ESC[0m` + flush; `Drop for StdHost` calls it; `read_key` flushes output first. stdin through one `BufReader<File>` (dup of fd 0) shared by `read_line`/`read_key`.
- Keys: `ESC[A/B/C/D` (and `ESCO…`) `up down right left` · `\r`,`\n` `enter` · `ESC[H`/`ESC[1~`/`ESCOH` `home`, `ESC[F`/`ESC[4~`/`ESCOF` `end` · `0x20` `space` · `ESC[5~`/`ESC[6~` `pgup`/`pgdn` · `\t` `tab`, `ESC[Z` `shift-tab` · `ESC[3~` `delete` · `0x7f`/`0x08` `backspace` · lone `ESC` `esc` · `0x01–0x1a` `ctrl-a…ctrl-z` · UTF-8 char itself · unknown sequence `unknown` (swallowed whole).
- Deps: `rustix` 1.1 (`termios`, `stdio`; dev `pty`), `unicode-width` 0.2. Release binary 3740848 → 3794096 bytes. Tests: golden `.env` files, `VALO_PATH` = `libs/`; `compiler/tests/tty.rs` (Linux pty): termios identical after success, err, runtime error, Ctrl+C.

## 6.2 terminal-libraries (L2, L3, L4) — done
Goldens: `libs/term`, `libs/layout`, `libs/prompt`.
- **`libs/term.vl`** (L2): `pub def term` (`color` 0 none/1 16/2 256/3 RGB, `unicode`, `width`, `height`, `interactive`), methods + same-name module fns over `pub let out = detect()`. Shortcuts: 8 colours + `gray`, `bold dim italic underline inverse strike`, `on_*`, `rgb`, `color256` (reduced to level), `style` combined with `+`, `strip`, `ask(q, default=)` (plain `io::read_line`). Nesting: inner close code replaced by close+open (`red('a' + green('b') + 'c')` keeps `c` red); bold/dim share close 22; a style ends and restarts at each line break; unknown style = runtime error; type `term::brush`; helpers `lines pieces open_codes close_codes`. Support, first match: `NO_COLOR` non-empty → 0; `FORCE_COLOR` (0–3) / `CLICOLOR_FORCE`; stdout not a terminal → 0; `TERM` dumb/unset → 0; `COLORTERM` truecolor/24bit → 3; `TERM` has `256color` → 2; else 1. `unicode`: `LC_ALL`/`LC_CTYPE`/`LANG` has utf-8 and `TERM` ≠ `linux`. Size: `tty::size()`, then `COLUMNS`/`LINES`, then 80×24. Without support every shortcut returns plain text.
- **`libs/layout.vl`** (L3), pure, returns `str`, widths via `tty::width`: `box(text, title='', border='round', pad=1, width=0)` (borders `round square double heavy ascii none`; ascii when not unicode) · `table(rows, head=[], align=[], border='square', max=0)` (align `'<' '^' '>'`) · `columns(rows, widths, gap=2, overflow='wrap'|'cut', max=)` (widths has n−1 entries; rightmost free, never padded) · `rule(title='', width=0, border=)` · `pad(s, n, align='<')` · `cut(s, n, mark=)` (ends `…`, `~` without unicode) · `wrap(s, n)`. `cut`/`wrap` never split an escape, close open styles at each line end.
- **`libs/prompt.vl`** (L4): `select<T>(question, items, show=x => str(x), height=10, start=0) -> T | none ! err`; `multiselect(…, marked: list<int>) -> list<T> | none ! err`. Keys `↑ ↓` (`k j`), `home end pgup pgdn` (no wrap-around), `enter`; multi: `space` toggles, `a` all/none; `esc` → `ok(none)`, `ctrl-c` → `err('interrupted')`; no items → `ok(none)` at once. Shows `min(height, rows - 3)` items, cursor kept inside (`top = clamp(top, cursor - height + 1, cursor)`), `↑ n more`/`↓ n more` on question/hint lines; size re-read per key. Pure core `step(state, key)`, `view(state, term) -> list<str>`; only `run` does io (`tty::raw` + `@tail` loop). Drawing: `ESC[?25l`, per frame `ESC[{n-1}A \r`, lines `ESC[2K` + text cut to `width - 1`, rest `ESC[J`; end: frame replaced by one line `Host? nas`, `ESC[?25h`; no alternate screen; one `print` per frame. Fallback when not both `tty::input()`/`tty::output()` or `TERM` dumb/empty/unset: numbered list + `io::read_line` (`2` or `1,3`); wrong input asks again; empty line = `ok(none)` / the marked ones; end of input = `err('input ended')`. Limit: no prompts inside `$(…)` (valo cannot print to stderr).

## 6.3 guide-tooling (L6) — done
Goldens: `libs/examples` (incl. `rich.stdout` for `examples/rich.vl`, checked by `tests/guide.rs`).
- `libs/README.md` final (one page per module; examples run by `guide.rs`), `examples/rich.vl`, syntax/grammar docs (imports, `env`, `tty`), modules/host/CLI/testing chapters, root README, showcase sample; LSP hover and go-to-definition through a library import.
- Manual checks done: `examples/rich.vl` in a terminal, `| cat`, `NO_COLOR=1`, `TERM=dumb`, 20 columns; `stty -a` before = after (also after Ctrl+C and a runtime error); `import term` from another folder via `--lib`, `VALO_PATH`, parent search; LSP no error; `print`/`io::read_line` goldens unchanged.
- Open: `R0501 cannot read standard input: Broken pipe` is really the output flush before a read; MSRV 1.85 untested; macOS/Windows untested.
