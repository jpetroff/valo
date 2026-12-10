# web: the valo documentation site

Interactive documentation for valo. The pages are the markdown of
[`docs/lang`](../docs/lang) and [`docs/impl`](../docs/impl), read at build time,
and every ```` ```valo ```` block in them is an editable example that runs in the
browser. The compiler and VM come from [`tooling/web`](../tooling/web), built to
WebAssembly. There is also a playground at `/playground`.

Stack: Svelte 5, Vite, Tailwind v4 and shadcn-svelte, with components and the theme
from the Spark UI registry.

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

`components.json` is the shadcn-svelte config. Components come from the Spark UI
registry (index at `/r/registry.json`), by URL:

```bash
npx shadcn-svelte@latest add https://5173--main--spark-ui--eugene.coder.intranet/r/button-svelte.json
```

Installed so far:

| Item | Where | What |
|------|-------|------|
| `spark-styles` | `src/lib/@ui/styles`, and `src/lib/components/ui/styles` (copy pulled in by the button) | cascade layers and functional tokens |
| `spark-theme-default` | `src/lib/@ui/themes/default` | dark theme: palette, semantic tokens, per-component CSS, Tailwind adapter |
| `button-svelte` | `src/lib/components/ui/button` | `Button` / `Button.Root` |

`src/app.css` imports the theme and its Tailwind adapter, so utilities like
`bg-spark-surface` and `text-spark-text-muted` work. It also points shadcn's
variables (`--background`, `--primary`, …) at Spark tokens, so components added
later from the shadcn-svelte registry match. Tailwind utilities are layered
above Spark's layers, so a class on a Spark component overrides it.

Notes on the registry (checked 2026-12-09):

- **Only `button-svelte` is a Svelte component.** The other 63 items
  (`select-react`, `field-react`, `dialog-react`, …) are React only, so the site's
  other controls are plain Svelte with Spark tokens. The React items do install
  cleanly: each is a `registry:lib` item, and it and its `source-*` dependencies
  land together under `src/lib/@ui/<name>` (plus shared code in
  `src/lib/@ui/_spark`), with every import resolving. Using one would need `react`,
  `react-dom` and the item's other npm dependencies (`add --no-deps` skips them),
  and a way to mount React inside Svelte.
- **Links use the public URL** (the registry's `homepage`), so `add` works from any
  machine that can reach it.
- **Items that bring `spark-styles` stop at an "overwrite existing files?"
  prompt**, since it is already installed. `--yes` does not answer it; pass
  `--overwrite`. The registry's copy matched ours, so this changed nothing.
- The CLI's log says dependencies were "installed at `src/lib/<item-name>`". That
  line is wrong: files go where their registry `target` says, under `src/lib/@ui/`.
- The registry must stay publicly shared in Coder: a private port redirects to
  the Coder login page, and the CLI cannot send credentials.

## Layout

```text
src/
├── App.svelte               header, sidebar, routes
├── app.css                  Tailwind + Spark theme, shadcn variables, .doc prose styles
└── lib/
    ├── router.svelte.ts     history routing, link interception
    ├── highlight.ts         Shiki with the valo grammar
    ├── share.ts             programs in playground URLs (#code=…)
    ├── docs/                content.ts (pages from ../docs), markdown.ts (segments)
    ├── valo/                runtime.ts, worker.ts, runner.svelte.ts, pkg/ (generated)
    ├── pages/               Home, DocPage, Playground
    ├── components/          CodeEditor, Example, OutputView; ui/ from the registry
    └── @ui/                 Spark styles and theme from the registry
```
