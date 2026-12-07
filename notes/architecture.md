# Architecture and core implementation decisions

Source: `plan-stage-1.md` §1–§5 (MVP plan), updated with later stages where they changed a shape. Decisions `D1–D29`, questions `Q1–Q30` keep their old IDs (cited in code).
Model: Lua 5.x VM/runtime (`lvm.c` luaV_execute, `lparser.c`/`lcode.c` FuncState+expdesc+freereg, `ldo.c` precall/pretailcall, `lfunc.c` upvalues, `ldebug.c`). Deviate only for functional needs; each deviation is a D-row.
Rule from the start: never invent concrete syntax in code/tests; syntax is owned by `decisions.md` (if forced to stub: `// PROVISIONAL-SYNTAX` + open item there).

## 1. Pipeline

```
file.vl ─► span::SourceMap (multi-file since I1: SourceFile{base}, 1-byte gaps, spans = 8 bytes)
  ▼ lexer.rs    tokens; NEWLINE/INDENT/DEDENT synthesized                       [check --dump tokens]
  ▼ parser.rs   ast::Program, every node NodeId(u32)+Span                       [--dump ast]
  ▼ desugar.rs  pipe, `_` partial, comprehensions, `in`, text ops → calls       (pre-resolve)
  ▼ modules.rs  Loader (disk / std / LSP buffers), dependency order, cycles     (I3)
  ▼ resolve.rs  scopes, captures, sigs, CallPlan, known types (infer), E02xx–E08xx [--dump resolved]
  ▼ codegen.rs  valo_vm::chunk::Program {inits, main, protos, globals, types, natives}  [--dump bytecode]
  ▼ vm::run(&Program, &mut dyn Host) -> Result<Value, RuntimeError>
  ▼ main.rs     stdout via Host | render Diagnostic / RuntimeError | exit code
every stage: Result<T, Vec<Diagnostic>>; stop after the first stage with errors
```
- `--dump <tokens|ast|resolved|bytecode>` on `check`/`run`; `run --echo` (ECHO after top-level exprs), `run --trace-exec` (debug only, never in goldens).
- VM never depends on the compiler (WASM, future `.vlc`). `unsafe_code = forbid`.

| crate/module | owns |
|---|---|
| vm/opcode | `OpCode` (`repr(u8)`), `Instr(u32)` encode/decode |
| vm/chunk | `Proto`, `Program`, `Const`, `UpvalDesc`, `Type`, `TypeDesc`, `FnSig`, debug info; disasm in `disasm.rs` |
| vm/value | `Value`, `Closure`, `ErrVal`, display/equality |
| vm/vm | `Vm`, `Frame`, dispatch loop, call protocol, `call_value` re-entry, `find_mismatch` |
| vm/error | `RuntimeError`, `ErrorKind` (plain `Copy` enum; wording in named constructors) |
| vm/builtins | `NATIVES` (append-only; `NativeId` = index; global slots 0..N) |
| vm/host | `trait Host` (stdout/stderr, read_line, files, env, tty), `StdHost`, `TestHost`, DAP `DapHost` |
| vm/signature | `fn_fits` (strict function types, F1) |
| vm/json, text, format, tty | JSON (serde Visitor), text operators, format specs, terminal |
| compiler/* | span, token, lexer, ast, parser, desugar, modules, headers (std `.vl` embedded), resolve, types, overload, pattern, codegen, diagnostic, format (`valo fmt`), main |

## 2. Data shapes

**Instruction (D2):** 32-bit, byte fields. `iABC = C|B|A|op`, `iABx = Bx(u16)|A|op`, `iAsBx = sBx(i16)|A|op`, `isJ = sJ(i24)|op`. Jumps relative to next instr. Limits: 255 regs/proto, 65535 consts, ±8M jump → E0301.

**Opcodes** (no CALLHOST, no CLOSE, no fused compare-jump, no RK operands):

| op | semantics | step |
|---|---|---|
| LOADUNIT, RETURN A | unit; return R[A] (one value, D19) | 1.1 |
| LOADI A sBx, LOADK A Bx | int immediate / constant | 1.1 |
| ADD SUB MUL IDIV MOD POW A B C | type-directed (D8–D11); ADD also str+str, list+list; MUL also str*int, list*int (5.1) | 1.1 |
| DIV | true division, always float | 1.2 |
| NEG, ECHO | negate (`fn -()` hook since 7.1); `--echo` print | 1.1 |
| MOVE, GETGLOBAL, SETGLOBAL | R0302 if global uninitialised | 1.2 |
| LOADBOOL, EQ NE LT LE, NOT, TEST, JMP | GT/GE = swapped LT/LE (D18); TEST needs bool (R0203) | 1.2 |
| ASSERT A B | B=1: R[A+1], R[A+2] = sides of a top-level comparison | 1.2 |
| CALL A B, TAILCALL A B | `required ≤ B ≤ arity` else R0207; pad `Missing` | 1.3 |
| CLOSURE A Bx | copy captures (D5) | 1.3/1.4 |
| LOADMISSING, JMPIFSET A sBx | omitted defaulted arg; skip default code if passed | 1.3 |
| GETUPVAL, GETSELF | capture read; current closure (local self-recursion) | 1.4 |
| CONCAT A B C | N-ary interpolation, display per part (D25) | 1.5 |
| LOADNONE, TRY A B C | `?`; C=1 lenient (top-level lines, Q23) | 1.5 |
| NEWLIST, INDEX | list literal; index list/dict/tuple/str | 1.6 |
| CHECKTYPE A Bx | `proto.checks[Bx]` else R0204 | 1.7 |
| NEWTUPLE, NEWDICT, GETFIELD A Bx | GETFIELD in place, 16-bit name; single dispatch point `vm::field` | 2.3 |
| ISTYPE A Bx (41), NOMATCH A B C (42) | dispatcher/match type test; R0209/R0210 | 2.2 |
| UNPACK (43) | ok/err payload, skip next | 2.2 |
| NEWOBJ | record construction | 2.4 |
| METHOD A Bx (45) | method lookup by receiver type (Lua SELF) | 2.4 |
| CALLOWN 46, TAILOWN 47 | own calls with accumulators (B = arity + accs) | 3.1 |
| TAKE 48, LOOP 49 | move last read; own tail call stays in frame | 3.2 |
| MATCHTEXT 50 A Bx | text pattern `patterns[Bx]`, holes to R[A..] | 5.2 |

**Proto:** `name, arity, required, param_names, num_regs, code, consts, protos, upvals: Vec<UpvalDesc{src: Reg|Upval|Current, name}>, ret_type: Option<Type>, checks: Vec<TypeCheck{ty, what}>, spans (per instr), def_span, overloads (non-empty = dispatcher), is_method, accs, loop_start, sigs: Vec<FnSig>, patterns`.
**Program:** `inits` (one `<module m>` proto per module, run as the only frame), `main`, `globals`, `types: Vec<TypeDesc{name, params, body: Alias|Record|Class}>`, `natives: Vec<FnSig>`, `files: Vec<FileDesc>`.
**Type** (`chunk::Type`, inline tree): `Any, Var, Unit, Int, Float, Bool, Str, None, Regex, List, Dict, Tuple, Union, Result(T,E), Fn, Named(TypeId)`. Display uses `->` < `!` < `|` precedence.

**Value (D3):** `Unit Bool Int(i64) Float(f64) Str(Rc<str>) List(Rc<Vec>) Tuple(Rc<[Value]>) Dict(Rc<IndexMap<Key,Value>>) Closure Native(NativeId) None Ok Err(Rc<ErrVal{payload, context, origin: Site, propagated: Vec<Site>}>) Obj(Rc<Obj>) Regex(Rc<Re>) Missing(internal)`.
- No nil; registers init to Unit. `Clone` written by hand (plain values inline, `clone_shared` out of line), `Value::store` skips drop of plain old value (5.1 perf note): a new plain variant goes before `Str` and into `is_plain`.
- Display vs repr: strings quoted inside containers/messages. `<fn f/n>`, `<native print/2>`, `<partial f@l:c>`, `<lambda@l:c>`, `<comprehension@l:c>`.
- Equality structural; functions → R0205; `none == x` allowed for any x; no cross-type comparison (R0201); ordering only int×int, float×float, str×str.
- `T | none | none` = `T | none` (cannot tell missing from present none, like TS).

**Frames:** callee window base = caller `base+A+1`, func slot at `base-1`. `Frame{closure, base, pc, ret_checks, tail_calls, reentry}`. Non-recursive dispatch for bytecode calls; Rust recursion only via `call_value` (natives calling back), capped `MAX_REENTRY = 200`. Limits `MAX_STACK = 1<<20`, `MAX_FRAMES = 200_000` → R0301. VM runs on a 64 MiB thread (`VM_STACK_BYTES`).

**Errors:** compile → `Diagnostic{code, message, primary span, labels, notes}` → ariadne box, exit 2. Runtime: `RuntimeError{kind, message, notes, trace, access, trail}`; trace = frames innermost first + `<native map>` marks. Rendering since M9: `error[CODE]: msg`, box `╭─[ file:l:c ]`, notes, R0601 trail, `stack trace (most recent call first)`; > 15 entries → first 10 + `... N frames omitted ...` + last 5; `(... N tail calls elided ...)`. Max 20 diagnostics shown.

## 3. Decisions D1–D29 (stage 1)

| id | decision | rejected (why) |
|---|---|---|
| D1 | codegen directly from resolved AST (`compile_expr(e, dst)`, FuncState free_reg) | ANF IR: +1 pass, no optimiser yet; revisit with HM |
| D2 | 32-bit byte-field instr | Lua bit-packing (fiddly); Rust enum (8–16 B, not serializable) |
| D3 | `enum Value`, Rc payloads | NaN-boxing (needs unsafe) |
| D4 | top-level bindings = indexed globals; top-level fns hoisted (CLOSURE+SETGLOBAL at main start → mutual recursion); top-level lets in order; use-before-def from top level E0203, from fn bodies R0302 | Lua `_ENV` (dynamic, no compile-time name errors) |
| D5 | flat closures: capture by value at CLOSURE, no open upvalues/CLOSE/RefCell; local self-recursion via GETSELF; no Rc cycles by construction (Q4) | Lua open/closed upvalues (only needed for mutation) |
| D6 | no auto-currying; arity-exact calls; static E0205 for known callees; `_` partial desugars to block of temps + lambda (fixed args evaluated once, before the closure) | auto-currying + PAP (user rejected) |
| D7 | map/filter/reduce = natives re-entering VM via `call_value`; trace `<native map>`; MAX_REENTRY | prelude in valo (O(n²) lists without move analysis; revisit with imbl); continuation natives (later, for effects) |
| D8 | int = i64 checked, overflow R0101 (Q1) | wrapping; bigint |
| D9 | Python ops: `/` always float (only implicit int→float), `//` floor, `%` floor mod, `**` (int neg exp → R0104); zero divisor R0102 for int and float (Q20); mixed int/float for `// % **` R0201 | one type-directed div |
| D10 | no implicit int/float mixing (R0201 + hint); explicit `int()`/`float()` (trunc; NaN/out of range R0103) (Q3) | Lua promotion |
| D11 | str = `Rc<str>` UTF-8 immutable, len in scalars; `+` str×str / list×list via ADD; CONCAT only for interpolation | `Rc<String>`+make_mut; rope; separate `++` op |
| D12 | list = `Rc<Vec>`; natives take owned args → `make_mut` in place when unique | `imbl` (later) |
| D13 | annotations checked at runtime (CHECKTYPE; params in callee prologue; returns via `ret_checks`, survives TAILCALL, deduped); compile-time only for literals (E0401); strict, no coercion; fn params+return required (S13); type vars/`any` outer shape only. Fn types by arity → superseded by S32 (phase 4) | static checking (needs inference) |
| D14 | natives = `NativeDef{name (full path `int::parse`), params: &[ParamSpec], effect, f}`; `effect` flag = hook for effect handler/inference (S22); arity range only for natives (`range`, Q26); desugarings reference natives by id | CALLHOST opcode |
| D15 | ariadne, colour off when not a TTY / `NO_COLOR` (Q12); `--color auto|always|never` | hand-rolled; codespan |
| D16 | exit codes 0 ok / 1 runtime / 2 compile / 64 usage or unreadable file (Q13); a program chooses its own with `env::exit(code)` (11.1) | |
| D17 | per-instr span table + `line_starts` | Lua delta lineinfo (later) |
| D18 | comparisons produce bool; branches TEST+JMP | fused EQ+JMP (later optimisation) |
| D19 | exactly one return value | Lua multiple results |
| D20 | nullary fns allowed | unit-arg workaround |
| D21 | data-first arg order (`map(xs, f)`, `reduce(xs, init, f)` with `f(acc, x)`) because pipe feeds first arg | data-last |
| D22 | `if` needs both branches (E0102) | else-less = unit (needs types) |
| D23 | display names: def name; lambda bound by `let` → binding name; `<partial f@l:c>`; `<lambda@l:c>`; `<main>` | |
| D24 | pipe = pure desugar: `x |> f(a)` → `f(x, a)` (first positional, before keywords); `x |> f` → `f(x)`; RHS with `_` → fills first `_`; LHS evaluated first (Q17); line starting with `|>` continues | pipe opcode |
| D25 | every normal string interpolates `{expr}`; `\{ \}`; raw `r'…'`; lexer mode stack; one CONCAT | `+`/str chain (n−1 allocations) |
| D26 | results: `ok/err` (was `Ok/Err`), `?` = TRY (records propagation site), returns from innermost fn/lambda (Q22); err carries context chain + origin + `?` sites (Zig-style, Q21); unhandled at top → R0601 exit 1; `x |> f(a)?` → `f(x, a)?` | exceptions; full stack snapshot per err |
| D27 | comprehensions = desugar (`map`/`filter`/`flat_map`, loop vars = lambda params, `<comprehension@l:c>`); index errors name the access path from source text | comprehension opcodes |
| D28 | keyword args + defaults (S19): defaults keyword-only (E0421), required after default E0423, keywords only to static callees (E0422), unknown E0424 (+did-you-mean), duplicate E0425; resolver normalises to positional slots + Missing; defaults compiled callee-side (JMPIFSET prologue, before CHECKTYPE); dynamic calls pass required args only | call-site inlining of defaults (wrong scope, impossible for dynamic calls) |
| D29 | `assert expr` from M3, never compiled out; R0701 with source text + left/right for a top-level comparison | wait for `test` blocks |

## 4. Questions Q1–Q30 (stage 1; all closed — default (a) unless stated)

| Q | topic | answer |
|---|---|---|
| 1 | int overflow | checked R0101 |
| 2 | int div/mod | **U** Python split `/ // % **` (D9) |
| 3 | int/float mixing | never implicit except `/` |
| 4 | upvalue model | capture by value (D5) |
| 5 | option/result | **U** bare `none` optional + result + `?` + `context` |
| 6 | program entry | script top level, expression results discarded |
| 7 | shadowing | **U** same-scope rebinding allowed (E0202 retired) |
| 8 | annotations | **U** fn params+return required (E0410); `let`/lambda optional |
| 9 | `list<T>` check depth | deep, with element path |
| 10 | print | any value, display + newline; `end=` keyword |
| 11 | bytecode files | post-MVP (phase 8.1) |
| 12/13 | renderer / exit codes | ariadne / 0-1-2-64 |
| 14 | builtin namespacing | **U** hybrid: prelude flat, rest `mod::name` |
| 15 | unit/function display | **U** `()`, `<fn f/n>` |
| 16 | local mutual recursion | unsupported, E0204 |
| 17 | pipe evaluation order | LHS first |
| 18 | scope of static arity/keyword checks | **U** known fns, natives, constructors, immutable bindings of those |
| 19 | `?` on `none` | R0208 (no compile-time check for literal `none?`) |
| 20 | div/mod by zero | R0102 for int and float |
| 21 | err trace data | origin + `?` sites |
| 22 | `?` in lambda | returns from lambda |
| 23 | discarded top-level err | unhandled → R0601 (lenient TRY on every top-level line) |
| 24 | dict | insertion order (`indexmap`), keys str/int/bool/tuple |
| 25 | non-prelude builtins before imports | flat, moved to modules in 2.1 |
| 26 | native positional overloads | `ParamSpec::positional` (`range`) |
| 27 | dynamic calls omitting defaults | allowed, Missing padding |
| 28 | `validate` nested coercion | dict → nested record (Pydantic) — open, phase 8.3 |
| 29 | auto-wrap `T ! err` body in `ok` | no; R0204 + help "wrap the value in ok(...)" |
| 30 | `assert` outside tests | yes (D29) |

## 5. Testing strategy (all phases)

- Goldens: `compiler/tests/golden/<area>/<topic>/<name>.vl` + expectations (index and conventions: `compiler/tests/golden/README.md`; harness doc: `compiler/tests/golden.rs`). Written by hand first; `VALO_BLESS=1` only after reviewing the diff; `VALO_GOLDEN=<substr>` filters. From M3 goldens may self-check with `assert`.
- insta snapshots per module (tokens, AST, resolved dump, disasm, diagnostics); VM unit tests via hand-built protos (`ProtoBuilder`, `TestHost`); proptests (instr roundtrip, arithmetic vs i64, lexer never panics, display/equality laws, json reformat, split/join identity).
- `compiler/tests/codes.rs`: every live E/R code appears as `error[CODE]` in some golden `.stderr` (exempt: retired E0202, R0501 tested in `cli.rs` via `/dev/full`, R0801 debugger-only, R0901 internal).
- `diagnostic.rs` test `positions_do_not_depend_on_the_other_files`: every golden with a stderr gives the same output as file 0 and file 1.
- `tests/guide.rs`: runs every program of `libs/README.md` and `examples/rich.vl` (expected: `golden/libs/examples/rich.stdout`). `tests/tty.rs`, `term.rs`, `prompt.rs`: real pty (Linux). `tests/fmt.rs`: every repo `.vl` (incl. goldens) round-trips through `valo fmt`.
- Done = `make ci` (fmt-check, clippy `-D warnings`, all tests). New natives shift global slots in snapshots: only numbers may change. Golden changes must be explained in the commit.
- Disassembly format is snapshot-stable: `function <main> arity=0 regs=3 consts=1 protos=1 ; file.vl:1:1`, then `0000 [1:1] CLOSURE 0 0 ; <fn fact/1>`.
