<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: 'Installing Valo',
    nav: 'Install',
    order: 1,
    description: 'Get the valo command, from a release or from source.',
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, CodeTabs, DocLink } from '$lib/docs/widgets'
</script>

<p>Valo is a single program without dependencies. Download it, put it on your <code>PATH</code>, and you are done.</p>

<h2>Download a release</h2>
<p>
  Each <a href="https://github.com/jpetroff/valo/releases" target="_blank" rel="noreferrer">release</a> has an
  archive per platform with the <code>valo</code> command inside.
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
        make install                       # → ~/.cargo/bin/valo and the editor tools
        valo --version
      `,
    },
  ]}
/>
<ul>
  <li><strong>Linux</strong> needs glibc 2.35 or newer (Ubuntu 22.04 and later).</li>
  <li>
    <strong>macOS</strong>: the binary is not signed. If you download it with a browser instead of
    <code>curl</code>, allow it once in System Settings › Privacy &amp; Security.
  </li>
  <li>
    <strong>Other systems</strong> (Windows, Intel Macs, Linux on ARM) have no prebuilt binary in 0.1. Build from
    source there.
  </li>
</ul>

<h2>Building from source</h2>
<p>
  Valo is written in Rust. With <a href="https://rustup.rs" target="_blank" rel="noreferrer">rustup</a> installed,
  the right toolchain is picked for you:
</p>
<Code lang="bash" code={`
  cargo build --release           # → target/release/valo
  make install                    # or: put valo and the editor tools into ~/.cargo/bin
`} />
<p><code>make install</code> gives you four programs. You will mostly use the first:</p>
<table>
  <thead><tr><th>Program</th><th>What it is</th></tr></thead>
  <tbody>
    <tr><td><code>valo</code></td><td>compiles and runs programs, checks and formats them</td></tr>
    <tr><td><code>valo-lsp</code></td><td>the language server, for editors</td></tr>
    <tr><td><code>valo-dap</code></td><td>the debugger, for editors</td></tr>
    <tr><td><code>valo-vm</code></td><td>runs programs that <code>valo build</code> compiled ahead of time</td></tr>
  </tbody>
</table>
<p>Next: <DocLink to="./first-program">your first program</DocLink>.</p>
