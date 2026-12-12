<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Driver and command-line interface",
    nav: "9 · Driver and command-line interface",
    order: 8,
    description:
      "valo FILE, valo check/fmt/build, --version, flags, output routing, control flow, library API, valo-vm placeholder",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>compiler/src/main.rs</code></p>

<p><strong>Abstract.</strong> The <code>valo</code> binary is a thin driver over the
<code>valo_compiler</code> library: it parses arguments with <code>clap</code>, reads the main
file, invokes the pipeline, runs the VM on a dedicated large-stack thread
with the real host, renders errors and maps outcomes to distinct exit
codes. All substantive logic is in the library, shared with the language
server and debug adapter.</p>

<p>File: <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/main.rs" target="_blank" rel="noreferrer"><code>compiler/src/main.rs</code></a>.</p>

<h2 id="91-synopsis">9.1 Synopsis</h2>

<Code lang="text"
  code={`
    valo [--lib DIR]… [--echo] [--trace-exec] [--dump tokens|ast|resolved|bytecode] <file> [args]…
    valo check <file> [--lib DIR]… [--dump tokens|ast|resolved|bytecode]
    valo fmt   <file|dir>… [--check] [--indent 2|4|tab]     rewrite in place; dir = every .vl below it
    valo fmt   --stdin [--check] [--indent 2|4|tab]         stdin → stdout
    valo build <file> [-o|--out FILE]                       not implemented (M11): error, exit 64
    valo -h|--help | -v|--version                           version, build date (UTC), git branch and commit
    global: --color auto|always|never                       (default auto)
  `}
/>

<table>
<thead>
<tr>
<th>Flag</th>
<th>Effect</th>
</tr>
</thead>
<tbody><tr>
<td><code>--echo</code></td>
<td>print the value of every top-level expression line (<code>ECHO</code> after each; not <code>let</code>/<code>fn</code>)</td>
</tr>
<tr>
<td><code>--lib DIR</code></td>
<td>library search folder for bare <code>import name</code>; repeatable, earlier first, before <code>VALO_PATH</code> (§4.7)</td>
</tr>
<tr>
<td><code>--trace-exec</code></td>
<td>one stderr line per executed instruction with the written register (§7.3)</td>
</tr>
<tr>
<td><code>--dump tokens</code></td>
<td>token list of the main file (§3)</td>
</tr>
<tr>
<td><code>--dump ast</code></td>
<td>S-expression AST of the main file, before desugaring (§4)</td>
</tr>
<tr>
<td><code>--dump resolved</code></td>
<td>slots and name uses of the whole program (§6.2)</td>
</tr>
<tr>
<td><code>--dump bytecode</code></td>
<td>disassembly of the whole program (§5.4); with <code>run --echo</code> includes <code>ECHO</code></td>
</tr>
<tr>
<td><code>fmt --check</code></td>
<td>write nothing; list files that would change on stdout; exit 1 if any</td>
</tr>
<tr>
<td><code>fmt --stdin</code></td>
<td>format stdin to stdout; diagnostics name <code>&lt;stdin&gt;</code></td>
</tr>
<tr>
<td><code>fmt --indent 2|4|tab</code></td>
<td>block indentation unit (default 2); other values are usage errors</td>
</tr>
<tr>
<td><code>--color</code></td>
<td>colour diagnostics; <code>auto</code> = stderr is a terminal and <code>NO_COLOR</code> unset</td>
</tr>
</tbody></table>

<p>Output routing: <code>check --dump</code> writes to stdout and runs nothing; <code>run --dump</code> writes to stderr before running, so stdout carries only program
output.</p>

<p>Environment: <code>VALO_PATH</code> (library folders, <code>PATH</code> syntax, after <code>--lib</code>),
<code>NO_COLOR</code>. Variables read by programs (<code>env::get</code>, e.g. <code>term</code> reads
<code>NO_COLOR</code>, <code>FORCE_COLOR</code>, <code>TERM</code>) are a library concern
(<a href="https://github.com/jpetroff/valo/blob/main/libs/README.md" target="_blank" rel="noreferrer"><code>libs/README.md</code></a>).</p>

<h2 id="92-control-flow">9.2 Control flow</h2>

<Diagram
  code={`
    flowchart TD
        A["main: Cli::try_parse()"] -->|usage error| X64["exit 64 (help/version: 0)"]
        A --> T["spawn thread with VM_STACK_BYTES (64 MiB)"] --> CMD["command(cli)"]
        CMD -->|no subcommand| RUN["run"]
        RUN --> LD["load(path): read main file"] -->|unreadable| X64b["error: cannot read …; exit 64"]
        LD --> DMP["dump_text (optional) → stderr"]
        DMP --> CP["compile_program"] -->|"Err(diags)"| X2["render → stderr; exit 2"]
        CP --> VM["Vm::new(&mut StdHost, {trace_exec}).run"]
        VM --> FL["host.flush()"]
        FL -->|Ok| X0["exit 0"]
        FL -->|flush failed| X1a["error[R0501]; exit 1"]
        VM -->|"Err(e)"| X1["render_runtime → stderr; exit 1"]
        VM -->|"Err(R0802)"| XC["env::exit(code): flush; exit code"]
  `}
/>

<ul>
<li><code>Cli::try_parse()</code> replaces <code>Cli::parse()</code> because clap&#39;s default usage
exit code (2) is reserved for compile errors.</li>
<li><code>clap</code> derives the parser and <code>--help</code> text from <code>///</code> comments;
<code>trace_exec</code> becomes <code>--trace-exec</code>; a <code>Vec</code> field makes <code>--lib</code>
repeatable; <code>--color</code> is <code>global = true</code>.</li>
<li><code>args</code> (11.1) is <code>trailing_var_arg</code> + <code>allow_hyphen_values</code>: everything
after the file goes to the program (<code>StdHost::with_program</code>, read by
<code>env::args</code>/<code>env::script</code>); a flag of <code>valo FILE</code> right after the file is
still the driver&#39;s, so <code>--</code> passes one through.</li>
<li><code>env::exit(code)</code> is the runtime error R0802 (<code>ErrorKind::Exit</code>); <code>run</code>
treats it like a normal end (flush, then that exit code) and never
prints it. Tasks are joined first, as for any end (<code>Vm::run</code>).</li>
<li>The main file is read by the driver (unreadable → 64); imported files
are read by the compiler (unreadable → E0501, exit 2).</li>
<li>Program output is flushed before any error is printed.</li>
<li><code>fmt</code>: syntax errors → exit 2; unsupported option → 64; formatter
self-check failure → 70.</li>
</ul>

<h2 id="93-library-api">9.3 Library API</h2>

<Code lang="rust"
  code={`
    pub fn parse_source(sm: &SourceMap) -> Result<ast::Program, Vec<Diagnostic>>;
    pub fn compile_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader,
                           opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;
    pub fn compile_modules(modules: &[Module], sm: &SourceMap, opts: CompileOptions)
        -> Result<Program, Vec<Diagnostic>>;
    pub fn compile_source(sm: &SourceMap, opts: CompileOptions) -> Result<Program, Vec<Diagnostic>>;
    pub fn check_program(sm: &mut SourceMap, main_key: &str, loader: &dyn Loader) -> Checked;
    pub struct CompileOptions { pub echo: bool }
  `}
/>

<h2 id="94-valo-vm">9.4 valo-vm</h2>

<p><code>vm/src/bin/valo-vm.rs</code> is a placeholder for a runner of precompiled
<code>.vlc</code> files (requires bytecode serialisation, M11). It prints
<code>valo-vm VERSION: not implemented: runs precompiled .vlc files</code> and exits
with 2.</p>

<h2 id="95-change-points">9.5 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>new flag</td>
<td>field (with <code>///</code> doc) on the <code>Command</code> variant; pass through in <code>command</code></td>
</tr>
<tr>
<td>new subcommand</td>
<td><code>Command</code> variant + arm in <code>command</code></td>
</tr>
<tr>
<td><code>valo fmt</code> option</td>
<td><code>Command::Fmt</code> → <code>fmt_options</code> → <code>format::FormatOptions</code></td>
</tr>
<tr>
<td>another <code>--indent</code> value</td>
<td><code>enum Indent</code>, <code>fmt_options</code>; <code>IndentUnit::is_supported</code> (<code>format.rs</code>)</td>
</tr>
<tr>
<td>new dump</td>
<td><code>enum Dump</code> + arm in <code>dump_text</code></td>
</tr>
<tr>
<td>exit codes</td>
<td><code>EXIT_RUNTIME</code>, <code>EXIT_COMPILE</code>, <code>EXIT_USAGE</code>, <code>EXIT_UNFORMATTED</code>, <code>EXIT_INTERNAL</code></td>
</tr>
</tbody></table>
