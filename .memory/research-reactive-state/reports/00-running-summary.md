# Running summary between passes (coordinator)
## P1 context (full: 01-context.md)
- `@needs(state: board)` above a fn = hidden argument, outside signature/arity/fn type/cache key. Filled at each call, checked at compile time. Bound by NAME, then type must fit.
- Without `live`: by value, fixed for the whole call. `live T`: the open object, current reads, may send events. Pass-through of reads inferred in private fns; `pub fn` writes all.
- A function value is filled where it is written, so `map(xs, row)` keeps fn types unchanged (S32). Fill by keyword: `header(80, state=a)`.
- Cached fns, class `on` lines, hooks, operators: no unfilled needs. Cache key = signature exactly. A value arm's `on` line lists every need below it.
- Cost measured (4-level chain): explicit typed record 414-421 ns, leaf reading a global (stand-in for heap context) 369-377 ns. Irrelevant; decide on readability.
- Open: `live` written on every level vs inferred; noise of `screen: live tui::screen` in drawing fns; stale closures in handler lambdas of by-value fns; names as contract across libraries; decorator name.
- Conflict to solve in P3: note §4.2 forbids a value arm to send to what it lists, but the user's example has body() triggering a state change during render.
## P2 caching, io, marks (full: 02-cache-changes.md)
- `@cached` above pure top-level fns/methods only; key = arguments after defaults + whole self; compile error on effects, `live`, open needs; run-time guard for unknown calls. `err` cached, faults not.
- Equality relation `same(a,b)` (no expression can tell them apart; pointer first; floats by bits; dict order counts; functions by code+captures) for cache, `on` lines, marks, "no new version". `==` is wrong (verified: dict order, -0.0, partial).
- Rendering: unmarked; drawing in a DRAW ARM `on screen->draw():` once per cycle in which anything changed, after all other arms, outer blocks first, buffer + diff; drawing elsewhere is an error. (Value arms would redraw only parts and paint over popups.)
- IO: only arms do io; the `on` line is io's argument list; results go into state; equal result = no change. No cached io.
- CHANGE ARM `on state.lines from old:` never at entry, may read anything, old = value at this arm's last SUCCESSFUL run (0 % lost in simulation, some repeats = at-least-once). Replaces @ref in §4.6 via `diff(old, new).added`.
- Marks: `changed(state.port)` = path not `same` between now and the version this arm last handled successfully. Opening = everything marked. Undo = ordinary transition; rollback never happened. A need hands over the pair (version, previous). Not visible in cached fns, class on/fn. Use marks to show/send a change, never to skip a calculation.
- Open: cycle end (P3); may change arms send to what they list; event arms on outer objects (child draws on outer screen); arm kinds now: value, change, event, draw, error (too many?); `changed(path)` looks like a call.
## P3 recalculation (full: 03-recalculation.md)
- Finish the frame, bundle, never abandon. In a frame nothing moves (one version). Draw arm: plain `state->pick(3)` is an error; `later state->pick(3)` is queued, applied in order after the frame, then one more pass; superseded pass never shown. (O4 = forbid only, is a valid first step; `later` can be added later.)
- Handlers: `->` has happened when the line is done (reads own writes; sends fold); to everybody else a run happened completely or not at all. Reactions to sends run after the run, never nested.
- External events only when settled; FIFO per source, sources take turns. A wait ends a run (= commit).
- THREE arm forms: state `on PATH [from OLD]:`, event `on x->e(args):`, error `on x ! e:`. Draw = event `on screen->draw():` declared by std as "when settled, read only". Value/change merge: without `from` runs at entry, reads only listed; with `from old` not at entry, reads anything, old = values at START of last successful run. Every form may name any open object in scope (broadcast, nothing consumed; but a waiting inner block has the keyboard).
- Cycle: 1 external event, 2 transition, 3 event arms outer first, 4 settle (internal events, ended waits, due state arms), 5 done/while, 6 draw if anything changed, 7 later → back to 4, 8 versions + screen diff + caches age, 9 sleep. One version per object and cycle = one undo step. Limit 100 causes in a row; overflow rolls back to just after the event's own transition.
- §4.2 ban "must not send to what it lists" dropped. Self-listening state: new source value + class `on` = one transition, between events only.
## P4 initialization (full: 04-init.md)
- No init construct, zero hooks (`on open`, `on close`, `fn done` dropped). Header holds a complete checked value; opening adds identity, changes no field. Init = ordinary fn: `with board::open(path)? as state:`.
- Header: sources, then state, then outputs (screen last). Each opened before next evaluated; later items may use earlier; failure closes earlier ones in reverse. `fs::watch(p)` is a pure value (`-> watched`, not `! err`); `?` in a header covers evaluation AND opening.
- Plain records in headers = read-only context. Opening an already open name = compile error.
- Cycle 0: eval/open each, first lines, reactions, state arms + children, (baseline for `from` arms taken HERE), while, draw, version 0. Undo cannot go before version 0. Everything marked as changed.
- Errors: header/first lines end the block outwards; state arm → `on ! e`.
- Loading default: in header; entry arm if it also follows changes; `waiting | value | err` field + child block for network; undoable things in an inner `with` once data is there.
- Invariants: `T ! err` from the fn/event taking the input, or distinct type; later `assert` lines in def. Computed default goes stale on copy-update (run): computed value = method.
- Gaps: keyed children (`on each t in state.tabs:`), `board::validate`, args/env, multi-line headers, an `err` returned by a send goes to caller or error arm?, `fs::watch(path, read=true)`.
## P5 interfaces (full: 05-interfaces.md)
- v1 no interfaces. "Values go in, values come out, the arm sends." Clipboard = its own context object (`clipboard() as clip`, `@needs(clip: live clipboard)`); as a field of an object with @history ctrl-c becomes an undo step (simulated).
- Missing feature = LIVE PATH: `state.clip->copy(t)`, `app(80, clip=state.clip)`, `on state.name.text`, = pure nested copy-update, one transition of the owner. Field's declared type must be exactly a class with `on` lines. `@history` per part class; both owner and part = error.
- Now: check members of unions at compile time (verified gap: `s: board | editor`, `s->copy()` compiles, R0211 at run). `def clipped as board | editor` = closed interface without syntax.
- v2 on evidence: structural `has(port: int, on use_port(p: int))` only as a parameter/need type; on-arguments invariant; whole object is cache key; no shape patterns.
- Open: event on a PLAIN value whose result is dropped is silent (should be compile error); tail call to a fn ending in `with`: beside or wait?; `with` without objects; lists of parts; long @needs lists.
