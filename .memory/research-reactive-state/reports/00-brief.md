# Shared brief for all research passes (valo, stateful context objects)

valo: a small functional scripting language (Rust compiler + register VM). Repo root (READ ONLY for you; do not edit, commit, or run git commands that write).
Read first: `.memory/considerations-reactive-state.md` (current design note; §3, §4, §4.6, §4.7, §5.1 matter most), `.memory/decisions-syntax.md`
(S13 types, S19 calls, S20 generics, S22 effects, S30 classes, S31 `@acc`/`@tail`, S32 strict function signatures). Built binary: `target/release/valo`
(`valo run f.vl`, `valo check f.vl`); put scratch files only in
`runs/`.

## Facts
- Everything immutable; by-value closures (D5); single thread; no exceptions (`T ! err`, `?`); faults (R-codes) end the program; no `try`.
- Records/classes: `def name as` + fields + methods; `.field` is data, `x->m()` is a call; no constructors, no statics, construct by keyword `disk(host='x')`, copy-update
  `disk(**d, used=1)`; nominal types; no inheritance, no interfaces; unions `a | b`; generics `[T]` on fns only, unchecked mostly.
- Every fn declares parameter and result types. Function types are strict (S32). Effects are inferred, no marker (S22, not implemented).
- Decorators above fns (closed set): `@acc`, `@tail`.

## Locked by the user (do not reopen)
L1. `with EXPR as NAME[, …][ while COND]:` blocks with `on` arms. Block without `on` runs once (Python-like); with `on` it waits.
L2. "Stateful context objects" are part of the language. Class `on name(args) = …` lines = pure transition "state → next state". They become live only inside `with`.
L3. A waiting `with` that is the last expression of an arm runs beside its parent (child); anywhere else code waits for it. Parent end closes children.
L4. Context objects must remain accessible to nested called functions and objects, as context.
L5. A context object marks every field that changed on transition from previous to new state, so other functions can reliably read what changed.
L6. There must be a way to mark a function as cached. Rendering must run every change cycle and is never cached (it has an effect; several actors change the screen; order matters).
    Calculations and io: if nothing changed in the arguments, they must not waste resources.
L7. `@ref` (hidden references) is removed entirely.

## User's questions, by pass
P1 Context passing: functions called inside `with` (incl. methods) need access to context; should declare the type of context (partial interface) they expect, but keep it
   away from the function signature, because the signature determines what changed for cached results. Alternative: only pure functions may be cached and they cannot use context,
   and context is passed explicitly as a parameter through every function in the chain. Help decide: effect on readability and composition, if context lives on the heap and is not
   passed in registers on every call.
P2 Caching + changed-field marks: how to mark a cached function; what is compared; what about io ("if nothing changed in the arguments")? How to read "what changed".
P3 Recalculation: `app->render()` calls header, body (triggers a state change), footer (triggers another). When is the next loop: abandon the rest at the first change (like an
   exception) or finish the frame and apply all changes as a bundle? What if state itself listens to a file or port and changes while app() executes?
P4 State initialization: no constructors; does state need initialization when put into `with`? Which mechanisms are available?
P5 Interfaces: `app()` may need `state.clipboard` (for ctrl+c/ctrl+v) on any broader state object. Are interfaces needed? How would they look?
P6 Open questions not listed, contradictions, logical completeness.

## Output rules for each pass
Write a report to the given file AND return a summary (max ~60 lines): findings with source URLs (say which pages you really read; mark anything else unverified; quote briefly), 2–4 options
with the same small valo example in each, effect on readability/composition/predictability/testing, one recommendation, consequences for other passes, open questions.
Design for clarity to a reader first; ignore VM cost unless it decides something. Be concrete: code over prose. Say what you are unsure of. Never put project or user details in web queries.
