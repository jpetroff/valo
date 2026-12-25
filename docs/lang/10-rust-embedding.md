# 10. Embedding valo in Rust

A Rust application can carry valo programs in its executable, call their public
functions, and offer functions of its own to them. The programs are compiled
when the application is built: it ships no source files and no compiler.

The Rust side (setting up Cargo, `build.rs`, types, errors) is in the
[guide of `valo-embed`](../../embed/README.md). This chapter is about the
programs.

## 10.1 A program for an application

```text
import app

let base = 2
fn helper(x: int) -> int = x + base
pub fn price(x: int) -> int = app::double(helper(x))
```

- The application calls the **`pub fn`s of the main file**, here `price`. It
  cannot call `helper`, or functions of imported files.
- **Top-level code runs once**, when the program starts. `base` is there for all
  calls that follow.
- Arguments and results are `()`, bools, ints, floats, strs, lists and values
  that may be `none`. A function that can fail returns `T ! err`: the application
  gets the `err` as a value.
- A **runtime error** ends the call, not the program: the application gets code,
  message and trace, and can call again.
- After `env::exit(code)` the program is closed. The application goes on.

## 10.2 Functions of the application

`app` in the example is a module that the application declares in a file:

```text
## Twice as much.
pub fn double(n: int) -> int
```

Programs use it like any other module, and calls are checked against it. The
declarations have annotations and no bodies; default values, named types,
type parameters and overloads are not possible there (E0509). When a program is
started, valo compares them with the Rust functions, so a program never runs with
functions that do not fit.

## 10.3 What a program may use

An embedded program can compute and print. Files, the network, processes, the
clock and so on have to be allowed by the application; what is not allowed is an
error when the application is built:

```text
error[E0508]: `fs::read` is not available here: it needs files
```

An application can also make a part optional. The program then starts without it,
and a call that needs it is the runtime error R0502. Tasks (`task::spawn`) do not
work in embedded programs.

## 10.4 Checking a program

```bash
valo check --target embedded --interface app=api/app.vla scripts/pricing.vl
```

reports the same errors as building the application. `--interface` names the
module and the file that declares it.
