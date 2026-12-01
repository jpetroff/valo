# P3 — Recalculation: when transitions apply, what a frame sees

Pass report, 2026-11-30. Nothing is implemented; `later`, draw arms, `on … from old`, `@needs` are PROVISIONAL.
Run: Python simulation `p3/cycle.py` + `p3/scenarios.py` (output `p3/result.txt`), queue model `p3/fair.py`, two checks on the built binary (`later` is a free word; `p3/pure.vl`). The rest is design.

## 1. Short answer

1. **Finish the frame, then apply the changes as a bundle.** Never abandon. During a frame nothing changes: header, body and footer see one version (§3).
2. **In a draw arm a plain `state->pick(3)` is an error; `later state->pick(3)` is allowed.** `later` = "take this event when the present run (or frame) is finished".
   All `later` events of one frame are applied together, in order, then the frame is drawn again. The first drawing is never shown.
3. **In all other arms `->` has happened when the line is done**; the arm reads its own changes. Everybody else sees all changes of an arm or none (§4).
4. **The outside never interrupts.** File, port, key: queued; taken one at a time, only when the program is settled. A state object that listens by itself follows the same rule (§5, §8).
5. **Three arm forms are enough**: state `on PATH [from OLD]:`, event `on x->e(…):`, error `on x ! e:`. `on screen->draw():` is an event arm with two extra rules (read only; when settled). Value and change arm merge (§7).
6. All arms may list or hear any open object in scope. The ban of §4.2 ("must not send to what it lists") goes; a limit of 100 causes in a row replaces it.

## 2. What other systems do

read = I read that part of the page or source; search = only a search summary.

| System | Change while drawing / computing | When visible | Limit |
|---|---|---|---|
| React, own component [1] (read) | allowed: "React will discard its output and immediately attempt to render it again"; "The rest of your component function will still execute (and the result will be thrown away)"; "hard to understand and is usually best avoided" | next run | 25 (`RE_RENDER_LIMIT`, source [2]); nested updates 50 |
| React, *another* component [1] (read) | "is an error" | – | – |
| React, handlers [3] (read) | "waits until *all* code in the event handlers has run before processing"; "does not batch across *multiple* intentional events like clicks"; `setNumber(number+1)` three times = +1, updater fn = +3 | next render | – |
| React external store [4] (read) | snapshot checked again before the DOM is written; if different "restart the update from scratch… to ensure that every component on screen is reflecting the same version" | – | – |
| Compose [5] (read) | "never write to state that has already been read… backwards write… recomposition on every frame, endlessly" | – | none |
| Compose recomposition [6] (read) | "optimistic and may be canceled"; a side effect "will be applied even if composition is canceled. This can lead to inconsistent app state" | – | – |
| Compose snapshots [7] (read: source comments) | changes "isolated… and are not visible to other snapshot"; applied "atomically"; conflict = failure | at `apply` | – |
| SwiftUI [8] (read: third-party article; no Apple page found) | "Modifying state during view update, this will cause undefined behavior". Deferring with `DispatchQueue.main.async` silences it, "instead, the CPU goes haywire" | – | none |
| Flutter [9] (read: source) | `setState() or markNeedsBuild() called during build` throws, except for one's own descendants "because the framework builds parent widgets before children" | – | – |
| Svelte 5 [10] (read) | `state_unsafe_mutation`: "Updating state inside `$derived`… or a template expression is forbidden… it introduces instability" | – | 1000 flushes (source) |
| Solid 2 RFC [11] (read) | writing inside effect, memo, component body "**throws** in dev. Writes belong in event handlers"; "reads continue to return the last committed value until the batch is flushed" | next microtask, `flush()` | – |
| TC39 Signals [12] (read) | `frozen` = a callback is running "which requires that the graph not be modified"; writing throws. Otherwise writes are "reflected immediately" | at once | – |
| Vue [13] (read: guide + scheduler source) | watchers batched; sync watchers "do not have batching and triggers every time" | after the tick | 100 per job |
| Elm [14] (read: runtime source) | `view` is pure, cannot. `update` runs at once per message; `draw` at most once per animation frame, newest model | – | – |
| Redux [15] (read) | "Reducers may not dispatch actions." A listener may; then "should not expect to see all state changes" | at once | none |
| egui [16] (read) | drawing code changes state freely. `request_discard`: "discard the visual output of this pass, and to immediately do another one… so the wrong placement is never visible" | at once | `max_passes` = 2 |
| VHDL / SystemC delta cycle [17] (read: Cambridge slide; Verilog details: search) | "Models write such events to the next field of the signal"; pending ones are committed together, then everything sensitive runs again. "To avoid shoot-through, these need to be delayed until all current evaluation is complete". Verilog has both: blocking `=` and non-blocking `<=` | end of the delta | simulator setting (not read) |
| Céu [18] (read) | external events during a reaction are "enqueued to run in the next reaction"; order = program text. Internal `emit` runs its listeners *at once*, on a stack | at once | bounded by compiler |
| Esterel [19] (search) | everything in one instant; "Programs that are not constructive must be rejected at compile time" | same instant | compile error |
| SCXML [20] (read) | macrostep = internal events until the internal queue is empty; only then the next external one | – | none |
| Erlang gen_statem [21] (read) | `next_event`: "processed before any already queued events"; a distinct type `internal` | – | none |
| PostgreSQL [22] (read) | statement-level AFTER triggers see "all modifications"; functions declared STABLE "will not see changes made by the calling command" whereas VOLATILE do; cascades: "no direct limitation… the trigger programmer's responsibility" | – | none; SQLite 1000 [23] (read) |
| Bevy [24] (read) | `Commands`: "queued commands are automatically applied in sequence when the `ApplyDeferred` system runs" | later sync point | – |
| ResizeObserver [25] (read) | after each round only *deeper* elements may react; the rest is reported as "loop completed with undelivered notifications" and waits for the next frame | – | tree depth |
| HTML event loop [26] (read) | a task runs to completion, then all microtasks; a browser may prefer input "three-quarters of the time", but never reorders within one source | – | – |
| STM [27] (search) | a transaction "may be re-run automatically, so it must do nothing irrevocable" | commit | – |

Conclusions
- Nobody new lets a drawing function change shared state at once. Forbidden: Flutter, Svelte, Solid 2, SwiftUI, TC39, Elm. Deferred: React handlers, Bevy, hardware. Mutable: immediate-mode GUIs, at the price of wrong frames, which egui then hides by a second pass.
- Abandon-and-restart appears only where running again is harmless (React's pure render, STM without io). valo's drawing is an effect (L6).
- Everyone who defers also needs an order (hardware: last write wins; Bevy, gen_statem: in sequence) and a limit (React 25/50, Vue 100, Svelte 1000, SQLite 1000).
- Hardware needed *two* operators, "now" and "after this step", because both are useful; which one is meant must be visible. That is `->` and `later`.
- PostgreSQL's STABLE / VOLATILE is P1's by-value / `live`: the same two meanings, in use for decades.

## 3. (a) The example

```
on screen->draw(): app()
fn app() -> () = header(); body(); footer()          # body changes a (0 → 1) once, footer changes b (0 → 1) once; every part shows a and b
```
(one line per call in real code.) Simulated (`scenarios.py`, 1):

**A abandon at the first change**
| Step | Code | Sees | Drawn |
|---|---|---|---|
| 1 | header | a0 b0 | head 0 0 |
| 2 | body sends a | – | nothing; **rest of the frame is skipped** |
| 3 | header, body | a1 b0 | head 1 0, body 1 0 |
| 4 | footer sends b | – | skipped again |
| 5 | header, body, footer | a1 b1 | complete: run 3 of 3 |

**B apply at once, go on**
| Step | Code | Sees | Drawn |
|---|---|---|---|
| 1 | header | a0 b0 | head 0 0 |
| 2 | body | after its send a1 b0 | body 1 0 |
| 3 | footer | a1 b1 | foot 1 1: **three versions in one picture** |
| 4 | all again | a1 b1 | complete: run 2 |

**C bundle** (`->` in a draw arm silently waits)
| Step | Code | Sees | Drawn |
|---|---|---|---|
| 1 | header, body, footer | a0 b0, all three | 0 0 everywhere; queue: a, b |
| 2 | apply a, then b | transitions see each other (fold) | – |
| 3 | all again | a1 b1 | complete: run 2 |

**D forbid**: `body` does not compile in a draw arm. **D + `later`**: C, but the word is in the text, and the first pass is not shown: simulated "frame 1 (pass 2): head 1 1, body 1 1, foot 1 1", one new version of `state`.

| | A | B | C | D | **D + `later`** |
|---|---|---|---|---|---|
| One frame = one version | yes | **no** | yes | yes | yes |
| Effects already done when the change comes | repeated or lost; needs a pure frame | repeated | repeated | none | only the screen's buffer, thrown away |
| Runs for k changes in k places | k + 1 | 2 | 2 | 1 | 2 |
| Code after the send runs | no: hidden jump. valo has no exceptions | yes | yes | – | yes |
| What the send returns | never returns | next value | next value, but `state.a` still old: contradicts "returns and stores" | – | `()`: nothing to misread |
| Same helper called from a handler and from a frame | two meanings (jump / no jump) | one | **two meanings** | compile error in a frame | one meaning each |
| Unconditional send = endless loop | never reaches the footer | endless frames | endless | impossible | 100 passes, then an error |
| Unbuffered terminal | half a screen | mixed screen | old, then new | – | nothing shown before the end |
| Test of `app` | needs the runner | order dependent | one call = one picture + list of sends | pure picture | one call = one picture + list of sends |
| L6 "runs every cycle, order matters" | some actors do not run | runs | runs | runs | runs |

**Why not plain C?** Same text, two times: `state->pick(3)` in a handler would be visible on the next line, in a frame not. A helper `choose(3)` cannot know. `later` moves the difference from the place of the call into the word.
**Why not "bundle everywhere"** (also handlers; Solid 2, React)? It is one rule and would let P1 drop `live` at every level. But:
```
on screen->key('ctrl-l'):
    doc->clear()
    save()              # @needs(doc: editor): would write the OLD text: silent data loss
```
In a frame everybody wants the old version; in a handler the next line wants the new one. Effects follow changes in handlers. So: frame fixed, handler current.

**What drawing code really needs to change**, and where it goes:
| Wish | Where |
|---|---|
| clamp a scroll position | compute it: `let top = min(state.top, last)`; no state needed |
| button in drawing code | draw it; `on screen->mouse('click', row, col):` with a pure `hit(state, row, col)` from the same layout fn |
| body is as high as … (measured) | `later state->measured(rows)`: settles, because an equal value is no change |
| row 300 becomes visible, load it | `later state->want(300)`; a state arm `on state.wanted:` does the io |
| highlight until seen | marks (P2), no change |

Draw arm rules: (1) no `->` that changes state, no waiting, no io except its screen (compile error through the call graph, because sending needs `live` (P1); R-error where a function value is unknown); (2) runs when everything is settled; (3) all or nothing: if it fails, what it drew is taken back, the others stay (§6).
Because of (1) a frame may be repeated or left out without changing the meaning of the program. `later` requires `live`, as `->` does.
```
error: a draw arm cannot change `state` now
  12 │ on screen->draw(): app()
     Note: app (line 30) → body (line 41) → choose: `state->pick(i)` (line 52)
     Help: `later state->pick(i)` is taken after the frame; or send it from an event arm
```

## 4. (b) Several sends in one arm

Rule (one sentence for the docs): **inside a run, `->` has happened when the line is done; outside it, the run happened completely or not at all.**

| Question | Answer |
|---|---|
| Second send sees the first? | yes. `state->inc()` twice = +2 (tested; fold over transitions). No React trap: an event carries an intention, not a value computed from an old copy |
| Does the arm read its own changes? | yes: `state.n`, `live` needs, and every by-value need *called after* the send |
| Two objects? | both or none for all others. Simulated: inside the arm `from=70 to=0`, the other arm sees `70 30`; with a fault between them the error arm sees `70 30` again (unchanged) |
| Do event arms run inside the send? | no, after the run, in order of sending. Céu nests them; then a listener would see `from=70 to=0` |
| Are those transitions undone if the run fails? | yes; their queued reactions and its `later` events are dropped |
| io, `out->write`, `conn->send` | at once, not undone |

By value against `live`:
```
on screen->key('n'):
    let s = state                 # a copy:            page 1
    state->next()                 # the object is now: page 2
    print(s.page, state.page)     # 1 2
    status()                      # @needs(state: board): copied at this call: page 2
```
Where the naive reading goes wrong (three cases, all documented, none silent for long):
1. *Reactions come later.*
```
on screen->key('p'):
    state->use_port(9)
    log->write('done\n')?
on state->use_port(p): log->write('port {p}\n')?     # log: "done", then "port 9". If the `?` above fails: no "port 9", and the port is back
```
2. *An event arm sees the event in its arguments, not in the state.* 500 sends in one arm: the event arm ran 500 times and read `n = 500` every time (simulated). Use the arguments, or `from old`.
3. *A handler value made in a frame keeps the frame's copy*: `() => state->go(state.page + 1)`. Harmless while every cycle draws (L6): the copy is as old as what the user sees. Better: an event `state->next()`.

By-value functions cannot contain case 1–2 in themselves: they cannot send (P1), so no line in them changes what another line reads.

## 5. (c) The outside during execution

1. The Host puts events into one bounded queue per source. The program takes one only when settled. So during arms, frames and class `on` no field moves by itself, also not `file.size`.
2. Simulated (4): the file changes while `app()` draws: frame 1 shows `10 … 10`, then the event, frame 2 `99 … 99`.
3. **Waiting in place ends a run.** What follows is a new run, caused by the event that ended the wait.

```
on screen->key('q'):
    state->say('asking')                                    # run 1: committed at the wait
    let yes = with dialog('sure?') as d: …                  # waits here
    if yes: state->stop()                                   # run 2
```
| Event (simulated, 7) | Transition | Arms | Frame |
|---|---|---|---|
| key q | – | run 1 up to the wait; `say` is committed | app "asking" + dialog |
| file change 1 → 2 | at once: `file.size` = 2 | app's event arm is kept for later (its block waits) | app shows size 2 **behind** the dialog |
| key x | – | dialog only | none (nothing changed) |
| key y | – | dialog closes; run 2: `let` copy from before the wait 1, `file.size` 2; here it fails: only run 2 is undone, status still "asking"; then the kept file event | app, size 2 |
| key z | – | app | |

- Events of an object the inner block listens to are *not* kept for the waiting block: the dialog has the keyboard. Otherwise `q q y` would be replayed into the app afterwards.
- State arms of a waiting block wait; they cover the gap with one run. Draw arms of a waiting block run (read only).
- Across a wait: `let` copies and by-value needs stay old, `state.x` in an arm and `live` needs are new. Lint: a by-value need read after a wait in the same function.
- `http::get(url)` called as a plain blocking function inside an arm is the same wait.

| Topic | Rule |
|---|---|
| Order within a source | arrival, always |
| Between sources | take turns. Not plain arrival order, no priorities in the language |
| Coalescing | by the source, declared in its std header: `tick`, `change`, `resize`, mouse motion keep the newest; `key`, `line`, `data`, `connect` never merge |
| Backpressure | a full queue stops the Host reading (note §5.1) |
| Internal against external | internal first (SCXML, gen_statem); bounded by the limit of §6 |
| Long frame | nothing preempts; Host threads go on filling queues; Ctrl-C works between instructions. Ten waiting keys = ten cycles = ten frames: L6 taken literally. The *writing* to the terminal may be skipped while events wait: not observable by the program. Skipping the frames themselves would be safe too (draw arms have no other effects), but touches L6: open question |

Turns against arrival order, measured (`fair.py`: one source floods, a key every 50 ms, 1 ms per cycle, worst key delay): queue 16: 15 ms / 0; 64: 64 / 0; 1024: 1043 / 0; unbounded: 7839 ms / 0. Taking turns is as good here as input priority and cannot starve anybody.

## 6. (d) Definitions

| Word | Definition |
|---|---|
| event | (object, name, arguments). *External*: from the Host. *Internal*: made by `->` or `later` in a run |
| transition | the class's `on` line: old value → new value, pure. Not the same as before (P2 `same`) = a change; otherwise nothing happened |
| run | one arm body, from its start (or the end of a wait) to its end (or the next wait). A transaction over the state of all objects |
| reaction | a run caused by an internal event |
| settled | no internal event waits, no state arm is due, no finished wait is pending |
| pass | settle, then one drawing by all draw arms |
| cycle | one external event (or the opening of the outermost block), and everything up to and including its last pass |
| frame | the drawing of the last pass; the only one shown. Earlier passes are thrown away |
| version | one per object and cycle in which it ended different from how it began. The unit of undo |
| due | a state arm is due when its listed values are not *the same* as those it last handled (or it has handled nothing yet) |

Phases of one cycle
```
 1 take      next external event (sources in turn)
 2 change    its transition
 3 react     every block that hears it, outer before inner: its first matching arm. The list of blocks is fixed before the first runs.
 4 settle    repeat the first that applies:
               a  an internal event waits:   [`later`: its transition, then] react as in 3     (order of sending)
               b  a wait has ended:          go on there;   an event was kept for a block:  deliver it
               c  a state arm is due:        run it         (outer before inner, top before bottom)
 5 end       `done` hooks, `while` conditions; blocks that end: children, last lines, objects. Something changed → 4
 6 draw      if anything changed since the last pass: buffer cleared, all draw arms, outer before inner, top before bottom
 7 again     `later` events from 6, or a failed draw arm: → 4 (next pass)
 8 finish    versions; screens write their difference; draw arms: previous := now; cached results age
 9 sleep     or next event
```
- Precedence of 4: events before states, outer before inner, top before bottom. No arm ever runs inside another.
- Opening the outermost block is cycle 0: header, first lines (one run), state arms without `from`, settle, frame. Sources start at once, but their events wait for cycle 1.
- **Marks are never cleared**: an arm's `previous` moves to the values *at the start* of its run when the run has ended well (not at its end: what it changed itself must reach it again, nothing is lost).
  A draw arm's `previous` is the last frame *shown*: simulated (8): relative to the last pass, the mark `***port 80***` is lost, because the pass that contained it was never seen.
- After an own send, `changed(state.port)` compares with what `state.port` reads now, so with the own change.
- Undo: one cycle = one step, also with reactions and several passes (2d: 500 sends, 2 versions).
- P2's cache generation = cycle; a pass does not age anything.

**Failures**
| What fails | Result |
|---|---|
| transition (err or fault) | no change, no reactions; error arm |
| event arm | its sends, reactions, `later`s undone; the event's own transition stays; other blocks still react |
| state arm | the same; not run again before the next change; `previous` stays, so the next run covers the gap (simulated 5: port 9000 → 1 failed, → 2: "handles 9000 → 2") |
| draw arm | what it drew and its `later`s go; other draw arms stay; error arm; next pass. Reported once per cycle, so an error arm that changes state does not loop. Simulated: `['head port=2 … R0301 in foot']` in the same frame |
| run after a wait | back to the wait |
| error arm | unhandled: block ends, outward (note §4.4) |
| no settling | below |

**Limit: 100 causes in a row** (depth, not number: 500 sends to an arm in one run are legal). Each internal event and each run of a state arm has the depth of its cause + 1; passes are counted separately, also 100. A third limit of 100 000 runs per cycle stops fan-out.
When reached, all objects go back to **just after the event's own transition**, queues are emptied, the error arm runs, one frame is drawn in which `later` is ignored. (My first version kept the 99 useless changes: `n = 100` on screen. Now `n=0 loop`.)
```
error[R….]: the program does not settle after `screen->key('a')`
  on state.n (line 7)  →  state->inc() (line 8)  →  on state.n (line 7)  →  … 100 times
  Note: state.n was 0, 1, 2, …, 99. The changes of this round were undone.
  Help: make the change stop (an equal value is no change), or use a `time::every` for something that should repeat
error[R….]: every drawing causes the next: `later state->inc()` (line 41, from body ← app)
```
Feedback that converges is fine (2b): `on state.port from old: if state.port > 65535: state->use_port(old)` ran twice, no version, because the end equals the beginning. A check in the class (`on use_port(p) = if p < 65536: … else: self`) is still better: it holds for a plain value too.

## 7. (e) Conflicts resolved, arm forms

| Conflict | Decision |
|---|---|
| "value arm must not send to an object it lists" (§4.2) | dropped. It was per object, too coarse: `on state.query: state->say('searching')` is harmless. Loops are caught by §6; converging ones are useful |
| change arms sending to what they list | allowed, same rule |
| children hearing outer objects (`draw`, `state->say`) | allowed for *all* arms: any open object in scope. **Broadcast**: every block that has a matching arm, outer before inner, one arm per block; nothing is consumed. "Only when no popup is open" is a guard: `on screen->key(k) if state.popup == none:`. Exception: a waiting block (§5). A child opened by an event does not hear that event (simulated 10) |
| "a value arm reads only what it lists", through calls (P1 rule 8) | kept for state arms without `from`; not for `from`, event, error, draw arms |
| five kinds of arms | three forms |
| P2: "draw once per cycle" | once per pass, shown once per cycle |
| note §4.3 step 5 "one version when nothing left" | per cycle, after the last pass |
| note §5.1 "its block takes no events while it waits (they queue)" | except objects the inner block hears; draw arms go on |
| error in value arm at entry etc. | unchanged |

**Value and change arm are one form.** `on PATHS [from NAMES]:` runs when the listed values are not the same as those the arm last handled. The only difference is what it has handled when the block opens:
| | `on state.port:` | `on state.port from old:` |
|---|---|---|
| starts having handled | nothing | the values at opening |
| so at entry | runs | does not run |
| sentence | "**keep** this in step with the port" | "**when** the port changes" |
| reads | only what it lists (its result must follow from it) | anything (it is about the difference) |
| child block | yes, replaced | yes, replaced |
| after own change of a listed value | due again | due again |

Could `from` be dropped (`old` given as `state->before()`)? Then the entry behaviour needs another word. Could the plain form be dropped? Then nothing can exist "while a value holds" from the start (`net::listen(state.port)`), except by a copy in the first lines. Could event arms be expressed as state arms? Not "each key". So the smallest set is:
1. **state** `on PATHS [from OLD]:` 2. **event** `on x->name(patterns) [if g]:` 3. **error** `on [x] ! e:`
`draw` needs no form: std declares in the header of `tui::screen` that this event is sent *when settled* and *read only*. The same mark serves later things (`page->render()` of a web server, a status line) without a new kind. Honest count: 3 forms, 4 behaviours.

## 8. (f) State that listens by itself

```
def sync as
    file: watched                                       # system object in a field (note §3.4)
    seen: int = 0
    on self.file->change(size, modified) = sync(**self, seen=self.seen + 1)
with sync(file=fs::watch('a')?) as state, tui::screen()? as screen:
    on state.seen from old: state->…
    on screen->draw(): app()
```
| Time | What | `state.seen`, `state.file.size` |
|---|---|---|
| t0 | frame 1 starts, header reads | 0, 1 |
| t1 | file changes; Host thread queues | 0, 1 |
| t2 | footer reads | 0, 1 |
| t3 | frame 1 ends, shown; cycle 0 finished | 0, 1 |
| t4 | cycle 1: new `file` value **and** the class's `on` line = one transition | 1, 7 |
| t5 | event arms, then `on state.seen from old` (0 → 1) | 1, 7 |
| t6 | frame 2 | 1, 7 |

(Simulated 9.) Between events only; the outer object never shows a new `file` with an old `seen`. If the line fails, neither changes.
Limits: class `on` has no io, so it cannot read the file; either the source carries the content (`fs::watch(path, read=true)`: P4/P6) or an arm reads it. Two watchers of one file = two events = two cycles.
Equal field after the transition keeps the source running, different closes and opens it: at phase 5, so never in the middle of a run.

## 9. Options and effect

| | O1 all at once (note) | O2 bundle everywhere | **O3 runs + fixed frame + `later`** | O4 forbid in frames, no `later` |
|---|---|---|---|---|
| Readability | frame may mix | `->` is "not yet" in scripts: surprising | two words, two times | one word |
| Composition | a helper that sends breaks the picture of its neighbours | helpers see stale state after sends | helper states which it is; compile error in the wrong place | drawing helpers never send |
| Predictability | depends on call order | best inside one arm | fixed in frames, sequential in arms | as O3 |
| Testing | order | list of sends | picture + list of sends | picture |
| User's example | runs, torn | runs | runs with `later` | must be rewritten |

O4 is the minimal first step; `later` can be added without changing any program.

## 10. RECOMMENDATION: O3
1. Cycle, phases, definitions as in §6. 2. Runs are transactions, read their own changes; reactions queue. 3. Frame = one version; draw arms read only; `later EVENT` for the rest; superseded passes not shown.
4. External events only when settled; sources take turns; a wait ends a run. 5. Three arm forms; every open object in scope; broadcast. 6. Limit 100 causes; back to the state after the event. 7. Draw arms all or nothing.

## 11. Consequences
- **P1**: `live` stays on every level: in handlers values do move between lines. In a frame a `live` need cannot move, it only gives the right to `later`. New inferred fact per fn: "sends now" (chain in the error). Event arms run with the block's scope as usual. Lint: by-value need read after a wait.
- **P2**: `previous` = values at the *start* of the last successful run; draw arms: last *shown* frame; a cycle is one external event; passes do not age caches. P1 rule 8 only for state arms without `from`.
- **P4**: opening = cycle 0; sources queue until it is finished; an init event sent in the first lines is one run, before the first state arm. A source that carries data would let self-listening classes do without arms.
- **P5**: an interface for `live` lists events; `later` uses the same list. Nothing more.
- **P6**: `later` as soft keyword before `name->` (today `later` is an ordinary name and `later s->inc()` is E0101, verified). Std headers need marks: *merges*, *when settled*, *read only*. Error codes for: send in draw arm, not settled, io in draw arm. Record/replay records external events and their order only: everything else follows.

## 12. Unsure / open
1. The word `later` (`post`, `next`, `after`). Is it worth a word, or O4 first?
2. Does L6 allow one frame for several waiting events? Semantically free; I left it strict.
3. Broadcast without consumption against "inner block first, takes the key" (DOM). Guards are visible but must be written in the outer block, which then knows about the popup.
4. Case 2 of §4 (event arm sees the newer state) is the price of not nesting reactions. Alternative: hand over the version right after the event by value; costs nothing (versions exist) but two versions of `state` in one arm confuse. Not chosen.
5. Undoing a non-settling cycle does not undo its io. Nothing can.
6. A draw arm that prints for debugging: `print` is io. P2 has the same question.
7. Limits 100 / 100 000 are taken from others (25–1000), not measured on programs.
8. Simulation leaves out: `while`, `done`, undo inside arms, merging sources, sources taking turns inside `cycle.py` (separate model), compile-time checks, nested waits of more than one level.
9. Not read: IEEE 1076/1364, Esterel primer, Lustre, Harris et al. (PDFs not readable here), Apple's own text, Dear ImGui beyond a search of its FAQ (nothing on frame lag there), Compose "backwards writes" page (only the best-practice section).

## 13. Sources
1 https://react.dev/reference/react/useState (repo md) · 2 facebook/react `ReactFiberHooks.js`, `ReactFiberWorkLoop.js` (searched) · 3 https://react.dev/learn/queueing-a-series-of-state-updates, /learn/state-as-a-snapshot · 4 https://react.dev/reference/react/useSyncExternalStore
5 https://developer.android.com/develop/ui/compose/performance/bestpractices · 6 https://developer.android.com/develop/ui/compose/mental-model · 7 androidx `Snapshot.kt` (comments, by search) · 8 https://swiftui-lab.com/state-changes/ · 9 flutter `widgets/framework.dart`
10 sveltejs/svelte `messages/client-errors/errors.md`, `reactivity/batch.js` · 11 solidjs/solid `documentation/solid-2.0/01-reactivity-batching-effects.md` (branch next) · 12 https://github.com/tc39/proposal-signals README (by search) · 13 https://vuejs.org/guide/essentials/watchers.html, vuejs/core `scheduler.ts`
14 elm/core `Platform.js`, elm/browser `Browser.js` · 15 redux `createStore.ts`, docs `api/Store.md` · 16 egui `context.rs`, `lib.rs` · 17 https://www.cl.cam.ac.uk/teaching/1415/SysOnChip/SP4-rtl/zhpe7e4493ed.html · 18 https://ceu-lang.github.io/ceu/out/manual/v0.30/
19 search results only, e.g. https://arxiv.org/pdf/1002.2868 · 20 https://www.w3.org/TR/scxml/ (macrostep, mainEventLoop) · 21 https://www.erlang.org/doc/apps/stdlib/gen_statem.html, …/gen_server.html (`{continue, …}`) · 22 https://www.postgresql.org/docs/current/trigger-datachanges.html, …/trigger-definition.html
23 https://sqlite.org/limits.html · 24 bevy_ecs `system/commands/mod.rs` · 25 w3c/csswg-drafts `resize-observer-1/Overview.bs` · 26 https://html.spec.whatwg.org/multipage/webappapis.html (parts) · 27 search only: https://hackage.haskell.org/package/stm/docs/Control-Monad-STM.html and the Harris et al. paper

---

# Appendix: summary the subagent returned

### P3 summary (recalculation)

Full report: reports/03-recalculation.md
Simulation: runs/p3/cycle.py, scenarios.py and fair.py in the same folder, output in result.txt. The simulated scenarios ran. No valo code for the design exists. All syntax is PROVISIONAL.

#### Recommendation (O3)
1. **Finish the frame, then apply changes as a bundle; never abandon.** Nothing moves during a frame, so header, body and footer see one version.
2. **Draw arm: a plain `state->pick(3)` is an error. `later state->pick(3)` is allowed** (taken after the frame or run, returns `()`). All `later`s of a frame are applied together, in order, then one more drawing pass. A superseded pass is never shown. Draw arms do no io except their screen and cannot wait.
3. **Other arms: "inside a run `->` has happened when the line is done; outside it, the run happened completely or not at all."** An arm reads its own writes, sends fold (two `inc()` = +2), and two objects change atomically for everyone else. Reactions to sends run after the run, never nested.
4. **External events are taken only when settled.** FIFO within a source, sources take turns. A wait ends a run (= commit); what follows is a new run.
5. **Three arm forms**: state `on PATH [from OLD]:`, event, error. Draw is an event arm that std declares "when settled, read only" (3 forms, 4 behaviours). Every form may name any open object in scope.

#### Options on the user's example (a, b change in body and footer)
| | A abandon | B at once | C silent bundle | D forbid | D + `later` |
|---|---|---|---|---|---|
| Drawing runs for 2 changes | 3 | 2, the first torn (a0b0 / a1b0 / a1b1) | 2 | 1 | 2, only the 2nd shown |
| Problem | hidden jump (valo has no exceptions); footer may never run; needs a pure frame | three versions in one picture | `->` has two meanings (handler / frame), contradicts "returns and stores" | measuring and lazy loading need other places | one more word |

Simulated D + `later`: "frame 1 (pass 2): head/body/foot a=1 b=1", one new version of `state`.
"Bundle everywhere" (also handlers, like React or Solid 2) is rejected: `doc->clear(); save()` would silently write the old text. D without `later` (O4) is a valid first step; adding `later` afterwards changes no program.

#### Cycle
1. Take an external event.
2. Its transition.
3. Every listening block reacts: outer first, first matching arm, list of blocks fixed beforehand.
4. Settle. Repeat the first that applies: (a) internal event, (b) ended wait or kept event, (c) due state arm. Outer before inner, top before bottom.
5. `done` / `while` / closing.
6. Draw, if anything changed.
7. `later` or a failed draw: back to 4 (next pass).
8. Versions, write screen difference, draw arms' previous := shown frame, caches age.
9. Sleep.

- One version per object and cycle = one undo step.
- Marks are never cleared. An arm's `previous` = the values at the **start** of its last successful run. For draw arms it is the last frame **shown**; with "last pass" the mark `***port 80***` was lost (simulated).
- Limit: 100 causes in a row (depth, so 500 sends in one arm are fine); passes separately 100; 100 000 runs per cycle. On overflow the state goes back to just after the event's own transition, the error arm runs, and one frame ignores `later`. The error text prints the chain.
- Failures: a failed run drops its sends, reactions and `later`s, while the event's own transition stays. A failed draw arm's output is taken back, others stay; reported once per cycle.

#### Conflicts resolved
- §4.2 ban "must not send to what it lists": dropped (per object, so too coarse; `on state.query: state->say(…)` is harmless). The limit replaces it. Correction arms converge (tested: 70000 → back to 9000, no new version).
- Value and change arm merge. Only difference: what has it handled at opening? Without `from`: nothing, so it runs at entry. With `from old`: the present values, so it does not. "Reads only what it lists" stays only for the form without `from`.
- Listening to outer objects: broadcast to all blocks, nothing consumed, guards for popups. Exception: while an arm waits for an inner block, events of objects that inner block hears are not kept for the waiting one ("the dialog has the keyboard"). Draw arms of a waiting block still run.
- State that listens by itself: the new field value and the class `on` line are one transition, between events only (timeline in the report). Class `on` cannot read the file; the source must carry content, or an arm reads it.

#### Simulation results
- A, B, C / D + later: as in the table above.
- Feedback loop: stopped, state undone, `n=0 loop` on screen. My first version left `n=100`, which is why undo-to-event was added.
- Draw loop: stopped after 100 passes.
- Two objects: inside the arm 70/0, others 70/30. After a fault the error arm sees 70/30 unchanged.
- External event during a frame: frame 1 `10…10`, frame 2 `99…99`.
- Failing arms: as ruled. The change arm then handled 9000 → 2 in one run (gap covered).
- Dialog wait: as ruled, second half rolled back only to the wait.
- Child opened by an event does not receive that event.
- Queue model, worst key delay behind a flood: arrival order with queue 1024 = 1043 ms, 64 = 64 ms; taking turns 0 ms, same as input priority and starves nobody.

#### Evidence (read unless marked)
- Change while drawing forbidden: [Flutter source](https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/widgets/framework.dart) (setState during build throws), [Svelte](https://github.com/sveltejs/svelte/blob/main/packages/svelte/messages/client-errors/errors.md) `state_unsafe_mutation`, [Solid 2 RFC](https://github.com/solidjs/solid/blob/next/documentation/solid-2.0/01-reactivity-batching-effects.md) ("throws in dev"), [TC39](https://github.com/tc39/proposal-signals) `frozen`, SwiftUI ([third-party article](https://swiftui-lab.com/state-changes/); no Apple page found).
- [React](https://react.dev/reference/react/useState): own component "discard its output and immediately attempt to render it again", another component "is an error"; limits 25/50 in source.
- [Compose](https://developer.android.com/develop/ui/compose/performance/bestpractices): backwards write recomposes "on every frame, endlessly". [Cancelled recomposition](https://developer.android.com/develop/ui/compose/mental-model) with side effects leads to "inconsistent app state".
- [egui](https://github.com/emilk/egui/blob/main/crates/egui/src/context.rs) `request_discard`, max 2 passes: model for not showing the first pass.
- [Delta cycles](https://www.cl.cam.ac.uk/teaching/1415/SysOnChip/SP4-rtl/zhpe7e4493ed.html): updates wait "until all current evaluation is complete". Verilog's two operators (search only) are the model for `->` / `later`.
- [PostgreSQL](https://www.postgresql.org/docs/current/trigger-datachanges.html) STABLE / VOLATILE = P1's by-value / `live`.
- Internal before external: [SCXML](https://www.w3.org/TR/scxml/) macrostep, [gen_statem](https://www.erlang.org/doc/apps/stdlib/gen_statem.html) `next_event`. [Céu](https://ceu-lang.github.io/ceu/out/manual/v0.30/): external events enqueued, but internal emits nest (not followed: breaks atomicity).
- Also read: Vue (limit 100), Elm runtime, Redux, Bevy Commands, ResizeObserver, HTML event loop, SQLite (1000), Compose Snapshot comments.
- Not read: Esterel and STM papers (search summaries only), Lustre, IEEE standards, Compose backwards-writes page, Dear ImGui beyond a search of its FAQ.

#### Effects on other passes
- **P1**: `live` on every level stays (values move in handlers). In frames `live` only gives the right to `later`. New inferred fact "sends now". Rule 8 only for state arms without `from`. Lint: by-value need read after a wait.
- **P2**: previous = start of last successful run / last shown frame. Cycle = one external event; extra passes do not age caches. Draw runs once per pass.
- **P4**: opening = cycle 0; sources queue until it ends; an init event in the first lines is one run before the state arms.
- **P5**: `live` interfaces list events; `later` uses the same list.
- **P6**: soft keyword `later` (free today, verified). Std header marks: merges / when settled / read only. Record/replay needs only the external events in order.

#### Open
1. The word `later`, or forbid only (O4) first?
2. May one frame serve several waiting events? Semantically free, but L6 is literal; left strict.
3. Broadcast without consumption against "inner block takes the key" (DOM).
4. Event arms see the newest state, not the state right after their event (500 sends: all 500 runs read n=500; use the arguments). Price of not nesting reactions.
5. `print` for debugging in draw arms (same question as cached fns).
6. Limits 100 / 100 000 are from precedent, not measured. The simulation omits `while`/`done`, merging sources, undo inside arms, and deeper nested waits.
