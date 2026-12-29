# 9 Driver and command-line interface

Code: `compiler/src/main.rs` (thin; the logic is in the library), `cache.rs`, `vm/src/runner.rs`. For users: [lang 03](../lang/03-running-and-tooling.md).

## 9.1 Synopsis

`valo FILE [ARGS]`, `valo check`, `valo fmt`, `valo build`; `--help` is made from the `///` comments. `check --dump` prints to stdout and runs nothing; `valo --dump` prints to stderr, so stdout holds only the program's output.

## 9.2 Control flow

- `Cli::try_parse`, since clap's own exit code 2 means compile error here.
- All work happens on a thread with `VM_STACK_BYTES`.
- Arguments after the file belong to the program (`trailing_var_arg`); `StdHost::with_program` holds them.
- The main file is read by the driver (unreadable: 64), imports by the compiler (E0501: 2).
- Output is flushed before an error is printed. `env::exit` is R0802: flush, then its code.

## 9.3 Library API

§0.1. `CompileOptions` holds `echo` and the target.

## 9.4 valo build and valo-vm

`build` compiles as `check` and writes `artifact::encode` (§16.3) next to its place, then renames. `valo-vm` (`vm/src/bin/valo-vm.rs`) decodes, verifies and runs; no compiler, so an error shows a place but no source. Both use `runner.rs`: thread, `finish` (flush, error, exit code), `render_history`.

## 9.5 Compiled programs are kept

`valo FILE` keeps bytecode in `~/.cache/valo` (`XDG_CACHE_HOME`, `VALO_CACHE`; `--no-cache`): a hit takes about a third of the time. `check`, `build` and failed compilations leave nothing.

- Name of an entry: hash of the compiler (`build.rs` hashes its sources), path, options, searched folders.
- An entry lists its inputs with hashes, also library files that did **not** exist; `find` checks them all. File times do not count.
- A damaged entry fails its checksum and is compiled again silently.
- Bytecode is trusted, so the folder must be the user's own (0700). Over 64 MiB the oldest go.

## 9.6 Change points

| Change | Place |
|---|---|
| flag, subcommand | variant or field of `Command`, arm in `command` |
| option of `fmt` | `Command::Fmt`, `fmt_options`, `format::FormatOptions` |
| dump | `enum Dump`, `dump_text` |
| what makes a kept program stale | `Job::entry`, `modules::Input` |
| exit codes | `EXIT_COMPILE`, `EXIT_UNFORMATTED`, `EXIT_INTERNAL`; `EXIT_RUNTIME`, `EXIT_USAGE` in `runner.rs` |
