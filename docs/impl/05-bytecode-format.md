# 5 Bytecode format

Code: `vm/src/opcode.rs`, `chunk.rs`, `disasm.rs`. As a file: §16.3.

## 5.1 Instruction encoding

`Instr(u32)`: the low byte is the opcode, then `A` (bits 8–15), `B` (16–23), `C` (24–31), each a register, count or flag. `Bx` (u16) or `sBx` (i16) take the place of `B` and `C`; `sJ` (i24) of all three. Constructors `Instr::abc`, `abx`, `asbx`, `sj`; property tests prove encode/decode.

## 5.2 Instruction set

`R` registers of the frame, `K` constants, `G` globals. "Skip" means: jump over the next instruction, which is a `JMP`.

| Opcode | Meaning |
|---|---|
| `LOADUNIT A`, `LOADNONE A`, `LOADBOOL A B`, `LOADI A sBx`, `LOADK A Bx` | load a constant |
| `MOVE A B`, `TAKE A B` | copy; `TAKE` leaves `()` behind, so that a list stays unshared |
| `GETGLOBAL A Bx`, `SETGLOBAL A Bx` | `G[Bx]`; not set yet: R0302 |
| `GETUPVAL A B`, `GETSELF A` | a captured value; the running closure |
| `ADD SUB MUL DIV IDIV MOD POW A B C`, `NEG A B` | arithmetic, or the operator method of a record |
| `EQ NE LT LE A B C`, `NOT A B` | `>` is `LT` with the operands swapped |
| `TEST A B` | `R[A]` must be a bool (R0203); skip if it is not `B` |
| `JMP sJ` | relative to the next instruction |
| `CALL A B`, `TAILCALL A B` | `R[A] = R[A](R[A+1..=A+B])` |
| `CALLOWN A B`, `TAILOWN A B` | the running fn calls itself, accumulators included, count not checked |
| `LOOP A B` | `R[0..B] = R[A..A+B]`, all other registers `()`; a `JMP` to the body follows |
| `RETURN A` | checks `ret_type` and `Frame::ret_checks` |
| `CLOSURE A Bx` | child `Bx` with its captures |
| `LOADMISSING A`, `JMPIFSET A sBx` | an argument left out; skip its default |
| `CHECKTYPE A Bx`, `ISTYPE A Bx` | against `checks[Bx]`: R0204; skip if it fits |
| `UNPACK A B C`, `MATCHTEXT A Bx`, `NOMATCH A B C` | `match`: content of `ok`/`err`; holes of a text pattern; nothing fits (R0209, R0210) |
| `CONCAT A B C`, `NEWLIST`, `NEWTUPLE`, `NEWDICT` | from `C` registers (pairs) starting at `B` |
| `INDEX A B C`, `GETFIELD A Bx`, `METHOD A Bx` | `R[B][R[C]]`; `.K[Bx]`; method `K[Bx]` of the value in `R[A+1]` |
| `NEWOBJ A Bx` | record or class of type `Bx`, only in constructors |
| `TRY A B C` | `?`; `C = 1` lets a value that is no result pass (top-level lines) |
| `ASSERT A B`, `ECHO A` | `B = 1`: both sides of the comparison are in `R[A+1]`, `R[A+2]` |

Numbers are dense and only appended (test `opcode_numbering_is_dense`).

## 5.3 Prototypes and programs

`Proto`: one function. `arity` (without accumulators), `required`, `accs`, `loop_start` (target of own loops), `num_regs`, `code`/`spans` (same length), `consts`, `protos` (children), `locals` (debug ranges), `upvals`, `checks`, `patterns`, `ret_type`, `overloads` (not empty: a dispatcher), `sigs`. `Program`: `inits` (top-level code of imported files, in order), `main`, `globals` (the natives have the first slots), `types`, `natives`, `files`, `needs` (capabilities), `imports` and `exports` (embedding). `chunk::Type` is the type language of the VM; `Type::outer` forgets inner types, for overloads.

Constants are kept once per prototype, floats by bit pattern. `ProtoBuilder` builds prototypes for tests of the VM without the compiler.

## 5.4 Reading a disassembly

`--dump bytecode`. Reading a line: `0001  [1:23]  LOADI  1 1  ; comment` is pc, line and column, instruction, and what the operand means (constant, global, jump target, type). Below each function: `constants:`, `upvals:` with their source (`<- R0`), `locals:` with pc ranges; at the end `types:`.

## 5.5 Change points

| Change | Place |
|---|---|
| opcode | end of `opcodes!`, arm in `Vm::execute`, emit in `codegen.rs`, comment in `disasm.rs`, `verify.rs` |
| kind of constant | `Const`, `LOADK` arm, `const_repr`, `const_entry`, `ConstKey` |
| layout of `Program` | raise `artifact::FORMAT` (§16.3) |
