# valo-vm

Bytecode format and runtime for the valo language: instruction encoding
(Lua-style 32-bit iABC/iABx/iAsBx words), function prototypes, immutable
`Rc`-based values, the register-based interpreter, runtime errors with stack
traces, the native function table, and the terminal (`tty.rs`: keys, raw mode,
the width of a text).

The runtime is independent of the compiler. See [the VM chapter](../docs/impl/07-virtual-machine.md) for execution today and [the Rust embedding plan](../notes/phase-12-embedding.md) for the proposed host API.
