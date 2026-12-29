# 10 Verification

Gate: `make ci` (tests, clippy with `-D warnings`, format). One test: `cargo test -p valo-compiler lexer`; one golden folder: `make test-golden FILTER=text/regex`; one docs page: `VALO_DOCS=09-standard cargo test -p valo-compiler --test docs`.

## 10.1 Layers

| Layer | Where | For |
|---|---|---|
| unit | `mod tests` in each file | local logic; the VM alone with `ProtoBuilder` + `TestHost` |
| snapshot | `compiler/src/snapshots/` | tokens, AST, resolution, disassembly, rendered errors |
| property | `proptest!` | encoding, arithmetic against 128 bits, the lexer never panics, patterns against regexes, JSON round trips, loop scheduling |
| **golden** | `compiler/tests/golden/` | behaviour users see: the main suite |
| process | `compiler/tests/*.rs` | flags, streams, pseudo-terminal, network, cache |
| docs | `compiler/tests/docs.rs`, `guide.rs` | every program in `docs/`, `libs/README.md` |
| tools | `tooling/*/tests/smoke.rs` | protocol sessions in memory |

A feature starts with a golden whose expected output is written by hand.

## 10.2 Snapshot tests

`insta::assert_snapshot!`. Intended change: `INSTA_UPDATE=always cargo test --workspace`, then review the diff of the `.snap` files.

## 10.3 Properties

In `opcode.rs`, `vm.rs`, `lexer.rs`, `text.rs`, `json.rs`, `state_loop/tests.rs`: `grep -rn 'proptest!' compiler vm`.

## 10.4 Golden tests

`golden/<area>/<topic>/<name>.vl` runs in a fresh folder with the real binary. Next to it: `.stdout` (required), `.stderr`, `.exit`, `.args` (flags of valo), `.argv` (arguments of the program), `.stdin`, `.env`, `.events` (timed keys, sizes and requests: `valo --events`), `.files/` (other modules, data). Folders and rules: [golden/README](../../compiler/tests/golden/README.md).

- Expected errors: `VALO_BLESS=1` (`make bless FILTER=…`) writes them; **review the diff**.
- The environment is fixed (`common/mod.rs`, `set_env`): `NO_COLOR`, no terminal, `VALO_PATH` = `libs/`, shown as `<libs>`.
- Every golden must also survive the formatter (`tests/fmt.rs`).

## 10.5 CLI, formatter and terminal tests

`cli.rs` flags and exit codes · `fmt.rs` all `.vl` files: same tree, idempotent, 2 ↔ 4 ↔ tab · `host.rs` programs on a `TestHost` · `tty.rs`, `term.rs`, `prompt.rs` in a `Pty` (`common/pty.rs`; `common/screen.rs` is a small terminal) · `net.rs` real sockets · `cache.rs`, `collect.rs` · embedding: `embed.rs`, `exports.rs`, `interface.rs`, `invoke.rs`, `link.rs`. Terminal tests need Linux; whatever does not appear within 10 s fails.

## 10.6 Error-code coverage

`codes.rs` wants every code of `E_CODES` and `ErrorKind::ALL` in some `.stderr`, except the retired ones, R0801, R0901 and R0501.

## 10.7 Documentation

`docs.rs` keeps `docs/` true: programs print what the page says (`# → text`, `# error[E0201]`, a `text` block after them), links and `§` lead somewhere, `docs/lang` names every public function, method and code, `docs/impl` names only things that exist in the code, no page is over 28 000 bytes. Conventions: its `//!` guide. The book for people has its own check: `npm run docs:check` in `web/`. Whether `docs/lang` is *enough* to write programs is measured with [tooling/docs-eval](../../tooling/docs-eval/README.md).
