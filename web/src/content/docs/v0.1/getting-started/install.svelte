<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Installing valo',
    nav: 'Install',
    order: 1,
    description: 'Prebuilt binaries for Linux and macOS, or a build from source.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Callout, Code, CodeTabs, DocLink } from '$lib/docs/widgets'
</script>

<h2>Download a release</h2>
<p>
  Each release on <a href="https://github.com/jpetroff/valo/releases" target="_blank" rel="noreferrer"
    >GitHub</a
  > has an archive per platform with the <code>valo</code> binary inside. Unpack it and put <code>valo</code> on your
  <code>PATH</code>:
</p>

<CodeTabs
  label="Platform"
  items={[
    {
      label: 'Linux x86-64',
      code: `
        curl -L https://github.com/jpetroff/valo/releases/latest/download/valo-linux-x64.tar.gz | tar xz
        sudo mv valo /usr/local/bin/
        valo --version
      `,
    },
    {
      label: 'macOS (Apple silicon)',
      code: `
        curl -L https://github.com/jpetroff/valo/releases/latest/download/valo-macos-aarch64.tar.gz | tar xz
        sudo mv valo /usr/local/bin/
        valo --version
      `,
    },
    {
      label: 'From source',
      code: `
        git clone https://github.com/jpetroff/valo && cd valo
        cargo install --path compiler      # → ~/.cargo/bin/valo
        valo --version
      `,
    },
  ]}
/>

<p>
  The Linux build needs glibc 2.35 or newer (Ubuntu 22.04 and later). The macOS binary is not signed: downloaded
  with a browser instead of <code>curl</code>, it has to be allowed in System Settings › Privacy &amp; Security once. Windows, Intel Macs and Linux on ARM have no
  prebuilt binary in 0.1; build from source there.
</p>

<h2>Check the installation</h2>
<p>
  <code>valo --version</code> (or <code>-v</code>) prints the version, when the binary was built, and the git branch and
  commit it was built from:
</p>
<Code
  code={`
    valo 0.1.0
    built:  2026-12-10 16:23 UTC
    branch: main
    commit: ca1719fe43
  `}
/>

<h2>Building from source</h2>
<p>
  valo is written in Rust. With <a href="https://rustup.rs" target="_blank" rel="noreferrer">rustup</a> installed, the
  checkout's <code>rust-toolchain.toml</code> picks the right toolchain on its own.
</p>
<Code
  lang="bash"
  code={`
    cargo build                     # → target/debug/valo, valo-lsp, valo-dap
    cargo build --release           # → target/release/valo: much faster programs
    make install                    # valo, valo-vm, valo-lsp and valo-dap into ~/.cargo/bin
    cargo run -q --bin valo -- demo.vl   # run a program without installing
  `}
/>

<table>
  <thead><tr><th>Binary</th><th>What it is</th></tr></thead>
  <tbody>
    <tr><td><code>valo</code></td><td>the compiler and runner: <code>valo FILE</code>, <code>check</code>, <code>fmt</code></td></tr>
    <tr><td><code>valo-lsp</code></td><td>the language server, for editors</td></tr>
    <tr><td><code>valo-dap</code></td><td>the debug adapter, for editors</td></tr>
    <tr><td><code>valo-vm</code></td><td>a placeholder for running precompiled files; it only prints a message in 0.1</td></tr>
  </tbody>
</table>

<h2>Editor support</h2>
<p>
  The tools in <code>tooling/</code> of the repository all use the same compiler, so they report the same errors as
  <code>valo check</code>.
</p>
<ul>
  <li>
    <strong>VS Code extension</strong>: highlighting, indentation on Enter, folding, errors as you type, hover
    documentation, go to definition, and a debugger with breakpoints and stepping.
  </li>
  <li><strong>Language server</strong> <code>valo-lsp</code>: the same features in any LSP editor (Neovim, Helix, Zed, …).</li>
  <li><strong>Prettier plugin</strong>: <code>prettier --write</code> formats <code>.vl</code> files through <code>valo fmt</code>.</li>
</ul>

<Callout kind="tip">
  <p>
    Libraries such as <code>term</code> and <code>layout</code> are found next to your program, in a
    <code>libs/</code> folder, or in the folders of <code>VALO_PATH</code>. See <DocLink to="language/modules#libraries"
      >Libraries</DocLink
    >.
  </p>
</Callout>
