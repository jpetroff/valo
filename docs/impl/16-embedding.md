# 16. Embedding valo in a Rust application

`build.rs` compiles with `valo-compiler`; the application holds bytecode and `valo-embed` (VM, no compiler). Guide with examples: [embed/README](../../embed/README.md). For script authors: [lang 10](../lang/10-rust-embedding.md).

## 16.1 Functions of the application

Declared in a `.vla` file, parsed like the headers of `std/` (`parse_std`, `Walk::app_module`), so calls are nothing special for the compiler (`GlobalSlot::Host`). `interface::check` (E0509): public, no defaults, at most `MAX_PARAMS` (8), only types both languages have. `host_imports` (`codegen.rs`) puts only the functions that some `GETGLOBAL` reads into `Program::imports`.

## 16.2 Linking and calling

`vm/src/link.rs`: the application gives a `Binding` per function (path, types, closure); `link::link` compares them with the imports before anything runs (R0502; `Vm::link_errors` lists all). The slot gets `Value::Host`; closures stay in the VM. `Vm::call_host` checks arguments, calls, turns the `Reply` into a value or an `err` with the place of the call, checks the result. The closure does not get the VM, so it cannot call back. Programs that use host functions get no tasks.

## 16.3 Bytecode as a file

`vm/src/artifact.rs`, little-endian: `VALO` · format version (`FORMAT`) · fingerprint of built-ins and instructions (`artifact::core`) · capabilities · length · `Program` by postcard. Built-ins are referred to by number, so a file fits only a VM with the same table; the fingerprint sees that by itself, but **`FORMAT` must be raised when the layout of `Program` changes** (a test with fixed bytes fails). `verify.rs` checks that every register, constant, jump and type exists. It protects against damage, not against malice.

## 16.4 Compiling in `build.rs`

`compiler/src/embed.rs`, `Builder`: `Target::embedded` with what `allow` and `optional` name. The result depends on the package only: `VALO_PATH` is ignored, names are relative, bytes are the same everywhere. `Recording` tells Cargo which files were read or looked for; never the package folder itself, which holds `target/`.

## 16.5 The Rust interface

`embed/src/`: `Engine` (bindings), `Script` (decoded program), `Instance` (a VM). Loading: `Vm::missing`, `Vm::link_errors`, `Vm::init`, each with its own `LoadError`. `Boundary::valo_type` is the one place that maps Rust types; the traits are sealed. Errors hold no `Rc` and can go to other threads.

**Stack**: the VM runs on the application's thread. Nested callbacks recurse in Rust: 3.5 KiB a level with optimisation, 48 KiB without (`examples/stack.rs`), so `Options::nesting` defaults to `valo_embed::NESTING`, 200 or 25.

## 16.6 Programs that change

Feature `compile`: `Script::compile(&builder, entry)` at run time, kept with `Builder::cache(dir)` as in §9.5.
