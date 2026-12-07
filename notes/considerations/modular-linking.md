# Considerations: modular linking — choosing std modules per build, Rust extension modules, `.vla` annotation files

Source: research session 2026-12-07 (code at `309bd40`). Status: **CONSIDERATION**, nothing implemented. Extends `functions-modules.md` § "Rust native modules" and backlog `phase-8-backlog.md` 8.1 (`.vlc`) and 8.9 (native modules).
Method: read the code paths below; cross-compiled the workspace for `wasm32-unknown-unknown`, `wasm32-wasip1`, `wasm32-wasip2`; **ran** `valo.wasm` (wasip1) and a std probe (unknown-unknown, wasip1) under Node's WASI; read the rustc platform-support docs (Rust 1.100.1). wasip2/wasip3 binaries were built, not run (the wasmtime run was blocked in this session); their rows come from the docs.

## Result
1. **Feasible.** The VM already compiles for the three wasm targets with no change: `rustix` is `cfg(unix)` only, and every Unix path has a `cfg(not(unix))` fallback. The compiler needed **one fix** to build on any 32-bit target (`overload.rs`), and the CLI **one fallback** to run on WASI (`main.rs`) — both **done 2026-12-07** (§6 items 1–3).
2. The real obstacle is **not Rust but the native table**: `NATIVES` is one `static` slice, `NativeId` = position, and positions are written into bytecode (`GlobalKind::Native(NativeId)`) and into the compiler (global slots `0..N`, `native_id("map")` in desugarings). `#[cfg]` on table entries compiles (verified) and **shifts every later id**.
3. Two steps, the second subsuming the first:
   - **A. std modules by Cargo feature, stable table** (small): keep every `NativeDef`, swap the `f` of a disabled module for a stub that raises "not in this build"; the compiler rejects `import tty` at compile time on such builds. The implementation code and its crates drop out of the binary.
   - **B. registry + link by name** (larger): core natives keep fixed ids; modules (std and third-party) register at start-up; bytecode names the natives it needs; the VM links them at load. Needed for third-party Rust extensions and for `.vlc` files that run on a VM built with other modules.
4. **Browser (`wasm32-unknown-unknown`) needs its own `Host`**: there `print` goes nowhere, and `Instant::now`, `SystemTime::now`, `thread::sleep` **trap** — and `Host::now`/`sleep`/`next_event` default to exactly those. Anything that waits (keys, `with` loops, `time::sleep`) needs a Web Worker + `Atomics.wait`, or JSPI; a resumable VM is a rewrite (natives nest the dispatch loop).
5. **`.vla` files are cheap**: the parser already has the mode (`parse_std`). A `.vla` is a file parsed in header mode; the LSP and `valo fmt` pick the mode by extension. The hard part is not parsing but *where natives' truth lives* when a build has modules the LSP does not know — answer: the `valo` binary that has the modules also serves the LSP (`valo lsp`) or exports its headers (`valo headers`).
6. **Size gain is modest** (§8): leaving out `tty`/`proc`/`task` makes a VM-only wasm build 8.7 % smaller (171 KB of 1,957 KB), a Linux one 10 %. The regex crate's optional features are the bigger lever: 20–39 % on their own.

## 1. How it works today (facts)
| piece | where | consequence for modularity |
|---|---|---|
| all natives in one `pub static NATIVES: &[NativeDef]` (112 entries) | `vm/src/builtins.rs:173` | one closed list; "append only" |
| `NativeId(pub u16)` = index in `NATIVES` | `vm/src/chunk.rs:538` | id depends on what is compiled in |
| compiler seeds globals `0..NATIVES.len()`, `Program.natives` = all sigs | `codegen.rs:163`, `resolve.rs:939` | compiler and VM must agree on the table *at compile time of valo itself* |
| desugarings call natives by id (`native_id("map")`, …) | `compiler/src/*.rs` | core natives must exist in every build |
| headers (types + docs) are `.vl` text embedded in the compiler: `FILES`, `MODULES` | `compiler/src/headers.rs:54,77` | VM-only builds carry no headers (good); extensions cannot add headers (bad) |
| a `pub fn` without body = native; `pub def T` without `as` = methods of built-in type `T` | `parser.rs:189` `parse_std`, `parser.rs:1657` | the `.vla` grammar exists already |
| header ↔ table checked by a test | `headers.rs:188` `headers_match_the_natives` | must become per-registry |
| std module names = namespaces found in `NATIVES` | `modules.rs:247` `native_modules` | availability is implicit |
| `$(…)`/`$&(…)` add a hidden `import proc` | `desugar.rs:90` | syntax depends on a module |
| loop sources hard-wired: `Source::{Keys, Every}`; `Event::{Key, Resize, TaskDone, …}` | `vm/src/state.rs:268`, `vm/src/event.rs:41` | an extension cannot be a `with` source (e.g. HTTP requests) |
| all effects go through `trait Host` (stdout, files, env, tty, time, events, commands, `share` for tasks) | `vm/src/host.rs:37` | the right seam per target |
| tasks spawn OS threads directly, not via `Host` | `vm/src/task.rs:231` | fails cleanly (`Err`) on wasm, but no fallback |
| CLI runs the VM on a 64 MiB thread | `compiler/src/main.rs:210`, `VM_STACK_BYTES` `vm.rs:93` | CLI dies on wasm: "cannot start the interpreter thread" |
| LSP compiles a std file as a normal program | `tooling/lsp/src/server.rs:401` `check` | every bodiless `fn` → E0101; `pub def str` → "expected `as`" |
| go-to-definition drops `valo-std:` locations | `tooling/lsp/src/analysis.rs:133` | std declarations are not navigable |
| VS Code registers only `.vl` | `tooling/vscode/package.json` `contributes.languages` | `.vla` needs one line |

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

`valo` itself on `wasm32-wasip1` (scratch copy with the two fixes of §6.1):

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

### 2.3 What this means per valo module
| module | native | wasip1 | wasip2/p3 | browser | Windows |
|---|---|---|---|---|---|
| prelude, `str`/`list`/`dict`/`tuple`, `int`/`float`/`bool`, `state` (internal) | ✓ | ✓ | ✓ | ✓ | ✓ |
| `json` (serde_json), `tree` | ✓ | ✓ | ✓ | ✓ | ✓ |
| `regex` (language-level: literals + `Value::Regex`) | ✓ | ✓ | ✓ | ✓ (size) | ✓ |
| `fs`, `env` | ✓ | preopens only | preopens only | host-provided (virtual FS) or ✗ | ✓ |
| `io::read_line`, `print` | ✓ | ✓ | ✓ | host-provided | ✓ |
| `time::now/sleep/every` | ✓ | ✓ | ✓ | host-provided (`performance.now`), sleep needs blocking (§3.5) | ✓ |
| `tty` | ✓ | width only (no termios on WASI) | same | host-provided (xterm.js) or ✗ | width only |
| `task` | threads | inline fallback only | inline (p3: later coop threads) | inline or Workers | threads |
| `proc` / `$(…)` | ✓ | ✗ | ✗ | ✗ | ✓ (no SIGTERM) |
| future `http` client | ✓ (`ureq`) | ✗ | p2/p3 via `wasi:http` / sockets | `fetch` via host | ✓ |
| future `http` server | ✓ | ✗ | p2/p3 (`wasi:http` incoming handler — inverted control, see §6) | ✗ | ✓ |

## 3. Design A — std modules selected at build time

### 3.1 Cargo features
```toml
# vm/Cargo.toml
[features]
default  = ["full"]
full     = ["fs", "env", "io", "time", "tty", "proc", "task", "json"]
fs = []
env = []
io = []
time = []
task = []
json = ["dep:serde_json"]           # if json may be dropped
tty  = ["dep:rustix", "rustix/termios", "rustix/event"]
proc = ["dep:rustix", "rustix/process", "rustix/pipe"]

# compiler/Cargo.toml — pass through, so `cargo build -p valo-compiler --no-default-features --features fs,time` works
[features]
default = ["full"]
full = ["valo-vm/full"]
tty  = ["valo-vm/tty"]
# …
[dependencies]
valo-vm = { workspace = true, default-features = false }
```
Rules: features only **add** (Cargo unifies them; never make `wasm` a feature that removes things). Platform differences go in `cfg(target_…)`, selection goes in features. `rustix` stays a `cfg(unix)` target dependency and becomes optional.

Profiles (documented, not features): `native` = `full`; `wasi` = `--no-default-features --features fs,env,io,time,json,task`; `browser` = `--no-default-features --features json,time,task` + a browser crate (§3.5).

### 3.2 Keep ids stable: stub, do not remove
```rust
NativeDef { name: "tty::raw", params: &[req("f")], effect: true, module: Some("tty"),
            f: if cfg!(feature = "tty") { tty_fns::raw } else { unavailable } },
```
`cfg!(…)` in a `const`/`static` initializer is fine; the `tty_fns` module itself is `#[cfg(feature = "tty")]`, with a tiny stand-in module of `unavailable` aliases otherwise, so no code of `tty.rs` is linked. Cost: ~100 bytes per disabled entry (name + params). Benefit: `NativeId`s, global slots, headers and goldens are identical in every build; `.vlc` stays portable between builds of one version.

### 3.3 Compile-time check
- `valo_vm::builtins::module_available(ns) -> bool` (from the cfgs). `modules.rs::import` gives a new **E05xx "module `tty` is not part of this valo build"** (with the target) instead of `Target::Native`. Same check for std modules with valo code (`proc.vl`, `tty.vl`, `task.vl`, `time.vl`): today they would compile and fail at run time.
- `$(…)`: the hidden `import proc` (`desugar.rs:90`) has no span of its own → the error must point at the `$(`.
- Runtime stub error: new R05xx "`tty::raw` is not part of this valo build (wasm32-wasip1)" for bytecode compiled elsewhere.
- Cross-building (`valo build --target …` producing `.vlc` for another VM) needs the *target's* module set, not the compiler's own: either a `--profile` list, or the VM checks the `.vlc` header's module list at load (8.1) — do both.

### 3.4 Host per target
| host | targets | notes |
|---|---|---|
| `StdHost` | native, wasip1/2/3 | works as-is on WASI (verified); `poll_slice` already has a non-unix branch |
| `TestHost`, `DapHost` | all | unchanged |
| `BrowserHost` (new crate, e.g. `tooling/web`) | `wasm32-unknown-unknown` | **must override** `write_stdout`/`write_stderr` (else silent), `now` (default traps), `sleep` and `next_event` (defaults trap), `read_file`/`write_file` (virtual FS or error), `env` |
Tasks: add `Host::spawn_task` (or a `task` feature switch) with an **inline executor** for single-threaded targets: `task::start` runs `f()` to completion at once; `wait/finished/ready` read the stored result. Same results for pure functions; only timing/`task::first` order differ. Today wasm gives R0501 instead.

### 3.5 Browser: blocking is the hard part
The VM is synchronous and natives re-enter it (`call_value`; `notes/considerations/live-output.md` item 7), so it cannot hand control back to the JS event loop in the middle of `tty::read_key`, `time::sleep` or a `with` loop.
| option | how | verdict |
|---|---|---|
| Web Worker + `SharedArrayBuffer` + `Atomics.wait` | VM in a worker; JS imports block on a SAB slot; main thread posts keys/timers | **recommended now**; page needs cross-origin isolation (COOP/COEP headers) |
| JSPI (JS Promise Integration) | wrap the import in `WebAssembly.Suspending`, the export in `WebAssembly.promising`; the wasm stack is suspended while a Promise runs | best long-term, no worker; check engine support before relying on it |
| resumable VM (`run` returns "pending") | | rewrite: every native that calls back would need to be a state machine. Not recommended |
| run-to-completion only | no keys, no sleep, no loops with sources | fine for a playground of pure programs; cheapest first step |
`wasm-bindgen` (0.2.130) builds under the workspace's `unsafe_code = "forbid"` (verified), so the browser crate can keep `[lints] workspace = true`. A raw `extern "C"` import without it would need `unsafe extern` (edition 2024) → not allowed.

### 3.6 Build commands (once A exists)
```bash
cargo build --release -p valo-compiler --target wasm32-wasip1 --no-default-features --features fs,env,io,time,json,task
```
```bash
RUSTFLAGS="-C link-arg=-zstack-size=67108864" cargo build -p valo-compiler --target wasm32-wasip1
```
Always build one package (`-p`): `cargo build --workspace` unifies `valo-vm`'s features across `valo-lsp`/`valo-dap` (resolver 3 does not separate normal deps of different members). Stack size for wasm belongs in `.cargo/config.toml` under `[target.wasm32-wasip1] rustflags`, not in code.

## 4. Design B — Rust extension modules

### 4.1 Shape
```rust
// crate valo-ext-http  (depends on valo-vm with default-features = false)
use valo_vm::ext::{Module, Args, Effect, Ctx};

pub fn module() -> Module {
    Module::new("http", include_str!("http.vla"))      // types + docs, read by the compiler only
        .func("get",   &["url", "timeout?"], Effect::Io, get)
        .opaque::<Server>("server")                    // a `pub def server` without `as` in http.vla
}

fn get(cx: &mut Ctx, a: Args) -> Result<Value, RuntimeError> {
    let url = a.str(0)?;                               // R0206 on a wrong type, with the name
    let timeout = a.int_or(1, 30)?;
    cx.host().http_get(url, timeout)                   // effects through the Host (see 4.4)
}
```
```rust
// a custom binary: my-valo/src/main.rs
fn main() -> std::process::ExitCode {
    valo_cli::Builder::new()          // today's compiler/src/main.rs, moved into a library
        .module(valo_ext_http::module())
        .module(valo_ext_sqlite::module())
        .run()                        // run / check / build / fmt / lsp — all see the same registry
}
```
First-party optional modules become Cargo features of the `valo` package (`cargo install valo --features http`); third-party ones use the builder. Registration is explicit and ordered — no linker tricks (`linkme` lists no wasm support; `inventory`-style constructors give no stable order, so ids would vary).

### 4.2 Registry and link by name
- `Registry { core: &'static [NativeDef] /* fixed ids 0..K: prelude, type methods, state */, modules: Vec<Module> }`; module natives get ids `K..` in registration order — build-specific.
- Compiler: `headers.rs` reads header text from the registry (core `.vla` + each module's) instead of `FILES`; `native_modules()` lists registry modules; resolve/codegen take `&Registry` instead of the `NATIVES` static (18 code lines: `grep -n NATIVES compiler/src/*.rs`).
- Bytecode: `Program.native_imports: Vec<Rc<str>>` (`"http::get"`); `GlobalKind::Native(import_index)`; at load the VM resolves names → error listing every missing native. The `.vlc` header (8.1) records module names + versions.
- `headers_match_the_natives` becomes `Registry::verify()`: one per module, run by each extension's own tests (`valo_vm::ext::testing::check(module())`).

### 4.3 Values and types
- Mapping (as planned in `functions-modules.md`): `i64/f64/bool/String/Vec<T>/Option<T>/Result<T,E>` ↔ `int/float/bool/str/list<T>/T | none/T ! err`; callbacks via `vm.call_value`.
- Opaque Rust data needs `Value::Foreign(Rc<dyn Foreign>)` + a type: today `Type` has no slot for it and `is_builtin_type` is a fixed list (`resolve.rs:441`). Proposal: `pub def server` without `as` in a `.vla` that is **not** a built-in type name = a new opaque type (`TypeDesc` body `Foreign`); with a built-in name it keeps today's meaning (methods of that type). Equality → R0205 like functions; display `<http::server>`.
- Tasks copy values through `Portable` (`vm/src/portable.rs`): a foreign value cannot cross unless the module gives a `Send` conversion → R05xx "cannot be sent to a task".
- Generic natives (`fn f<T>(…)`) only as `any` + checks; Rust monomorphisation does not map.

### 4.4 Effects, sources, threads
- An extension doing I/O itself bypasses `Host` → `--dry-run`/`--replay` (S22, 8.4) cannot see it. Rule: `Effect::Io` by default; `Effect::Pure` must be declared. Or give `Ctx` a generic effect channel (`cx.host().call_ext("http", req)`) that a recording host can intercept.
- Loop sources (`with … as s`) are hard-wired (`Source::{Keys, Every}`, `Event`). An HTTP server is naturally a source (one change per request). Needs `trait EventSource` in the event loop and `Event::Ext(module, payload)` — part of B, not A.
- Blocking natives on the main thread block keys and loops; long work belongs on the `task` workers (which need `Send` data, see above).

### 4.5 Dynamic loading
Out of scope: `.rlib` cannot be loaded; `cdylib` + `libloading` needs `unsafe` (forbidden) and has no stable Rust ABI. Possible later direction that keeps `unsafe` out: extensions as **WASM components** loaded by a host-side runtime (wasmtime) — portable and sandboxed, but heavy.

## 5. `.vla` — valo annotation files

### 5.1 What a `.vla` is
A `.vl` file parsed in header mode (`parse_std`). Allowed in addition to everything a `.vl` allows:
- `pub fn name(params) -> ret` without a body: a native;
- `pub def T` without `as`: methods of built-in type `T`, or (B) a new opaque type;
- private bodiless `fn` (helpers like `proc::poll`), `@state def`, `##` docs — as today in `std/`.
Bodies stay allowed (`proc.vl`, `task.vl` wrap natives in valo code). Precedents: TypeScript `.d.ts` / `declare function`, Python `.pyi`, Hack `.hhi`, LuaLS `---@meta` files, php-src `*.stub.php` (stubs that also generate the C arginfo).
A bodiless `fn` in a `.vl` file stays **E0101** (that shape is reserved for declarations, `functions-modules.md` "Decided 2026-11-28").

### 5.2 Changes
| place | change |
|---|---|
| `compiler/src/std/*.vl` | rename to `*.vla` (`include_str!` paths in `headers.rs`) |
| `modules.rs` | `import ./x` finds `x.vla` after `x.vl`? Decide (5.4). `Module.std`-like flag "header file" from the extension |
| `lib.rs` `check_program` / LSP `check` | main file with `.vla` → `parse_std`, and resolve it as a std module (its own natives in scope, `pub def str` allowed) |
| natives check in an opened `.vla` | bodiless `fn` whose path is in the registry: compare params (as the test does); **not** in the registry: *information* "no native `x::y` in this valo build", never an error — the file may belong to an extension the LSP binary lacks |
| `valo fmt`, prettier plugin | accept `.vla` (same printer, header mode) |
| VS Code `package.json` | `"extensions": [".vl", ".vla"]` (same language id `valo`) |
| go-to-definition into std | stop dropping `valo-std:` (`analysis.rs:133`): serve the text with a custom request (`valo/stdText`) and a `TextDocumentContentProvider` for the `valo-std` scheme in `extension.js` (Deno does this with `deno:` documents), or write the embedded `.vla`s to a cache dir and point there |
| `valo headers [--out dir]` | writes the `.vla` of every module in *this* binary (core + features + extensions) — for editors, docs, review |
| `valo lsp` | the LSP as a subcommand of the (custom) `valo` binary, so it knows exactly the registry (Deno `deno lsp`, Gleam `gleam lsp`); the standalone `valo-lsp` keeps working for the default module set |

### 5.3 Single source of truth
| option | how | verdict |
|---|---|---|
| `.vla` hand-written, checked against Rust (today's model) | `Registry::verify` in tests | **recommended**: valo types are richer than Rust signatures (unions, `T ! err`, defaults, keyword params, generics, docs) |
| `.vla` generated from Rust (proc-macro `#[valo::export]`) | like `pyo3-stub-gen`, napi-rs `index.d.ts` | later, for the typed-fn layer; loses unions/docs unless annotated |
| Rust glue generated from `.vla` (`build.rs`) | like php-src `gen_stub.php` | needs the valo parser as a build-dependency of every extension; heavy |

### 5.4 Open questions
- `import ./foo` with both `foo.vl` and `foo.vla` present: error (ambiguous), or `.vla` = interface of `.vl` (OCaml `.mli` style)? Recommendation: **error**; a `.vla` is only a module of its own (std or extension).
- Can a user library ship a `.vla` without Rust? Only meaningful if it pairs with natives; without them every call is R05xx "not in this build". Allow, with the information diagnostic of 5.2.
- Name: `.vla` is fine (no known clash). Alternatives: `.d.vl` (keeps `.vl` editor associations, but the module name would be the stem `foo.d`), `.vli`.

## 6. Corner cases and issues
1. **Done.** 32-bit build failed: `compiler/src/overload.rs` `Kinds::All => 1 << 32` in a `usize` — `deny(arithmetic_overflow)` on every 32-bit target (all wasm). Fixed by making `Kinds::size` a `u64` (not `usize::MAX`: the sizes of all parameters are summed, which would overflow).
2. **Done.** CLI could not start on WASI: `main.rs` spawned the VM thread → "cannot start the interpreter thread: Not supported (os error 58)". Now `on_vm_stack` runs `command(cli)` on the main thread under `cfg(target_family = "wasm")`.
3. **Done.** Silent memory corruption risk on wasm: the Rust stack in linear memory has **no guard page**; deep native re-entry in a debug build trapped as "memory access out of bounds" — not as a stack overflow — and a smaller overflow could corrupt data silently. `.cargo/config.toml` now links every wasm target with `-zstack-size` = `VM_STACK_BYTES` (64 MiB); debug depth 199 verified. Caveat: a `RUSTFLAGS` environment variable replaces config rustflags. Still open: a lower `MAX_REENTRY` on wasm, and 64 MiB of initial memory may be much for a browser page.
4. **`Host` defaults trap in the browser**: `now`, `sleep`, `next_event` use `SystemTime`/`thread::sleep`. Make them `Err(Unsupported)`/`0.0` under `cfg(all(target_family = "wasm", target_os = "unknown"))`, so a host that forgets one does not abort.
5. **`print` vanishes in the browser** (stdout is a sink) — a `StdHost` must not be constructible there.
6. **Id shift**: `#[cfg]` on `NATIVES` entries compiles and silently renumbers later natives; mismatched `.vlc` would call the wrong function. Use §3.2 or §4.2, never bare cfg on entries.
7. **Feature unification**: building the workspace enables `full` for `valo-vm` everywhere; test slim builds with `-p` and a CI matrix (`cargo hack --each-feature`/`--feature-powerset`).
8. **Tests and goldens per feature**: `headers_match_the_natives`, golden folders `os/*`, `std/*`, `compiler/tests/tty.rs` need `#[cfg(feature = …)]` or skip lists.
9. **Language features that depend on modules**: `$(…)`/`$&(…)` → `proc`; `with tty::keys()` → `tty`; regex literals → `regex` (lexer + `Value::Regex` + `regex-syntax` in the compiler) — `regex` should stay core; if dropped, regex literals become a compile error.
10. **std modules with valo code** (`json`, `tree`, `task`, `proc`, `tty`, `time` in `MODULES`) compile even if their natives are stubs → check availability before `std_module`.
11. **Windows**: `tty` compiles but has no raw mode/keys/size (`tty.rs:430`); treat `tty` as unavailable there or add a Windows console backend.
12. **WASI fs = preopens**: absolute paths outside preopened dirs fail; `fs` error messages should say so; `VALO_PATH` / library search (`modules.rs:116`) reads the env, which a WASI runtime may not pass.
13. **`IsTerminal` under WASI** reported `false` under Node; on a real terminal through wasmtime it may differ — not verified.
14. **Tasks on wasm**: `task.rs` uses `thread::Builder` (returns `Err`, good); `process.rs:86,177` use `thread::spawn` (panics) but run only after a process started, which never happens on wasm — keep it that way when gating.
15. **Cross-compiling bytecode**: the compiler's own registry ≠ the target VM's. `.vlc` must list modules; the VM checks at load.
16. **Foreign values**: equality, display, `any` checks, `json::write`, task transfer (`Portable`), debugger view (DAP variables) all need a case.
17. **Extension that blocks**: a native that waits (network) freezes key handling and `with` loops on the main thread.
18. **Headers in VM-only builds**: the `.vla` strings of extensions are dead weight in a `valo-vm`-only binary; gate `Module::header` behind a `headers` feature if size matters.
19. **wasip3** changes the ABI (shadow-stack pointer in a task context slot); nothing in valo depends on it, but tooling that inspects the binary might.
20. **LSP and extensions**: a standalone `valo-lsp` cannot know a custom binary's modules — hence `valo lsp` / `valo headers` (5.2).

## 7. Suggested order
| step | content | size |
|---|---|---|
| 1 | ~~fix `overload.rs`; inline-VM fallback in `main.rs` for wasm; wasm stack flags in `.cargo/config.toml`~~ (done 2026-12-07); still: CI job `cargo build -p valo-compiler --target wasm32-wasip1` | S |
| 2 | `.vla`: rename std files, LSP/`fmt` header mode by extension, VS Code extension list, `valo-std:` documents | S–M |
| 3 | Design A: features + stub table + E05xx/R05xx + inline task executor | M |
| 4 | browser crate: `BrowserHost`, `wasm-bindgen` `run(src) -> {stdout, diagnostics}`; run-to-completion first (**done** 2026-12-07, phase 11.6: `tooling/web`), Worker + `Atomics.wait` second | M |
| 5 | Design B: registry, link by name, `valo_cli::Builder`, `Value::Foreign`, `valo lsp`/`valo headers` | L (needs 8.1 `.vlc` header) |
| 6 | pluggable event sources (HTTP server as a `with` source) | L |

## 8. Size: what leaving modules out saves (measured 2026-12-07)
Method: scratch copies only. A VM-only runner (`postcard`-decoded `Program`, `Vm::run`; what a `.vlc` runner would be — the real `valo-vm` binary is a placeholder that links almost nothing), built `--release` (thin LTO, `codegen-units = 1`, stripped). "Without `tty`/`proc`/`task`" = their 16 natives point at one stub (`tty::width` kept), `task::{join, finished, wait}` return at once, and a minimal `Host` (stdout, stdin, files, env) replaces `StdHost` — what §3.2 + §3.4 would compile. The runner printed the same output in every variant. Per-crate numbers: wasm name section of unstripped builds (code section only).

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

Conclusions:
- Gating `tty`/`proc`/`task` is worth it mainly for **correctness** (compile-time "not in this build" instead of runtime errors; no dead task system); the size gain is ~9 %, two thirds of it `task`.
- The big lever for a browser download is **regex**, which is a language feature (§6 item 9), not a module. Its Cargo features can be a build option of their own:
  - without `perf`: same results (still guaranteed linear time), slower matching, ~20 % smaller;
  - without `unicode`: patterns change meaning — Unicode-aware `\w`, `\d`, `\s`, `\b` and case-insensitive matching fail to build unless the pattern says `(?-u)`. A language decision, not a build tweak.
- Not measured: `wasm-opt -Oz`, `opt-level = "z"`, regex speed without `perf`, leaving out `json` (`serde_json` ≈ 48 KB of code, plus valo's `json` 24 KB).

## 9. Not verified here
- Running on wasip2/wasip3 (built only); `std::net` on wasip2 per docs/knowledge.
- JSPI and `Atomics.wait` integration (design only).
- Size of a real gated build (§8 simulates one with stubs).
