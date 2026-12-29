# 10. Embedding valo in Rust

Programs are compiled into a Rust application at build time. Rust side (`build.rs`, types, errors): [embed/README.md](../../embed/README.md). This page: the valo side.

## 10.1 A program for an application

```text
import app                                     # functions offered by the application

let base = 2                                   # top-level code runs once, at the start
fn helper(x: int) -> int = x + base            # private
pub fn price(x: int) -> int = app::double(helper(x))   # callable from Rust
```

- Callable: the `pub fn`s of the **main file** only.
- Types that cross: `()`, bool, int, float, str, lists, `T | none`, and `T ! err` as a result.
- A runtime error ends the call, not the program. After `env::exit(code)` the program is closed; the application goes on.

## 10.2 Functions of the application

Declared in an interface file (`app.vla`), one signature per function, no bodies: `pub fn double(n: int) -> int`, with `##` docs above. No defaults, named types, type parameters or overloads (E0509). They are compared with the Rust functions at the start.

## 10.3 What a program may use

Computing and `print` only, unless the application allows more: E0508 ``` `fs::read` is not available here: it needs files ```; optional parts are R0502 when called. Tasks do not work.

## 10.4 Checking a program

```bash
valo check --target embedded --interface app=api/app.vla scripts/pricing.vl
```
