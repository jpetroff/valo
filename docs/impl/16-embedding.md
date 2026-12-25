# 16. Embedding valo in a Rust application

An application compiles its scripts in `build.rs` with `valo-compiler`, puts
the bytecode into its executable, and runs it with `valo-embed`, which holds
the VM and no compiler. Guide with examples: [`embed/README.md`](../../embed/README.md).

## 16.1 Functions of the application

Files: [`compiler/src/interface.rs`](../../compiler/src/interface.rs),
[`compiler/src/modules.rs`](../../compiler/src/modules.rs) (`Walk::app_module`),
[`compiler/src/codegen.rs`](../../compiler/src/codegen.rs) (`host_imports`).

The application declares what scripts can call, in valo syntax without
bodies:

```text
pub fn double(n: int) -> int            api/app.vla
```

`import app` makes that file a module of the program (`Module::app`), parsed
like the headers in `std/` (`parser::parse_std`, `FnDef::native`). Its
functions have global slots (`GlobalSlot::Host`) and signatures like all
others, so nothing else in the compiler treats their calls in a special way.
Restrictions (`interface::check`, E0509): only public functions, no defaults,
at most `MAX_PARAMS` parameters, only types both languages have.

After code generation `host_imports` looks for the slots that some `GETGLOBAL`
reads. Those functions make up `Program::imports`, in the order of their
declaration, and their slots are `GlobalKind::Host(i)`. An application has to
provide no more than these.

## 16.2 Linking and calling

Files: [`vm/src/link.rs`](../../vm/src/link.rs), [`vm/src/vm.rs`](../../vm/src/vm.rs)
(`Vm::bind`, `can_start`, `call_host`).

An application gives the VM a `Binding` per function (path, types, Rust
closure) before it starts a program. `link::link` finds the binding of every
entry of `Program::imports` by name and compares the types, where only the
order in a union may differ. If one is missing or has other types, nothing of
the program runs (R0502); `Vm::link_errors` tells the reasons one by one.

`prepare` fills the slot of a function with `Value::Host(HostFn)`: which import
it is, and its declaration. The closures stay in the VM, so values never hold
Rust code. `CALL`, `TAILCALL` and `call_value` reach `Vm::call_host`:

1. The number and types of the arguments are checked (R0207, R0204), as at the
   start of a function in valo.
2. The closure gets them and returns a `Reply`: a value, or the text of an
   `err`. The VM makes the `err`, since it knows the place of the call.
3. The value is checked against the declared result.

The closure does not get the VM. It cannot call the program, so no frame can
be above it and stack traces need no line for it; an error points at the call.

The functions belong to the thread of the VM. `portable.rs` refuses to copy
them, and a program that uses any gets no `task` capability.

## 16.3 Bytecode as a file

Files: [`vm/src/artifact.rs`](../../vm/src/artifact.rs),
[`vm/src/verify.rs`](../../vm/src/verify.rs).

| Bytes | Content |
|---|---|
| 0–3 | `VALO` |
| 4–5 | format version (`FORMAT`), then two zero bytes |
| 8–11 | fingerprint of the built-ins and instructions (`artifact::core`) |
| 12–19 | capabilities: required, optional (`Caps::bits`) |
| 20–27 | length of the payload |
| 28– | `Program`, written by postcard |

Numbers are little-endian. Bytecode refers to built-ins by number, so it fits
only a VM with the same ones. The fingerprint is computed from their names,
parameters and capabilities, not from the features of a build, which only turn
functions off. Nobody has to remember to raise a version for it. `FORMAT`
stands for the layout of `Program`; a test with fixed bytes fails when that
changes.

`decode` checks the header, reads the program, and calls `verify`: every
register, constant, jump, function, global, type and position exists. This
costs a tenth of reading or less. Debug builds of the compiler run `verify` on
everything they compile, so each golden test tests it. It guards against
damaged files and other versions. It does **not** make bytecode from a
stranger safe: load only what your own compiler wrote.

## 16.4 Compiling in `build.rs`

Files: [`compiler/src/embed.rs`](../../compiler/src/embed.rs),
[`compiler/src/modules.rs`](../../compiler/src/modules.rs) (`Recording`,
`Libraries::within`).

`Builder` compiles for `Target::embedded`: a program may use what `allow` and
`optional` name and the target system has; the rest is E0508. The features of
`valo-vm` in the build script say nothing about those in the application, so
they are not looked at. The application checks when it loads the program.

The result depends on the package alone. `VALO_PATH` is ignored, and `libs/`
folders count only inside the package. Names of files are relative to it, so
the bytes are the same on every machine.

`Recording` wraps a loader and notes each file that was read, and each file
that was looked for and would have been taken. Cargo gets the first ones as
they are, and for the others the nearest folder that exists. Cargo looks at
everything in a folder, so the package itself, which holds `target/`, is never
among them.

## 16.5 The Rust interface

Files: [`embed/src/`](../../embed/src/lib.rs).

`Engine` collects the bindings, `Script` holds a decoded `Rc<Program>`, and
`Instance` a VM. Loading goes through `Vm::missing`, `Vm::link_errors` and
`Vm::init` in this order, so each kind of failure has its own `LoadError`.

A Rust type implements `Boundary::valo_type` once; registration, linking and
the messages of failed conversions all use it. The traits are sealed.
`HostFunction<Args>` is implemented for closures of zero to eight arguments;
`Args` keeps these implementations apart.

Errors are copied out of the VM with their positions resolved, hold no `Rc`,
and can go to other threads.

**Stack.** The VM runs on the thread of the application, not on one of its
own. Every nested callback (`map` in `map`) is a Rust recursion, and
overflowing the stack ends the process. `examples/stack.rs` measures it: 3.5
KiB for a level with optimisation, 48 KiB without. `Options::nesting` lowers
`MAX_REENTRY`, and `valo_embed::NESTING` is 200 or 25, which leaves room on the
2 MiB of a thread nobody configured.

## 16.6 Programs that change

An application can compile programs while it runs: the feature `compile` of
`valo-embed` adds `Script::compile(&builder, entry)`. The `Builder` is the one
of build scripts; `Builder::cache(dir)` keeps the results as described in
[9.5](09-driver-and-cli.md). The feature links the compiler, so it is off by
default.
