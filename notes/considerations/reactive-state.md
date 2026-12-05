# Considerations: stateful context objects and `with` blocks (reactive state)

Source: `.memory/considerations-reactive-state.md` (RS), revision 5, 2026-11-30; background `.memory/research-reactive-state/` (README with per-topic analysis, verbatim reports 00–06 (`06-review` = R6), Python models and `.vl` runs in `runs/p1…p6, v`, web records `web/w1…w9`; later reports correct earlier ones; this note wins). Topic closed 2026-12-01.
Status: L1–L7 **locked by user** (= S33 in `decisions.md`). Everything else **PROPOSAL** for the 20 decisions below. Nothing implemented. Plan: `phase-8-backlog.md` 8.8.
Evidence: run = valo binary at 9bdc12a · sim = Python model · else design. ID warning: RS L1–L7 ≠ phase-6 milestones L0–L6 ≠ concurrency levels L0–L3; RS marks M1/M2 ≠ milestones M1/M2; RS decisions 1–20 ≠ D1–D29.

## Locked (L1–L7 = S33)
| | |
|---|---|
| L1 | `with EXPR as NAME, … [while COND]:` blocks with `on` arms; without `on` runs once, with `on` waits |
| L2 | stateful context objects = class with `on name(args) = …` lines (pure state → next); ordinary immutable value until a `with` opens it |
| L3 | a waiting `with` that ends an arm runs beside its parent; elsewhere the code waits; a parent closes its children first |
| L4 | context objects stay accessible to nested functions and objects |
| L5 | a context object marks every field changed from previous to new state |
| L6 | functions can be marked cached; rendering runs every change cycle, never cached; calculations and io waste no work when nothing changed |
| L7 | `@ref` removed (with `@memo`, `before()`, `live` views, hooks, old `@ref` example) |
Words: open object (held by a block) · transition (one `on` line applied) · run (one arm body) · cycle (one outside event + all it causes) · frame (one drawing) · need (context a fn uses).

## Model on one page
| part | rule |
|---|---|
| CLASS | `on say(t: str) = board(**self, status=t)` pure; returns next value or `class ! err`; on a plain value just returns it |
| OPEN | `with board::open(p)? as state, tui::screen()? as screen while COND:` left to right evaluate, open, bind; `?` covers both; opening changes no field; closed on every exit: children first, then objects in reverse |
| WRITE | `x->e(a)` on an open object = transition, the only write; as a value `x` is the present value |
| ARMS | `on a.x, b.y:` keep in step (at entry + when a listed value changed) · `on a.x from old:` on change, not at entry; `old` = what this arm last handled successfully · `on x->e(pattern) if g:` event · `on x ! e:` / `on ! e:` error · `on screen->draw():` std event when settled and something changed; may only draw |
| RUN | one arm body up to end or a wait; `->` done when the line is done; whole or nothing: on `?`, err line or fault its transitions are undone, then `on ! e` |
| CYCLE | one outside event + all it causes, then one frame; outside never interrupts; ≤ 1 new version per object = one undo step; 100 causes in a row → error, undone |
| FRAME | nothing moves; changing `->` is an error; `later x->e(a)` applied after the frame, then drawn again |
| NEEDS | `@needs(state: board, state->say)` above a fn/method; not in signature, fn type or cache key |
| CACHED | `@cached` above a pure fn without needs: equal args → stored result |
| CHANGED | `changed(state.port)`: differs from the start of this cycle |
| HISTORY | `@history(n)` above a class: `x->undo() x->redo() x->versions()` |
Cycle order: outside event → transition → event arms → state arms (repeat until nothing due; outer block first) → frame (draw) → versions (undo step) → sleep; next events queue; `later` feeds back after the frame.

## Context passing (question A)
- Finding: a cached fn reading context outside its args shows stale results (`@cached fn header(width)` reading `state.port`). → calculation/formatting/parsing: may be `@cached`, **parameters only**; drawing/handlers/deep fns: never cached, context **declared with `@needs`** (React: read context outside, pass as prop to memoized child).
| 5 fns | A explicit params | **B `@needs` (preferred)** | C inferred |
|---|---|---|---|
| transport-only mentions | 15 | 5 | 0 |
| new context at a leaf | 6 places | 1 line | 0 |
| what `row` depends on | signature | signature + line above | read all bodies below |
| what call `body(80)` depends on | visible | hover only | nowhere |
| typo `statee.port` | E0201 | E0201 | "needs `statee`", far away |
| library between your layers | must carry your types | unchanged | unchanged |
| test | `header(b, 80)` | `with b as state: header(80)` | same |
- Heap vs registers: 4-level chain 414–421 ns passing a record vs 369–377 ns reading a global (run) — irrelevant. Matters: can it change while I look (no: not in a frame, not from outside, only via `->`) · where visible (line above; not at intermediate calls — the real price) · who chooses (by name). One level: use a parameter; per-call data always a parameter.
- Rules (preferred, §3.4):
  1. params are values, needs are open objects; `@needs(…)` above a fn/method like `@acc`; not in signature, arity, `_`, fn type, cache key.
  2. items = partial interface: `state: board` (read all) · `state.port: int` (this path) · `state->say` (may send; with arg types if class not listed `state->say(str)`); nothing else usable; `out->write` on `fs::file` is io, no item.
  3. filled at the call at compile time **by name first, then the type must fit** (nearest block or caller's own need); misfit = error. Other object: `header(80, state=left)`; two of a kind `@needs(src: conn, dst: conn)`, `copy(src=a, dst=b)`. By type alone rejected (ambiguous, silent capture).
  4. a fn writes what it uses itself; passing on inferred in private fns; `pub fn` writes everything.
  5. a fn value is filled where written (`map(xs, row)` stays `str -> str`, S32 unchanged; Kotlin eager resolution). Price: a library cannot inject context into your callback.
  6. not for class `on` lines, hooks, operators, `@cached`; L4 "nested objects" = `fn` methods (may have needs).
  7. lambdas may use open names but not leave the block (only exception to D5).
  8. no defaults; missing context = compile error. (LO decision 10 proposes defaults for plain records: `@needs(t: term = term::out)`.)
- Sends listed in needs (`state->say`) keep side effects visible (user requirement "clear side effects"); review wanted inference (S22 style) → decision 1. Not prototyped.

## Cached functions, io, marks (question B)
- `@cached`: pure top-level fns/methods without needs; an effect = compile error; an unknown fn value doing io faults at run time; key = args (after defaults) + `self`.
- Equality: `==` is wrong (run: dict key order, `0.0 == -0.0`, functions, mixed types). Rule: **equal = no expression can tell them apart** (identity first; floats by bits; dict order counts; fns by code + captures). Same relation for `on` lines, marks, "no new version".
- err results cached, faults not; entries used in the last cycle stay (one entry per fn: 0 % hits with 200 rows or two boards, sim); cache unobservable except by time.
- Rendering: `on screen->draw(): app()` every cycle with a change, after other arms, outer blocks first; whole frame into a buffer, diff written. Per-part value arms rejected (repaint over popups). `put` elsewhere = error except in a block without `on` (one frame, for tests). Drawing is an effect → `@cached` on it doesn't compile; cache the text (`numbered`), not the put.
- Io: same args ≠ same content; no system caches io by args (Nix output hash, HTTP validators, Shake re-asks, TanStack staleTime bets). The arm's `on` line is the io's argument list:
| io | valo | runs when |
|---|---|---|
| read a file | `on file->change(_, _): state->load(fs::read(path)?)` | file changed |
| HTTP GET | `on state.query:` + `with http::get(url(state.query))? as req: on req->response(r): state->got(r)` | another query; old request closed |
| poll | `on state.query, clock.count:` | query or timer |
| write | `on doc.text from old: fs::write(path, doc.text)?` | text changed, never at start |
| send new lines | `on state.lines from old: diff(old, state.lines).added \|> each(l => conn->send(l))` | lines changed |
| expensive parse | `@cached fn parse(text: str)` | other text |
  Equal result = no change, stops there. Later option `@cached(io)` = promise; observable when dropped → never drop (decision 7).
- `from old` replaces `@ref`: `old` = value at this arm's last **successful** run (sim with 5 % failures: nothing lost, 5 % repeated; "since last event" lost 50–75 %).
- Marks (L5) `changed(state.port)` in an arm or a fn with that need:
| | **M1 per cycle (preferred)** | M2 per arm |
|---|---|---|
| meaning | differs from start of this cycle | differs from what this arm last handled |
| same answer everywhere | yes | no |
| lost reports (sim: drawing / +5 % failures / waiting blocks / 10 % failures) | 0 / 4.2 / 12.9 / 8.1 % | 0 / 0 / 0 / 0 % |
| lives in | object (present + start-of-cycle) | arm |
  Opened this cycle → all marked; equal assignment not marked; undo marks; failed run marks nothing; nested paths ok; lists marked whole (elements: `diff`). Use marks to show, `from old` to act, `@cached` to save work; warn on `changed` outside drawing.

## Recalculation (question C)
`app->render()` where body sets `a=1`, footer sets `b=1` (sim, start `a=0 b=0`):
| answer | drawings | problem |
|---|---|---|
| 1 abandon at first change | 3 | hidden jump without exceptions; footer may never run |
| 2 apply at once | 2 | first picture shows three states |
| 3 bundle silently | 2 | `->` means "now" in handlers, "later" in frames |
| **4 bundle, written `later`** | 2 | one more word |
- **Finish the frame, then apply all changes as one bundle; never abandon.** In a frame `->` is an error; `later state->measured(n)` = afterwards (Flutter, Svelte, Solid 2 forbid immediate change; hardware delta cycle). First implementation: forbid only; `later` addable without breaking programs.
- In handlers `->` is immediate (`line->clear()` then `line.text == ''`; two `inc()` add 2; React-style bundling would make `doc->clear()` + `save()` write old text). Reacting arms run after this run, never nested. Failed run: transitions undone; io stays done.
- Outside changes: a listening object changes only between cycles (file change during frame is queued; header and footer both see old value; next cycle new). In order per source; sources take turns (sim: key behind a flood waits 0 ms instead of 1043 ms). A wait inside an arm (`let ok = with dialog() as d: …`) ends the run: work so far committed.
- Due/loops: a state arm is due when values differ from its last **attempt**; `old` from last **success** (with "success" for both, refused port 9001 → undo to 9000 leaves nothing listening; found by review). An arm may send to what it lists (`if state.port > 65535: state->use_port(old)` settles); 100 causes in a row → state back to just after the outside event, error names the chain. Failed frame shows nothing new, reported once. An err-valued line fails the run.

## Initialization (question D)
**No constructor, no hooks** (`on open`, `on close`, `fn done` dropped). Header holds a complete checked value; opening only gives identity. Init = ordinary function (Rust convention): `pub fn open(path: str) -> board ! err = ok(board(path=path)->load(fs::read(path)?))`. Header order: sources first (`fs::watch(path)? as file` — changes during load queued), then state (may use earlier names), outputs last (failed load leaves terminal alone).
| "init" means | mechanism |
|---|---|
| defaults | field defaults |
| computed value | a method (computed default goes stale: `b(**b(path='a'), path='z')` keeps `title='board a'`, run) |
| load, can fail | function in header + `?` |
| reload on change | `on file->change(_, _): state->load(…)` |
| slow load | field `waiting \| list<str> \| err` + `http` child block; first frame "loading" |
| undoable document | inner `with editor(lines=xs) as doc:` once data is there |
| per connection | `with c as conn, peer(name=conn.peer) as me:` |
| restore | saved value in the header; state arms open what it says, `from` arms silent |
| read-only context | plain record: `with dark as look:` |
Sequence: eval A, open a, eval B, open b, first lines, their reactions, state arms + children, baseline of `from` arms, `while`, draw, version 0, cycle 1… (events queue from the first open). Failure in header/first lines: close what is open in reverse, error goes outward; in a state arm: `on ! e`, program lives. Undo ends at version 0. Baseline placement matters (else autosave writes back the just-loaded file). `fs::watch(p)` is a pure value (`-> watched`). `with state as s` on an open name = error. Input-taking fn/`on` line returns `T ! err`; maybe `assert` lines in `def` later.

## Interfaces (question E)
| option | per extra class | undo | missing member found | new concepts |
|---|---|---|---|---|
| **1 own context object** (`clipboard() as clip`, `@needs(clip: clipboard, clip->copy, line: prompt, line->put)`) — preferred | nothing | clipboard untouched | compile, by name | none |
| 2 path needs `@needs(state.clipboard: str, state->copy(str))` | a field + `on` line | in the undo step | compile, at call | path in `@needs` |
| 3 part by path `state.clip->copy(t)` (after v1, reserved) | one field | per-part history possible | compile | path sends |
| 4 named `def has_clip as has(clipboard: str, on copy(t: str))` (v2, only on evidence) | field + `on` line | as 2 | compile | interface types |
| concrete class / `any` | a copy / nothing | – | compile / **run** time | none |
- Undo decides for 1 (clipboard inside a `@history` object: ctrl-z empties the clipboard, sim). **No interfaces in v1**; a path need is a consumer-defined structural interface (Go advice).
- **Fix now, independent:** union members not checked (`fn f(s: board | editor) -> any = s->copy('a')` compiles, R0211 at run). With the check `def clipped as board | editor` is a closed interface. → 8.12 / order 0.
- If `has(…)` comes: only as param/need type; fields covariant; `on` args same type; cache key = whole object; never in patterns, overloads, construction.

## Examples (summary; full code in source §8)
- 8.1 counter: `def counter` with `on add(k)`; `with counter() as count, tui::screen()? as screen:` + key arms + `on screen->draw(): draw()`; `@needs(count: counter, screen: tui::screen) fn draw()` using `changed(count.n)`.
- 8.2 port/file/screen/clipboard/undo (`parts.vl` + `app.vl`): `board` (load, say), `@history(20) config` (`use_port` → `ok`/`err('port must be 1..65535, got {p}')`), `clipboard`, `prompt`; `pub fn run(path, term: tui::screen) -> parts::config ! err` with header `(fs::watch, parts::open, config, clipboard, prompt, fs::open(path,'a'), term)` `while screen->is_open()`; arms: file change → load; `on conf.port:` re-open `net::listen` child (`on server->connect(c): serve(c)` runs beside); keys ctrl-c/v/z/q, enter, chars; `on screen->draw(): app()`; `on ! e: state->say(str(e))`; result `ok(conf)`. Test: `app::run('t.txt', tui::script(['8','0','enter','ctrl-q']))?.port == 80`. Simulated over 16 frames (except peers): cache hits, file change during a frame waits a cycle, failed port 9001 → `on ! e`, ctrl-z due by last attempt, `use_port(0)` err undoes run, ctrl-q closes peers → listener → objects in reverse. Weak spot: header may show a port nothing listens on (`conf.port` = wish, status = truth).

## Contradictions removed (rev 5)
| was | now |
|---|---|
| context outside signature and cached by signature | cached = no needs |
| rendering as value arms | draw event, whole frame |
| `@ref` | `from old`, last successful run |
| value arm must not send to what it lists | dropped; loop limit; `later` in frames |
| `fs::watch` "data" but `! err` | pure value; header `?` covers opening |
| popup without source ends at once | ends by `while` or when outer objects its arms name close |
| moving `with c as conn` into `serve(c)` stopped server | "last" = tail position through tail calls; `serve(c)?` waits (warning) |
| `hosts \|> map(run)` in an arm faulted | only `with` waits, natives block |
| err from a send or `each(f)` vanished | err line fails the run; dropped err/next value = compile error; std `try_each` |
| `x->add(5)` on a plain value as statement does nothing | compile error (dropped next value) |
| drawing only in draw arms untestable | also in blocks without `on`; sources as parameters (`tui::script`) |
| "reads only what it lists" as error had a hole | warning |
| redo died when an arm reacted to undo | changes in an undo cycle belong to that step |
| S22 "not a restriction" | amend: `on` lines, `@cached`, `COND`, frames restricted by inferred effects |
| example block at top level of importable file (E0506) | main `with` in a `pub fn run` |
| two needs rules, version pairs | one: needs are open objects |

## Unasked questions (defaults)
- Before code: tail position through calls · input goes to the innermost block with an arm, then stops (broadcast typed into text behind a help popup, sim) · other events to all blocks, outer first · end of blocks without source · natives never wait · dropped values · multi-line headers `with (A as a, B as b):` · first-line `let`s visible in arms · closing a block whose arm waits closes the inner one and skips the rest · Ctrl-C = key event in raw terminal; second one after 1 s without taking events interrupts; exit 130; unhandled err/fault exit 1.
- Can wait: resize = changed field · time `clock.now`, same within a cycle · randomness only in arms as event arg · one child per element `on each t in state.tabs:` (reserve `each`) · same port/file twice: OS decides; second screen = err · writes atomic (rename) · never-ending arm: trace after 1 s, no preemption · memory: now + start of cycle + history + `old` per arm (10 000-int list = 257 KB/version → persistent lists before advertising `@history`) · replay = outside events in order + Host answers · `os::args`/`os::env` missing · `print` while debugging cached fns and frames.
- Weak points that stay: call dependencies invisible at the call · beside-or-wait through calls needs hover · catch-all key arms in popups swallow app keys · names are a contract between libraries · inferred call-graph facts (needs, sends, draws, waits, io; ~10 rules) unprototyped: **do first**.
- **Order:** 0 union check, dropped values, `try_each` · 1 `with` without `on` · 2 call-graph facts + `@needs` + `@cached` · 3 tasks, arms, `fs::watch`, `io::lines`, `time::every`, `tui::script` · 4 `on` in `def`, `from old`, `changed` · 5 screen, draw, net, children · 6 `@history`, path sends, `later` · 7 http, processes, replay.

## Decisions (open; * = review disagreed with an earlier pass)
| # | decision | options | pick, reason |
|---|---|---|---|
| 1* | sends visible in needs? | **a) `state->say` listed** · b) inferred (review) · c) `live` along chain | a: visible where it happens; b smaller, fits S22 better |
| 2* | partial interface | whole classes · **path needs** · `has(…)` | path needs, no new type |
| 3* | marks | **per cycle** · per arm · none (`old` as param) | one fact; per arm if reliability > simplicity |
| 4 | state change while rendering | forbid · **bundle with `later`** · silent bundle | delay visible; forbid first |
| 5* | "ends the arm" (L3) | in text only · **tail position through calls** · keyword | moving code into a fn must not stop a server |
| 6* | input with a popup open | all blocks · **innermost with an arm** · focus object | popups need no guards |
| 7 | cached io | **arms only** · `@cached(io)` promise · version key | io cache observable |
| 8* | block without a source | ends at once · **outer objects or `while`** · always `while` | else no dialogs |
| 9 | fault in an arm | ends program · **contained, undone, `on ! e`** | one bad line must not end an app |
| 10* | dropped err / next value | silent (today) · **error** · warning | silent data loss |
| 11* | blocking natives in arms | wait · **block** | `map(hosts, run)` works; commit points visible |
| 12 | rendering | **draw event** · one arm listing all · returned lines | every cycle, in order |
| 13* | state arm due again | last success · **last attempt** | undo after failed port |
| 14* | unlisted read in a state arm | error · **warning** · free | error had a hole |
| 15* | redo after reactions to undo | cleared · **kept** | else redo never works |
| 16* | parts by path `state.clip->copy` | v1 · **after v1, reserved** · never | safe to add later |
| 17 | `?` in header covers opening | **yes** · no sign | failure visible |
| 18 | app tests | **sources as parameters** · script syntax | no syntax; needs S25 |
| 19 | long headers | **`with ( … ):`** · nesting | Python |
| 20 | name | **`@needs`** · `@context` · `@with` | reads as a sentence; `context()` exists |

## VM mechanism (rev 4, §13)
- Tasks: each independent block = task with own `stack` + `frames`; waiting leaves the dispatch loop (nesting would force reverse-order ends and hit `MAX_REENTRY` 200). Sources (threads: file watch, keys, sockets) → `mpsc` channel → scheduler → resume a task → `execute()` → wait; `SEND` feeds the live table. No async runtime.
| part | change | size |
|---|---|---|
| `execute`, calls, closures, opcodes, checks | stay; one more way to leave (wait) | S |
| compiler: `with`, arms, `on` in `def`, `@needs`, effects | arms = code of the surrounding fn reached by jump table after the wait; a child = hidden closure | L |
| leaving early | `RETURN`, `?`, tail calls in a block emit `LEAVE`; a call in a block without arms is no tail call (`@tail` reports it); a call ending an arm is, and a waiting `with` it reaches becomes a child | M |
| opcodes | `OPEN WAIT LEAVE SPAWN READ SEND` | M |
| live table | `Vec<Cell>` (versions, class, block, state); internal `Value::Live(id)` hidden like `Missing` | S |
| tasks, scheduler | swap `stack`/`frames`; event queue | M |
| faults | mark at each `WAIT` (frame depth, registers, pc); cut back instead of unwind | S |
| total comparison | new fn, pointer first | S |
| Host | `open(desc) close(id) send(id, data) next_event(timeout)`; plain data; TestHost/DapHost scripted | M |
| wait inside `map`/`filter`/hook callback | runtime error (Lua C-call limit) | S |
| debugger | stack per task; "why did this arm run" | M |
| WASM | `Vm` must return when idle; tasks allow it; `Vm::run` needs a `poll` form | M |
- Threads: `notify` handler on its own thread; `crossterm` blocking `read` + `poll(timeout)` → one reader thread; sockets thread each or one `mio::Poll` + `Waker`; all into one `std::sync::mpsc` of plain data.
- Prototype (scratch copy of 9bdc12a, not kept): two interleaved blocks; div-by-zero in a `map` callback contained; wait inside a callback rejected. Numbers: direct `call_value` 167 ns · resume→run→wait 246/248/250 ns for 1/100/10 000 tasks · + fault mark 275–280 ns · start+drop task 130 ns · contained fault 0.5 µs · waiting task depth 1/11 = 400/1680 B (10 000 connections ≈ 4 MB). Not prototyped: live table, state arms, queue, Host, compiler; programs without `with` must pay nothing (unmeasured).
- Speed at 9bdc12a (±10 %): building 10/100/1000 rows 1.6/16/150 µs · record copy-update 3 scalars 0.2 µs, beside untouched `list<str>` 1000/10 000 2.5/**24 µs** (type `any`: 0.16) · `q + [x]` 1000/10 000 5/**47 µs** · `==` 10 000-list with itself **18 µs**. Redraw every cycle is cheap (100 rows = 0.1 % of a 60 Hz frame); state updates are the cost → before order step 4: skip rechecking spread fields of an already-typed value, pointer-first equality, persistent lists/dicts (`imbl`) (→ 8.10).
- System objects (std classes; `on` lines without body; Host sends events with new field values; plain until opened):
| object | fields | events | closes itself |
|---|---|---|---|
| `fs::open(path, mode)` | `path` | – (resource) | never |
| `fs::watch(path)` | `path size modified` | `change`, `remove` | removed |
| `io::lines()` | – | `line(text)` | end of input |
| `tui::screen()` | `rows cols typed` | `key(name) enter(text) mouse(kind,row,col) resize` (+ `draw`) | terminal lost |
| `net::listen(port)` | `port` | `connect(conn)` | – |
| `net::connect(addr)`, `conn` | `peer` | `data(text)`, `line(text)` | other side closes |
| `http::get(url, …)` | `status` | `response(r)` | after response |
| `time::every(s)`, `time::after(s)` | `count` | `tick` | `after`: after one |
| `os::signals()` | – | `interrupt`, `terminate` | – |
| `proc::start(cmd)` | `pid` (+ `status`, LO) | `line(text)`, `exit(status)` | exit |
- History: `{past, present, future}` sharing unchanged parts; 176 B/version for a 4-scalar record; 257 KB/version for a changed 10 000-int list; io and other objects not undone; `@history` error on classes holding system objects.
- Precedents: Python `with`, QML `on<Signal>`, Erlang `receive`, Céu (one reaction at a time, abortion by scope), Trio nurseries, Redux undo; notify, crossterm, mio.

## Sources
React memo · Kotlin KEEP-0367 context parameters · Flutter framework.dart · Svelte client errors · Solid 2.0 batching · delta cycles (Cambridge SoC notes) · Rust API guidelines (predictability) · Go code review (interfaces) · Scala CanThrow · Effekt captures · Koka · Compose CompositionLocal · Swift SE-0311 task locals · JEP 506 scoped values · egui context · SCXML · Céu · GenServer · LiveView · CodeMirror undo. URLs in the source §12 and the research README.
