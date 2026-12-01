# Elm commands and subscriptions, MobX reactions, Riverpod refs, Electric

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read and report precise semantics with short quotes and the URL per claim:
1. https://guide.elm-lang.org/effects/ and https://guide.elm-lang.org/architecture/ : commands vs subscriptions, update purity.
2. https://mobx.js.org/reactions.html : autorun vs reaction vs when, "use reactions sparingly" guidance, disposal.
3. https://riverpod.dev/docs/concepts2/refs (or https://riverpod.dev/docs/concepts/reading if that fails): ref.watch vs ref.read vs ref.listen rules.
4. https://electric.hyperfiddle.net or https://github.com/hyperfiddle/electric : reactivity granularity, e/watch, mount/unmount of branches.

## Report

### 1. Elm: commands vs subscriptions, update purity

Both pages were fetched (HTTP 200), but they contain only the introductory sections. Neither page as fetched states the detailed `Cmd`/`Sub` return rules or the purity guarantee for `update`, so I have not filled those in from memory.

- Effects page (https://guide.elm-lang.org/effects/):
  - Programs "send `Cmd` and `Sub` values to the runtime system."
  - Commands: "our programs can **command** the runtime system to make an HTTP request or to generate a random number."
  - Subscriptions: "They can also **subscribe** to the current time."
  - It says `Browser.element` is the first program type that introduces these ideas, and that `Browser.sandbox` has no commands or subscriptions.
- Architecture page (https://guide.elm-lang.org/architecture/):
  - Three parts: "**Model** — the state of your application", "**View** — a way to turn your state into HTML", "**Update** — a way to update your state based on messages".

Gap: the `update` signature, return shape, and purity statement are not in either fetched page. The same-site pages `/effects/http`, `/effects/time` and `/effects/random` would likely show concrete `Cmd`/`Sub` usage. I can fetch them if you want.

### 2. MobX reactions (https://mobx.js.org/reactions.html)

- **autorun** (`autorun(effect: (reaction) => void, options?)`):
  - Runs once on creation: "It also runs once when you create the `autorun` itself."
  - Tracking is dynamic: it tracks what the effect reads during its run. "Once the function finishes, MobX will collect and subscribe to all observables that were read".
  - Only observable state triggers it: "It only responds to changes in observable state, things you have annotated `observable` or `computed`."
  - Reads inside actions are not tracked: "Autorun won't track observables that are read by an action invoked by the autorun".
- **reaction** (`reaction(() => value, (value, previousValue, reaction) => { sideEffect }, options?)`):
  - Split into a tracked data function and an untracked-for-tracking effect function. "the side effect _only_ reacts to data that was _accessed_ in the data function".
  - Does not run on creation: "Unlike `autorun`, the side effect won't run once when initialized".
  - Fires only when the data value changes: "By default, the result of the _data_ function has to change".
- **when** (`when(predicate, effect?, options?)`):
  - "`when` observes and runs the given _predicate_ function until it returns `true`."
  - "Once that happens, the given _effect_ function is executed and the autorunner is disposed."
  - Without an effect, it returns a Promise: "If no `effect` function is provided, `when` returns a `Promise`."
- **Scheduling:** "Affected reactions run by default immediately (synchronously) if an observable is changed. However, they won't run before the end of the current outermost (trans)action."
- **Guidance to use sparingly:** "the APIs discussed here should rarely be used." The three principles:
  1. "Only use Reactions if there is no direct relation between cause and effect". Trigger directly from the event when there is one.
  2. "Reactions shouldn't update other observables", and "Reactions should not compute new data, but only cause effects." Use `computed` instead.
  3. "Reactions should be independent", since "MobX does not guarantee the order in which reactions will be run."
  - The page calls these "principles, not _laws_."
- **Disposal:** every one returns a disposer. "they all return a disposer function that can be used to stop them and unsubscribe from any observables they used." Also: "We strongly recommend to always use the disposer function that is returned from these methods".
  - Failing to dispose can leak memory when a longer-lived observable keeps the reaction alive.
  - The `reaction` argument can also be disposed from inside: "calling `reaction.dispose()`."

### 3. Riverpod refs (https://riverpod.dev/docs/concepts2/refs)

The page was fetched successfully, so the fallback was not needed. It gives usage guidance rather than a formal rule list. It does not state where each method may or may not be called, beyond the notes below.

- **ref.watch:** "It is the most common way to listen to providers, and should be your go to choice." When used, "your widget/provider subscribes to `myProvider`, and will rebuild whenever `myProvider` changes." Providers can also watch other providers. Narrow with `select`: "Use "select" to only listen to the specific part of the state you care about."
- **ref.read:** for one-off reads, not subscriptions. "For this case, Ref.read exists." Example use: "You can safely call Ref.read button clicks to perform work." Warning: "Do not use [Ref.read] as a mean to "optimize" your code by avoiding [Ref.watch]."
- **ref.listen:** for side effects on change. "It uses a typical "addListener" style of listening. Powerful, but more complex." Listed uses: "Showing a dialog", "Navigating to a new screen", "Logging a message".
  - Inside `build`: "It is safe to use WidgetRef.listen inside the `build` method of a widget."
  - Outside `build` (such as `State.initState`): use `WidgetRef.listenManual`, per the page's note.
- **Related:** `ref.invalidate` resets state. `ref.refresh` is "syntax sugar for [Ref.invalidate] followed by [Ref.read]."
- Lifecycle: `ref.onDispose` cleanup. "Riverpod automatically cleans them up when the provider is reset."

### 4. Electric (https://github.com/hyperfiddle/electric)

The README was fetched. It is the v3 README, and it does not cover reactivity granularity, `e/watch`, or mount/unmount behaviour.

- Status: "Electric v3 is no longer maintained." "Electric v4 development is ongoing and is built on WebAssembly instead of Clojure."
- Reactivity: "reactivity is built directly into the programming language itself. Reactive-if, reactive-for, reactive lambda."
- Other claims: "Electric uses a custom Clojure/Script compiler to perform deep graph analysis", which splits client and server code at compile time.
- License: "Electric v3 is free for bootstrappers and non-commercial use, but is otherwise a commercial project."
- Not found in the fetched text: `e/watch`, granularity, and branch mount/unmount semantics. The README links to external Google Docs ("Tutorial and reference") for those details. I did not fetch them because they are on a different host. Tell me if you want them. The Electric starter app and the v3 CHANGELOG are on GitHub and could also be fetched.

Final URLs read:
- https://guide.elm-lang.org/effects/
- https://guide.elm-lang.org/architecture/
- https://mobx.js.org/reactions.html
- https://riverpod.dev/docs/concepts2/refs
- https://github.com/hyperfiddle/electric

## Addresses requested

- https://guide.elm-lang.org/effects/
- https://guide.elm-lang.org/architecture/
- https://mobx.js.org/reactions.html
- https://riverpod.dev/docs/concepts2/refs
- https://github.com/hyperfiddle/electric
