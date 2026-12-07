# 10 Verification

**Abstract.** Correctness is established by five complementary test
layers: unit tests beside the code, insta snapshot tests of intermediate
representations, proptest properties, end-to-end golden tests of the real
binary (the main regression suite, 574 programs), and process-level tests
with a pseudo-terminal. A meta-test guarantees every error code is
exercised. The acceptance gate for a milestone is all tests, clippy with
`-D warnings` and `cargo fmt --check` passing.

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

Doctests (`ProtoBuilder`, `Diagnostic::new`) run as part of `cargo test`.

## 10.1 Layers

| Layer | Location | Catches |
|-------|----------|---------|
| unit | `#[cfg(test)] mod tests` per file | local logic: opcode numbering and extremes, line index, column counting, layout cases, recovery, constant dedup, E0301, VM semantics via `ProtoBuilder` + `TestHost` (no compiler) |
| snapshot | `compiler/src/snapshots/*.snap` | unintended changes of token dumps, ASTs, resolution, disassembly, rendered diagnostics |
| property | `proptest!` blocks | whole bug classes on random inputs |
| golden | `compiler/tests/golden.rs`, `golden/` | user-visible behaviour: stdout, stderr wording, exit code |
| CLI / formatter / terminal | `compiler/tests/*.rs` | flags, exit codes, streams, formatter invariants, raw-mode behaviour |
| tooling | `tooling/lsp/tests/smoke.rs`, `tooling/dap/tests/smoke.rs` | protocol sessions against the real server loops in memory |

`cargo test -p valo-compiler lexer` runs a subset by name.

## 10.2 Snapshot tests

`insta::assert_snapshot!(text)` stores
`src/snapshots/<crate>__<module>__tests__<name>.snap`. Current set
(compiler crate): codegen 19, parser 7, diagnostic 6, resolve 4, lexer 3
(e.g. `three_op_expression`, `closures`, `overload_dispatcher`,
`own_loops`, `precedence_and_associativity`, `operators_maximal_munch`,
`indentation_blocks`, `capture_chain`, `traces_name_each_file`). Intended
changes: `INSTA_UPDATE=always cargo test --workspace`, then review the
`.snap` diff.

## 10.3 Properties

| Property | Test (file) |
|----------|-------------|
| encode → decode is identity for every format | `abc_roundtrip`, `abx_roundtrip`, `asbx_roundtrip`, `sj_roundtrip` (`vm/src/opcode.rs`) |
| `+ - *` agree with `checked_*` | `add_sub_mul_match_checked` (`vm/src/vm.rs`) |
| floor identity; remainder sign and magnitude | `floor_div_mod_identity` (`vm.rs`) |
| lexer never panics, always ends with `EOF` (random Unicode; guards byte slicing inside code points) | `never_panics_and_ends_with_eof`, `text_syntax_never_panics` (`compiler/src/lexer.rs`) |
| DEDENTs never exceed INDENTs | `indents_balance` (`lexer.rs`) |
| text patterns agree with an equivalent regex; slices agree with a char list | `holes_match_like_a_regex`, `slices_like_a_list_of_chars` (`vm/src/text.rs`) |
| JSON escape/reformat round trips; errors are located | `escape_round_trip`, `reformat_keeps_the_value`, `round_trip`, `errors_have_a_place` (`vm/src/json.rs`) |

## 10.4 Golden tests

Each `compiler/tests/golden/<area>/<topic>/<name>.vl` is run through the real
`valo run` binary in a fresh scratch directory under `target/` (with a
copy of the program and its fixtures, so paths in messages are stable and
written files stay contained). Folders are grouped by language area (`basics`, `collections`,
`diagnostics`, `functions`, `libs`, `match`, `modules`, `recursion`,
`results`, `std`, `text`, `types`); the index is
[`compiler/tests/golden/README.md`](../../compiler/tests/golden/README.md).

| File | Meaning |
|------|---------|
| `.vl` | program |
| `.stdout` | expected stdout (required) |
| `.stderr` | expected stderr (absent = empty) |
| `.exit` | expected exit code (absent = 0) |
| `.args` | extra `valo run` flags |
| `.stdin` | input |
| `.env` | `KEY=VALUE` sets, bare `KEY` removes a variable |
| `.files/` | fixtures copied next to the program (data files, imported modules) |
| `.events` | timed keys and window sizes on a virtual clock (`<ms> key <name>`, `<ms> resize <c> <r>`), and HTTP clients (`<ms> request GET /p [body]`, `socket /p`, `message <n> <text>`, `close <n>`; 11.5), passed as `valo run --events` (10.1) |

Environment normalisation (`compiler/tests/common/mod.rs`, `set_env`):
`NO_COLOR=1`; terminal-describing variables (`TERM`, `LANG`, `COLUMNS`, …)
removed unless `.env` sets them; `VALO_PATH` = repository `libs/`, written
`<libs>` in expected output.

Workflow: write `.vl` and a hand-written `.stdout` first; for error tests
generate `.stderr`/`.exit` with `VALO_BLESS=1 cargo test -p valo-compiler
--test golden` and review them. `VALO_GOLDEN=<substring>` filters by path.
Goldens of earlier milestones must pass unchanged unless a change is
intended.

## 10.5 CLI, formatter and terminal tests

| File (`compiler/tests/`) | Scope |
|--------------------------|-------|
| `cli.rs` | exit 64 (missing file, bad args), 0 (`--help`, `--version`), `check --dump bytecode`, `--color`, `--lib` and `libs/` lookup from another folder, R0501 writing to `/dev/full` (Linux), `valo fmt` (in place, folders, `--check`, `--stdin`, `--indent 2\|4\|tab`, files with errors) |
| `fmt.rs` | every `.vl` in the repository (examples, `libs/`, std headers, VS Code showcase, goldens): formatting preserves the syntax tree and is idempotent for 2/4/tab; 2 → tab → 4 → 2 round trip is identity |
| `host.rs` | programs on a `TestHost` with scripted keys, variables, window size |
| `common/pty.rs` | `Pty`: pseudo-terminal driver (send keys, read output, resize, compare termios before/after) |
| `common/screen.rs` | `Screen`: minimal terminal emulator (visible lines after output and resizes) |
| `tty.rs` | keys, raw mode, window size; terminal restored after ok, err, runtime error and Ctrl+C |
| `term.rs`, `prompt.rs` | libraries `term`, `prompt` in a `Pty` (`prompt.rs` inspects the `Screen`) |
| `guide.rs` | runs every program in `libs/README.md` and compares with the guide; `examples/rich.vl` |
| `smoke.rs` | crate links |

All except `host.rs` and most of `guide.rs` require Linux. Timeouts: any
expected output not shown within 10 s fails with the output so far; keys
are sent only after the program has drawn in raw mode. Key decoding and
text width are pure functions with unit tests in `vm/src/tty.rs`;
libraries also have goldens (`libs/term`, `libs/layout`, `libs/prompt`).

## 10.6 Error-code coverage

`compiler/tests/codes.rs` scans all expected `.stderr` files and requires
every code of `E_CODES` and `ErrorKind::ALL` to appear at least once.
Exempt: retired codes (`E_RETIRED`), R0801 (debugger only), R0901
(internal, unreachable from valid bytecode), R0501 (covered by `cli.rs`).
Goldens for codes not needed by any milestone live in `golden/diagnostics/codes/`.
