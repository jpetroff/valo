# valo-embed

Run valo programs inside a Rust application. They are compiled when the
application is built, and their bytecode is part of its executable. The
application calls their public functions, and they call functions that it
offers.

A complete application is in [`tests/consumer`](tests/consumer).

## Set up

```toml
[dependencies]
valo-embed = { path = "../valo/embed" }

[build-dependencies]
valo-compiler = { path = "../valo/compiler", default-features = false }
```

Take both from the same revision: bytecode of another version is refused.

`api/app.vla` declares what programs can call:

```text
## Twice as much.
pub fn double(n: int) -> int
```

`scripts/pricing.vl` is a program:

```text
import app

let base = 2
pub fn price(x: int) -> int = app::double(x + base)
```

`build.rs` compiles it:

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    valo_compiler::embed::Builder::new()
        .module_file("app", "api/app.vla")
        .compile_to_out_dir("scripts/pricing.vl", "pricing.vlc")?;
    Ok(())
}
```

The application runs it:

```rust
use valo_embed::{Engine, Module, RestrictedHost};

const PRICING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pricing.vlc"));

let mut host = RestrictedHost::new();
let mut engine = Engine::new();
engine.register(Module::new("app").function("double", |n: i64| n * 2)?)?;
let mut pricing = engine.load(&mut host, PRICING)?;
let price: i64 = pricing.call("price", (19,))?;
```

Check a program without building the application:

```bash
valo check --target embedded --interface app=api/app.vla scripts/pricing.vl
```

## Types

| Rust | valo |
|---|---|
| `()`, `bool`, `i64`, `f64`, `String` | `()`, `bool`, `int`, `float`, `str` |
| `Vec<T>` | `list<T>` |
| `Option<T>` | `T \| none` |
| a function returning `Result<T, E>` | `T ! err`, with the text of `E` |
| `ValoResult<T>` of a call | `T ! err` |

Functions have at most eight parameters. A program whose declarations differ
from the Rust functions does not start.

## What a program may do

By default: compute. Everything else is allowed three times.

| Where | How | If it is missing |
|---|---|---|
| `build.rs` | `Builder::allow(Cap::Fs)` | the build fails with E0508 at the line |
| `Cargo.toml` | the feature `fs` of `valo-embed` | `LoadError::Capabilities` |
| the application | `RestrictedHost::new().allow(Cap::Fs)` | `LoadError::Capabilities` |

With `Builder::optional(Cap::Fs)` the program starts without it, and only a
call that needs it fails (R0502). Printing goes nowhere until
`RestrictedHost::stdout` says where. Tasks (`task::spawn`) do not run in
embedded programs.

## Programs that change while the application runs

The feature `compile` puts the compiler into the application:

```rust
use valo_embed::{Builder, Script};

let builder = Builder::new().root("/etc/shop").cache("/var/cache/shop/valo");
let script = Script::compile(&builder, "pricing.vl")?;
```

With `cache` a program is compiled only the first time and after a change in it
or in a file it imports. The folder must belong to the user who runs the
application, and nobody else may write to it; otherwise it is not used.

## Failures

`CallError::Fault` has the code, the message, and the trace with files and
lines. The program can be called again. After `env::exit` or a panic in a
function of the application it is closed.

## Threads and stack

A program stays on its thread. For several threads, decode the bytes on each.
Functions such as `map` that call back into the program take stack:
`Engine::nesting` limits how deep they can be nested.

## Cost

Decode once (`Script`), start as often as you like, call as often as you can.
On a Ryzen AI MAX+ 395: decoding 8 to 90 KB of bytecode takes 0.06 to 0.43 ms,
starting a small program 0.65 µs, a call 0.16 µs.

Load only bytecode that your own compiler wrote. Nothing limits the time and
memory of a program.
