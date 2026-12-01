# Signals, Elm, React purity and `use`

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read these pages and report precise semantics with short exact quotes and the URL for each claim:
1. https://github.com/tc39/proposal-signals (README): definition of computed (lazy? cached? equality cutoff?), glitch-free guarantee, writes inside computed allowed or not, why effects are excluded from the core API, Watcher notify restrictions, dynamic dependency tracking, untrack, error caching, cycle handling.
2. https://elm-lang.org/news/farewell-to-frp : why signals were removed, what subscriptions and commands are.
3. https://react.dev/learn/you-might-not-need-an-effect and https://react.dev/reference/rules/components-and-hooks-must-be-pure : purity rules, when effects are wrong, where side effects belong (event handlers).
4. https://react.dev/reference/react/use : can `use` be called conditionally, rules vs other hooks.

## Report

### 1. TC39 Signals proposal README

Source: https://github.com/tc39/proposal-signals. The page was truncated at about 40k of 78k characters. Items marked **[summary]** come from the tool's model-extracted summary of the rest, not verbatim text.

- **Stage:** "Stage 1 ([explanation](https://tc39.es/process-document/))".
- **Computed, lazy:** "Computed Signals are lazy, i.e., pull-based: they are only re-evaluated when they are accessed".
- **Computed, cached:** "both state and computed Signals remember their current value".
- **Equality cutoff:** the API sketch has "Custom comparison function between old and new value. Default: Object.is." Also "only trigger recalculation of computed Signals which reference them if they actually change".
- **Glitch-free:** "no unnecessary calculations are ever performed". The design goal is that "when an application reads a computed Signal, there is a topological sorting of the potentially dirty parts of the graph to run".
- **Writes inside a computed:** allowed but not enforced. Under "Some conditions which are _not_ enforced": "Computed Signals can write to other Signals, synchronously within their callback". The Soundness section says "This proposal does allow signals to be both read and written from computed and effect signals". The callback "should generally be "pure"".
- **Why effects are excluded:** **[summary]** "Effects inherently tie into scheduling and disposal, which are managed by frameworks and outside the scope of this proposal." The verbatim design goal is "Enable JS frameworks to do their own scheduling. No Promise-style built-in forced-on scheduling."
- **Watcher `notify` restrictions:** "No signals may be read or written during the notify." Also "The `notify` callback of a Watcher cannot read or write any signals". Work queued from notify is allowed: "Work which is queued by a Watcher's `notify` callback may read or write signals".
- **Dynamic dependency tracking:** "Computed Signals track their dependencies dynamically". A dependency on an unused branch "will not cause the computed Signal to be recalculated".
- **`untrack`:** the API comment says "Run a callback with all tracking disabled". The soundness note says it "should be used when the untracked accesses will not change the result of the computation". The design goal is "Discourage `untrack` and mark its unsound nature".
- **Error caching:** "If a computed Signal's callback throws, then that error is cached just like another value, and rethrown every time the Signal is read."
- **Cycle handling:** "It is an error to read a computed recursively." **[summary]** the README also says care is taken to avoid circularities for computeds that are not watched.

### 2. Elm "Farewell to FRP"

Source: https://elm-lang.org/news/farewell-to-frp. The fetch returned HTTP 200 but only the text `news/farewell-to-frp` (20 characters), with no article body. I did not retry, and I cannot report why signals were removed or what subscriptions and commands are. If you need this, paste the article text or use a different copy.

### 3. React: "You Might Not Need an Effect" and "Components and Hooks must be pure"

Sources: https://react.dev/learn/you-might-not-need-an-effect and https://react.dev/reference/rules/components-and-hooks-must-be-pure

**When Effects are the wrong tool** (you-might-not-need-an-effect):
- "Effects are an escape hatch from the React paradigm."
- "If there is no external system involved ... you shouldn't need an Effect."
- On derived data: "You don't need Effects to transform data for rendering." Its fix is "calculated during rendering" rather than state plus an Effect.
- On events: "You don't need Effects to handle user events." Also "In the Buy button click event handler, you know exactly what happened."
- The rule: "Use Effects only for code that should run because the component was displayed to the user."
- Resetting state: use a `key`, since "React will ... reset the state" of the subtree.
- Fetching: "You don't need to move this fetch to an event handler." The page says you must "add a cleanup function to ignore stale responses".
- The extracted summary said the text had no data-fetching section. That is wrong, because the verbatim text includes a "Fetching data" section.

**Where side effects belong** (components-and-hooks-must-be-pure):
- Pure means "Idempotent", "Has no side effects in render", and "Does not mutate non-local values".
- "Side effects are typically written inside of event handlers or Effects. But never during render."
- Effects are a last resort: "only as a last resort".
- Local mutation is fine: "local mutation is absolutely fine" (for example, pushing into an array created inside the component).
- Lazy initialization is fine.
- Not allowed in render: "Side effects that are directly visible to the user are not allowed in the render logic of React components." The example is `document.title = product.title`.
- For non-idempotent calls like `new Date()`, the page moves them into an Effect: "By wrapping the non-idempotent `new Date()` call in an Effect, it moves that calculation outside of rendering."
- Immutability: "Props and state are immutable", "Once values are passed to a hook, you should not modify them", and "Don't mutate values after they've been used in JSX."

### 4. React: `use`

Source: https://react.dev/reference/react/use

- **Conditional calls: yes.** "Unlike `useContext`, `use` can be called within loops and conditional statements like `if`." The `use(promise)` section says: "Despite its name, `use` is not a Hook. Unlike Hooks, it can be called inside loops and conditional statements like `if`."
- **Example:** the page shows `if (show) { const theme = use(ThemeContext); ... }`.
- **Contrast with `useContext`:** "`useContext` must be called at the top level of your component".
- **Rules that do apply:** "`use` must be called inside a Component or a Hook." Also "`use` cannot be called inside a try-catch block."
- **Promise caveat:** the Pitfall says "Unlike other hooks, `use` can be called inside conditions and loops", but "it must always be called for the Promise itself". Promises passed to `use` "must be cached".
- The page does not list the full hook-ordering rules for `use`. It only states the differences above, so I am not adding rules from memory.

## Addresses requested

- https://github.com/tc39/proposal-signals
- https://elm-lang.org/news/farewell-to-frp
- https://react.dev/learn/you-might-not-need-an-effect
- https://react.dev/reference/rules/components-and-hooks-must-be-pure
- https://react.dev/reference/react/use
