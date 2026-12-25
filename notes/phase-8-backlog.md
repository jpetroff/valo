# Valo backlog

The active backlog has **44 items** in four groups. IDs such as A01 are review IDs. Phase numbers and older implementation IDs stay unchanged. [Dropped ideas](dropped.md) are recorded separately.

## A · Rust embedding

Follow [phase 12](phase-12-embedding.md) for the API, implementation order and acceptance tests. The target is a Rust executable that embeds its own compiled Valo and supports calls in both directions.

| ID | Step | Deliverable |
|---|---|---|
| A01 | 12.0 | Runtime crate and an independent Rust consumer fixture |
| A02 | 12.1 | Public root functions exported by resolved global slot |
| A03 | 12.2 | Initialize once, invoke repeatedly and recover after errors |
| A04 | 12.3 | Type-check imports against application-provided declarations |
| A05 | 12.4 | Bind Rust callbacks and their state to each VM |
| A06 | 12.5 | Cargo build-time compilation and verified, versioned embedded bytecode |
| A07 | 12.6 | Typed calls, conversions, diagnostics and host permissions |
| A08 | 12.7 | Verify the executable in isolation, measure costs and document usage |
| A09 | 12.8 | Capabilities: optional parts of a build, rejected early where they are missing |
| A10 | 12.9 | `valo build` and the VM-only runner `valo-vm` |
| A11 | 12.10 | Compiled programs reused between runs |

## I · Runtime and compiler performance

Formerly 8.10. Compare each change with the current [VM and compiler](architecture.md) on the same target and profile. Preserve observable behavior and source locations.

| ID | Work |
|---|---|
| I01 | Benchmark structurally shared lists and maps against copy-on-write updates. |
| I02 | Evaluate moving collection helpers into a Valo prelude after I01. |
| I03 | Avoid checking unchanged, already-typed fields again during record spread. |
| I04 | Try pointer identity before structural equality where the results agree. |
| I05 | Compile `map`, `each` and comprehensions to bytecode to reduce native re-entry. |
| I06 | Delta-compress instruction source locations. |
| I07 | Fuse comparison and conditional jump instructions. |
| I08 | Evaluate immediate and register-or-constant operands. |
| I09 | Evaluate an intermediate representation for optimization. |
| I10 | Measure cold startup against the target of less than 20 ms. |

## K · Editor and language server

[Language server implementation](../tooling/lsp/README.md) · L2–L5

| ID | Work |
|---|---|
| K01 | References, document highlights and safe rename across scopes and captures |
| K02 | Document outline for functions and types |
| K03 | Completion for visible names, keywords and comprehension variables |
| K04 | Field completion for records and dictionaries, plus field navigation |
| K05 | Constructor completion and display of match coverage diagnostics |
| K06 | Semantic tokens, including expressions inside strings |
| K07 | Quick fixes from structured diagnostics |
| K08 | Parameter hints and effect hints where metadata exists |
| K09 | Range formatting |
| K10 | Workspace indexing and incremental recomputation |
| K11 | Go to definition inside standard library sources |
| K12 | Run and debug test code lenses when the host supplies test targets |

## L · Debug adapter

[Debugger implementation](../tooling/dap/README.md) · D5–D7 and inspection improvements

| ID | Work |
|---|---|
| L01 | Evaluate expressions and calls in paused frames. |
| L02 | Conditional, hit-count and function breakpoints, plus logpoints. |
| L03 | Integrated terminal, stdin, launch arguments, working directory and environment. |
| L04 | Debug `.vlc` artifacts and check source identity when checksums are available. |
| L05 | List loaded sources. |
| L06 | Step back and reverse-continue when replay data is available. |
| L07 | Inspect task stacks and stop at breakpoints in worker VMs. |
| L08 | Expose a dry-run launch option when supported by the host. |
| L09 | Page lists and verify stepping through callbacks and early returns. |
| L10 | Show exception source snippets and annotated variable types. |
| L11 | Display tagged union variant names when provided by the target. |

**Scope** · K05, K08, K12, L04, L06, L08 and L11 cover tooling only. If a target lacks the required data or capability, leave that part pending. These entries do not authorize new language features, standalone commands or runtime services.
