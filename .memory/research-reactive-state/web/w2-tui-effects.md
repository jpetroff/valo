# Compose side effects, Textual, Mosaic, Svelte `$effect`, Ratatui

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read these pages and report precise semantics with short exact quotes and the URL for each claim:
1. https://developer.android.com/develop/ui/compose/side-effects : definition of side effect, composables should be side-effect free, LaunchedEffect keys/cancel/restart, DisposableEffect onDispose, derivedStateOf, rememberUpdatedState.
2. https://textual.textualize.io/guide/reactivity/ : smart refresh batching, recompose, watch order, compute, equality check, mutation caveat, data binding.
3. https://github.com/JakeWharton/mosaic (README): how static output / permanent logs are separated from redrawn output, state example.
4. https://svelte.dev/docs/svelte/$effect : what is tracked, async reads, when not to use, teardown, timing (microtask), untrack, infinite loops.
5. https://docs.ratatui.rs or https://ratatui.rs/concepts/application-patterns/the-elm-architecture/ and https://ratatui.rs/concepts/application-patterns/component-architecture/ : how TEA is used for terminal apps, immediate mode.

## Report

### 1. Android: side effects in Compose
Source: https://developer.android.com/develop/ui/compose/side-effects (verbatim text)

- **Definition:** "A **side-effect** is a change to the state of the app that happens outside the scope of a composable function."
- **Side-effect free:** composables "should ideally be side-effect free". Effect APIs are for when side effects are needed so they run "in a predictable manner."
- **LaunchedEffect:** it "launches a coroutine" on entering composition. "The coroutine will be cancelled if LaunchedEffect leaves the composition." On a key change, "the existing coroutine will be cancelled and the new suspend function will be launched in a new coroutine."
- **Keys:** the rule is that "mutable and immutable variables used in the effect block of code should be added as parameters to the effect composable." A value that must not restart the effect should be wrapped in `rememberUpdatedState`.
- **Constant keys:** "LaunchedEffect(true) is as suspicious as a while(true)." Keys such as `Unit` or `true` make the effect follow the call site's lifecycle.
- **DisposableEffect:** "If the DisposableEffect keys change, the composable needs to dispose (do the cleanup for) its current effect, and reset by calling the effect again." It "must include an onDispose clause as the final statement."
- **derivedStateOf:** "You should use the derivedStateOf function when your inputs to a composable are changing more often than you need to recompose." It is "expensive". The page says that combining two state objects into a string does not need it: "this is purely overhead."
- **rememberUpdatedState:** it is for "a value in an effect that shouldn't restart if the value changes." The example uses `val currentOnTimeout by rememberUpdatedState(onTimeout)` inside `LaunchedEffect(true)`.
- **Related:** `SideEffect` "executes after every successful recomposition". `produceState` "conflates".

### 2. Textual: reactivity
Source: https://textual.textualize.io/guide/reactivity/ (the page was truncated at about 40k of 70k characters. The first part is verbatim. Items marked SUMMARY come from a model-extracted summary of the rest and were not checked against verbatim text.)

- **Smart refresh and batching (verbatim):** after a reactive is modified, Textual refreshes by calling `render()`. "If you modify multiple reactive attributes, Textual will only do a single refresh to minimize updates." Assigning the same value does not refresh: "assigning the same value wont prompt an unnecessary refresh."
- **Opting out (verbatim):** `var` creates an attribute that "wont cause a refresh or layout." `layout=True` makes a change trigger a layout update.
- **Validation (verbatim):** a method named `validate_<name>` "will be called when you assign a value" and returns the value to set.
- **Watch methods (verbatim):** named `watch_<name>`, called with the new value, or with old and new values if it takes two arguments. "Textual only calls watch methods if the value of a reactive attribute _changes_." `always_update=True` overrides this.
- **Dynamic watch (verbatim):** `self.watch(widget, "counter", callback)` adds a watcher at runtime.
- **Recompose (verbatim):** `recompose=True` removes all child widgets and calls `compose()` again. "any child widgets will have their state reset after a recompose."
- **Watch order (SUMMARY):** compute, then validate, then watch. Validate-before-watch is consistent with the verbatim validation example, but the compute step and the full order were not read verbatim.
- **Compute methods (SUMMARY):** `compute_<name>`, with cached results that update when another reactive changes. Not verified verbatim.
- **Equality check:** the verbatim text says watchers are not called when the value is unchanged (see above).
- **Mutation caveat (SUMMARY):** in-place changes to collections are not detected. The summary names `mutate_reactive` as the fix. Not verified verbatim.
- **Data binding (SUMMARY):** `data_bind` links parent and child reactives, described as one-directional. Not verified verbatim.
- **Correction:** the summary said smart refresh and batching were not covered. The verbatim text covers both, as quoted above.

### 3. Mosaic: static output vs. redrawn output
Source: https://github.com/JakeWharton/mosaic (README, verbatim)

- **Static vs. redrawn output:** the README does not describe separating permanent logs from redrawn output. The fetched text has no static-output API. The module list (`mosaic-runtime`, `mosaic-terminal`, `mosaic-testing`, etc.) is shown without descriptions. The docs site at jakewharton.github.io/mosaic/docs/0.x/ is linked but was not fetched.
- **Entry point:** "The entrypoint to Mosaic is the `runMosaicMain` function. The lambda passed to this function is responsible for both output and performing work."
- **Redraw:** the FAQ says that piped or IDE output "will strip ANSI control characters which prevent Mosaic from redrawing over a previous frame."
- **State example (verbatim code):**
```kotlin
fun main() = runMosaicMain {
  var count by remember { mutableIntStateOf(0) }

  Text("The count is: $count")

  LaunchedEffect(Unit) {
    for (i in 1..20) {
      delay(250.milliseconds)
      count = i
    }
  }
}
```
The README notes that `getValue` and `setValue` imports may need to be added manually.

### 4. Svelte: $effect
Source: https://svelte.dev/docs/svelte/$effect (verbatim text)

- **Tracking:** "When Svelte runs an effect function, it tracks which pieces of state (and derived state) are accessed (unless accessed inside untrack), and re-runs the function when that state later changes."
- **Async reads:** "Values that are read _asynchronously_ — after an `await` or inside a `setTimeout`, for example — will not be tracked."
- **Dependency rule:** an effect "only depends on the values that it read the last time it ran." An effect "only reruns when the object it reads changes, not when a property inside it changes."
- **Timing:** effects run "after the component has been mounted to the DOM, and in a microtask after state changes. Re-runs are batched." They run "after any DOM updates have been applied."
- **$effect.pre:** "runs before DOM updates that are scheduled after it." Otherwise it "works exactly like `$effect`."
- **Teardown:** "An effect can return a _teardown function_ which will run immediately before the effect re-runs." Teardown also runs "when the component is destroyed" or when the parent effect re-runs.
- **When not to use:** "$effect is best considered something of an escape hatch." Avoid it "to synchronise state." Use `$derived` instead, for example `let doubled = $derived(count * 2);`.
- **Infinite loops:** "Generally speaking, you should _not_ update state inside effects, as it will make code more convoluted and will often lead to never-ending update cycles." If you must, "use untrack."
- **untrack:** the page links to `svelte#untrack`, but that reference was not fetched. Its details are unknown to me beyond the "unless accessed inside untrack" note.
- **Other:** effects "only run in the browser", and `$effect.tracking()` returns true inside an effect.

### 5. Ratatui: TEA and component architecture
Sources: https://ratatui.rs/concepts/application-patterns/the-elm-architecture/ and https://ratatui.rs/concepts/application-patterns/component-architecture/ (both verbatim)

**TEA**
- **Parts:** "**Model**: This is your application's state." "**Update**: When there's a change (like user input), the update function takes the current model and the input, and produces a new model."
- **Update returns:** `update` may return `Option<Message>`. The page says "it can also return another `Message`", so the main loop calls `update` again until it gets `None`.
- **Mutability:** the page prefers immutable updates, but says "it would be perfectly valid" to use `fn update(model: &mut Model, msg: Message)`.
- **View:** "It's essential that the view function remains a pure function." `StatefulWidget`s need `&mut` state at render time, so the page allows `view(model: &mut Model, f: &mut Frame)`.
- **Loop (from the full example):** `terminal.draw(|f| view(&mut model, f))`, then `handle_event`, then "Process updates as long as they return a non-None message." The loop runs until `RunningState::Done`.
- **Immediate mode:** the page says "the `view` function is only aware of the area available to draw in at render time." It calls this "a recognized constraint of immediate mode GUIs." The page does not define immediate mode in full.
- **Alternative:** tui-realm is linked as a ratatui framework "based on The Elm Architecture".

**Component architecture**
- **Definition:** "Each component encapsulates its own state, event handlers, and rendering logic."
- **Contrast with TEA:** the page says "This contrasts with Elm's single update function that handles messages for the entire application." Component state is "private to the component, which differs from Elm's global model."
- **Methods (trait sketch):** `init`, `handle_events`, `handle_key_events`, `handle_mouse_events`, `update(&mut self, action: Action) -> Action`, and `render(&mut self, f: &mut Frame, rect: Rect)`.
- **Benefit:** "it incentivizes co-locating the `handle_events`, `update` and `render` functions on a component level."

### URLs read
- https://developer.android.com/develop/ui/compose/side-effects
- https://textual.textualize.io/guide/reactivity/ (truncated, see above)
- https://github.com/JakeWharton/mosaic
- https://svelte.dev/docs/svelte/$effect
- https://ratatui.rs/concepts/application-patterns/the-elm-architecture/
- https://ratatui.rs/concepts/application-patterns/component-architecture/

## Addresses requested

- https://developer.android.com/develop/ui/compose/side-effects
- https://textual.textualize.io/guide/reactivity/
- https://github.com/JakeWharton/mosaic
- https://svelte.dev/docs/svelte/$effect
- https://ratatui.rs/concepts/application-patterns/the-elm-architecture/
- https://ratatui.rs/concepts/application-patterns/component-architecture/
