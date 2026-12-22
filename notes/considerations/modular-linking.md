# Native IDs, compiler interfaces and build measurements

Historical study of `309bd40` on 2026-12-07. File positions, module counts and target observations describe that revision.
Method: read the code paths below; cross-compiled the workspace for `wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm32-wasip2`; **ran** `valo.wasm` (wasip1) and a std probe (unknown-unknown, wasip1) under Node's WASI; read the rustc platform-support docs (Rust 1.100.1). wasip2/wasip3 binaries were built, not run (the wasmtime run was blocked in this session); their rows come from the docs.

## Findings
1. **Feasible.** The VM already compiles for the three wasm targets with no change: `rustix` is `cfg(unix)` only, and every Unix path has a `cfg(not(unix))` fallback. The compiler needed **one fix** to build on any 32-bit target (`overload.rs`), and the CLI **one fallback** to run on WASI (`main.rs`) — both **done 2026-12-07**.
2. The real obstacle is **not Rust but the native table**: `NATIVES` is one `static` slice, `NativeId` = position, and positions are written into bytecode (`GlobalKind::Native(NativeId)`) and into the compiler (global slots `0..N`, `native_id("map")` in desugarings). `#[cfg]` on table entries compiles (verified) and **shifts every later id**.
3. The compiler already supports header parsing through `parse_std`. The [Rust embedding plan](../phase-12-embedding.md) uses application declarations at compile time and per-VM callback bindings at load time.
4. **Size gain is modest**: leaving out `tty`/`proc`/`task` makes a VM-only wasm build 8.7 % smaller (171 KB of 1,957 KB), a Linux one 10 %. The regex crate's optional features are the bigger lever: 20–39 % on their own.

## 1. Code at the time of the study
| piece | where | consequence for modularity |
|---|---|---|
| all natives in one `pub static NATIVES: &[NativeDef]` (112 entries) | `vm/src/builtins.rs:173` | one closed list; "append only" |
| `NativeId(pub u16)` = index in `NATIVES` | `vm/src/chunk.rs:538` | id depends on what is compiled in |
| compiler seeds globals `0..NATIVES.len()`, `Program.natives` = all sigs | `codegen.rs:163`, `resolve.rs:939` | compiler and VM must agree on the table *at compile time of valo itself* |
| desugarings call natives by id (`native_id("map")`, …) | `compiler/src/*.rs` | core natives must exist in every build |
| headers (types + docs) are `.vl` text embedded in the compiler: `FILES`, `MODULES` | `compiler/src/headers.rs:54,77` | VM-only builds carry no headers |
| a `pub fn` without body = native; `pub def T` without `as` = methods of built-in type `T` | `parser.rs:189` `parse_std`, `parser.rs:1657` | the parser has a header mode |
| header ↔ table checked by a test | `headers.rs:188` `headers_match_the_natives` | guards agreement between compiler and VM |
| std module names = namespaces found in `NATIVES` | `modules.rs:247` `native_modules` | availability is implicit |
| `$(…)`/`$&(…)` add a hidden `import proc` | `desugar.rs:90` | syntax depends on a module |
| loop sources hard-wired: `Source::{Keys, Every}`; `Event::{Key, Resize, TaskDone, …}` | `vm/src/state.rs:268`, `vm/src/event.rs:41` | HTTP sources arrived in phase 11.5 |
| all effects go through `trait Host` (stdout, files, env, tty, time, events, commands, `share` for tasks) | `vm/src/host.rs:37` | the right seam per target |
| tasks spawn OS threads directly, not via `Host` | `vm/src/task.rs:231` | fails cleanly (`Err`) on wasm, but no fallback |
| CLI runs the VM on a 64 MiB thread | `compiler/src/main.rs:210`, `VM_STACK_BYTES` `vm.rs:93` | CLI dies on wasm: "cannot start the interpreter thread" |
| LSP compiles a std file as a normal program | `tooling/lsp/src/server.rs:401` `check` | every bodiless `fn` → E0101; `pub def str` → "expected `as`" |
| go-to-definition drops `valo-std:` locations | `tooling/lsp/src/analysis.rs:133` | std declarations are not navigable |

Natives per namespace: prelude 25 · `str->` 17 · `list->` 9 · `tty` 8 · `state` 8 (internal) · `json` 6 · `dict->` 5 · `proc` 5 · `task` 4 · `time` 3 · `tuple->` 3 · type namespaces (`int::`, `str::`, …) 10 · `regex` 2 · `fs` 2 · `io` 1 · `env` 1.

## 2. Rust on the targets

### 2.1 Measured (this session)
Probe: one call per API, `1` = Ok, `Err` = returned an error, TRAP = panic (wasm panics abort → `unreachable`).

| std API | `wasm32-unknown-unknown` (Node, no imports) | `wasm32-wasip1` (Node WASI p1) |
|---|---|---|
| `Instant::now()` | **TRAP** | ok |
| `SystemTime::now()` | **TRAP** | ok |
| `thread::sleep` | **TRAP** | ok |
| `thread::Builder::spawn` | `Err` (`thread::spawn` would panic) | `Err(Unsupported)`, os error 58 |
| `std::fs` | `Err` | ok inside preopened dirs, `Err` elsewhere |
| `env::var` | always `None` | ok (what the runtime passes) |
| stdout `write_all` | `Ok`, **output discarded** | ok |
| stdin | EOF | ok |
| `IsTerminal` | false | false under Node |
| `process::Command` | `Err` | `Err` |
| `Mutex` | ok | ok |
| `TcpListener::bind` | `Err` | `Err` (p1 has no sockets) |

`valo` itself on `wasm32-wasip1` (scratch copy with the two fixes listed under build fixes):

| program | result |
|---|---|
| `print('hello from wasm')` | ok |
| `time::now()`, `time::sleep(0.05)` | ok |
| `fs::write`/`fs::read` in a preopened dir, `env::get` | ok |
| `tty::output()`, `tty::size()`, `tty::width('héllo')` | `false`, `none`, `5` |
| `tty::raw(…)` | `err('no raw mode: standard input is not a terminal')` |
| `task::spawn(…)` | R0501 `cannot start a task: Not supported (os error 58)` |
| `$(ls)` | ``err('cannot run `ls`: operation not supported on this platform')`` |
| diagnostics (ariadne) | rendered correctly |
| 100+ nested native callbacks (`map` → `f` → `map` …), **debug** build | **trap "memory access out of bounds"** |
| same, depth 199 (cap `MAX_REENTRY` = 200), release build | ok |
| same, debug build with `-C link-arg=-zstack-size=67108864` | ok |

Sizes (release): `valo.wasm` wasip1 3.2 MB; native x86_64 `valo` 4.6 MB. Debug `valo.wasm` 66 MB (debug info).

### 2.2 From the rustc docs (Rust 1.100)
| target | tier | std | threads | fs / env / clock | processes | sockets | notes |
|---|---|---|---|---|---|---|---|
| `wasm32-unknown-unknown` | 2 | compiles, mostly stubs ("println! does nothing, std::fs always return errors, thread::spawn will panic") | no | no (time traps) | no | no | browser/embedding; everything via JS imports (`wasm-bindgen`) |
| `wasm32v1-none` | 2 | `no_std` only (core+alloc), MVP features | – | – | – | – | not usable: VM uses `std` (`Rc`, `HashMap`, regex, serde_json) |
| `wasm32-wasip1` | 2 | yes, partly ("spawning a thread will always return an error", "spawning a process will always return an error") | no | yes, via preopens | no | no | Node `node:wasi`, wasmtime, wasmer, browser shims |
| `wasm32-wasip1-threads` | 2 | as p1 + threads | yes, via `wasi-threads` (runtime flag, e.g. wasmtime `--wasi threads`) | yes | no | no | "not a stable target" for engines |
| `wasm32-wasip2` | 2 | "supports std fully" (component model) | no | yes | no | via `wasi:sockets` (runtime must grant network) — **not run here** | wasmtime; `cfg(all(target_os = "wasi", target_env = "p2"))` |
| `wasm32-wasip3` | 2 since **1.100.0** | as p2 + native async | `Err` today; cooperative threads "expected … before the end of" 2026 | yes | no | yes | different ABI (shadow-stack pointer in a task-context slot) |
| `wasm32-unknown-emscripten` | 2 | libc emulation | pthreads with SAB | emulated FS | no | emulated | heavy; not recommended |
| Linux / macOS / *BSD | 1–2 | full | yes | yes | yes | yes | `rustix` termios, poll, signals (today's code) |
| Windows | 1 | full | yes | yes | yes (no SIGTERM: `kill` only) | yes | valo's `cfg(not(unix))` paths: **no raw mode, no keys, no terminal size** — `tty` is effectively unavailable |

cfg names to use: `target_family = "wasm"`, `target_os = "wasi"`, `target_env = "p1" | "p2" | "p3"`, `target_os = "unknown"` (browser). **`cfg(unix)` is false on every wasm target**, which is why today's code already compiles there.

## 3. Application imports

The compiler and target VM must agree on core native IDs. Removing one entry renumbers later entries. A successful build alone cannot detect that mismatch. See steps 12.3–12.5 for import checks, callback linking and artifact verification. A blocking callback also holds up the calling VM’s event loop.

### Browser host
| host | targets | notes |
|---|---|---|
| `StdHost` | native and wasip1 | tested on wasip1; `poll_slice` already has a non-unix branch |
| `TestHost`, `DapHost` | all | unchanged |
| `BrowserHost` | `wasm32-unknown-unknown` | [Phase 11.6](../phase-11-system.md) records the JavaScript bridge and overrides for output, clocks and waits. |

## 4. Build fixes from the study
1. **Done.** 32-bit build failed: `compiler/src/overload.rs` `Kinds::All => 1 << 32` in a `usize` — `deny(arithmetic_overflow)` on every 32-bit target (all wasm). Fixed by making `Kinds::size` a `u64` (not `usize::MAX`: the sizes of all parameters are summed, which would overflow).
2. **Done.** CLI could not start on WASI: `main.rs` spawned the VM thread → "cannot start the interpreter thread: Not supported (os error 58)". Now `on_vm_stack` runs `command(cli)` on the main thread under `cfg(target_family = "wasm")`.
3. **Done.** Silent memory corruption risk on wasm: the Rust stack in linear memory has **no guard page**; deep native re-entry in a debug build trapped as "memory access out of bounds" — not as a stack overflow — and a smaller overflow could corrupt data silently. `.cargo/config.toml` now links every wasm target with `-zstack-size` = `VM_STACK_BYTES` (64 MiB); debug depth 199 verified. Caveat: a `RUSTFLAGS` environment variable replaces config rustflags.

Node reported `IsTerminal` as `false` on WASI. Other terminal hosts were unverified.

## 5. Size measurements (2026-12-07)
Method: scratch copies only. A VM-only runner (`postcard`-decoded `Program`, `Vm::run`), built `--release` (thin LTO, `codegen-units = 1`, stripped). "Without `tty`/`proc`/`task`" = their 16 natives point at one stub (`tty::width` kept), `task::{join, finished, wait}` return at once, and a minimal `Host` (stdout, stdin, files, env) replaces `StdHost`. The runner printed the same output in every variant. Per-crate numbers: wasm name section of unstripped builds (code section only).

| VM-only build | raw | gzip -9 | saved |
|---|---|---|---|
| wasm32-wasip1, today (everything) | 1,957 KB | 655 KB | – |
| wasm32-wasip1, without `tty`/`proc`/`task` | 1,786 KB | 597 KB | **171 KB (8.7%)** |
| + `regex` features `["std", "unicode"]` (no `perf`) | 1,401 KB | 481 KB | 557 KB (28%) |
| + `regex` features `["std", "perf"]` (no `unicode`) | 1,471 KB | – | 486 KB (25%) |
| + `regex` features `["std"]` | 1,083 KB | 387 KB | 874 KB (45%) |
| x86_64 Linux, today | 2,930 KB | – | – |
| x86_64 Linux, without `tty`/`proc`/`task` | 2,638 KB | – | 293 KB (10%) |
| for scale: full `valo.wasm` (compiler + CLI) | 3,217 KB | 1,087 KB | |

Where the code (1,495 KB code + 454 KB data, unstripped wasm) goes: `regex_automata` + `regex_syntax` + `aho_corasick` + `memchr` 37 %, `valo_vm` 28 % (`builtins` 85 KB, `state` 61, `vm` 58, `text` 39, `error` 28, `portable` 24, `json` 24, `task` 16, `process` 11, `host` 8, `tty` 4, `event` 1.5), `core`/`alloc`/`std` 24 % (partly generic code of the others), `serde_json` 3 %, `postcard` 2 %. The data section is mostly regex's Unicode tables.

Where the 171 KB come from (wasm, code): `portable` −24 KB, `builtins` −19, `postcard` −17, `task` −16, `chunk` −14 (`Serialize` of `Program`), `core` −13, `process` −11, `serde_core` −11, `std::sys` −11, `host` −8, `hashbrown` −7, `std::sync` −7, `tty` −2, `std::thread` −2, `event` −1.5. Mostly **tasks**: worker VMs need the `Program` serialized (`portable`, postcard, serde) plus thread/sync code. On wasm, std's process/thread/net code is only stubs, so `proc` and `tty` cost little there; on Linux they also bring `rustix` and real thread/process code (hence 10 %).

Interpretation of the regex measurements:

- Omitting `perf` reduced size by about 20%. Matching speed was unmeasured.
- without `unicode`: patterns change meaning — Unicode-aware `\w`, `\d`, `\s`, `\b` and case-insensitive matching fail to build unless the pattern says `(?-u)`.

The build comparisons used stubs. The study did not run wasip2 or wasip3.
