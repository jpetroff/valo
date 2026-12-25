# Phase 12 — Embedding Valo in Rust

**Status** · Done 2026-12-25, see the [step log](#7-step-log). Baseline `2a42c79`. Step IDs 12.0–12.10. Steps 12.8–12.10 were added on 2026-12-25 and run in the order of [§6](#6-sequencing).
**U** marks the requested outcome. **D** marks a proposed implementation choice, open to revision during implementation.

**U** A Rust application can ship compiled Valo inside its executable, call exposed Valo functions repeatedly, and let those functions call selected Rust APIs in the same process.

**D** Target trusted, application-owned scripts built with the executable first. Keep the existing register VM, source syntax, compiler/VM dependency direction and CLI behavior. A build script runs the compiler. A runtime instance owns the initialized VM and Rust callbacks and borrows the application's effect host.

Backlog items A01–A08 cover trusted application code built with its Rust host. See the [linking research](considerations/modular-linking.md) and [task portability notes](phase-9-concurrency.md).

## 1. First release and acceptance example

The example below defines the proposed API. Only the Valo language syntax and the existing VM/compiler primitives are available today.

### Application contract and script

The application supplies a declaration file, `api/app.vla`. The build script explicitly associates it with the module name `app`. The proposed extension identifies an interface file. Its contents reuse the existing bodyless standard-header grammar.

```valo
pub fn double(n: int) -> int
```

The root file, `scripts/pricing.vl`, is ordinary Valo.

```valo
import app

let base = 2
fn helper(x: int) -> int = x + base
pub fn price(x: int) -> int = app::double(helper(x))
```

### Application build script

```rust
// build.rs in the consuming Rust application
fn main() -> Result<(), Box<dyn std::error::Error>> {
    valo_compiler::embed::Builder::new()
        .module_file("app", "api/app.vla")
        .compile_to_out_dir("scripts/pricing.vl", "pricing.vlc")?;
    Ok(())
}
```

`valo-compiler` is a build dependency. `valo-embed` is a normal dependency. Both default features are disabled in this example. Pin both to the same revision. The compiler helper handles artifact encoding via its existing VM dependency. It must not depend on the target application or execute application callbacks.

### Application runtime

```rust
use valo_embed::{Engine, Module, RestrictedHost};

const PRICING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pricing.vlc"));

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut host = RestrictedHost::new();
    let mut calls = 0;
    {
        let app = Module::new("app").function("double", |n: i64| {
            calls += 1;
            n.saturating_mul(2)
        })?;
        let mut engine = Engine::new();
        engine.register(app)?;
        let mut instance = engine.load(&mut host, PRICING)?;

        let first: i64 = instance.call("price", (19_i64,))?;
        let second: i64 = instance.call("price", (20_i64,))?;
        assert_eq!((first, second), (42, 44));
        instance.finish()?;
    }
    assert_eq!(calls, 2);
    Ok(())
}
```

**Release test** · Build the example as a separate consumer, copy just the executable to an empty working directory and run it without a Valo installation or source files. Assert the two results and callback count. Ensure `helper` is inaccessible, an erroneous call yields a useful diagnostic and the next valid call still succeeds. The test callback's saturation is an application decision. The bridge never silently changes numeric types or overflow behavior.

## 2. Baseline and design boundaries

| Existing behavior | Change needed |
|---|---|
| [compile_program](../compiler/src/lib.rs) loads dependencies, resolves names and emits a [Program](../vm/src/chunk.rs). | Add an optional interface environment and retain host-visible imports and exports. Keep current entry points working with an empty environment. |
| [Resolver::exports_of](../compiler/src/resolve.rs) knows visibility. [Codegen](../compiler/src/codegen.rs) merges functions and lets into user globals. Global names may repeat. | Preserve resolution results by slot. Looking up prototype names cannot enforce visibility or choose the correct binding. |
| [Vm::run](../vm/src/vm.rs) prepares globals, runs imported initializers and root code, then joins tasks. Normal compiled root code returns unit. | Initialize once. Call actual closures from initialized slots under an outer error boundary. |
| [Vm::call_value](../vm/src/vm.rs) leaves failed frames for its caller. [run_task](../vm/src/vm.rs) already provides an outer entry pattern. | Capture the trace while frames still exist and reset transient state before handing control to Rust. |
| [NATIVES](../vm/src/builtins.rs) is a static table. Native signatures and compiler-generated operations depend on its ordering. | Keep core IDs stable. Give application functions their own program-local imports and runtime bindings. |
| [Host](../vm/src/host.rs) handles effects. [BrowserHost](../tooling/web/src/lib.rs) demonstrates host-specific operations. | Keep effect policy separate from application function registration. No JSON or JavaScript dependency in the bridge. |
| [portable.rs](../vm/src/portable.rs) already sends postcard bytes to worker VMs. The [build command](../compiler/src/main.rs) and [runner](../vm/src/bin/valo-vm.rs) are placeholders. | Share the program schema. Give embedded artifacts a fallible, versioned library API independent of both commands. |

**Evidence from the earlier experiment** · At `2a42c79`, two temporary Rust programs compiled a 5,290-byte two-module payload and ran it in a VM-only consumer. The callback used a typed Valo wrapper over `Host::js`, and the caller manually built a capture-free closure. Calls returned `ok(42)` and `ok(44)`. A boolean argument from Rust yielded R0204 with an empty trace. A separate position-preserving visibility edit produced an identical compiled program. These results establish feasibility and motivate the tests below. The release example uses a direct integer return and a native module.

### Proposed ownership and dependency graph

```text
Build dependencies     build.rs → valo-compiler → valo-vm
                              ↓
                       OUT_DIR/pricing.vlc
                              ↓ include_bytes!
Runtime dependencies   application → valo-embed → valo-vm
```

- **D** Add a small workspace member `embed/` named `valo-embed`. Keep shared data structures, bytecode I/O, protected invocation and callback dispatch in `valo-vm`. Keep parsing, declaration validation and Cargo integration in `valo-compiler`. Expose the ergonomic Rust interface and conversions through `valo-embed`. Avoid a dependency cycle. Preserve workspace MSRV and the ban on unsafe code.
- **D** Start with synchronous calls on one thread. Use one VM per instance. Keep the existing `Rc` representation. A host running the VM on a dedicated thread should create it there with the existing `VM_STACK_BYTES` guidance (64 MiB for deep debug re-entry). Exchange owned application data across threads.
- **D** Keep built-in effects behind `Host`. `RestrictedHost` should deny file, process, network, terminal and JavaScript operations by default. Give stdin EOF, discard stdout/stderr by default, provide a bounded capture option, and explicitly override blocking sleep/event defaults. Document clock and randomness behavior. Allow an explicit custom host or `StdHost`. A Rust callback can perform its own I/O. Register only trusted code and classify callbacks as effectful by default.
- **D** Disable Valo worker tasks in embedded instances even if the host supports `share`. Keep CLI and debugger behavior unchanged. Application callbacks execute synchronously on the instance thread.

## 3. Rust API contract

All signatures here are proposed. Use concrete error enums implementing `std::error::Error`. Keep VM registers, native indices and raw closures out of the public embedding interface.

| Operation | Contract |
|---|---|
| `Builder::module_file(name, path)` | Add a declaration source to the build. Also offer an in-memory text equivalent for tests and tooling. |
| `Builder::compile_to_out_dir(entry, output)` | Compile the full import graph, emit Cargo rebuild directives and write the encoded artifact. A lower-level compile method takes a `SourceMap`, `Loader` and interfaces, returning a program or diagnostics without Cargo output. |
| `Module::new(name).function(name, f) -> Result<Self, RegistrationError>` | Infer a fixed signature from the Rust adapter. Accept `FnMut` closures with owned or borrowed state. Retain the module-qualified name and callback for this engine only. |
| `Engine::register(&mut self, module)` | Reject duplicate modules, duplicate functions, invalid identifiers and reserved names. Never overwrite an existing binding silently. |
| `Engine::load(self, host: &'h mut dyn Host, bytes: &[u8]) -> Result<Instance<'h>, LoadError>` | Consume a configured engine. Decode, verify, link, then initialize. Own decoded data and callback storage. The byte slice can be released after load. |
| `Instance::exports(&self)` | List public root functions in declaration order with arities and signatures. Keep slots private. |
| `Instance::call<A: IntoArgs, R: FromValo>(&mut self, name: &str, args: A) -> Result<R, CallError>` | Accept positional arguments as a Rust tuple. Use `()` for zero arguments and `(x,)` for one. Dispatch through the ordinary Valo call path and decode the result. |
| `Instance::finish(self) -> Result<(), FinishError>` | Flush the host, release captured borrows and drop VM resources. Dropping alone releases resources without panicking. Call `finish` to observe flush errors. |

**Lifetimes** · Give `Module<'h>`, `Engine<'h>` and the VM's callback collection the same upper bound on borrowed state as the instance. Store an erased callback such as `Box<dyn FnMut(...) -> ... + 'h>` in an owned vector in the VM. The VM already borrows a host. Do not put that host inside the same struct that borrows it. Separate applications can load identical bytes with independent state. Avoid process-wide registration and a `'static` requirement on borrowed callbacks.

**Conversions** · Use private or sealed adapters to derive both the interface type descriptor and the conversion from one implementation. Keep the low-level VM callback ABI fallible and independent of the facade. Implement typed function adapters with an argument-tuple marker to separate arities. Cover zero through eight arguments in v1, with a precise diagnostic for unsupported signatures in application interfaces. Valo-to-Valo calls retain their current limits.

| Rust boundary type | Valo | Rules |
|---|---|---|
| `()`, `bool`, `i64`, `f64`, `String` | `()`, `bool`, `int`, `float`, `str` | Strict matching, owned strings on return. No implicit numeric casts. |
| `Vec<T>` | `list<T>` | Convert recursively. Include argument or return position and element index on errors. |
| `Option<T>` | `T \| none` | A supplied `None` is a real argument. An omitted trailing argument activates the Valo default. Reject ambiguous nested options. |
| Callback return `Result<T, String>` | `T ! err` | Construct ordinary `ok` or `err` using the call site's origin. The error stays available to Valo's `?` and `context`. |
| Export return `ValoResult<T>` | `T ! err` | Return success or a domain error with payload, context, origin and propagation sites. Preserve a diagnostic representation for unsupported payloads. The outer Rust `Result` reports call failures. |

Start with concrete first-order types in application declarations. Support result values at the return boundary only. Reject unsupported host types at declaration or adapter creation. Public Valo functions with richer types remain valid Valo. Report a boundary error if their values cannot be converted. Never expose `Value::Missing`, a VM-owned closure or an object tied to another instance. A failed return conversion may follow application side effects. Document this explicitly.

### Lifecycle and errors

```text
decode → verify → link → initialize once → ready → calling
                                           ↑          │
                                           └──────────┘ success or handled fault
ready → finish → closed                    calling → exit or panic → closed
```

| Stage | Required behavior |
|---|---|
| Compile | Render existing diagnostics with paths and spans for scripts and declaration files. A failed build never publishes a fresh artifact. |
| Register/link | Return structured Rust errors for duplicate, missing and incompatible bindings. Collect all missing or mismatched imports in deterministic order, including expected and actual signatures. Run no Valo code on failure. |
| Initialize | Execute dependency initializers and root top-level code once. If initialization faults or exits, release the instance and return the trace or exit status. Already completed external effects remain visible. |
| Invoke | Distinguish unknown export, invalid arguments, unsupported conversion, Valo fault, host failure and closed instance. Preserve error codes, frames and source locations. An ordinary Valo `err` is a returned value. |
| Exit | Report `env::exit(code)` to the caller, close the instance and permit cleanup. Never exit the Rust process. |
| Panic | Mark the instance unusable before entering user callbacks and restore readiness only on normal return or handled failure. Let Rust unwinding propagate under the application's panic policy. If the caller catches a panic, only cleanup is allowed. No recovery guarantee for aborting builds. |

## 4. Implementation steps

All decisions below are **D**. Add the named regressions before each implementation step. Use compiler golden tests for CLI-observable behavior and Rust integration tests for the embedding-only interface. The standard CLI has no host declarations. Do not make its golden runner depend on a specific embedding application.

### 12.0 — consumer-contract

**Goal** · Establish the crate boundaries and reproducible consumer test.

- Register `embed/` in the workspace with a runtime dependency on `valo-vm` using `default-features = false`. Forward `net` explicitly. Keep the compiler out of the normal dependency graph.
- Create a dedicated test consumer with its own Cargo manifest, build script, interface and Valo sources. Keep its target directory isolated from the parent test invocation. Give the standalone fixture its own empty `[workspace]` table and exclude it from the parent workspace. Start with a pure Valo function and an in-memory compile harness. Add the full §1 application as steps land.
- Record baseline release binary size, artifact size and initialization latency in a reproducible environment. Add repeated pure-call timings in 12.2. Use the existing VM-only path for comparison where possible. Record revision, target, toolchain, profile and sample count.

**Tests and errors** · Rust fixture tests only. Begin with a workspace build and the dependency graph assertion. No new E/R codes. **Done when** the consumer can be built independently and its runtime graph excludes `valo-compiler`.

### 12.1 — public-exports

**Goal** · Map public root functions to initialized global slots without new opcodes.

- In [resolve.rs](../compiler/src/resolve.rs), retain a root export list in `Resolved` when `exports_of` has chosen each public binding. Preserve declaration identity so a constructor or public let cannot be mistaken for a function. Reuse visibility, shadowing and overload rules from module resolution.
- In [chunk.rs](../vm/src/chunk.rs), add `Program.exports` entries with name and global slot. In [codegen.rs](../compiler/src/codegen.rs), emit one entry per public root function, pointing overloads to their dispatcher. Read arity, required count and `Proto.sigs` from the initialized closure. Keep accumulators hidden. Do not scan names in `main.protos`.
- Exclude private and nested functions, imported bindings, types, methods, constructors and lets, including function-valued lets. Expose a dependency deliberately through a public root wrapper. Update hand-built programs, builders, disassembly and serialization round trips. Validate duplicate names and slot bounds.

**Tests and errors** · Rust compiler snapshots compare private/public programs, repeat names, families, dependency wrappers and deterministic ordering. Keep the `modules/paths`, `modules/imports` and `functions/overloads` goldens green. No new E/R codes. **Done when** a position-preserving `pub` edit changes the export metadata and lookup cannot reach a private helper.

### 12.2 — protected-invocation

**Goal** · Call a pure Valo export repeatedly from Rust using an initialized program in memory.

- In [vm.rs](../vm/src/vm.rs), factor shared setup from `run` and `run_program`. Add an embedding entry that initializes a fresh VM exactly once and publishes the export lookup only after success. Preserve standalone `run` and its task join semantics.
- Add an outer `invoke_export` entry resolving a slot to the actual initialized closure. Validate call readiness, arity and argument limits. Use `call_value` for execution so defaults, overload dispatch, tail calls and runtime checks still work. Retain its nested callback semantics.
- Factor outer error handling with `run_task` where applicable. On a fault, notify the debugger and build the trace **before** clearing frames. Reset stack, frames, native markers, re-entry depth and active loop state on every return path, including early argument errors. Account for registers left by `run_top_level`. Preserve globals, types, program, RNG and captured application state. Audit [state.rs](../vm/src/state.rs) cleanup around failed nested loops.
- Disable task spawning at the embedding VM boundary in [task.rs](../vm/src/task.rs) before creating a runtime or sharing a host. Keep this policy independent of `Host::share`. Reject recursive external calls on a busy instance.

**Tests and errors** · VM tests for repeated calls, wrong arity R0207, annotation R0204, overload failure R0209, exit and stack limits R0301. Exercise `fault → success` after a nested callback and after a state loop. Check the existing `functions/keywords-defaults`, `state/errors` and task goldens. No new E/R codes. **Done when** repeated failures leave no residual frames or stack growth and a subsequent call sees the original initialized globals.

### 12.3 — application-interfaces

**Goal** · Compile `import app` with typed module functions while keeping ordinary source parsing unchanged.

- Introduce an explicit compiler environment passed through load, resolve, check and codegen. Existing `compile_source`, `compile_program` and `check_program` delegate with an empty environment. Share declaration parsing with [headers.rs](../compiler/src/headers.rs) via [parse_std](../compiler/src/parser.rs). Keep application declarations out of the global standard-header cache.
- Load each interface into the source map for diagnostics. Allow only public, bodyless, monomorphic functions with named, required positional parameters and supported boundary types. Reject duplicate declarations, bodies, methods, defaults, unsupported unions and conflicting module names. Return diagnostics for invalid input instead of the assertions used for bundled internal headers.
- In [modules.rs](../compiler/src/modules.rs), give registered interfaces an owned module ID. Reserve standard and built-in type names. Check registered interfaces for bare imports. If a registered name also resolves to a library, report the collision instead of silently choosing one. Keep relative imports file-based. Support qualified, selective and aliased imports. Never fall back to a newly discovered host function when an unrelated import fails.
- Extend [resolve.rs](../compiler/src/resolve.rs) with an application slot kind. Build ordinary `Sig` data so existing argument planning, named calls, literal type checks and function typing work. Keep compiler special cases for built-ins independent of application slots.
- In `Program`, store `host_imports` entries containing qualified name, canonical parameter and result types, arity and declaration location. Use `GlobalKind::Host(import_index)`. Emit each referenced function once, including first-class function references in reachable modules. Use a deterministic ordering and relocation pass so unused declarations do not require a runtime binding. Leave the existing core native slots intact. Check representable index limits before narrowing.

**Tests and errors** · Compiler integration fixtures for header parsing, source spans, `from app import double`, aliases, library collisions, unused imports, wrong literal E0401, unknown module E0501 and invalid signatures. Reuse E codes only for matching meanings. Use typed interface configuration errors with source spans for embedding-only restrictions. Keep `modules/std-headers` goldens unchanged. **Done when** a declaration change alters the expected signature in the artifact and invalid application calls fail during compilation.

### 12.4 — host-linking

**Goal** · Bind Rust callbacks to Valo callables once before initialization. Both ordinary and tail calls must work.

1. Add VM binding descriptors with a qualified name, canonical signature and erased callback. At load, check every required import by name and exact type structure, including arity, optional values and result wrappers. Parameter names determine Valo source argument planning. Rust bindings match positional types. Allow unused registered functions. Build a callback vector in program import order. Never serialize code pointers or captured state.
2. Keep `NativeId` and [the static table](../vm/src/builtins.rs) for core functions. Add a distinct host callable value holding an import reference with slot, display name and signature. Keep the mutable callback only in the VM. Populate host globals in `prepare`. Fail ordinary unlinked `Vm::run` on programs requiring bindings before executing a single instruction.
3. Extend `call`, `tail_call`, `call_value` and function type matching. Validate dynamic arguments, move them into owned storage, invoke the callback and validate its return. Release the callback borrow before creating Valo errors or touching the VM again. Supply no mutable VM reference to application callbacks in v1.
4. Update `value.rs`, `signature.rs`, `debug.rs`, `disasm.rs`, error traces, JSON rejection and other exhaustive matches. Display the qualified name. Treat callable equality like existing functions. Update native frame markers to distinguish core and host frames. Preserve the Valo call site for host failures. Reject host values in `portable.rs`, including values nested in containers or captures.
5. Audit compiler and VM uses of `NATIVES`, `NativeId` and `GlobalKind`. Preserve the core assumption in `codegen::native` that a core ID also addresses its global slot. Keep callback resolution per VM. No new instruction is needed.

**Tests and errors** · Rust integration tests for registration order permutations, duplicate registration, missing or incompatible imports, two isolated hosts, tail calls, use as a higher-order Valo argument, callback state and invalid dynamic values. Verify that a missing import prevents a top-level host side effect. Use typed link errors and existing R0206/R0207 where applicable. **Done when** a Rust closure with borrowed state executes through the ordinary Valo import syntax without a JavaScript bridge.

### 12.5 — embedded-artifacts

**Goal** · Produce and load one self-contained versioned artifact with predictable rebuild behavior.

- Add a dedicated artifact module in `valo-vm`. Reuse serde/postcard serialization of `Program`. Keep worker transport separate. Expose fallible encode/decode with typed errors instead of forwarding the empty-vector or `Option` fallbacks of the worker helpers.
- **D** Specify a fixed little-endian prefix with four magic bytes `VALO`, a format version (`u16`), core ABI version (`u16`), required feature bits (`u32`) and payload length (`u64`). The payload is exactly one postcard program including exports, host imports, signatures and file/line tables. Reject unsupported versions, unknown required features, overflow, length mismatch and trailing bytes. Reserve any format change for an explicit version bump. Keep a versioned test fixture and a snapshot of the ordered core native names and signatures to detect accidental ABI drift.
- Check artifact size before decoding. Validate global kinds, native IDs, import/export indices, co-dependent type references, function metadata, instructions, jumps, register windows, constant/prototype/upvalue indices and source tables before execution. Walk nested prototypes with explicit limits. Reuse existing opcode information. Test a valid artifact for each instruction family. Same-build trusted artifacts remain the supported input. Structural checks alone cannot provide isolation or bound arbitrary execution.
- Implement the compiler helper using the existing disk loader or a caller-provided loader. Resolve relative paths from the consumer manifest. Report all loaded disk inputs, interface files, relevant search directories and configuration variables for Cargo change tracking. Include transitive imports and directories where a new file could change resolution. Use stable logical file names in artifacts to avoid leaking absolute build paths. Write a temporary file inside `OUT_DIR` and publish only after successful encoding. Return build diagnostics on failure.
- Keep network functionality opt-in. Track capabilities required by actual references, independent of the build machine's enabled features. Preserve existing CLI stub behavior. Do not equate the set of all core native signatures in `Program.natives` with the capabilities a script needs.

**Tests and errors** · Artifact unit and property tests for round trips, header fields, incompatible ABI, truncated inputs, corrupt indices and invalid instructions. Integration tests for changes to a nested file, a declaration and a library search path. Typed build/decode/verification errors, no new E/R codes. **Done when** the consumer embeds bytecode at build time and uses only the VM and facade at runtime.

### 12.6 — typed-facade

**Goal** · Deliver the §3 API around the protected VM and binding layer.

- Implement `Engine`, `Module`, `Instance`, `RestrictedHost`, type adapters and error types. Share signature derivation between registration and conversion. Wrap unsupported arities and type mismatches with the qualified function name. Avoid exposing implementation-specific storage or pointers.
- Convert Valo domain failures with their context chain intact. Use [FileDesc and Program::line_col](../vm/src/chunk.rs) for source-free diagnostics. Own enough diagnostic text and locations for errors to remain useful after dropping an instance. Return host failures separately from application-level results.
- Implement `finish` and cleanup after initialization errors. Set and test busy/terminal state across panics and exit. Document the lifetime of borrowed host state, the cost of collection conversions, allowed effects and task restrictions.

**Tests and errors** · Rust API tests and documentation examples for tuples, zero arguments, strings, bool, integers, floats, optionals, lists, domain errors and unsupported conversions. Compile-fail examples for outliving captured state or crossing threads. Check `finish` reports a host flush error. **Done when** §1 builds unchanged against the proposed public API.

### 12.7 — release-verification

**Goal** · Prove embedding is usable outside the repository and existing Valo workflows still work.

- Run the release matrix below. Add the separate consumer test to CI. Keep assertions deterministic. Record overhead for pure Valo calls, callbacks, nested list conversion, decode and initialization separately from compilation. Compare against 12.0 on the same target and profile. Investigate disproportionate regressions before proposing performance thresholds.
- Document the Rust consumer, one fallible callback, host policy, compatibility guarantees and error recovery in the language and implementation guides. Update the crate READMEs and examples. Explain how applications supply declarations to the check API.
- Update the phase index, backlog cross-references and compatibility notes as steps land. Record verification dates and commit IDs only after tests pass.

**Tests and errors** · Run the complete matrix. No new E/R codes planned. **Done when** a clean consumer build, the copied executable and all existing workspace checks pass.

### 12.8 — capabilities

**Goal** · One rule for what a program may use, wherever it runs, and custom builds that leave parts out.

- **U** Reject early. A program that uses something its target lacks fails to compile. One that needs something its runtime or host lacks fails to load, before any of its code runs. Only a capability marked *optional* can fail at run time, always with the same fault.
- **U** Tasks are off in embedded instances for now. Standalone builds may include or leave out tasks like any other capability.
- **D** Capabilities: `stdin fs env tty proc task net js time random json` ([capability.rs](../vm/src/capability.rs)). Output, pure helpers (`fs::join`, `tty::width`, `time::iso`), questions about the terminal, `js::available` and `env::exit` need none.
- **D** Each is a Cargo feature of `valo-vm`, forwarded by `valo-compiler` and `valo-embed`. The table of built-ins keeps every entry in every build, so `NativeId`s agree between a compiler and a VM built with different features. An entry that is left out points at a stub.
- **D** `Host::capabilities()` says what a host offers and defaults to nothing. Offering `tty` does not mean a terminal is attached: that stays an `err` the program can handle.
- **D** The compiler walks what is reachable from top-level code and exports. An import alone asks for nothing.

**Errors** · E0508 (compile), R0502 (load, and run time for optional capabilities). `Vm::missing` gives the same list as data, for the `LoadError` of the facade. **Done when** a build with any subset of the features compiles, passes its tests and reports missing capabilities at the same three places.

### 12.9 — build-and-runner

**Goal** · `valo build FILE` writes a `.vlc` file in the 12.5 format and `valo-vm FILE.vlc` runs it without the compiler.

**Done when** the runner gives the same output and exit code as `valo FILE`, with traces that name file, line and column.

### 12.10 — disk-cache

**Goal** · Compile a source program once, for applications that load `.vl` files while running and for `valo FILE`.

- **U** Both users share one cache implementation. Embedded scripts compiled in `build.rs` never need it.
- **D** An entry is valid by content: hashes of every input file, the library paths that did not exist, the options and a fingerprint of the compiler. No timestamps.
- **D** Anything wrong with an entry means compiling again, silently. A hit restores the source map, so errors look the same.
- **D** The CLI cache is on by default only if a hit takes at most half the time of a miss.

**Done when** output and errors match an uncached run and every kind of change in the inputs is noticed.

## 5. Verification matrix

| Layer | Required checks | Failure the test must detect |
|---|---|---|
| Compiler metadata | Public/private pair, global name reuse, overload dispatcher, dependency with the same function name, unused host declaration | Wrong slot exposed or accidental host requirement |
| VM initialization | Two calls on one instance, two instances with different callbacks, top-level effect counter, failed import and failed initializer | Re-running initialization, leaking state or publishing half-initialized instances |
| Call and recovery | Loop over success, wrong type, wrong arity, nested fault and success. Assert trace names, file/line, frame depths and stack lengths | Empty or stale trace, stale loop state, stack growth or loss of globals |
| Rust callbacks | Direct call, tail call, callback passed to a Valo higher-order function, result propagation, borrowed counter and a caught panic under unwinding | Wrong dispatch, lost error origin, aliasing or continued use after panic |
| Value boundaries | Empty list, Unicode, i64 bounds, nested list failure index, `none` versus omitted parameter, Valo `err` versus VM fault | Silent coercion or treating a domain failure as a VM fault |
| Host policy | Denied file/process/JS/network effects, sleep policy, no task worker even with a shareable host, explicit exit and flush error | Unexpected external action, blocking operation or termination of the Rust process |
| Artifacts | Current fixture, wrong format/core ABI, unknown feature, bad length, invalid slot/register/jump, transitive rebuild | Executing incompatibly linked code or silently shipping stale bytecode |
| Consumer and regressions | Debug/release builds, default features off, opt-in networking, isolated launch and runtime dependency inspection | Accidental compiler or source dependency and breakage of the CLI, browser, debugger or workers |

### Commands to run during implementation

These commands target the future crates and test fixtures. The existing `make ci` target covers formatting, Clippy and workspace tests. Run focused tests during each step and the complete checks before marking it done.

```sh
cargo test -p valo-vm --no-default-features
cargo test -p valo-compiler --no-default-features
cargo test -p valo-embed --no-default-features
cargo test -p valo-embed --features net
make test-golden FILTER=modules
make test-golden FILTER=functions
make ci
cargo tree --manifest-path embed/tests/consumer/Cargo.toml -e normal
cargo build --manifest-path embed/tests/consumer/Cargo.toml --release
```

Use [the golden conventions](../compiler/tests/golden/README.md) for any new CLI behavior. If implementation reveals a need for a new language error code, add it to the relevant registry with an end-to-end `.stderr` case and update [the code coverage test](../compiler/tests/codes.rs) as necessary. Rust API errors are tested as structured values. Exercise existing WASM targets through the [WASM workflow](../.github/workflows/wasm.yml) after VM or compiler changes.

## 6. Sequencing

| Milestone | Steps and dependencies | Result |
|---|---|---|
| Rust calls Valo | 12.0 → 12.1 → 12.2 | Protected repeated calls to pure public functions using an in-memory program |
| Valo calls Rust | 12.3 uses 12.1 metadata conventions. 12.4 needs 12.2 and 12.3 | Bidirectional calls through typed declarations and per-instance Rust state |
| Single executable | 12.5 uses the schema from 12.1 and 12.3. 12.6 integrates 12.2, 12.4 and 12.5 | Cargo-based precompilation and typed public API |
| Custom builds | 12.8 after 12.0 | One rule for unavailable features, before artifacts record what they need |
| Files and caches | 12.9 after 12.5. 12.10 after 12.6 | `.vlc` files, the VM-only runner and compiled programs reused between runs |
| Release | 12.7 last | Verified standalone consumer and documentation |

Order of work: 12.0, 12.8, 12.1, 12.2, 12.3, 12.4, 12.5, 12.6, 12.9, 12.10, 12.7.

## 7. Step log

### 12.0

Added [`embed/`](../embed) and the [consumer fixture](../embed/tests/consumer), a workspace of its own. `make test-consumer` builds it, checks that its runtime dependencies hold no compiler and runs a copy of the executable in an empty folder with an empty environment.

Baseline at `4fb4322`, Linux x86-64, Ryzen AI MAX+ 395, rustc 1.100.1, release profile. `cargo run --release -p valo-embed --example measure -- FILE…` prints the table (medians of 51 runs, one process, so the headers of the standard library are parsed already).

| Program | Compile | Bytecode | Decode |
|---|---|---|---|
| `examples/counter.vl` | 0.22 ms | 7,731 B | 50 µs |
| `examples/search.vl` | 0.42 ms | 12,058 B | 71 µs |
| `examples/chat.vl` | 1.70 ms | 40,083 B | 184 µs |
| `examples/rich.vl` | 4.74 ms | 91,270 B | 931 µs |

A fresh process pays more: `valo check` takes 2.6, 2.6, 4.3 and 7.7 ms on them, of which 0.55 ms is starting the process. Binary sizes: `valo` 5,195,824 B, the consumer (VM without `net`) 4,741,272 B.

### 12.8

Added `Cap`/`Caps`/`Needs` ([capability.rs](../vm/src/capability.rs)), `NativeDef::cap`, the gate in `Vm::call`, the load check in `Vm::run`, `Host::capabilities`, [`RestrictedHost`](../vm/src/restricted.rs) and the compiler pass ([capabilities.rs](../compiler/src/capabilities.rs)). CLI: `--deny`, `check --target`, a `has:` line in `--version`. `make test-builds` tests the builds without features and type-checks each feature alone.

- **Changed behavior** · `js::get` and the rest are R0502 outside a browser, no longer an `err`. `js::available()` is still `false`. `http::listen` on WASI, in a page or in a build without `net` is E0508, no longer an `err`.
- **Known limit** · Reachability ignores conditions: `if false: fs::read('x')` needs `fs`.
- A loop that has to wait without `time` is R0502, not a busy loop.

Release size of `valo`, same machine as 12.0 (before: 5,195,824 B):

| Features | Size |
|---|---|
| all | 5,263,280 B |
| all, without `regex-perf` and `regex-unicode` | 4,748,392 B |
| `fs,json,env` without the regex features | 4,293,040 B |
| none | 4,050,816 B |

Checks: 440 tests and golden shards, `make test-consumer`, browser build under Node (12 programs), Clippy for `wasm32-wasip1`.

### 12.1

`Program::exports` lists the `pub fn`s of the main file in source order: name and global slot, for overloads the slot of the dispatcher. `Resolver::public_fns` picks them from what `exports_of` decided, so shadowing and visibility follow the module rules. `Program::function(slot)` finds the function; arity and signatures stay there. `Target::exports` says whether the capabilities they use count. `--dump bytecode` shows them. Tests: `compiler/tests/exports.rs`.

### 12.2

`Vm::init` runs the top-level code of a program once, `Vm::invoke` calls the function in an export's slot as often as wanted. `Phase` says whether that is possible: a fault keeps the program `Ready`, `env::exit` and a panic of the host close it. A `?` in the called function returns the `err` to Rust; in a task or at the top level it stays an unhandled err. `init` takes away `task`, whatever the host offers.

- The VM holds `Rc<Program>` and copies nothing out of it. VMs on one thread share a decoded program. `Vm::run` takes an `Rc<Program>` or, copying, a `&Program`.
- A regex literal read from bytecode is compiled at its first use. In a build without `regex-unicode` that can fail: R0502, not at load.

Same machine and method as 12.0:

| Measure | 12.0 | 12.2 |
|---|---|---|
| Decode `counter` / `search` / `chat` / `rich` | 50 / 71 / 184 / 931 µs | 49 / 67 / 167 / 355 µs |
| Start a small decoded program in a new VM | – | 0.57 µs |
| Call `price(x)`, which calls a helper | – | 0.16 µs |

Tests: `compiler/tests/invoke.rs`, `calls_from_outside_after_one_start` in `vm.rs`.

### 12.3

An application's declaration file is a module of the program whose functions have no body, like the headers in `std/` ([interface.rs](../compiler/src/interface.rs)). Calls, names, types and messages need no code of their own. `WithInterfaces` wraps any `Loader`, so `compile_program`, `check_program` and the language server take interfaces without a new parameter.

- `Program::imports` lists the functions the program uses, in the order of their declaration, with their types. The slot of a function nobody uses stays empty.
- **D** Restrictions on declarations are a new code, E0509, so that they render like every other error. The plan had typed errors only.
- **D** A name that is also a library is E0504, whichever the program meant.
- `valo check --interface NAME=FILE` checks a program of an application on the command line.
- A program with imports does not start in `valo FILE`: R0502, "no application provides `app::double`".

Tests: `compiler/tests/interface.rs`.

### 12.4

[`link.rs`](../vm/src/link.rs): `Binding` (path, types, closure), `Vm::bind`, `Vm::link_errors`. `Value::Host` is the value of such a function; `Vm::call_host` checks the arguments, calls and checks the result. A missing or different function is R0502 before any code runs, with typed reasons (`LinkError`).

- **D** Wrong arguments are R0204 with the name of the parameter, as for functions in valo, and not R0206 as for built-ins. `HostImport::params` has the names.
- **D** No native frame markers for host functions: they cannot call back, so no frame is ever above them.
- A VM owns closures now, so a VM in the head of a `match` keeps its host borrowed until the end of the `match`. The browser host needed a `let`.
- A program that uses host functions gets no tasks, also with `Vm::run`.

Tests: `compiler/tests/link.rs`, `functions_of_an_application_stay` in `portable.rs`.

### 12.5

[`artifact.rs`](../vm/src/artifact.rs) (`encode`, `decode`, `Header`), [`verify.rs`](../vm/src/verify.rs), [`embed.rs`](../compiler/src/embed.rs) (`Builder`). The consumer fixture uses the builder.

- **D** The header has a computed fingerprint of the built-ins and instructions in place of a core ABI version that someone has to raise, and the optional capabilities next to the required ones. It is 28 bytes long.
- **D** `VALO_PATH` and `libs/` folders outside of the package do not count in builds: use `Builder::library`.
- `verify` runs after every compilation in debug builds. All golden programs pass.
- A stack overflow is possible for made-up bytes with types nested very deep, while they are read. Bytecode of strangers stays unsupported.

Same machine as 12.0, release:

| Program | Bytecode | Decode and verify | Verify alone |
|---|---|---|---|
| `examples/counter.vl` | 7,763 B | 59 µs | 3 µs |
| `examples/search.vl` | 12,090 B | 78 µs | 4 µs |
| `examples/chat.vl` | 40,116 B | 261 µs | 19 µs |
| `examples/rich.vl` | 91,302 B | 432 µs | 49 µs |

Cargo runs the build script again when a source changes, and does nothing in an unchanged tree. Tests: `compiler/tests/embed.rs`, `artifact.rs`, `verify.rs`.

### 12.6

[`embed/src`](../embed/src/lib.rs): `Engine`, `Script`, `Instance`, `Module`, `ValoResult`, `LoadError`, `CallError`. The consumer is the application of [§1](#1-first-release-and-acceptance-example).

- **D** A callback may return `Result<T, E>` with any `E` that can be printed, not only `String`. `&str` is an argument type, too.
- **D** Wrong arguments of a call are a `Fault` with R0207 or R0204, not a case of their own.
- **D** Registering checks names against the modules of valo; an unused module or function is no error.
- **Found** · Nested callbacks run on the stack of the application. In a debug build 200 levels need 9 MiB, and overflowing it ends the process. `Engine::nesting` limits them; the default is 200 with optimisation, 25 without.

| Levels | Debug | Release |
|---|---|---|
| 20 | 1.0 MiB | 0.1 MiB |
| 100 | 4.7 MiB | 0.3 MiB |

Tests: `embed/tests/api.rs`, documentation examples (three must not compile), `make test-consumer`.

### 12.9

`valo build FILE [-o OUT]` with the flags of `valo check`, and `valo-vm FILE.vlc [ARGS]`. [`runner.rs`](../vm/src/runner.rs) holds what `valo FILE` and `valo-vm` share: thread, flushing, exit codes, stack trace.

- **D** `build` refuses to overwrite its source. `valo tool.vlc` says to use `valo-vm`.
- **D** Without source text an error has one line with its place. The access path (`rows[1][3]:`) and the text of a failed `assert` are missing.
- **Open** · A `.vlc` file names libraries by their absolute path on the build machine.

Tests: [`runner.rs`](../vm/tests/runner.rs) runs every golden program without flags through `valo-vm` and compares output, exit code and trace. `build_writes_bytecode` in `compiler/tests/cli.rs`.

### 12.10

[`cache.rs`](../compiler/src/cache.rs) behind the feature `cache` (part of `full`). `valo FILE` uses it; applications get it with `Builder::cache` and `Script::compile` of `valo-embed` (feature `compile`).

**Gate** · A hit must take at most half the time of a miss. It is on by default. Medians of 100 or more release runs of the whole process:

| Program | Off | Miss | Hit | Hit / miss |
|---|---|---|---|---|
| counter | 2.59 ms | 2.90 ms | 0.92 ms | 0.32 |
| search | 2.91 ms | 3.21 ms | 0.99 ms | 0.31 |
| chat (recorded events) | 4.57 ms | 5.08 ms | 1.26 ms | 0.25 |
| rich | 9.07 ms | 9.67 ms | 2.67 ms | 0.28 |

- **D** No `SourceCache` type. `Builder` already knows root, modules and capabilities, and takes the folder.
- **D** An entry is named by the path of the program and its settings, not by its contents. Editing a program replaces its entry.
- **Found** · Imports are identified by their canonical path. A link that leads elsewhere changes no file that was read, so links are inputs, too (`Input::Link`). `Builder::compile_to_out_dir` now watches them as well.
- **D** The folder must belong to the user and be writable by nobody else, or it is ignored: the VM trusts bytecode.
- **D** Downloaded from crates.io the compiler cannot hash the sources of its VM. There the versions and the fingerprint of the built-ins stand in.

Tests: [`cache.rs`](../compiler/tests/cache.rs), `golden_from_the_cache` (every golden program twice, output and errors byte for byte), [`compile.rs`](../embed/tests/compile.rs).

### 12.7

Verified on 2026-12-25, Linux x86-64, the machine of 12.0.

| Check | Result |
|---|---|
| `make ci` equivalent (format, Clippy, all workspace tests) | passed |
| `make test-builds` (no features, each alone, `compile`) | passed |
| `make test-consumer`, debug and release, copied executable in an empty folder | passed |
| `valo` on WASI under Node, compiled and from the cache | passed |
| `tooling/web/test.mjs` | passed |

[`ci.yml`](../.github/workflows/ci.yml) runs the first three on GitHub. It has not run there yet. macOS and Windows were not tested.

Release profile, medians of 51 runs. Compiling costs what it did in 12.0; decoding now includes the verifier.

| Program | Compile | Decode and verify | of it verify |
|---|---|---|---|
| counter | 0.23 ms | 58 µs | 3 µs |
| search | 0.43 ms | 80 µs | 4 µs |
| chat | 1.75 ms | 202 µs | 21 µs |
| rich | 4.42 ms | 446 µs | 50 µs |

| Through `valo-embed` | Time |
|---|---|
| Start a small program with one function of the application | 3.7 µs |
| Call `price(x)` | 0.15 µs |
| Call a function that calls Rust | 0.16 µs |
| 100 lists of 100 ints, there and back | 93 µs |

| Executable | 12.0 | Now |
|---|---|---|
| `valo` | 5,195,824 B | 5,409,120 B |
| Consumer | 4,741,272 B | 2,528,768 B |
| `valo-vm` | – | 3,368,544 B |

- **Found** · WASI has no process ids, and asking for one panics. `valo build` and the cache named their temporary files with it. `wasm.yml` now runs its program twice with a cache.
- **Found** · Two terminal tests started `valo` through a shell without the environment of the tests and wrote to the user's cache.

Documentation: [the guide of `valo-embed`](../embed/README.md), [chapter 10](../docs/lang/10-rust-embedding.md) for the language side, [chapter 16](../docs/impl/16-embedding.md) for the implementation.
