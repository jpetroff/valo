# web: the valo documentation site

Interactive documentation for valo. The pages are the markdown of
[`docs/lang`](../docs/lang) and [`docs/impl`](../docs/impl), read at build time,
and every ```` ```valo ```` block in them is an editable example that runs in the
browser. The compiler and VM come from [`tooling/web`](../tooling/web), built to
WebAssembly. There is also a playground at `/playground`.

Stack: Svelte 5, Vite and Tailwind v4, with components and the theme from the
Spark UI registry, installed with the shadcn CLI.

## Run it

Needs Node 20+, [rustup](https://rustup.rs) and `wasm-bindgen-cli` at the version
in `Cargo.lock`. The repository's `rust-toolchain.toml` names the toolchain and its
wasm32 targets, so rustup installs them on first use (or `rustup toolchain install`):

```bash
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # = the crate's version in Cargo.lock
```

`npm run wasm` runs `scripts/build-wasm.sh`: `cargo build --profile web -p valo-web`,
then `wasm-bindgen --target web` into `src/lib/valo/pkg/` (git-ignored). Both
`dev` and `build` run it first; it takes well under a second when nothing changed.
The script uses rustup's toolchain even when another Rust comes first on `PATH`
(one without the wasm32 standard library fails with "can't find crate for `core`"),
and stops with the install command when `wasm-bindgen` is missing or not the
version in `Cargo.lock`.

The site routes by path (`/docs/lang/05-bindings-and-functions`), so a static host
must serve `index.html` for unknown paths (SPA fallback).

## How examples run

`src/lib/valo/runtime.ts` compiles the wasm module once. Each run gets its own
Web Worker (`worker.ts`), which instantiates the module and streams output back.
A worker can be terminated, so **Stop** and the 10 s timeout end endless loops.
One spare worker is kept warm. Programs that `import dom` need the page's
`document`, so they run on the main thread and cannot be stopped. Compile errors
while typing come from `check` in a long-lived worker and appear as squiggles in
the editor.

`src/lib/docs/markdown.ts` turns a page into HTML and examples, keeping the
manual's conventions:

- a ```` ```stdin ```` block right before a program is its standard input;
- a plain or ```` ```text ```` block right after a program without `# →` comments
  is its expected output. The example shows it before the first run, then says
  whether the real output matches;
- a block whose first line names a file (`# lib/shapes.vl`) is that file, and every
  example on the page can import it.

Links between doc files become site links; links to other repository files go to
GitHub. Highlighting uses Shiki with the VS Code extension's grammar
(`tooling/vscode/syntaxes/valo.tmLanguage.json`).

Libraries work as on disk: `import layout` finds `libs/layout.vl` among the
page's files, else the built-in `term`, `layout` and `prompt` (`tooling/web`
embeds the repository's `libs/`). Programs get `LANG=C.UTF-8` by default
(`runtime.ts`), so `term` and `layout` draw Unicode, as in a UTF-8 terminal.

What the browser host cannot do: processes (`$(…)`), network, tasks and keys.
Examples that use these show the error. Of the 128 examples in the docs, 99
exit with code 0 and most of the rest show an error on purpose. Of the 14 with
expected output, 12 match; the other two run a process and open a server.

## Components: the Spark UI registry

Components and the theme come from the Spark UI registry, installed with the
`shadcn` CLI. `components.json` names the registry as `@spark`; add items by name:

```bash
npm run ui -- @spark/toast-svelte          # Svelte components are <name>-svelte
npm run ui -- @spark/spark-theme-default
```

Add `--overwrite` to update files that already exist (shared `_spark/` code is
skipped when identical).

Where items land (the registry's `@ui/...` and `@components/...` targets follow the
`ui` and `components` aliases):

| Item | Where |
|------|-------|
| `*-svelte` components, `spark-styles`, shared `_spark/` code | `src/lib/components/ui/` |
| `spark-theme-default` | `src/lib/components/css/default/` |

`src/app.css` imports the functional foundation, the theme and its Tailwind adapter,
so utilities like `bg-spark-surface` and `text-spark-text-muted` work. Tailwind
utilities are layered above Spark's layers, so a class on a Spark component
overrides it.

Only the Spark registry is ever contacted:

- `tailwind.baseColor` is `""`. With a base color set, shadcn fetches
  `ui.shadcn.com/r/colors/<color>.json` on every add.
- `style` is `""`. It only matters for bare-name dependencies, which Spark items do
  not use.
- The `ui` script sets `REGISTRY_URL` to the Spark registry, so anything that would
  fall back to shadcn's default registry asks Spark instead and fails there.
- The registry must stay publicly shared in Coder: a private port redirects to the
  Coder login page, and the CLI cannot send credentials.

## Layout

```text
src/
├── App.svelte               header, sidebar, routes
├── app.css                  Tailwind + Spark theme, .doc prose styles
└── lib/
    ├── router.svelte.ts     history routing, link interception
    ├── highlight.ts         Shiki with the valo grammar
    ├── share.ts             programs in playground URLs (#code=…)
    ├── docs/                content.ts (pages from ../docs), markdown.ts (segments)
    ├── valo/                runtime.ts, worker.ts, runner.svelte.ts, pkg/ (generated)
    ├── pages/               Home, DocPage, Playground
    └── components/          CodeEditor, Example, OutputView; ui/ and css/ from the registry
```
