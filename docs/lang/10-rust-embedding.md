# 10. Embedding Valo in Rust

**Planned.** The current CLI compiles and runs a [.vl source file](03-running-and-tooling.md). The embedding API described here is a design for Rust applications. It is not available in the current release.

## What the application would do

A Rust executable would include its own compiled Valo program. Rust would call public functions from the root module, and Valo could call Rust functions that the application explicitly provides.

For example, the [pricing example](../../notes/phase-12-embedding.md) exposes a Valo function called `price`. It adds a base amount of 2 to its argument and calls a Rust function named `app::double`. Calling `price(19)` from Rust would return 42. A second call with 20 would return 44, using the same initialized VM.

## How the parts fit together

1. **Build.** A Cargo build script would compile the application’s Valo sources, check imports against the Rust application’s declarations and include the resulting bytecode in the executable.
2. **Load.** The application would register its callbacks and supply a host for I/O. Loading would verify the bytecode and callback signatures before running module initialization.
3. **Call.** Rust would invoke an exported function by name. The API would convert arguments and results, report failures with source locations and keep private helpers internal.

The [implementation plan](../../notes/phase-12-embedding.md) covers the proposed Rust API, compiler and VM changes, and acceptance tests. See [modules and libraries](08-modules-and-libraries.md) for imports available today.
