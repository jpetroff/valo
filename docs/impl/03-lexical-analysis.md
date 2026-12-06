# 3 Lexical analysis

**Abstract.** A hand-written, single-pass scanner converts source text into
a token vector that already encodes block structure (`NEWLINE`, `INDENT`,
`DEDENT`) and splits strings into text and interpolation tokens. It uses
maximal munch with at most two characters of lookahead (plus a bounded
look-ahead for format specs), never stops at the first error, and always
terminates the stream with `EOF`.

Files: [`compiler/src/token.rs`](../../compiler/src/token.rs),
[`compiler/src/lexer.rs`](../../compiler/src/lexer.rs).

```rust
pub fn lex(src: &str) -> Lexed;              // Lexed { tokens: Vec<Token>, diags: Vec<Diagnostic> }
pub fn lex_file(file: &SourceFile) -> Lexed; // lex + shift spans by file.base (§2.2)
pub fn dump(tokens: &[Token]) -> String;     // `--dump tokens`: "start..end TOKEN" per line
pub fn indent_width(line: &str) -> u32;      // shared with the formatter
```

## 3.1 Tokens

```rust
pub struct Token { pub kind: TokenKind, pub span: Span }
```

| Group | `TokenKind` variants |
|-------|---------------------|
| literals | `Int(i64)`, `Float(f64)`, `Ident(String)`, `Kw(Keyword)`, `Regex(String)` |
| arithmetic | `Plus Minus Star StarStar Slash SlashSlash Percent` |
| text operators (S34) | `Backslash` `\`, `BackslashStar` `\*`, `BackslashQuestion` `\?`, `BackslashQuestion2` `\??`, `BackslashMinus` `\-`, `BackslashSlash` `\/` |
| brackets | `LParen RParen LBracket RBracket LBrace RBrace` |
| punctuation | `Comma Dot Colon ColonColon Eq EqEq NotEq Lt Le Gt Ge` |
| arrows etc. | `Arrow` `->`, `FatArrow` `=>`, `SquigArrow` `~>`, `PipeGt` `\|>`, `Bar` `\|`, `Bang` `!`, `Question` `?`, `At` `@` |
| strings | `StrStart`, `StrText(String)`, `InterpStart`, `Format(String)`, `InterpEnd`, `StrEnd` |
| layout | `Newline Indent Dedent Eof` |

`Keyword`: `let fn def as if elif else then match and or not true false
none import from pub for in assert test mock overload self`. Keywords are
classified after scanning an identifier (`Keyword::lookup`); constructor
names (`ok`, `err`) and decorator names (`tail`, `acc`) remain `Ident`.
Literal values are decoded in the lexer (`0xff` → `Int(255)`); the parser
never re-reads digits. `TokenKind::describe` provides wording for messages.
The lexer recognises tokens of syntax not yet implemented, so later
milestones change only the parser.

## 3.2 Scanner state and main loop

```rust
struct Lexer<'a> {
    src: &'a str, pos: usize,                 // byte cursor
    tokens: Vec<Token>, diags: Vec<Diagnostic>,
    indents: Vec<u32>,                        // indentation stack, initially [0]
    indent_style: Option<(char, Span)>,       // ' ' or '\t', fixed by first indented line
    depth: u32,                               // open ( [ { — layout suspended while > 0
    at_line_start: bool, line_has_tokens: bool,
    pending_newline: Option<Span>,            // NEWLINE deferred for `|>` continuation
    interps: Vec<Interp>,                     // string-mode stack (§3.6)
}
```

```text
loop:
    if at_line_start and depth == 0: line_start()     # indentation → INDENT/DEDENT
    skip ' ', '\t', '\r'
    match next char:
        none → stop
        '#'  → skip to end of line
        '\n' → if depth == 0: defer NEWLINE (if line had tokens); at_line_start = true
        c    → token(c)
finish()                                              # final NEWLINE, all DEDENTs, EOF
```

`token(c)`: digit → `number`; letter/`_` → `ident`; otherwise one `match`
whose guards implement maximal munch (longer spellings first:
`'*' if two(self, "**")` before `'*'`). Brackets adjust `depth`.
Special arms: `'` → `string`; `r'`/`r"` → raw string; `re'…'` → `Regex`
token validated by `regex-syntax` (E0011); `"` → E0001 (strings use single
quotes) then lexed as a string; `$(`/`$&(` → `command` (commands, §14.4); `` ` `` → E0001
with the hint `$(…)`;
`=~`/`!~` → E0101 with a hint to `\?` (`other_match`); anything else → E0001.

## 3.3 Layout (offside rule)

Python's algorithm. At the first token of each non-blank logical line, with
indentation width `w` and stack top `t`:

| Condition | Action |
|-----------|--------|
| `w > t` | push `w`, emit `INDENT` |
| `w == t` | — |
| `w < t` | pop and emit `DEDENT` until `t == w`; no matching level → E0003 |
| `w < t`, line starts with `elif`/`else`, `w` strictly between two open levels | pop as above, then push `w` and emit `INDENT` (indented `if` chain; `Lexer::at_else_keyword`) |
| EOF | `DEDENT` for every open level |

```text
fn f(x: int) -> int        Kw(fn) f ( x : int ) -> int NEWLINE
    let y = x              INDENT Kw(let) y = x NEWLINE
    y                      y NEWLINE
f(3)                       DEDENT f ( 3 ) NEWLINE EOF
```

Ordering invariant: the `NEWLINE` of a line is emitted *before* the
`DEDENT`s that close blocks after it (the parser relies on this, §4.6).

**Indentation character.** Width counts characters (tab = 1). The first
indented line fixes the file's indentation character; any line whose
leading whitespace starts a logical line must use only it
(`indent_chars`, E0006). Lines inside brackets, `|>` continuation lines,
blank and comment lines are exempt, so the formatter may emit tabs for
levels followed by spaces for alignment.

## 3.4 Deferred NEWLINE and implicit joining

| Mechanism | Rule |
|-----------|------|
| pipe continuation | a `\n` stores `pending_newline`. In `line_start`, if the next non-blank line begins with `\|>`, the pending NEWLINE is dropped and indentation is not processed; otherwise it is emitted, then indentation is processed |
| blank / comment lines | skipped without touching the pending NEWLINE or the indent stack |
| implicit joining | while `depth > 0` newlines and indentation are ignored entirely |

```text
xs                  →  xs |> f |> g NEWLINE
    |> f
    |> g
```

## 3.5 Numbers

| Input | Result | Rule |
|-------|--------|------|
| `1_000` | `Int(1000)` | `_` only between digits (`check_underscores`) |
| `0xff`, `0o755`, `0b1010` | `Int(255)`, `Int(493)`, `Int(10)` | radix prefixes |
| `1.5`, `2e3`, `1e-2` | `Float` | |
| `1.x` | `Int(1) Dot Ident(x)` | fraction requires a digit after `.` |
| `007` | E0010 | leading zeros forbidden (`00` allowed) |
| `12ab` | E0010 | letters glued to a number (`bad_suffix`) |
| `9223372036854775808` | E0002 | exceeds `i64` |

There are no negative literals (`-5` is `Minus Int(5)`); consequently
`i64::MIN` has no single-literal spelling. Codegen folds `-literal` (§6.14).

## 3.6 Strings: a moded lexer

A string is a token sequence, so interpolated expressions are parsed by
the ordinary expression grammar (D25; same technique as PEP 701):

```text
'a {x + 1} b'  →  StrStart StrText('a ') InterpStart x + 1 InterpEnd StrText(' b') StrEnd
'{x:>8}'       →  StrStart InterpStart x Format(>8) InterpEnd StrEnd
```

```mermaid
stateDiagram-v2
    [*] --> Normal
    Normal --> StringBody: opening quote, emit StrStart
    StringBody --> StringBody: text and escapes, emit StrText
    StringBody --> Normal: open brace, emit InterpStart, push Interp
    Normal --> StringBody: closing brace at the recorded depth, emit InterpEnd, pop
    StringBody --> Normal: closing quote, emit StrEnd
```

- `string_body` decodes escapes `\n \t \r \0 \' \\ \{ \} \u{1–6 hex}`;
  others are E0005.
- Each `Interp` entry records the bracket depth at `{`; only the `}` at
  that depth closes the interpolation, so `{ f({1: 2}) }` and nested
  strings `'{'in{y}'}'` work. Layout is suspended inside `{…}` (`depth` is
  incremented).
- `raw_body` (`r'…'`): no escapes, no interpolation; ends at the first
  quote.
- Format specs (S34): after `:` inside an interpolation, `format_spec`
  looks ahead for a complete spec followed by `}` outside all brackets;
  a `:` belonging to `if`/`elif`/`else` inside the interpolation is
  disambiguated by the preceding token. Malformed spec → E0012.

| Error | Condition |
|-------|-----------|
| E0004 | string reaches end of line (inside an unclosed `{…}` only E0007 is reported) |
| E0007 | line break or EOF inside `{…}` (`unclosed_interps`) |
| E0008 | empty interpolation `{}` |

## 3.7 Errors

The lexer records a diagnostic, skips the offending characters and
continues; `lex` always returns a token list ending in `Eof` (so the parser could always
run). The pipeline nevertheless stops before parsing if any lexical error
exists (`parse_source`), and `--dump tokens` prints the lexical errors
instead of a dump (exit 2).

| Code | Meaning | Site in `lexer.rs` |
|------|---------|--------------------|
| E0001 | unexpected character; string in double quotes | `token` (last arm), `double_quoted` |
| E0002 | integer literal out of range | `out_of_range` |
| E0003 | dedent matches no outer level | `line_start` |
| E0004 | unterminated string | `unterminated` |
| E0005 | invalid escape | `escape`, `bad_escape` |
| E0006 | tabs and spaces mixed in indentation | `indent_chars` |
| E0007 | unterminated interpolation | `unclosed_interps` |
| E0008 | empty interpolation | `string_body` |
| E0010 | malformed number literal | `number`, `bad_suffix`, `check_underscores` |
| E0011 | invalid regex | `regex`, `regex_error` |
| E0012 | malformed format spec | `format_spec`, `Parser::formatted` |
| E0013 | unterminated command | `unterminated_command` |
| E0014 | shell syntax in a command | `shell_syntax` |
| E0015 | malformed command | `Parser::command` |

## 3.8 Change points

| Change | Location |
|--------|----------|
| new operator | `TokenKind` + `Display` (`token.rs`); arm in `Lexer::token` above any shorter prefix; `operators_maximal_munch` snapshot |
| new keyword | `Keyword`, `Keyword::lookup`, `Keyword::as_str` (no lexer change) |
| new escape | `Lexer::escape`; `value::quote` (VM, writes strings back) |
| triple-quoted strings | `Lexer::string`, `string_body` |
| tabs-or-spaces rule | `Lexer::indent_chars`; tab width: `indent_width` (shared with formatter) |
