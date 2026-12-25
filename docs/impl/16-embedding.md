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
