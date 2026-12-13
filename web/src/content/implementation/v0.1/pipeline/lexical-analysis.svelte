<script module lang="ts">
  import type { DocMeta } from '$lib/docs/widgets'

  export const meta = {
    title: "Lexical analysis",
    nav: "3 · Lexical analysis",
    order: 2,
    description:
      "Hand-written scanner with layout tokens (offside rule), deferred NEWLINE for pipe continuation, moded string lexing, E00xx",
  } satisfies DocMeta
</script>

<script lang="ts">
  import { Code, Diagram } from '$lib/docs/widgets'
</script>

<p class="text-spark-body text-spark-text-muted">Main code: <code>compiler/src/lexer.rs</code>, <code>token.rs</code></p>

<p><strong>Abstract.</strong> A hand-written, single-pass scanner converts source text into
a token vector that already encodes block structure (<code>NEWLINE</code>, <code>INDENT</code>,
<code>DEDENT</code>) and splits strings into text and interpolation tokens. It uses
maximal munch with at most two characters of lookahead (plus a bounded
look-ahead for format specs), never stops at the first error, and always
terminates the stream with <code>EOF</code>.</p>

<p>Files: <a href="https://github.com/jpetroff/valo/blob/main/compiler/src/token.rs" target="_blank" rel="noreferrer"><code>compiler/src/token.rs</code></a>,
<a href="https://github.com/jpetroff/valo/blob/main/compiler/src/lexer.rs" target="_blank" rel="noreferrer"><code>compiler/src/lexer.rs</code></a>.</p>

<Code lang="rust"
  code={`
    pub fn lex(src: &str) -> Lexed;              // Lexed { tokens: Vec<Token>, diags: Vec<Diagnostic> }
    pub fn lex_file(file: &SourceFile) -> Lexed; // lex + shift spans by file.base (§2.2)
    pub fn dump(tokens: &[Token]) -> String;     // \`--dump tokens\`: "start..end TOKEN" per line
    pub fn indent_width(line: &str) -> u32;      // shared with the formatter
  `}
/>

<h2 id="31-tokens">3.1 Tokens</h2>

<Code lang="rust"
  code={`
    pub struct Token { pub kind: TokenKind, pub span: Span }
  `}
/>

<table>
<thead>
<tr>
<th>Group</th>
<th><code>TokenKind</code> variants</th>
</tr>
</thead>
<tbody><tr>
<td>literals</td>
<td><code>Int(i64)</code>, <code>Float(f64)</code>, <code>Ident(String)</code>, <code>Kw(Keyword)</code>, <code>Regex(String)</code></td>
</tr>
<tr>
<td>arithmetic</td>
<td><code>Plus Minus Star StarStar Slash SlashSlash Percent</code></td>
</tr>
<tr>
<td>text operators (S34)</td>
<td><code>Backslash</code> <code>\</code>, <code>BackslashStar</code> <code>\*</code>, <code>BackslashQuestion</code> <code>\?</code>, <code>BackslashQuestion2</code> <code>\??</code>, <code>BackslashMinus</code> <code>\-</code>, <code>BackslashSlash</code> <code>\/</code></td>
</tr>
<tr>
<td>brackets</td>
<td><code>LParen RParen LBracket RBracket LBrace RBrace</code></td>
</tr>
<tr>
<td>punctuation</td>
<td><code>Comma Dot Colon ColonColon Eq EqEq NotEq Lt Le Gt Ge</code></td>
</tr>
<tr>
<td>arrows etc.</td>
<td><code>Arrow</code> <code>-&gt;</code>, <code>FatArrow</code> <code>=&gt;</code>, <code>SquigArrow</code> <code>~&gt;</code>, <code>PipeGt</code> <code>|&gt;</code>, <code>Bar</code> <code>|</code>, <code>Bang</code> <code>!</code>, <code>Question</code> <code>?</code>, <code>At</code> <code>@</code></td>
</tr>
<tr>
<td>strings</td>
<td><code>StrStart</code>, <code>StrText(String)</code>, <code>InterpStart</code>, <code>Format(String)</code>, <code>InterpEnd</code>, <code>StrEnd</code></td>
</tr>
<tr>
<td>layout</td>
<td><code>Newline Indent Dedent Eof</code></td>
</tr>
</tbody></table>

<p><code>Keyword</code>: <code>let fn def as if elif else then match and or not true false none import from pub for in assert test mock overload self</code>. Keywords are
classified after scanning an identifier (<code>Keyword::lookup</code>); constructor
names (<code>ok</code>, <code>err</code>) and decorator names (<code>tail</code>, <code>acc</code>) remain <code>Ident</code>.
Literal values are decoded in the lexer (<code>0xff</code> → <code>Int(255)</code>); the parser
never re-reads digits. <code>TokenKind::describe</code> provides wording for messages.
The lexer recognises tokens of syntax not yet implemented, so later
milestones change only the parser.</p>

<h2 id="32-scanner-state-and-main-loop">3.2 Scanner state and main loop</h2>

<Code lang="rust"
  code={`
    struct Lexer<'a> {
        src: &'a str, pos: usize,                 // byte cursor
        tokens: Vec<Token>, diags: Vec<Diagnostic>,
        indents: Vec<u32>,                        // indentation stack, initially [0]
        indent_style: Option<(char, Span)>,       // ' ' or '\\t', fixed by first indented line
        depth: u32,                               // open ( [ { — layout suspended while > 0
        at_line_start: bool, line_has_tokens: bool,
        pending_newline: Option<Span>,            // NEWLINE deferred for \`|>\` continuation
        interps: Vec<Interp>,                     // string-mode stack (§3.6)
    }
  `}
/>

<Code lang="text"
  code={String.raw`
    loop:
        if at_line_start and depth == 0: line_start()     # indentation → INDENT/DEDENT
        skip ' ', '\t', '\r'
        match next char:
            none → stop
            '#'  → skip to end of line
            '\n' → if depth == 0: defer NEWLINE (if line had tokens); at_line_start = true
            c    → token(c)
    finish()                                              # final NEWLINE, all DEDENTs, EOF
  `}
/>

<p><code>token(c)</code>: digit → <code>number</code>; letter/<code>_</code> → <code>ident</code>; otherwise one <code>match</code>
whose guards implement maximal munch (longer spellings first:
<code>&#39;*&#39; if two(self, &quot;**&quot;)</code> before <code>&#39;*&#39;</code>). Brackets adjust <code>depth</code>.
Special arms: <code>&#39;</code> → <code>string</code>; <code>r&#39;</code>/<code>r&quot;</code> → raw string; <code>re&#39;…&#39;</code> → <code>Regex</code>
token validated by <code>regex-syntax</code> (E0011); <code>&quot;</code> → E0001 (strings use single
quotes) then lexed as a string; <code>$(</code>/<code>$&amp;(</code> → <code>command</code> (commands, §14.4); <code>`</code> → E0001
with the hint <code>$(…)</code>;
<code>=~</code>/<code>!~</code> → E0101 with a hint to <code>\?</code> (<code>other_match</code>); anything else → E0001.</p>

<h2 id="33-layout-offside-rule">3.3 Layout (offside rule)</h2>

<p>Python&#39;s algorithm. At the first token of each non-blank logical line, with
indentation width <code>w</code> and stack top <code>t</code>:</p>

<table>
<thead>
<tr>
<th>Condition</th>
<th>Action</th>
</tr>
</thead>
<tbody><tr>
<td><code>w &gt; t</code></td>
<td>push <code>w</code>, emit <code>INDENT</code></td>
</tr>
<tr>
<td><code>w == t</code></td>
<td>—</td>
</tr>
<tr>
<td><code>w &lt; t</code></td>
<td>pop and emit <code>DEDENT</code> until <code>t == w</code>; no matching level → E0003</td>
</tr>
<tr>
<td><code>w &lt; t</code>, line starts with <code>elif</code>/<code>else</code>, <code>w</code> strictly between two open levels</td>
<td>pop as above, then push <code>w</code> and emit <code>INDENT</code> (indented <code>if</code> chain; <code>Lexer::at_else_keyword</code>)</td>
</tr>
<tr>
<td>EOF</td>
<td><code>DEDENT</code> for every open level</td>
</tr>
</tbody></table>

<Code lang="text"
  code={`
    fn f(x: int) -> int        Kw(fn) f ( x : int ) -> int NEWLINE
        let y = x              INDENT Kw(let) y = x NEWLINE
        y                      y NEWLINE
    f(3)                       DEDENT f ( 3 ) NEWLINE EOF
  `}
/>

<p>Ordering invariant: the <code>NEWLINE</code> of a line is emitted <em>before</em> the
<code>DEDENT</code>s that close blocks after it (the parser relies on this, §4.6).</p>

<p><strong>Indentation character.</strong> Width counts characters (tab = 1). The first
indented line fixes the file&#39;s indentation character; any line whose
leading whitespace starts a logical line must use only it
(<code>indent_chars</code>, E0006). Lines inside brackets, <code>|&gt;</code> continuation lines,
blank and comment lines are exempt, so the formatter may emit tabs for
levels followed by spaces for alignment.</p>

<h2 id="34-deferred-newline-and-implicit-joining">3.4 Deferred NEWLINE and implicit joining</h2>

<table>
<thead>
<tr>
<th>Mechanism</th>
<th>Rule</th>
</tr>
</thead>
<tbody><tr>
<td>pipe continuation</td>
<td>a <code>\n</code> stores <code>pending_newline</code>. In <code>line_start</code>, if the next non-blank line begins with <code>|&gt;</code>, the pending NEWLINE is dropped and indentation is not processed; otherwise it is emitted, then indentation is processed</td>
</tr>
<tr>
<td>blank / comment lines</td>
<td>skipped without touching the pending NEWLINE or the indent stack</td>
</tr>
<tr>
<td>implicit joining</td>
<td>while <code>depth &gt; 0</code> newlines and indentation are ignored entirely</td>
</tr>
</tbody></table>

<Code lang="text"
  code={`
    xs                  →  xs |> f |> g NEWLINE
        |> f
        |> g
  `}
/>

<h2 id="35-numbers">3.5 Numbers</h2>

<table>
<thead>
<tr>
<th>Input</th>
<th>Result</th>
<th>Rule</th>
</tr>
</thead>
<tbody><tr>
<td><code>1_000</code></td>
<td><code>Int(1000)</code></td>
<td><code>_</code> only between digits (<code>check_underscores</code>)</td>
</tr>
<tr>
<td><code>0xff</code>, <code>0o755</code>, <code>0b1010</code></td>
<td><code>Int(255)</code>, <code>Int(493)</code>, <code>Int(10)</code></td>
<td>radix prefixes</td>
</tr>
<tr>
<td><code>1.5</code>, <code>2e3</code>, <code>1e-2</code></td>
<td><code>Float</code></td>
<td></td>
</tr>
<tr>
<td><code>1.x</code></td>
<td><code>Int(1) Dot Ident(x)</code></td>
<td>fraction requires a digit after <code>.</code></td>
</tr>
<tr>
<td><code>007</code></td>
<td>E0010</td>
<td>leading zeros forbidden (<code>00</code> allowed)</td>
</tr>
<tr>
<td><code>12ab</code></td>
<td>E0010</td>
<td>letters glued to a number (<code>bad_suffix</code>)</td>
</tr>
<tr>
<td><code>9223372036854775808</code></td>
<td>E0002</td>
<td>exceeds <code>i64</code></td>
</tr>
</tbody></table>

<p>There are no negative literals (<code>-5</code> is <code>Minus Int(5)</code>); consequently
<code>i64::MIN</code> has no single-literal spelling. Codegen folds <code>-literal</code> (§6.14).</p>

<h2 id="36-strings-a-moded-lexer">3.6 Strings: a moded lexer</h2>

<p>A string is a token sequence, so interpolated expressions are parsed by
the ordinary expression grammar (D25; same technique as PEP 701):</p>

<Code lang="text"
  code={`
    'a {x + 1} b'  →  StrStart StrText('a ') InterpStart x + 1 InterpEnd StrText(' b') StrEnd
    '{x:>8}'       →  StrStart InterpStart x Format(>8) InterpEnd StrEnd
  `}
/>

<Diagram
  code={`
    stateDiagram-v2
        [*] --> Normal
        Normal --> StringBody: opening quote, emit StrStart
        StringBody --> StringBody: text and escapes, emit StrText
        StringBody --> Normal: open brace, emit InterpStart, push Interp
        Normal --> StringBody: closing brace at the recorded depth, emit InterpEnd, pop
        StringBody --> Normal: closing quote, emit StrEnd
  `}
/>

<ul>
<li><code>string_body</code> decodes escapes <code>\n \t \r \0 \&#39; \\ \&#123; \&#125; \u&#123;1–6 hex&#125;</code>;
others are E0005.</li>
<li>Each <code>Interp</code> entry records the bracket depth at <code>&#123;</code>; only the <code>&#125;</code> at
that depth closes the interpolation, so <code>&#123; f(&#123;1: 2&#125;) &#125;</code> and nested
strings <code>&#39;&#123;&#39;in&#123;y&#125;&#39;&#125;&#39;</code> work. Layout is suspended inside <code>&#123;…&#125;</code> (<code>depth</code> is
incremented).</li>
<li><code>raw_body</code> (<code>r&#39;…&#39;</code>): no escapes, no interpolation; ends at the first
quote.</li>
<li>Format specs (S34): after <code>:</code> inside an interpolation, <code>format_spec</code>
looks ahead for a complete spec followed by <code>&#125;</code> outside all brackets;
a <code>:</code> belonging to <code>if</code>/<code>elif</code>/<code>else</code> inside the interpolation is
disambiguated by the preceding token. Malformed spec → E0012.</li>
</ul>

<table>
<thead>
<tr>
<th>Error</th>
<th>Condition</th>
</tr>
</thead>
<tbody><tr>
<td>E0004</td>
<td>string reaches end of line (inside an unclosed <code>&#123;…&#125;</code> only E0007 is reported)</td>
</tr>
<tr>
<td>E0007</td>
<td>line break or EOF inside <code>&#123;…&#125;</code> (<code>unclosed_interps</code>)</td>
</tr>
<tr>
<td>E0008</td>
<td>empty interpolation <code>&#123;&#125;</code></td>
</tr>
</tbody></table>

<h2 id="37-errors">3.7 Errors</h2>

<p>The lexer records a diagnostic, skips the offending characters and
continues; <code>lex</code> always returns a token list ending in <code>Eof</code> (so the parser could always
run). The pipeline nevertheless stops before parsing if any lexical error
exists (<code>parse_source</code>), and <code>--dump tokens</code> prints the lexical errors
instead of a dump (exit 2).</p>

<table>
<thead>
<tr>
<th>Code</th>
<th>Meaning</th>
<th>Site in <code>lexer.rs</code></th>
</tr>
</thead>
<tbody><tr>
<td>E0001</td>
<td>unexpected character; string in double quotes</td>
<td><code>token</code> (last arm), <code>double_quoted</code></td>
</tr>
<tr>
<td>E0002</td>
<td>integer literal out of range</td>
<td><code>out_of_range</code></td>
</tr>
<tr>
<td>E0003</td>
<td>dedent matches no outer level</td>
<td><code>line_start</code></td>
</tr>
<tr>
<td>E0004</td>
<td>unterminated string</td>
<td><code>unterminated</code></td>
</tr>
<tr>
<td>E0005</td>
<td>invalid escape</td>
<td><code>escape</code>, <code>bad_escape</code></td>
</tr>
<tr>
<td>E0006</td>
<td>tabs and spaces mixed in indentation</td>
<td><code>indent_chars</code></td>
</tr>
<tr>
<td>E0007</td>
<td>unterminated interpolation</td>
<td><code>unclosed_interps</code></td>
</tr>
<tr>
<td>E0008</td>
<td>empty interpolation</td>
<td><code>string_body</code></td>
</tr>
<tr>
<td>E0010</td>
<td>malformed number literal</td>
<td><code>number</code>, <code>bad_suffix</code>, <code>check_underscores</code></td>
</tr>
<tr>
<td>E0011</td>
<td>invalid regex</td>
<td><code>regex</code>, <code>regex_error</code></td>
</tr>
<tr>
<td>E0012</td>
<td>malformed format spec</td>
<td><code>format_spec</code>, <code>Parser::formatted</code></td>
</tr>
<tr>
<td>E0013</td>
<td>unterminated command</td>
<td><code>unterminated_command</code></td>
</tr>
<tr>
<td>E0014</td>
<td>shell syntax in a command</td>
<td><code>shell_syntax</code></td>
</tr>
<tr>
<td>E0015</td>
<td>malformed command</td>
<td><code>Parser::command</code></td>
</tr>
</tbody></table>

<h2 id="38-change-points">3.8 Change points</h2>

<table>
<thead>
<tr>
<th>Change</th>
<th>Location</th>
</tr>
</thead>
<tbody><tr>
<td>new operator</td>
<td><code>TokenKind</code> + <code>Display</code> (<code>token.rs</code>); arm in <code>Lexer::token</code> above any shorter prefix; <code>operators_maximal_munch</code> snapshot</td>
</tr>
<tr>
<td>new keyword</td>
<td><code>Keyword</code>, <code>Keyword::lookup</code>, <code>Keyword::as_str</code> (no lexer change)</td>
</tr>
<tr>
<td>new escape</td>
<td><code>Lexer::escape</code>; <code>value::quote</code> (VM, writes strings back)</td>
</tr>
<tr>
<td>triple-quoted strings</td>
<td><code>Lexer::string</code>, <code>string_body</code></td>
</tr>
<tr>
<td>tabs-or-spaces rule</td>
<td><code>Lexer::indent_chars</code>; tab width: <code>indent_width</code> (shared with formatter)</td>
</tr>
</tbody></table>
