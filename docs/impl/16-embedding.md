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
