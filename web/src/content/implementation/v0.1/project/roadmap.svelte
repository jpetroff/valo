<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Milestones and roadmap",
    nav: "11 · Milestones and roadmap",
    order: 2,
    description:
      "Component map of every completed milestone, planned work, extension recipes",
  } satisfies DocMeta
</script>

<p>The <a href="https://github.com/jpetroff/valo/blob/main/notes/README.md" target="_blank" rel="noreferrer">phase index</a> records completed work and the <a href="https://github.com/jpetroff/valo/blob/main/notes/decisions.md" target="_blank" rel="noreferrer">syntax decisions</a> explain language rules. The table below maps milestones to compiler and VM components.</p>

<h2 id="111-completed-milestones">11.1 Completed milestones</h2>

<table>
<thead>
<tr>
<th>Milestone</th>
<th>Feature</th>
<th>Lexer</th>
<th>Parser / AST</th>
<th>Resolve / desugar</th>
<th>Codegen</th>
<th>VM</th>
</tr>
</thead>
<tbody><tr>
<td>M0–M1</td>
<td>pipeline; integer arithmetic</td>
<td>all tokens, layout</td>
<td>Pratt expressions</td>
<td>—</td>
<td><code>LOADI</code>/<code>LOADK</code>, arithmetic</td>
<td>dispatch loop, <code>int_arith</code></td>
</tr>
<tr>
<td>M2</td>
<td><code>let</code>, names, blocks</td>
<td>—</td>
<td><code>Item::Let</code>, <code>Name</code>, blocks</td>
<td>scopes, locals, globals</td>
<td><code>MOVE</code>, <code>GETGLOBAL</code>, <code>SETGLOBAL</code></td>
<td>globals</td>
</tr>
<tr>
<td>M3</td>
<td>bool, float, comparisons, <code>and/or/not</code>, <code>if</code>, <code>assert</code></td>
<td>—</td>
<td>comparisons, logic, <code>if</code></td>
<td>—</td>
<td><code>TEST</code>+<code>JMP</code>, backpatching, <code>DIV</code></td>
<td><code>Bool</code>, <code>Float</code>, comparisons</td>
</tr>
<tr>
<td>M4</td>
<td><code>fn</code>, calls, built-ins, pipes</td>
<td>—</td>
<td><code>Item::Fn</code>, call postfix, annotations</td>
<td>function scopes, arity, pipe rewrite</td>
<td><code>FuncState</code> stack, <code>CLOSURE</code>, <code>CALL</code></td>
<td>frames, natives</td>
</tr>
<tr>
<td>M4b</td>
<td>keyword/default arguments</td>
<td>—</td>
<td><code>name=value</code></td>
<td><code>CallPlan</code></td>
<td><code>LOADMISSING</code>, <code>JMPIFSET</code></td>
<td><code>Missing</code></td>
</tr>
<tr>
<td>M5</td>
<td>proper tail calls</td>
<td>—</td>
<td>—</td>
<td>tail position</td>
<td><code>TAILCALL</code></td>
<td>frame reuse, limits</td>
</tr>
<tr>
<td>M6</td>
<td>lambdas, closures, local fns, <code>_</code> partials</td>
<td>—</td>
<td><code>Lambda</code>, <code>paren_lambda_ahead</code></td>
<td>captures (<code>Res::Upvalue</code>), partial rewrite</td>
<td><code>compile_function</code>, <code>closure</code>, <code>GETUPVAL</code>, <code>GETSELF</code></td>
<td>capture by copy</td>
</tr>
<tr>
<td>M7</td>
<td>strings, <code>none</code>, <code>ok</code>/<code>err</code>, <code>?</code>, file/stdin I/O</td>
<td>string mode stack</td>
<td><code>Str</code>, <code>Interp</code>, <code>None</code>, <code>Try</code></td>
<td><code>?</code> in pipes</td>
<td><code>CONCAT</code>, <code>LOADNONE</code>, <code>TRY</code></td>
<td><code>Str</code>, results, <code>Host</code> I/O, R0601</td>
</tr>
<tr>
<td>M8</td>
<td>lists, indexing, comprehensions, <code>in</code>, higher-order built-ins</td>
<td>—</td>
<td><code>List</code>, <code>Index</code>, <code>Comprehension</code>, <code>In</code></td>
<td>rewrite to built-ins by id, E0208</td>
<td><code>NEWLIST</code>, <code>INDEX</code></td>
<td><code>List</code>, <code>call_value</code></td>
</tr>
<tr>
<td>M9</td>
<td>diagnostics quality</td>
<td>—</td>
<td>per-line recovery, 20-error cap</td>
<td>did-you-mean</td>
<td>—</td>
<td>rendered runtime errors, <code>--color</code></td>
</tr>
<tr>
<td>M10</td>
<td>runtime type checks</td>
<td>—</td>
<td>—</td>
<td>—</td>
<td><code>CHECKTYPE</code>, <code>ret_type</code>, E0401</td>
<td><code>find_mismatch</code>, R0204</td>
</tr>
<tr>
<td>I0–I4</td>
<td><code>ok</code>/<code>err</code> lowercase, <code>::</code> paths, modules, <code>import</code>, built-in headers</td>
<td><code>::</code></td>
<td><code>Import</code>, <code>modules.rs</code>, <code>parse_std</code></td>
<td>exports, privacy, E0501–E0507, <code>headers.rs</code></td>
<td>one proto per file</td>
<td><code>Program::inits</code></td>
</tr>
<tr>
<td>O1–O3</td>
<td><code>overload fn</code>, <code>match</code>, clauses</td>
<td>—</td>
<td><code>FnDef::overload</code>, <code>Match</code>, <code>Parser::clauses</code></td>
<td>families, <code>pattern.rs</code>, E0601–E0605</td>
<td>dispatcher, <code>match_expr</code></td>
<td><code>ISTYPE</code>, <code>NOMATCH</code>, <code>UNPACK</code>, R0209, R0210</td>
</tr>
<tr>
<td>C0 (was M8b)</td>
<td>tuples, dicts, <code>.key</code></td>
<td>—</td>
<td><code>Tuple</code>, <code>Dict</code>, <code>Field</code></td>
<td>dict comprehension</td>
<td><code>NEWTUPLE</code>, <code>NEWDICT</code>, <code>GETFIELD</code></td>
<td><code>Tuple</code>, <code>Dict</code>, <code>Key</code></td>
</tr>
<tr>
<td>C1</td>
<td><code>def</code> aliases and records</td>
<td>—</td>
<td><code>TypeDef</code>, <code>Arg::Spread</code></td>
<td>types per module, E0701, E0704</td>
<td><code>compile_constructor</code>, <code>Slot::Spread</code></td>
<td><code>Program::types</code>, <code>Obj</code>, <code>NEWOBJ</code></td>
</tr>
<tr>
<td>C2</td>
<td>methods, <code>self</code>, <code>-&gt;</code>, classes</td>
<td><code>self</code></td>
<td><code>MethodCall</code>, class bodies</td>
<td>known types (<code>infer</code>), E0404, E0702, E0703</td>
<td>static vs. <code>METHOD</code></td>
<td><code>METHOD</code>, <code>unwrapped</code>, R0211</td>
</tr>
<tr>
<td>C3</td>
<td>methods of built-in types, hooks, operator methods</td>
<td>—</td>
<td><code>operator_name</code>, <code>builtin_type</code></td>
<td><code>method_of</code></td>
<td>—</td>
<td><code>native_method</code>, <code>Vm::&#123;display, hook, operator&#125;</code></td>
</tr>
<tr>
<td>C4</td>
<td>std module <code>json</code></td>
<td>—</td>
<td><code>FnDef::native</code></td>
<td>std modules in valo (<code>module_text</code>, <code>Walk::std_module</code>)</td>
<td>—</td>
<td><code>json.rs</code></td>
</tr>
<tr>
<td>A1–A3</td>
<td><code>@tail</code>, <code>@acc</code>, own-call loops</td>
<td><code>@</code></td>
<td><code>Parser::decorators</code>, <code>FnDef::&#123;tail, accs&#125;</code></td>
<td>own calls, <code>Pos</code>, <code>Slot::Keep</code>, E0801–E0804</td>
<td><code>own_tail_call</code>, <code>own_loop</code></td>
<td><code>CALLOWN</code>, <code>TAILOWN</code>, <code>TAKE</code>, <code>LOOP</code>, <code>loop_start</code></td>
</tr>
<tr>
<td>F1–F3</td>
<td>strict function types (S32)</td>
<td>—</td>
<td>—</td>
<td><code>expect</code>, <code>lambda_types</code></td>
<td><code>Proto::sigs</code>, <code>Program::natives</code></td>
<td><code>signature.rs</code></td>
</tr>
<tr>
<td>T1–T5</td>
<td>text operators, regex, slices, text patterns, formats (S34)</td>
<td><code>\…</code>, <code>Regex</code>, <code>Format</code></td>
<td><code>Text</code>, <code>Slice</code>, <code>Format</code>, text patterns</td>
<td>rewrites, <code>pattern_name</code></td>
<td><code>text_pattern</code></td>
<td><code>text.rs</code>, <code>format.rs</code>, <code>MATCHTEXT</code>, <code>Regex</code></td>
</tr>
<tr>
<td>L1–L4, L6</td>
<td>libraries (<code>--lib</code>, <code>VALO_PATH</code>, <code>libs/</code>), std <code>env</code>, <code>tty</code>; libraries <code>term</code>, <code>layout</code>, <code>prompt</code> (S35)</td>
<td>—</td>
<td>—</td>
<td><code>Libraries</code>, <code>Loader::library</code></td>
<td>—</td>
<td><code>tty.rs</code>, terminal <code>Host</code> methods</td>
</tr>
<tr>
<td>X1</td>
<td>special methods <code>iter contains [] slice get int float head last json</code>, <code>fn -()</code>, E0705 (S36)</td>
<td>—</td>
<td><code>INDEX_METHOD</code>, <code>NEG_METHOD</code>, <code>FnDef::method_key</code></td>
<td><code>HOOKS</code>, <code>hook_shape</code>, <code>hooks_of</code></td>
<td>—</td>
<td><code>hook_with</code>, <code>checked_hook</code>, <code>less_than</code>, <code>list_arg</code> via <code>iter</code></td>
</tr>
<tr>
<td>X2</td>
<td>generic <code>def name&lt;T&gt; as</code>, <code>module::type&lt;…&gt;</code></td>
<td>—</td>
<td><code>type_params</code>, <code>type_vars</code>, <code>generic_method</code></td>
<td><code>type_args</code> (E0403), <code>lookup_path_type</code></td>
<td><code>Types::instance</code>, <code>substitute</code></td>
<td>type arguments of records/classes erased</td>
</tr>
<tr>
<td>X3</td>
<td><code>json::encode(sort_keys=, ascii=)</code>, <code>json</code> method, <code>minify indent escape unescape</code>, <code>json-&gt;at pointer set remove merge paths</code></td>
<td>—</td>
<td>—</td>
<td>—</td>
<td>—</td>
<td><code>json::&#123;Style, reformat, escape, unescape&#125;</code>, <code>json_ready</code></td>
</tr>
<tr>
<td>X4</td>
<td>std module <code>tree</code></td>
<td>—</td>
<td><code>def_as_follows</code></td>
<td>—</td>
<td>—</td>
<td>none (pure valo)</td>
</tr>
<tr>
<td>X5</td>
<td>grammar/tooling for S36</td>
<td>—</td>
<td>—</td>
<td><code>Resolved::hooks</code>, <code>hook_called</code></td>
<td>—</td>
<td>LSP hover on hooks</td>
</tr>
<tr>
<td>9.1–9.4</td>
<td>tasks, <code>$(…)</code>, <code>$&amp;(…)</code> (S37, §14)</td>
<td><code>CmdStart</code>, <code>CmdText</code>, <code>CmdSep</code>, <code>CmdPipe</code>, <code>CmdEnd</code></td>
<td><code>Command</code>, <code>CmdArg</code>; desugar to <code>proc$::pipe</code></td>
<td>—</td>
<td>serde derives on <code>Program</code></td>
<td><code>portable.rs</code>, <code>task.rs</code>, <code>process.rs</code>, natives <code>task::* time::* proc::*</code></td>
</tr>
</tbody></table>

<h2 id="112-planned-work">11.2 Planned work</h2>

<p>The <a href="https://github.com/jpetroff/valo/blob/main/notes/phase-8-backlog.md" target="_blank" rel="noreferrer">active backlog</a> has four areas of work.</p>

<table>
<thead><tr><th>Area</th><th>Backlog IDs</th><th>Planned work</th></tr></thead>
<tbody>
<tr><td><a href="https://github.com/jpetroff/valo/blob/main/notes/phase-12-embedding.md" target="_blank" rel="noreferrer">Rust embedding</a></td><td>A01–A08</td><td>Compile Valo during a Cargo build, verify the embedded program and initialize it once. Let Rust call public Valo functions and bind typed Rust callbacks to each VM.</td></tr>
<tr><td><a href="https://github.com/jpetroff/valo/blob/main/notes/phase-8-backlog.md" target="_blank" rel="noreferrer">Compiler and VM performance</a></td><td>I01–I10</td><td>Benchmark shared collections and startup time. Reduce repeated type checks and native callbacks. Evaluate bytecode optimizations, compact source locations and an intermediate representation.</td></tr>
<tr><td><a href="https://github.com/jpetroff/valo/blob/main/tooling/lsp/README.md" target="_blank" rel="noreferrer">Editor support</a></td><td>K01–K12</td><td>Add safe rename, references, outlines, completion, semantic tokens, quick fixes, hints, range formatting, workspace indexing and navigation into the standard library.</td></tr>
<tr><td><a href="https://github.com/jpetroff/valo/blob/main/tooling/dap/README.md" target="_blank" rel="noreferrer">Debugging</a></td><td>L01–L11</td><td>Evaluate expressions in paused frames, improve breakpoints and inspection, support terminal input, list loaded sources and debug worker VMs.</td></tr>
</tbody>
</table>

<p>Some tooling features depend on the target. For example, the editor can offer run and debug actions when the host supplies test targets, and reverse stepping requires execution history.</p>

<h2 id="113-extension-recipes">11.3 Extension recipes</h2>

<table>
<thead>
<tr>
<th>Task</th>
<th>Steps</th>
</tr>
</thead>
<tbody><tr>
<td>token</td>
<td><code>token.rs</code> + <code>Lexer::token</code> (§3.8)</td>
</tr>
<tr>
<td>syntax</td>
<td><code>ExprKind</code>/<code>Item</code> variant + <code>Parser::prefix</code>/<code>expr</code>/<code>item</code>; exhaustive <code>match</code>es list every site to update (§4.8)</td>
</tr>
<tr>
<td>rewrite</td>
<td><code>desugar.rs</code> (§4.5)</td>
</tr>
<tr>
<td>instruction</td>
<td><code>opcodes!</code> + <code>Vm::execute</code> + <code>FuncState</code> (§5.5, §6.15, §7.11)</td>
</tr>
<tr>
<td>value type</td>
<td><code>Value</code> variant + <code>type_name</code> + <code>Display</code> + <code>arith</code>/<code>values_equal</code> + <code>find_mismatch</code></td>
</tr>
<tr>
<td>error</td>
<td>code, constructor/message, golden test (§8.7, §10.6)</td>
</tr>
<tr>
<td>feature</td>
<td>golden test with hand-written expected output <em>before</em> implementation</td>
</tr>
<tr>
<td>editor support</td>
<td>rule in <code>tooling/vscode/syntaxes/valo.tmLanguage.json</code>, line in <code>tooling/vscode/samples/showcase.vl</code>; LSP/DAP checklists</td>
</tr>
</tbody></table>
