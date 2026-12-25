# Dropped ideas

These **120 items** are outside the [active backlog](phase-8-backlog.md). Review IDs identify the original choices. A dropped proposal does not change existing behavior or retire a shipped feature.

## B · Bytecode distribution and extensions

- **B01** Standalone bytecode CLI and runner · **B02** Source fingerprints and format migration · **B03** Self-appending executable · **B04** Isolation and budgets for untrusted scripts
- **B05** Reusable extension crates and custom CLI · **B06** Macro-generated bindings · **B07** Rich Rust values and opaque handles · **B08** Generic native overloads · **B09** Async, re-entrant or worker callbacks
- **B10** Shared libraries and C ABI · **B11** WASM plug-ins · **B12** Standard header migration and separate interface rules · **B13** Custom module discovery in CLI, LSP and formatter

## C · Patterns, records and types

- **C01** List, rest, tuple and dictionary patterns · **C02** Record and variant patterns · **C03** Alternatives, ranges and aliases · **C04** Exhaustiveness analysis · **C05** Destructuring bindings · **C06** Destructuring comprehensions
- **C07** Tagged unions and variant constructors · **C08** Binary and search trees · **C09** Nested validation and coercion · **C10** Dictionary spread for records and calls · **C11** Separate positional constructor diagnostic
- **C12** Union-wide member checks · **C13** Generic field inference · **C14** Full static inference, consistent type variables and row polymorphism

## D · Syntax, operators and collections

- **D01** Negative indexing and slice bounds · **D02** Lazy streams and pull iterators · **D03** Optional-value filtering syntax or helpers · **D04** Triple-quoted strings · **D05** Sets · **D06** Tuple comparison and concatenation
- **D07** Colon-free conditionals · **D08** Required arguments by name · **D09** Regex lookaround and backreferences · **D10** Custom equality · **D11** Reflected operators · **D12** User-defined dictionary keys and hashing · **D13** Formatting hooks
- **D14** Raw access to wrapped strings and booleans · **D15** Field, method and signature visibility changes · **D16** Private distinct-type constructors · **D17** Recomputed copy defaults · **D18** Nested JSON wrapping changes · **D19** Receiver placeholders · **D20** Method overloads

## E · Diagnostics, testing and effects

- **E01** Unused shadowed binding warnings · **E02** Ignored result and update checks in functions · **E03** Error-propagating iteration · **E04** Pre-read flush diagnostics · **E05** JSON diagnostics · **E06** Structured instrumentation
- **E07** Test discovery, blocks and CLI · **E08** Per-test mocks · **E09** Dry runs and effect traces · **E10** Record, replay and deterministic execution · **E11** Purity inference and reporting · **E12** Loop I/O warnings and effect restrictions · **E13** Explicit purity assertions
- **E14** Secret redaction · **E15** Default timeouts and unchecked failure lints · **E16** Idempotent plan/apply helpers

## F · State, events and terminals

- **F01** Open versus plain state parameters · **F02** Local loop error handlers · **F03** Context dependencies · **F04** Cached computations · **F05** Event-driven task groups · **F06** Extensible event queues
- **F07** File watching and log tailing · **F08** Live input lines and timer sources · **F09** Signal events and terminal recovery · **F10** Terminal line flushing and explicit flush API · **F11** Quiet input
- **F12** Host-rendered frames · **F13** Progress and spinner library · **F14** Background animation and redraw limits · **F15** Reactive screen drawing and prompt integration

## G · Processes and concurrency

- **G01** Task cancellation · **G02** Detached processes · **G03** Block-owned jobs and stoppable host threads · **G04** Bounded command pools · **G05** Streaming job output and exit events
- **G06** Background native jobs · **G07** Resumable polling and async host runtime · **G08** Coroutines · **G09** Implicit spawn warnings · **G10** Pure-only parallel map and ownership benchmarks · **G11** Windows process support

## H · Standard library and language experiments

- **H01** Bytes and binary I/O · **H02** HTTP client · **H03** TLS · **H04** SSH · **H05** DNS and TCP checks
- **H06** YAML · **H07** TOML · **H08** CSV · **H09** Markdown parsing and rendering
- **H10** Datalog rules · **H11** PEG grammar values · **H12** Line-oriented CLI shortcuts · **H13** Interactive REPL

## J · Portability and modular builds

- **J01** Per-module build features and test matrix · **J02** Target-aware compilation and availability errors · **J03** Single-thread WASM task fallback · **J04** Browser waits and DOM events in loops
- **J05** Browser stack and host default changes · **J06** Additional WASI targets and diagnostics · **J07** Real-browser CI · **J08** Slim WASM and regex size experiments · **J09** Windows terminal backend

## M · Release and distribution options

- **M01** Additional release platforms · **M02** Static musl binaries · **M03** macOS signing and notarization · **M04** Editor tool archives
- **M05** Registry publication · **M06** Installer or Homebrew tap · **M07** Changelog · **M08** Native PR and pre-tag checks · **M09** Minimum Rust version and cross-platform terminal verification
