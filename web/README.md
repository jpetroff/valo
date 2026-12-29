# web: the valo documentation site

Interactive documentation for valo, in two collections of versioned pages written
by hand as Svelte components, with text and widgets (runnable examples, diagrams,
callouts, steps, tabs, cards). See [Content](#content).

- **Docs** (`/docs/<version>/…`, [`src/content/docs`](src/content/docs)): the Valo
  book, for people who learn or use the language. See [The book](#the-book).
- **Implementation** (`/implementation/<version>/…`,
  [`src/content/implementation`](src/content/implementation)): how the compiler,
  the VM and the editor tools are built, chapter by chapter.

The markdown manual in [`docs/lang`](../docs/lang) is not part of the site. It is
written for language models: dense, complete, made for grep. Pages link to it on
GitHub for exact rules.

Examples run in the browser. The compiler and VM come from [`tooling/web`](../tooling/web), built to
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

The site routes by path (`/docs/v0.1/language/functions`), so a static host
must serve `index.html` for unknown paths (SPA fallback).

## Content

Each folder of `src/content` is a collection: a header link and a part of the site
at `/<folder>`. Its `collection.json` gives the header title, a description (on the
home page) and the order of the header links:

```json
{ "title": "Implementation", "description": "How the compiler … is built.", "order": 2 }
```

Each folder of a collection named like a version (`v0.1`, `v1.2.3`, `v2.0-beta`)
is one version of it, with its own version menu. Its tree of `.svelte` files is
the tree of pages:

```text
src/content/docs/v0.1/
├── version.json                 label, status, release date
├── index.svelte                 /docs/v0.1
├── getting-started/
│   ├── index.svelte             /docs/v0.1/getting-started (the section's page)
│   └── install.svelte           /docs/v0.1/getting-started/install
└── language/functions/
    ├── index.svelte             /docs/v0.1/language/functions
    └── recursion.svelte         /docs/v0.1/language/functions/recursion
```

- `name.svelte` is a page; `name/index.svelte` is a page whose children are the
  other pages in `name/`. A folder without `index.svelte` is a group in the
  sidebar with no page of its own.
- Files and folders starting with `_` are not pages: put widgets or partials used
  by one version there.
- Every page names itself in its module script. Only literal values are allowed,
  since the server reads them without running the page:

  ```svelte
  <script module lang="ts">
    import type { DocMeta } from '$lib/docs/widgets'
    export const meta = {
      title: 'Recursion and accumulators',  // the h1 and the default sidebar label
      nav: 'Recursion',                     // optional shorter sidebar label
      description: 'Loops without loop statements.',  // under the title, on cards
      order: 1,                             // among siblings; without it: after, by title
      // hidden: true                       // routable but not listed
      // badge: 'new'                       // a tag in the sidebar
    } satisfies DocMeta
  </script>

  <script lang="ts">
    import { Example, Callout, DocLink } from '$lib/docs/widgets'
  </script>

  <h2>Tail calls</h2>
  <p>Plain HTML is prose; h2 and h3 get anchors and make the table of contents.</p>
  <Example code={`print('hi')`} />
  ```

- `version.json`: `{ "label": "v0.1", "status": "current", "released": "2026-12-10" }`.
  `status` is `current` (released), `next` (unreleased) or `archived`. The newest
  `current` version is the default: `/docs` and `/docs/latest/…` open it, and the
  other versions show a banner that points to it. Each collection has its own
  versions.

To add a collection, create `src/content/<name>/collection.json` and a version
folder; the header, the home page and the routes pick it up.

`plugins/docs-manifest.ts` (a Vite plugin) scans the tree and serves it as
`virtual:valo-docs`: each collection's versions, their page trees, and a lazy
import per page. The dev
server watches the tree: a page or folder added or removed rebuilds the sidebar,
and a change to a page's `meta` updates it in place, without a reload. The build
and the dev server warn about links (`<DocLink to>`, `<Card to>`) to pages that do
not exist.

Widgets in `src/lib/docs/widgets` (import them from `$lib/docs/widgets`):

| Widget | What it is |
|--------|------------|
| `Example` | a runnable, editable program: `code`, `stdin`, `files`; indentation in the markup is removed |
| `Code` | a highlighted block that does not run (`lang`: `valo`, `bash`, `rust`, `toml`, `json`, `ts`, `js`, `python`, `text`; optional `title`). Grammars other than valo and bash load when a page needs them |
| `Diagram` | a [Mermaid](https://mermaid.js.org) diagram from `code`; optional `caption`. Mermaid loads only on pages with a diagram; wide diagrams scroll |
| `CodeTabs` | one code block per tab: `items={[{ label, code, lang }]}` |
| `Callout` | `kind`: `note`, `tip`, `warning`, `planned` (not in this version); optional `title` |
| `Steps`, `Step` | numbered steps, each with a `title` |
| `Cards`, `Card` | link cards; `Card to=…` shows the target's title and description unless given |
| `ChildPages` | cards for the pages below this one, so a section lists new pages by itself |
| `DocLink` | a link within the version: `to="language/errors"` from the version root, `to="./install"` or `to="../records"` from the page's folder, `to="implementation:pipeline/lexical-analysis"` in another collection (same version, else its default), `#anchor` allowed |
| `FormatPlayground` | try format specifications live |
| `Kbd` | a key |

Write code in attributes as template literals; use ``String.raw`…` `` when it has
backslashes (`'a\n'`), so they reach valo as written.

```bash
npm run docs:new -- docs/v0.1/language/strings "Strings"   # a new page (a trailing / makes a section)
npm run docs:version -- docs v0.2                          # a new version: a copy of the newest, marked unreleased
npm run docs:check                                         # run every program of the pages with the wasm build
```

`docs:check` fails unless every page keeps its promises:

- A comment `# → text` in an `Example` is a line of its output, in this order.
- An `Example` that fails on purpose says so: `print(limt)   # error[E0201]`.
- A `<Code lang="valo">` compiles. Use it for programs that a browser cannot run, and
  try those by hand (`valo --events` plays keys and requests). Fragments that are not
  whole programs are `lang="text"`.
- Links to headings (`to="language/records#methods"`) find them.

### The book

The model is the [Scala 3 Book](https://docs.scala-lang.org/scala3/book/introduction.html):

- *Getting started* → *A taste of Valo* (one short page per idea) → *The language* (the
  same ideas in the same order, in full) → *Writing programs* (one task per page) →
  *Coming from Python, JavaScript* → *Reference*. A new feature gets its place in a
  chapter, a line in the reference and, if it is important, a word in the taste.
- A page starts with one to three sentences on what it is about. Each heading is one
  idea: a sentence, a small program, then what to notice about it.
- Address the reader as "you". Explain a term when it first appears, in *italics*.
  Assume programming experience, but not in functional languages.
- Use only what came before, or link to where it is explained. No rule codes, corner
  cases or internals: link to the manual instead.
- Tables are for looking things up, not for teaching.

## How examples run

`src/lib/valo/runtime.ts` compiles the wasm module once. Each run gets its own
Web Worker (`worker.ts`), which instantiates the module and streams output back.
A worker can be terminated, so **Stop** and the 10 s timeout end endless loops.
One spare worker is kept warm. Programs that `import dom` need the page's
`document`, so they run on the main thread and cannot be stopped. Compile errors
while typing come from `check` in a long-lived worker and appear as squiggles in
the editor.

Highlighting uses Shiki with the VS Code extension's grammar
(`tooling/vscode/syntaxes/valo.tmLanguage.json`).

Libraries work as on disk: `import layout` finds `libs/layout.vl` among the
example's `files`, else the built-in `term`, `layout` and `prompt` (`tooling/web`
embeds the repository's `libs/`). Programs get `LANG=C.UTF-8` by default
(`runtime.ts`), so `term` and `layout` draw Unicode, as in a UTF-8 terminal.

What the browser host cannot do: processes (`$(…)`), network, tasks and keys.
Show such programs with `<Code lang="valo">`.

## Components: the Spark UI registry

Components and the theme come from the Spark UI registry, installed with the
`shadcn` CLI. `components.json` names the registry as `@spark`; add items by name:

```bash
npm run ui -- @spark/toast-svelte          # Svelte components are <name>-svelte
npm run ui -- @spark/spark-theme-default
```

To update everything that is installed, run this from the repository root:

```bash
make web-ui-update
```

It reinstalls `spark-styles`, `spark-theme-default` and every component folder with an
`index.ts`, and overwrites them without asking, so commit first and review `git diff`
after. Files that the registry no longer ships stay on disk. The site's own additions
to the theme are in `src/lib/styles/`, which the command does not touch.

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
├── content/                 collections: docs/, implementation/; <version>/… Svelte pages
├── app.css                  Tailwind + Spark theme, .doc prose styles
└── lib/
    ├── styles/              text elements and extra utilities on Spark tokens
    ├── router.svelte.ts     history routing, link interception
    ├── highlight.ts         Shiki with the valo grammar
    ├── share.ts             programs in playground URLs (#code=…)
    ├── site.ts              REPO_URL
    ├── docs/
    │   ├── versioned/       registry, page shell, sidebar tree, version menu
    │   └── widgets/         Example, Diagram, Callout, DocLink, … for content pages
    ├── valo/                runtime.ts, worker.ts, runner.svelte.ts, pkg/ (generated)
    ├── pages/               Home, Playground
    └── components/          CodeEditor, Example, OutputView; ui/ and css/ from the registry
```
