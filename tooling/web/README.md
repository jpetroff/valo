# valo-web: valo in a browser

The compiler and the VM built for `wasm32-unknown-unknown` (11.6), with
JavaScript glue from the `wasm-bindgen` CLI. No network, processes, threads
or keys: a program runs to its end, then the page repaints.

## Build

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # = the crate's version in Cargo.lock
cargo build --profile web -p valo-web --target wasm32-unknown-unknown
wasm-bindgen --target web --remove-name-section --remove-producers-section \
    --out-dir tooling/web/pkg target/wasm32-unknown-unknown/web/valo_web.wasm
python3 -m http.server -d tooling/web 8000     # then open http://localhost:8000
```

The repository's `rust-toolchain.toml` lists the wasm32 targets, so with rustup the
first `rustup` line is only needed for an older rustup. `web/scripts/build-wasm.sh`
(the docs site's `npm run wasm`) does the build and the `wasm-bindgen` step.

`--target nodejs --out-dir tooling/web/pkg-node` makes the Node version;
`node tooling/web/test.mjs tooling/web/pkg-node` runs the tests.

## API

```js
import init, { run, check, version } from './pkg/valo_web.js';
await init();
const r = run("print('hi')\n", {
  name: 'main.vl',                         // the program's file name
  args: ['a'], env: { USER: 'ann' },       // env::args(), env::get()
  files: { 'data.txt': '…', 'lib/x.vl': '…' },  // fs:: and `import ./lib/x`
  stdin: 'a line\n',                       // io::read_line()
  stdout: (text) => {}, stderr: (text) => {},   // called as the program writes
});
// r = { code, stdout, stderr, files, diagnostics }
check(source, { name, files });            // [{ code, message, file, line, column, endLine, endColumn, label, help }]
```

`code`: 0, 1 after a runtime error, 2 after compile errors, or what
`env::exit(n)` gave. `files` holds every file after the run, the program's
own included.

`import ./x` reads `x.vl` from `files`, next to the importing file.
`import name` finds a library as on disk: `libs/name.vl` in `files`, next to
the main file or in a folder above it; else `term`, `layout` or `prompt`, the
libraries of the repository's `libs/`, built into the wasm. `term` draws
Unicode only when the locale says UTF-8, so pass `env: { LANG: 'C.UTF-8' }`
for boxes like a terminal's.

In the program, `import js` reaches JavaScript (`js::get`, `set`, `call`,
`eval`, values as JSON) and `import dom` the page (`dom::text`, `html`,
`value`, `get_text`, `attr` by CSS selector). `env::platform()` is
`'browser'`; `time::sleep` and loops with `time::every` spin until their time
has passed.
