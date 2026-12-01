# P6 — Adversarial review, smallest rule set

Pass report, 2026-11-30. Nothing here is implemented; all new syntax is PROVISIONAL.
Run on the built binary: `p6/*.vl` (plain parts; `fn` for `on`). Simulated on P3's `cycle.py`: program (i) (`p6trace.py` → `trace.txt`), the undo bug (`due.py`), input routing (`popup.py`), marks (`marks.py`).
"reasoned" = neither run nor simulated. No web pages were read in this pass; P1–P5 sources were not re-checked.

## 1. Verdict

1. The passes fit together in the large: frame with one version, runs as transactions, `on` line = arguments of io, values in / arm sends. I found no contradiction that breaks L1–L7.
2. **Nine real defects** (§2, marked D1–D9): two lose behaviour silently in the note's own example (D1 undo after a failed port, D2 swallowed errors), three make natural programs impossible or wrong (D3 popups end at once, D4 extracting `serve(c)` stops the server, D5 `run` inside `map` inside an arm), four are rule conflicts.
3. **Biggest simplification: drop `live` altogether.** *Parameters are values, needs are open objects.* One way to read (the present value), sending is inferred like every effect (S22), no chain of `live`, no stale copies, fewer rules than P1 in every case I tried (§2 F).
4. The user's "partial interface, kept away from the signature" is dropped by P5 to v2. It can be had in v1 without interfaces: **`@needs(state.port: int, state.clip: clipboard)`**: a need is a *path* with a type (§2 C4).
5. Marks: the user asked for one mark per object and transition; P2 gives one per arm. Per *cycle* is the literal wish and has one meaning for all functions; it loses 4–13 % of reports in arms that fail or wait (simulated). My pick: per cycle for `changed`, per arm for `from old`, warning when `changed` is used in a state arm (§2 C2).

## 2. Contradictions

Order: defects first, then the letters of the task. Every entry: where, example, resolution.

### Defects

**D1 A failed state arm + undo = nothing listens.** P3 §6: "due: … not *the same* as those it last **handled**"; failed arms keep `previous` ("the next run covers the gap"); note Q20: "close, then open".
```
on conf.port:
    with net::listen(conf.port)? as server: …       # 9000 ok → 9001 in use → ctrl-z
```
9001 fails: child 9000 is closed already, `previous` = 9000. Undo: 9000 is the same as `previous`, so the arm is *not due*. Simulated (`due.py`): P3's rule `[9000] → [] → port 9000, listening []`; corrected `[9000]`.
Resolution: **due = differs from the last *attempt*; `old` = last *success*.** Two memories per state arm. (A→B fails→A runs with `old` = A; harmless.)

**D2 `each` swallows errors, so `old` moves on although nothing was sent.** P2 §4.3 shows `diff(old, state.lines).added |> each(l => conn->send(l))` and claims "loses nothing … when an arm fails". Run (`eacherr.vl`): `each(f)` and `each(x => f(x)?)` both drop the `err` and go on. If `send` returns `() ! err`, the arm never fails and the lines are lost. Same in note §4.6.
Resolution: `conn->send` queues and returns `()`; a lost connection arrives as `conn ! e`. And std needs `try_each(xs, f) -> () ! err` (stop at the first err); a lint for an fn with result type `… ! err` given to `each`.

**D3 A popup without a source ends at once.** Note §4.1: "Resources and user objects without sources do not keep it open … ends after its value arms ran once". P3 §7 lets arms hear outer objects; P4 L4 (`with editor(lines=xs) as doc: on screen->key(k): …`), P5 `choose()` (`with menu(…) as m while m.open:`) and note §7's dialogs all rely on it.
Resolution: **a block ends when the sources in its header are closed; a header without sources ends when all outer objects named by its arms are closed; `while` ends either earlier.** Nothing named at all: ends after entry (warning). This also answers "the terminal is lost while an arm waits for a dialog" (deadlock today: the parent cannot close because its arm waits, the dialog has no end).

**D4 Extracting a block into a function changes the program.** L3: "A waiting `with` that is the last expression of an arm"; note §5.1: "Anywhere else: … a function body … waits **here**"; but the same note: "It is the tail-call idea".
```
on server->connect(c):                    on server->connect(c): serve(c)     # literal reading: the server takes no second connection
    with c as conn: …                     on server->connect(c): serve(c)?    # `?` is not a tail position (S31.11; E0801 shown in wait_tail.vl): waits
```
Resolution: **"last" means tail position, also through tail calls** (the M5 rule valo already has): `serve(c)` runs beside, `serve(c)?` waits and gets a warning ("an err of a child goes to `on ! e`; drop the `?`"). `if`/`match` branches are tail positions (P2's `if state.query != '': with …` needs that). A `with` whose value is used, or that is followed by a line, waits. Cost: whether `choose()` waits depends on its place; hover says so. Must be decided before the first line of code: it changes silently later.

**D5 In an arm, `hosts |> map(h => run(…))` is a fault.** Note §4.2: "`io::read_line()` inside an arm: the arm waits, other blocks go on"; P3 §5: "`http::get(url)` called as a plain blocking function … is the same wait"; note Q15: waiting in a `map` callback = run-time error. S22's standard example (`fn df` over hosts) is exactly that.
Resolution: **only `with` waits.** Every native blocks the whole program, as today. Long work: an object (`proc::start`, `http::get`, `time::after`) in a `with`. Then a run ends only where the text (or an inferred, hover-visible fact) says `with`, and P3's commit points are visible.

**D6 An `err` returned by a send disappears.** Note §4.4: goes to `on x ! e`. P4 §10: "with a caller the err is the value of the send, no second report". Then `conf->use_port(0)` as a line does nothing at all. Today: at the top level a dropped err is R0601 (`drop.vl`), inside a fn it is dropped silently (`dropf.vl` prints 3).
Resolution: **an arm is like the top level: a line whose value is an `err` fails the run.** (So `on screen->key('enter'): enter()` needs no `?`.) Inside functions: compile error for a dropped `T ! err` (existing hole, independent of this design; a P6 proposal, with `let _ = …` to drop on purpose).

**D7 `print`/drawing rules make the drawing functions untestable.** P2 §3: "`screen->put` outside a draw arm = error"; P3 §3: "one call = one picture" as a test advantage; P1/P5 tests call drawing functions. A test has no draw arm, and arms cannot be driven (S25 has no scripted events).
Resolution: `put` is legal in draw arms **and in blocks without `on`** (they are one frame). `tui::fake(rows=2, cols=40)` is a `tui::screen` in memory. And because a source is a plain value (P4 §5.2 b), an app takes it as a parameter: `run(path, term: tui::screen)`; tests pass `tui::script(['8', 'enter', 'ctrl-q'])`. No new test syntax.
S25 itself is not implemented (E0009; there is no `valo test`), and imported files may hold no statements (E0506, run): **the main `with` must stand in a `pub fn run`**, else it cannot be tested. The note's §4.6 is at top level.

**D8 P5's main example contradicts P5.** `@history(100) def board` contains `find: parts::input`, "what can be undone": typing into the search box becomes undo steps, the very thing U2 warns against. Also `older=[self.text] + self.older` puts `''` into the list at the first copy, and `fit` cannot be written today (str has only `len trim lines split contains`, run). Resolution: search box = own object; examples fixed in §5.

**D9 Returned objects bypass "reads only what it lists".** Note §4.2, P1 rule 8, P3 §7 keep it as a compile error for plain state arms; a send "returns and stores" the *whole* object.
`on state.port: let b = state->say('x')` + `b.lines` reads an unlisted field (plain part run, `retsend.vl`). And a nested block's arms inside the state arm (`on state.lines from old` inside `on state.port`) must be exempt, which no pass says.
Resolution: with a draw arm the rule has lost its main reason (stale screens). **Make it a warning** ("reads `state.host`, not listed: the arm will not run when it changes"), direct reads and inferred needs of the arm's own run only. P1 rule 8 goes.

### The task's letters

**C1 (a) "functions and objects".** P1: records never need context, class `on` pure, methods may. Example and limits:
```
def view as
    mark: str = '* '
    @needs(state.lines: list[str], screen: tui::screen)
    fn body() -> () = state.lines |> each(l => screen->put('{self.mark}{l}'))      # ok: a method is a function
    on next() = view(**self, mark=state.mark)                                      # error: `on` is pure; give it as argument: on next(m: str)
    fn str() -> str = '{state.port}'                                               # error: a hook runs where no call is visible
```
So "objects" = their `fn` methods. An object that *holds* a context object is impossible (no identity in data): good, L4 says accessible as context, not stored. Trap: in a method `self->pick(3)` is the pure call; result dropped = nothing (`selfdrop.vl` prints `n 0`). Must be a **compile error "the next value is not used"** (P5 §9 found it; it is load-bearing here). A method that shall send to its own object needs it by name (`@needs(state: board)`), which may be a *different* board than `self`: error when the class of the need is the method's own class? Default: allowed, hover shows; document "send from functions, not methods".

**C2 (b) marks.** L5: "marks every field that changed on transition"; P2: "per reader". Literal wish: one fact per object. Cases:

| Case | per cycle | per arm (P2) |
|---|---|---|
| same fn called twice / from two arms | same answer | from two arms: may differ ("both are right") |
| under `if`, popup opens later | not marked | not marked (P2 §5.5): **P2 does not win here** |
| draw arm, several passes | right by definition (start of cycle); P3's special rule "last *shown* frame" disappears | needs that rule |
| own send, then helper reads | includes it | includes it |
| event arm | "so far in this cycle" | "the one before its event", but versions exist only per cycle (P3): that version does not exist as a version |
| `on state: if changed(state.port)` after its block waited or the arm failed | **arm runs, mark false: lost** | right |
| trace, debugger | one table per cycle: `state: port 9000→9001, status` | one table per arm |
| storage | one previous value per object | one per (arm, object); needs must carry a pair |
| by-hand fill, plain value | question does not arise (§2 F) | P1 says "nothing", P2 "everything" (contradiction between passes) |

Simulated, changes never reported: draw arm 0 % / 0 %; draw arm, 5 % fail 4.2 % / 0 %; state arm whose block sometimes waits 12.9 % / 0 %; state arm, 10 % fail 8.1 % / 0 %.
So neither is free: per arm is *reliable*, per cycle is *one fact*. `from old` already is per arm and reliable, and gives the old value too. **Pick: `changed(path)` = differs from the value at the start of this cycle (opened in this cycle: everything).** In a state arm (direct or through a call): warning "this arm may run after the cycle of the change; use `from old`".
If the user's "reliably" weighs more than "simple", P2's version is the other honest choice. P2's `changes()` (names as text) and `state->before()` (dropped by P2 §5.3, still used in P3 §7 and P4 §6) both go.

**C3 (c) io in L6.** "Calculations **and IO**: if nothing changed in the arguments". P2: "IO is never cached by arguments". The wish is met only if the io stands in an arm; a plain script that calls `info(host)` three times does io three times, and "only arms do io" is false for every program without `with`.
P2's argument against a version key is also inconsistent: "two writes within the clock's resolution: wrong forever" hits its own `on file.modified:` equally (same value = arm not due). Use the *event* `on file->change(_, _):`.
The argument that does hold: an io cache is **observable**, because what a call returns depends on whether the entry was dropped. So an honest io cache never drops silently:

| Option | Example | Judgement |
|---|---|---|
| A arms (P2) | `on file->change(_, _): state->load(fs::read(path)?)` | default; "arguments" = the `on` line |
| B promise | `@cached(io)` + `fn show(hash: str) -> str ! err = run(…git show {hash}…)` | sound iff the *user promises* same arguments → same result (content-addressed, config read once). Kept until the program ends; `err` not kept; not callable in draw arms or pure places |
| C version | `@cached(per=file.modified)` | key hides context: against P1 rule 7 and the user's own "signature determines what changed"; undo to an old version returns new content |
| D time | `@cached(for=60)` | a bet; `time::every(60)` + arm says it openly |

Pick A for v1; B is the honest answer to "mark an io function as cached" and costs one word; add it when scripts ask. C and D: no. Not the plain word `@cached`, so that a reader sees the promise.

**C4 (d) partial interface.** User: "declare the type of context (partial interface) … keep it away from function signature". P1 wrote `state: (port: int)`; P5 §9: "drop the spelling", `has(…)` "only on evidence". So v1 offers only whole classes: a wish of the question is refused.
Proposal, without a type form: a need is `PATH: TYPE`, PATH = open name plus fields.
```
@needs(state.port: int, state.clip: clipboard)     # any `state` whose class has these fields
fn bar() -> () …  state.port …  state.clip->copy('x')
```
Checked at the fill (class known): declared field type fits (reads) or is exactly the class (if it sends). Bare `state` inside = error "only `state.port` is declared". Nothing hidden is reachable, so P5's unsoundness (printing the whole object) does not arise. It is P5's live path in need position; it answers "app() may need `state.clipboard` on any broader state" literally. No methods, no events of the owner, no shape types in parameters: those stay v2 (`has`) or never.
P5's other advice stands: a clipboard inside an object with `@history` makes ctrl-c an undo step.

**C5 (e) `app->render()`.** Who is `app`? A plain class whose methods draw (runs today in plain form, also without fields: `needlocal.vl`, `emptyclass.vl`). The user's example, final syntax:
```
def view as
    mark: str = '* '
    @needs(screen: tui::screen)
    fn render() -> ()
        self->header()
        self->body()
        self->footer()
    @needs(state: board, screen: tui::screen)
    fn header() -> () = screen->put('{state.path} on port {state.port}')
    @needs(state: board, screen: tui::screen)
    fn body() -> ()
        numbered(state.lines, screen.rows - 2) |> each(l => screen->put('{self.mark}{l}'))
        later state->measured(len(state.lines))           # equal value = no change, so it settles
    @needs(state: board, screen: tui::screen)
    fn footer() -> ()
        screen->put('{state.rows} lines  {state.status}')
        if state.status != '': later state->shown()

with board(path='shared.txt') as state, tui::screen()? as screen:
    let app = view(mark='> ')
    on screen->draw(): app->render()                       # every change cycle; both `later`s as one bundle, then one more pass
```
Unstated in all passes: are `let`s of the first lines visible in arms? Default yes (captured once). `let app = app()` shadows the constructor (E0422 on the next `app(name=…)`, run): name class and value differently.
L6 "every change cycle" and P3's "if anything changed since the last pass" agree. A second window of an *inner* block draws by its own draw arm, outer first.

**C6/F (f) by value against `live`.** P1: two kinds of needs + written chain + lint for waits (P3) + pair of versions (P2) + D5 exception only for `live`. Where do by-value and current reads differ at all? A by-value function cannot call a sender (P1 rule 4), so only through (1) callbacks, (2) waits, (3) escaping lambdas; in all three the *old* value is the surprise (P3 §4 case 3, §5 "lint").

| Rule set | Reads own writes in handlers | One frame = one version | Sending visible |
|---|---|---|---|
| S1 P1: by value / `live` chain | yes (filled at each call) | yes | in every header of the chain |
| S2 present value; `live` only on the sender | yes | yes (draw arms cannot send) | at the sender |
| **S3 present value; sending inferred** | yes | yes | `->` in the body; hover; `valo check --effects` |

P3's simulator already *is* S3 (objects read their current value); all P3 scenarios ran that way. S22 is DECIDED: "Effects (inferred, no marker)", "Not a restriction": a written `live` is an effect marker and contradicts it more than S3 does. `live T` parameters also go: `note('x', log=audit)` with `@needs(log: fs::file)`; two of a kind: `@needs(src: conn, dst: conn)`, `copy(src=a, dst=b)`.
A fill takes an open name or path, never a plain value. To give a plain value, open it: `with lk as skin: paint(s)` (no `on`: runs once; pure, so allowed inside `@cached` when the header has no sources). P1's `paint(s, skin=lk)` and its tests change to that; the contradiction "nothing / everything marked" disappears.
Lost: the header does not say "sends"; inside a function a value may move between two lines if something called in between sends. The same is true of files today. Callbacks of unknown origin that send in a draw arm are run-time errors in S1 too.
S22 needs an amendment in any case: class `on`, `@cached`, draw arms, `while` *do* restrict by inferred effects ("no marker" stays, "not a restriction" does not).

**(g) `later`.** P3 itself: "O4 is the minimal first step". The user's question assumes that rendering changes state, so forbidding answers half of it. Keep, one sentence, last step of the implementation. Without it: measured layout and "load row 300" need a computed value + state arm; possible, longer.

**(h)** = D4. Also: in a tail-called function the child keeps the function's needs (open objects of the parent): fine, parents close after children. If the needed object belongs to a *sibling* or an inner block that ends earlier: impossible by lexical nesting.

**(i) arm forms.** P2 five kinds, P3 "three forms, four behaviours". Honest count of uses of `on`: class line, state arm, `from` arm, event arm, error arm = 5, + draw as a std mark + P5's `on self.part->e`. The last one cut. `from` really is a different behaviour (entry, memory); keep one form in the grammar, teach two: "**keep** in step" / "**when** it changes".

**(j) history.** Open in all passes: (1) undo after a send in the same run: default, undo first removes what this cycle changed. (2) Redo: note "a new change clears `future`"; but the state arm that follows an undo often sends (`state->say('')`): redo would be dead at once. Default: **changes made in a cycle that undid belong to that step and do not clear redo.** (3) A waiting arm (dialog) spans cycles = several undo steps for one user action: accept, document. (4) File reload into an object with `@history` is an undo step (P4's GitLab bug): keep undoable and outside-driven fields in different objects (done in §5). (5) A child's history dies with it.

**(k)** = D6. Also: `on ! e` inside a child catches the child's arms only; an err that *is the value* of a child (`serve` returns `err`) counts as unhandled there and goes to the opener's `on ! e` (P4/P5 silent).
"Faults … end the program; no `try`" (brief) against note Q8 "contained": decision 9.

**(l) decorators.** `decorated := (decorator NEWLINE)+ ('pub')? ('fn'|'def')`; order free, each once. `@needs` on top-level, `pub`, methods; not on local fns (they see the enclosing names; E0803), lambdas, overload families, `on` lines, hooks. `@needs` names may not equal parameters or `@acc` names (E0207). `@cached` + `@needs`: E. `@cached` not on local fns. `@history` only on `def` (today: "unknown decorator", E0803, run). A tail own call keeps its needs, so `@tail` is unaffected; a keyword fill for the own name in a tail call is allowed.

**(m) `while`.** Note "checked after every event", P3 "phase 5, when settled", P4 "once at entry". Rule: pure; evaluated when a cycle is settled, also cycle 0; not during a wait inside the block's own arm (the arm must end first; D3 covers lost outer objects). A fault in it ends the block, outwards.

**(n) names.** `with setup() as setup` shadows the constructor; `state` is a golden's local (P1's error "state is a parameter here" hits only calls of needing functions: fine). Built-ins on *every* live object (`close pause resume is_open before` + `undo redo versions changes`, "a class cannot redefine them", note §3.2) collide with natural user events (`on close()` of a popup). Resolution: `close`, `is_open`, `pause`, `resume` only on std sources; `undo redo versions` only with `@history`; `before`, `changes` gone.

**(o)** = D7. **(p)** S26 (E0506, run): imported file: `with` only inside fns; `let x = with …` in an imported file: error. Top-level `with` in the main file: allowed; its names are *not* visible in top-level fns (block scope), so `@needs` is needed there too. Good: no global context.

**(q) `?`.** S10: returns from the enclosing **fn**. In an arm it must not (the fn is waiting): it fails the run → `on ! e`. Three readings in one function: first lines and header → leave block and fn; arm → error arm; lambda → the lambda. Rule: "`?` leaves the nearest lambda, arm or fn". Block with arms that can fail and no `on ! e`: the fn must return `! err` (compile error). Today `?` in an `-> int` fn is only a run-time R0204 (run): the compile check is needed first.

**(r) D5.** Not a copy exception if stated so: an open name is the name of an *object*; a lambda captures the object by value, reading it is a read. P1's shrunken exception (copy for reads) goes with S3; result is simpler but every lambda that mentions an open name may not escape (compile error where visible, else R "closed").

**(s) printing.** `print` is io: forbidden in draw arms, `@cached`, class `on` (P2/P3 open); while a screen is open it destroys the picture. Default: `debug(x)` is exempt from all effect rules, goes to stderr, held back until the screen closes (or `valo run --debug-to f`); `print` while a screen is open: the same hold-back. `valo run --trace=cycles`: event, arms, fields changed, cache hits.

**Input (from P3).** "Broadcast … nothing is consumed", and a waiting block is an exception ("the dialog has the keyboard"). So a help popup written as the *last* line of an arm shares every key with the editor behind it, the same popup followed by one more line does not. Simulated, keys `a ? x y q b`: text `axyqb` under P3, `ab` with the rule below.
Resolution: **input (`key`, `mouse`, `enter`: marked in std) goes to the innermost, newest block with a matching arm, which takes it; every other event goes to all, outer first.** P3's exception for waiting blocks and the popup guards in outer blocks disappear.

Minor: P4 moves the `from` baseline to "after entry" (P2/P3: opening): agreed, keep P4. P3's "draw" needs three std marks, input one more. P2 LRU sizes and `@cached(100000)`: implementation, not language. Note §3.4 (system objects in fields) is not needed by any example: cut. `http`/`watch(read=true)` sources that carry data: std, later.

## 3. Open questions nobody listed

| Question | When | Default |
|---|---|---|
| Is "last" tail position through calls (D4) | **before** | yes |
| Who gets input (above) | **before** | innermost takes it |
| When does a source-less block end (D3) | **before** | outer objects its arms name, or `while` |
| Do natives wait (D5) | **before** | no, only `with` |
| Dropped err / dropped next value | **before** | compile error |
| Multi-line header (4–7 objects are normal) | **before** | `with (A as a, NEWLINE B as b):` as Python; a `(` after `with` whose items contain `as` is a header, not a tuple |
| `let` of first lines in arms; in last lines | **before** | visible, both |
| Closing while an arm of that block waits | **before** | inner block closes, code after the wait does not run (as Ctrl-C) |
| Ctrl-C | **before** | in a raw terminal it is a key *event*; P3's "Ctrl-C works between instructions" is false there. Second Ctrl-C while the program takes no events for 1 s = interrupt. No screen: ends all blocks, exit 130, terminal restored |
| Exit code | before | 0; unhandled err or fault 1; interrupt 130; `os::exit(n)` closes all blocks first |
| Resize | wait | `screen.rows/cols` are fields, so a change, so a frame; newest kept. Programs must not write `app(80)` |
| Time | wait | no clock in pure places; `time::every(1) as clock`, `clock.now` is a field: same within one cycle |
| Randomness | wait | native in arms only, value as event argument |
| Keyed children (P4 §9) | wait, **but reserve the word** `each` after `on` | event per element; note it is not undone |
| Ordering of one event over siblings | before | oldest first (broadcast), newest first (input) |
| Same file/port/terminal twice | wait | OS decides; second `tui::screen()` = err "terminal is in use" |
| File written by two programs, half-written reads | wait | document; `fs::write` atomic (rename) |
| Runaway: arm never ends | wait | nothing preempts; trace after 1 s |
| Deadlock: arm waits for block that cannot end | wait | warning if no `while`, no source |
| Memory | wait | per object: now + start of cycle + history(n); per `from` arm: old. Lists are copied whole (257 KB per version of 10 000 ints, note §6): persistent lists before `@history` is advertised |
| Equal fields inside a changed object | wait | keep the old field value (pointer), so caches and diffs stay cheap |
| Replay | wait | record external events in order taken + host answers; internal order is determined; caches unobservable |
| Recursion: a fn that opens a block and calls itself | wait | names shadow; limit as for calls |
| One frame per event or per burst | wait | per event (L6), terminal *write* may be skipped |
| `!` type of `err` in events over time | wait | – |
| Word: "context object" | before docs | *class with `on` lines* / *open object* / *need*; avoid "stateful", "live" |

## 4. Reference (the whole rule set)

```
 1  CLASS    def board as … on say(t: str) = board(**self, status=t)
 2  An `on` line is pure: self + arguments → the next value (or `class ! err`). On a plain value it just returns it.
 3  A class without `on` is an ordinary record. `fn` lines are ordinary functions. A dropped next value is an error.
 4  OPEN     with board::open(p)? as state, tui::screen()? as screen while COND:
 5  Left to right: evaluate, open, bind; later items may use earlier names; `?` covers both steps. Opening changes no field of your
 6  classes. Sources (file, port, keys, time) are plain values until opened. On every exit: children, then objects in reverse order.
 7  No `on` in the block: it runs once. With `on`: it waits, until COND is false (checked when settled), or all sources of its header are
 8  closed; without sources: until the outer objects named in its arms are closed. Last lines run at a normal end; value = last line.
 9  `x->e(a)` on an open object is a transition: the object keeps the next value. This is the only write. As a value, `x` is the present value.
10  A field whose class has `on` lines is part of the object: `state.clip->copy(t)` replaces that field, one transition of `state`.
11  ARMS     on a.x, b.y:            keep in step: runs at entry and when a listed value changed
12           on a.x from old:        when it changes: not at entry; old = what this arm last handled successfully
13           on x->e(pattern) if g:  each event; first matching arm of a block
14           on x ! e:   on ! e:     a failed run, a source error
15           on screen->draw():      an event sent by std when a cycle is settled and something changed; may only draw
16  An arm may name any open object in scope. Input (keys, mouse) goes to the innermost block that has an arm for it and stops there;
17  every other event goes to all blocks, outer before inner.
18  POSITION A `with` in tail position of an arm (also through tail calls) runs beside its parent; a state arm replaces its earlier child.
19  Anywhere else the code waits there. Only `with` waits; natives block. A parent closes its children first.
20  RUN      One arm body, up to its end or a wait. Inside, `->` has happened when the line is done. It succeeds whole or not at all: on
21  `?`, a line whose value is an err, or a fault, all its transitions are undone and `on ! e` runs (then the opener's, outwards). Io stays done.
22  Reactions to sends run after the run, in order; events before state arms; outer before inner; top before bottom.
23  A state arm is due when its values differ from those of its last attempt. It may send to what it lists.
24  CYCLE    One event from outside and everything it causes, until nothing is due; then one frame. The outside never interrupts.
25  A cycle makes at most one new version per object: one undo step. An equal value is no change. 100 causes in a row: error, undone.
26  FRAME    Nothing moves; all drawing functions see one version. `->` that changes state is an error there.
27  `later x->e(a)`: the event is taken after this run or frame, in order; the frame is then drawn again and the first one never shown.
28  NEEDS    @needs(state: board, look.mark: str)     above a fn or method
29           fn header(w: int) -> () …
30  Parameters are values, needs are open objects. A need is a name, or a path of it, with a type. Not in signature, fn type or cache key.
31  Filled at the call, by name, checked at compile time: nearest block, or the caller's own need. Or `header(80, state=left)`, an open name or
32  path. With a path, only that path may be used. Write what the function itself uses; `pub fn` also what it passes on.
33  A function value is filled where it is written. Lambdas see open names of their place and may not leave the block.
34  Not for `on` lines, hooks, operators, `@cached`. A plain value is given by opening it: `with dark as look: …`.
35  CACHED   @cached above a pure top-level fn or method without needs: equal arguments (and self) → the stored result. Equal = no
36  expression can tell them apart. No program can notice it except by time. Drawing and io are effects, so never cached;
37  io runs because its arm's `on` line fired, and puts its result into an object.
38  CHANGED  changed(state.port): differs from the start of this cycle (opened in this cycle: true). Same answer for everybody in an arm or in
39  a function with that need. To act reliably on a change use `from old`; to save work use @cached, never `changed`.
40  HISTORY  @history(n) above a def: x->undo(), x->redo(), x->versions(). Undo is a transition; arms follow; what it causes belongs to its step.
41  EFFECTS  Inferred, never written: sends, draws, waits, io, needs (hover, `valo check --effects`). Pure by force: `on` lines, @cached, COND.
```
41 lines. **Cut**: `live` (types, parameters, chains), by-value needs, plain-value fills, `@ref`, `@memo`, hooks `on open/close/done`, `before()`, `changes()`, marks per arm and pairs in needs, "reads only what it lists" as error, capture exception for waiting blocks, popup guards, waiting natives, `has(…)`, nominal interfaces, owner reactions `on self.part->e`, system objects in fields, short form `with … as f on f:`, `@cached(n)`, io caching, `pause/resume/close` on user objects, `assert` lines (separate topic).

| Concept | Needed? | Breaks without it |
|---|---|---|
| `live` | **no** | header no longer says "sends"; nothing else |
| `later` | small, keep as the last step | the user's `body()`/`footer()` example is a compile error |
| `from old` | yes | send-since-last needs a cursor object; autosave writes at start |
| `changed()` | for L5 only | nested functions take `old` as a parameter; runs fine. Cheapest candidate to postpone |
| `@needs` | L4 | explicit passing (P1 A: 15 transport mentions against 5) |
| path in a need | the user's partial interface | whole classes or `has` |
| `@cached` | L6 | recalculation each frame; correct |
| path send `state.clip->copy` | for parts | 2 lines of forwarding per event; safe to add later, because it is an error (rule 3) until then |
| draw arm | L6 | `on a, b, c:` lists everything; popups painted over (P2 §3) |
| error arm | errors must not end the program | `match` on every io, faults fatal |
| `while` | L1 | dialogs need a source to close |

## 5. Two programs

(i) Plain parts run (`app.vl`: transitions, `numbered`, `port_in`, `news`), `diff` is P2's tested `since2.vl`. The blocks are simulated, not run.
```
# parts.vl
import fs
pub def board as                                     # what is true outside: the file, the last message
    lines: list[str] = []
    status: str = ''
    on load(text: str) = board(**self, lines=text->lines())
    on say(text: str) = board(**self, status=text)

@history(20)
pub def config as                                    # what ctrl-z takes back
    port: int = 9000
    on use_port(p: int) =
        if p > 0 and p < 65536 then ok(config(**self, port=p)) else err('port must be 1..65535, got {p}')

pub def clipboard as
    text: str = ''
    on copy(t: str) = if t == '' then self else clipboard(text=t)

pub def prompt as
    text: str = ''
    on put(t: str) = prompt(text=self.text + t)
    on clear() = prompt()

pub fn open(path: str) -> board ! err = ok(board()->load(fs::read(path)?))

pub fn port_in(text: str) -> int | none
    match int::parse(text):
        p: int ~> p
        _ ~> none

fn last_rows(lines: list[str], n: int) -> list[str] =
    if len(lines) <= n then lines else [lines[i] for i in range(len(lines) - n, len(lines))]

@cached
pub fn numbered(lines: list[str], height: int) -> list[str] =
    last_rows(['{i + 1} {lines[i]}' for i in range(len(lines))], height)

pub fn news(port: bool, lines: bool, clip: bool) -> str
    let xs = (if port then ['port'] else []) + (if lines then ['lines'] else []) + (if clip then ['clipboard'] else [])
    if len(xs) == 0 then 'nothing' else xs->join(', ')

# app.vl
import fs
import net
import tui
import ./parts

pub fn run(path: str, term: tui::screen) -> parts::config ! err
    with (fs::watch(path)? as file,
          parts::open(path)? as state, parts::config() as conf, parts::clipboard() as clip, parts::prompt() as line,
          fs::open(path, 'a')? as out, term? as screen) while screen->is_open():

        on file->change(_, _): state->load(fs::read(path)?)          # file → state

        on conf.port:                                                # new port: old listener closed, new one opened
            state->say('')
            with net::listen(conf.port)? as server:
                on server->connect(c): serve(c)                      # tail position: beside

        on screen->key('ctrl-c'): clip->copy(line.text)
        on screen->key('ctrl-v'): line->put(clip.text)
        on screen->key('ctrl-z'): conf->undo()
        on screen->key('ctrl-q'): screen->close()
        on screen->key('enter'): enter()
        on screen->key(k) if len(k) == 1: line->put(k)

        on screen->draw(): app()
        on ! e: state->say(str(e))

        ok(conf)                                                     # last line: the final value

@needs(line: parts::prompt, conf: parts::config, out: fs::file)
fn enter() -> () ! err
    let text = line.text
    line->clear()
    match parts::port_in(text):
        p: int ~> conf->use_port(p)?                                 # refused: the whole run is undone, the text stays
        none ~> out->write('{text}\n')?                              # state → file; comes back as a change
    ok(())

@needs(state.lines: list[str], out: fs::file)
fn serve(c: net::conn) -> ()
    with c as conn:
        on conn->line(text): out->write('{text}\n')                  # peer → file
        on state.lines from old: diff(old, state.lines).added |> each(l => conn->send(l))     # state → peer

@needs(screen: tui::screen)
fn app() -> ()
    header()
    body(screen.rows - 2)
    footer()

@needs(state.status: str, conf.port: int, screen: tui::screen)
fn header() -> () = screen->put('port {conf.port}  {state.status}')

@needs(state.lines: list[str], screen: tui::screen)
fn body(height: int) -> () = parts::numbered(state.lines, height) |> each(l => screen->put(l))

@needs(state.lines: list[str], conf.port: int, clip.text: str, line.text: str, screen: tui::screen)
fn footer() -> ()
    let seen = parts::news(changed(conf.port), changed(state.lines), changed(clip.text))
    screen->put('> {line.text}   changed: {seen}')

# main.vl                                            # app_test.vl
import ./app                                         import ./app
import tui                                           import tui
app::run('shared.txt', tui::screen())?               test 'a number changes the port':
                                                         assert app::run('t.txt', tui::script(['8', '0', 'enter', 'ctrl-q']))?.port == 80
```
(`diff` from P2 in `parts.vl`; in app.vl it would read `parts::diff`. `conf` in `ok(conf)` is the present value.)

(ii) Beginner, 14 lines (plain part run, `begin.vl`, `interp.vl`):
```
import tui

def counter as
    n: int = 0
    on add(k: int) = counter(n=self.n + k)

with counter() as count, tui::screen()? as screen:
    on screen->key('+'): count->add(1)
    on screen->key('-'): count->add(-1)
    on screen->key('q'): screen->close()
    on screen->draw(): draw()

@needs(count: counter, screen: tui::screen)
fn draw() -> () = screen->put('{count.n}  (+ - q){if changed(count.n) then ' *' else ''}')
```

**Trace of (i)** (`trace.txt`; 16 frames, `numbered` ran 3 times; serve/peers and the terminal itself not simulated)

| Cycle | Event | Transitions, arms | Frame (head · footer) | Undo steps |
|---|---|---|---|---|
| 0 | start | file, state, conf, clip, line, out, screen opened; `on conf.port` at entry: listener 9000; baseline of `from` arms; cached fn run 1 | `port 9000` · `changed: port, lines, clipboard` (all new) | 0 |
| 1–2 | keys h, i | `line->put`; no other arm due | `> hi  changed: nothing`; cached fn not run | 0 |
| 3 | ctrl-c | `clip->copy('hi')` | `changed: clipboard` | 0 |
| 4 | key `!`; during its frame the file changes | event queued; frame finishes on the old version | lines one, two · `> hi!  nothing` | 0 |
| 5 | file change | `state->load`; every `from` arm of peers gets `old`; cached fn run 2 | + three · `changed: lines` | 0 |
| 6–7 | enter (text) | `line->clear`, `out->write`; 7: the write comes back as change; run 3 | + hi! · `changed: lines` | 0 |
| 9 | 8080, enter | `conf->use_port(8080)`; state arm: child 9000 (and its peers) closed, 8080 opened | `port 8080` · `changed: port` | 1 |
| 11 | 9001, enter: in use | `conf.port` = 9001; state arm: child 8080 closed, open fails, its `say('')` undone; `on ! e`: status | `port 9001  port 9001 in use` · `changed: port` | 2 |
| 12 | ctrl-z | `conf` back to 8080; arm due again (last *attempt* was 9001): 8080 opened, status cleared. Under P3's rule: nothing listens | `port 8080` · `changed: port` | 1 |
| 14 | 0, enter | `use_port` returns err, `?`: run undone, `line` is still `0` | `port must be 1..65535, got 0` · `nothing` | 1 |
| 15 | ctrl-q | `screen->close`, `while` false: listener + peers, `ok(conf)`, then screen, out, line, clip, conf, state, file | terminal restored, value `ok(config(port=8080))` | – |
| – | terminal Ctrl-C while the VM computes | not an event the program takes: interrupt after 1 s, same closing without last lines, exit 130 | | |

What the trace shows as weak: after a failed port the screen says `port 9001` although nothing listens (truth = wish; the status line tells). In cycle 4 with several keys waiting each gets a frame.

## 6. Decisions for the user, most important first

* = I disagree with an earlier pass.

| # | Decision | Options | Pick, reason |
|---|---|---|---|
| 1* | Needs: `live`? | a P1 by value + `live` chain · b `live` only at the sender · c none, sending inferred | **c**: one way to read, "parameters are values, needs are open objects", and S22 says effects are not written |
| 2* | Partial interface | a whole classes (P5) · b **path needs** `state.port: int` · c `has(…)` | **b**: your wish literally, no new kind of type |
| 3* | Marks | a per arm (P2, reliable, caller-dependent) · b **per cycle** (one fact, 4–13 % missed in failing/waiting arms, `from old` for those) · c none in v1, pass `old` | **b**: your words "the object marks"; take a if "reliably" weighs more |
| 4 | State change while rendering | a forbid (first step) · b **bundle with `later`** · c plain `->` silently waits | **b**, implemented last: your example runs, and the word shows the delay |
| 5* | "Last" in L3 | a lexically in the arm · b **tail position, through calls** · c keyword | **b**: extracting `serve(c)` must not stop the server |
| 6* | Input | a broadcast (P3) + exception · b **innermost takes keys** · c explicit focus object | **b**: the same popup behaves the same in both positions |
| 7 | Cached io | a **arms only** · b `@cached(io)` as a promise · c version or time keys | **a now, b later**: io caches are observable, so they must be a visible promise |
| 8* | End of a source-less block | a ends at once (note) · b **outer objects its arms name / `while`** · c always needs `while` | **b**: otherwise popups and editors cannot be written |
| 9 | Faults in arms | a end the program (facts of today) · b **contained, run undone, `on ! e`** · c contained only if `on ! e` says `fault` | **b**, but `on ! e` must show the trace: an app must survive one bad line |
| 10* | Dropped err and dropped next value | a silent (today in fns) · b **compile error; in arms an err line fails the run** · c warning | **b**: both are silent data loss (run) |
| 11* | Waiting natives | a arms wait at `read_line`, `http::get` (note, P3) · b **only `with` waits** | **b**: `map(hosts, run)` works, commit points are visible |
| 12 | Drawing | a **draw arm** · b one value arm listing everything · c functions return lines | **a**: the only one that is "every change cycle, in order" |
| 13* | Due after failure | a last success (P3) · b **last attempt; `old` = last success** | **b**: undo after a failed port (simulated) |
| 14 | Plain state arm reads unlisted values | a error (note, P1) · b **warning** · c free | **b***: the error has a hole (D9) and lost its reason |
| 15 | Undo and redo | a any change clears redo · b **changes of the undo cycle do not** | **b**: else redo never works when an arm reacts |
| 16 | Path sends `state.clip->copy` | a v1 · b **after v1, same syntax reserved by rule 3** · c never | **b***: safe to add; path *reads* in needs are v1. (If you want the clipboard inside `state` from the start: a) |
| 17 | Header `?` covers opening | a **yes** · b opening errors always go outwards without a sign | **a**: failure stays visible |
| 18 | Tests | a **sources as parameters, `tui::script/fake`** · b event-script syntax | **a**: needs nothing new; but `test` blocks (S25) must exist first |
| 19 | Multi-line header | a **`with ( … ):`** · b nested `with` · c break after comma | **a**: Python |
| 20 | Name of the decorator | **`@needs`** · `@context` · `@with` | `@needs`: reads as a sentence; `context()` is taken |

## 7. Smallest order of work
1 dropped err / unused next value, `?` result check, union members (P5 §4): useful today, independent. 2 `with` without `on`. 3 *same*, pointer-first. 4 effect fixpoint (S22): needs, sends, waits, draws, io in one pass. 5 tasks, arms, sources, runs. 6 `on` in `def`, `@needs`, `from old`, `@cached`. 7 draw arm, children, input rule, `changed`. 8 `@history`, path sends, `later`.
Step 4 is the only big compiler piece and carries rules 2, 15, 26, 28–37: prototype it first; nothing in P1–P6 has.

## 8. Unsure
1. S3: programmers may miss the word that says "sends". Hover is not enough in a diff; a lint `--needs=all` could print it. If that matters most, option 1b.
2. Path needs: long lists (`footer` has five). A whole class is always allowed instead.
3. "Innermost takes input": a catch-all arm in a popup swallows ctrl-q of the app. Needs a convention.
4. Tail position through calls is invisible at `serve(c)`; hover and a warning on an unused value are the only help.
5. `with ( … )` against a parenthesised tuple: grammar not tried.
6. Simulations: one thread of small models, all by the same authors as the rules; peers, `while`, close order, path needs and the fixpoint are reasoned, not run. `marks.py` uses invented rates.
7. `changed` per cycle inside long waits (cycle of the *continuation*) reasoned only.

---

# Appendix: summary the subagent returned

Report: reports/06-review.md (463 lines). Scratch files are in runs/p6/ ; the repo is untouched.
- **Run on the binary:** plain parts only (`fn` instead of `on`).
- **Simulated on P3's cycle.py:** program (i), the undo bug, input routing. A separate small model, marks.py, covers marks.
- **Reasoned only:** peers, `while`, close order, path needs, effect fixpoint, `with ( … )` grammar. P1–P5 web sources were not re-checked.

#### Verdict
The passes fit together and L1–L7 hold. I found nine defects, and one large simplification: drop `live` completely.

**Defects**
- **D1 (simulated): undo after a failed port leaves nothing listening.** P3 compares a state arm with its last *success*. 9000 ok → 9001 in use (child already closed) → undo to 9000 = not due. Fix: due = differs from the last *attempt*; `old` = last *success*.
- **D2 (run): `each` drops errs**, so P2's "send since last" loses lines if `send` can fail. Fix: `conn->send` queues and returns `()`, failure arrives as `conn ! e`; std needs `try_each`.
- **D3: popups without a source end at once** (note §4.1). P4 L4 and P5 `choose()` rely on the opposite. Fix: such a block ends by `while`, or when the outer objects its arms name are closed. This also removes a deadlock (terminal lost during a dialog).
- **D4: extracting the block into `serve(c)` silently stops the server** if L3 is read literally; `serve(c)?` waits too. Fix: "last" = tail position, also through tail calls.
- **D5: waiting natives make `hosts |> map(run)` a fault inside arms.** Fix: only `with` waits; natives block.
- **D6: a dropped err from a send vanishes** (P4; dropped errs inside a fn are silent today, run). Fix: an arm line whose value is an err fails the run, as at top level; compile error for a dropped err or dropped next value.
- **D7: "put outside a draw arm = error" makes drawing untestable.** Fix: legal in blocks without `on`; sources are plain values passed as parameters (`tui::script([...])`). The main `with` must sit in a `pub fn` (E0506, run). S25 is not implemented.
- **D8: P5's example puts the search box into an `@history` object**, against P5's own advice.
- **D9: "reads only listed" is bypassed**, because a send returns the whole object. Make it a warning; P1 rule 8 goes.

**Letters of the task**
- (a) "Objects" = `fn` methods with needs; `on` lines, hooks and records never. `self->pick(3)` in a method is a silent no-op today → compile error.
- (b) The literal L5 is one mark per object. "One per arm" (P2) is reliable but depends on the caller, and "the version before the event" does not exist as a version in P3. Reports lost, per cycle / per arm: draw 0/0, draw with 5 % failures 4.2/0, waiting blocks 12.9/0, 10 % failing 8.1/0 %. Pick: `changed` per cycle, `from old` per arm, warning when `changed` is in a state arm.
- (c) P2's "clock resolution" argument also hits its own `on file.modified:`; use the event `on file->change(_, _):`. The valid argument is that an io cache is observable when an entry is dropped. Honest later option: `@cached(io)` = the user's promise, never evicted.
- (d) P5 refuses the user's partial interface. v1 without interfaces: a need is a path, `@needs(state.port: int, state.clip: clipboard)`.
- (e) `app` = a plain class with methods, `let app = view()`, `on screen->draw(): app->render()`; full user example with `later` in the report.
- (f) By value and current reads differ only through callbacks, waits and escaping lambdas, and there the old value is the surprise. S22 "inferred, no marker" argues against `live`, but S22's "Not a restriction" needs amending anyway.
- Input: P3 broadcast gives text `axyqb` for a help popup in last position, innermost-takes gives `ab` (simulated).
- (g) `later`: keep, implemented last.
- (h) = D4, (k) = D6, (o) = D7. (i) (j) (l) (m) (n) (p)–(s) are in the report.

**Open questions that must be decided before code:** position through calls, input routing, end of source-less blocks, waiting natives, dropped values, multi-line header, `let`s of first lines visible in arms, closing while an arm waits, Ctrl-C (a key event in raw mode, so P3's "works between instructions" is false there), exit codes, sibling order. Can wait, with defaults: resize, time, randomness, keyed children (reserve `on each`), memory, replay, file races, runaway arms.

#### One-page rule set (condensed; 41-line version in report §4)
```
CLASS   `on say(t: str) = board(**self, …)`: pure, next value or `class ! err`. Dropped next value = error.
OPEN    with board::open(p)? as state, tui::screen()? as screen while COND:   left to right; `?` covers evaluate + open;
        opening changes no field; sources are plain values until opened; closed on every exit: children first, then reverse order.
        No `on`: runs once. With `on`: waits until COND is false / header sources closed / (no source) outer objects its arms name closed.
WRITE   x->e(a) on an open object = transition, the only write; x as a value = present value.
        state.clip->copy(t) = one transition of state.
ARMS    on a.x, b.y:        keep in step (entry + changes)
        on a.x from old:    when it changes; old = last success
        on x->e(pat) if g:  event        on x ! e / on ! e:  error
        on screen->draw():  std event: settled and something changed; may only draw
        Any open object may be named. Input goes to the innermost block with an arm; all other events to all, outer first.
PLACE   `with` in tail position of an arm (through tail calls) runs beside, a state arm replaces its child; elsewhere the code waits.
        Only `with` waits. Parent closes children first.
RUN     One arm body up to its end or a wait; `->` has happened when the line is done; whole or not at all
        (`?`, err line, fault → undone, `on ! e`, then outwards). Reactions after the run; events before state arms; outer before inner.
        Due = differs from last attempt. May send to what it lists.
CYCLE   One outside event and all it causes, then one frame. Never interrupted. One version per object = one undo step.
        100 causes in a row = error, undone.
FRAME   Nothing moves; `->` that changes state is an error. `later x->e(a)`: after the frame, in order, then drawn again;
        the first drawing is never shown.
NEEDS   @needs(state: board, look.mark: str) above fn/method. PARAMETERS ARE VALUES, NEEDS ARE OPEN OBJECTS.
        Outside signature, fn type and cache key. Filled by name at compile time, or header(80, state=left) (open name/path only).
        Write own uses; pub fn also passes on. Function values filled where written. Lambdas with open names may not leave the block.
        Not for on lines, hooks, operators, @cached. Plain value: open it.
CACHED  @cached: pure, top-level fn/method, no needs; equal = indistinguishable. Drawing and io never; io's arguments are its arm's `on` line.
CHANGED changed(state.port): differs from the start of this cycle. Show with it; act with `from old`; save work with @cached.
HISTORY @history(n): undo/redo/versions; undo is a transition, what it causes belongs to its step.
EFFECTS inferred, never written (sends, draws, waits, io, needs); pure by force: on lines, @cached, COND.
```
**Cut:** live, by-value needs, plain fills, @ref, @memo, hooks, before(), changes(), per-arm marks, "reads only listed" as an error, capture exception and popup guards, waiting natives, `has(…)`, nominal interfaces, owner reactions, system objects in fields, short form, `@cached(n)`, io caching.
**Cheapest to postpone:** `changed`, `later`, path sends.

**Programs:** (i) parts/app/main/test, 16 simulated frames, cached fn ran 3 times, trace table covers start, keys, copy, file change while drawing, port ok / in use / refused, undo, ctrl-c (copy key and terminal interrupt, the interrupt reasoned), quit. (ii) is a 14-line counter. Weak spot seen in the trace: after a failed port the header shows `port 9001` though nothing listens.

#### Decisions for the user, most important first (* = disagrees with an earlier pass)
1* `live`: P1 chain / only at sender / **none, inferred**: one way to read, fits S22
2* Partial interface: whole classes (P5) / **path needs** / `has`: the user's wish, no new type
3* Marks: per arm (P2, reliable) / **per cycle** (one fact) / none: "the object marks"; take per arm if "reliably" weighs more
4 State change while rendering: forbid / **bundle with `later`** / silent wait: the user's example runs, the delay is visible
5* "Last" in L3: lexical / **tail position through calls** / keyword: extraction must not stop a server
6* Input: broadcast (P3) / **innermost takes it** / focus object: the same popup in both positions
7 Cached io: **arms only now** / `@cached(io)` later / version or time key: io caches are observable
8* Source-less block: ends at once (note) / **outer objects or `while`** / always `while`: else no popups
9 Faults in arms: end the program / **contained + rollback** / only if asked: an app survives one bad line, trace shown
10* Dropped err / next value: silent / **error; err line fails the run** / warning: silent data loss today
11* Waiting natives (note, P3): yes / **only `with` waits**: `map(hosts, run)` works, commit points visible
12 Drawing: **draw arm** / value arm listing all / returned lines: the only "every cycle, in order"
13* Due after failure: last success (P3) / **last attempt**: undo bug simulated
14* Unlisted reads in state arms: error / **warning** / free: the error has a hole
15* Redo: any change clears / **changes of the undo cycle do not** (P3/note silent or opposite): else redo dies at once
16* Path sends: v1 / **after v1, syntax reserved** / never: safe to add (v1 if the clipboard must live inside `state` from the start)
17 Header `?` covers opening: **yes** / no sign: failure stays visible
18 Tests: **sources as parameters, tui::script/fake** / script syntax: needs nothing new, but S25 must exist first
19 Multi-line header: **`with ( … ):`** / nested / comma break: Python
20 Name: **`@needs`** / `@context` / `@with`: reads as a sentence, `context()` is taken

**Least sure:**
- Sending invisible above a function, the cost of decision 1 (fallback: option b).
- Tail position through calls invisible at the call.
- Catch-all arms in popups swallowing app keys.
- The effect fixpoint carries about 10 rules, and nobody has prototyped it: do that first.
