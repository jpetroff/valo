# Algebraic effects, React as re-execution, XState, re-frame, Brick, glitches

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read these pages (skip any that fail) and report precise semantics with short exact quotes and the URL for each claim:
1. https://overreacted.io/algebraic-effects-for-the-rest-of-us/ : relevance to dependency reads as effects.
2. https://acko.net/blog/react-the-missing-parts/ : React as incremental re-execution; state order; use.gpu Live.
3. https://stately.ai/docs/machines and https://stately.ai/docs/invoke : entry/exit, invoke lifetime cancelled on state exit.
4. https://clojure.org/reference/refs or https://day8.github.io/re-frame/a-loop/ : re-frame six dominoes, effects as data, subscriptions graph. Also https://day8.github.io/re-frame/EffectfulHandlers/ .
5. https://hackage.haskell.org/package/brick or https://github.com/jtdaugherty/brick/blob/master/docs/guide.rst : appDraw pure function, appHandleEvent, BChan custom events.
6. https://tla.msr-inria.inria.fr or https://www.hyperfiddle.net (Electric Clojure) : reactive language, `e/watch`, how function re-runs at expression granularity; also https://en.wikipedia.org/wiki/Reactive_programming section on glitches.

## Report

### Report

Pages that failed are noted under each item. Quotes come from non-preapproved sources and stay under 125 characters.

#### 1. Algebraic effects (overreacted.io)
URL read: https://overreacted.io/algebraic-effects-for-the-rest-of-us/

- **Semantics:** "Instead of throwing an error, we _perform an effect_." A `handle` block is found up the call stack, and `resume with` "lets us jump back to where we performed the effect, and pass something back to it".
- **Resumption:** `resume` can happen later, e.g. inside a `setTimeout`. The article calls it "a one-shot delimited continuation".
- **Relevance to dependency reads:** the article does not discuss reactive dependency tracking. Its closest claim is that you "can think of `useState()` as of being a `perform State()` effect which is handled by React."
- **Suspense:** the article says `movieCache.read(id)` throws a Promise and React retries later. It adds: "This isn't an algebraic effect per se, even though this trick was inspired by them."
- **Caveat:** the article says the syntax is made up, and that algebraic effects are "a research programming language feature."

#### 2. React as incremental re-execution (acko.net)
URL read: https://acko.net/blog/react-the-missing-parts/ (published 2022-02-05)

- **Premise:** "React is shaped like an incremental, resumable effect system." The author builds "Live", a React-like runtime with "props, state and hooks", but with no HTML rendering.
- **State order:** "Hooks can have a state, which is associated anonymously with each hook." Hence "you need to make the exact same calls each time, otherwise they would get the wrong state."
- **Conditionals:** the article proposes `useNo...` hooks that "skip ahead by 1 hook" so hooks can sit inside `if`. It notes a `useNo...` call "will have to run clean-up for the previous not-no-hook."
- **Effects:** "The Effect-analog in React are the Components themselves." The author says "I am not talking about the React `useEffect` hook."
- **Live's use:** "Live still has no `useEffect` at all." It uses `useResource`, a `useMemo` with disposal.
- **Yeet:** values flow child-to-parent and are reduced at the closing tag, described as a "long-range `yield`".
- **use.gpu Live:** the article links the Live source at https://gitlab.com/unconed/use.gpu. I did not fetch it.

#### 3. Stately / XState entry, exit and invoke
URLs read: https://stately.ai/docs/machines and https://stately.ai/docs/invoke

- **Entry and exit (machines page):** the page shows `entry: { type: 'doSomething' }` but does not describe entry/exit ordering. Actions are "fire-and-forget side-effects." I could not confirm exit semantics from this page.
- **Invoke lifetime:** "The invoked actor will start when the state is entered, and stop when the state is exited."
- **Lifecycle:** "They are created and started when the state is entered, and stopped when the state is exited."
- **Eventless transitions:** "If a state is entered and then immediately exited... then no actors will be invoked on that state."
- **Re-entry:** a transition to the same parent or a child does not stop the parent's invoked actors. A transition with `reenter: true` does stop them.
- **Promises:** "If the state where the invoked promise is active is exited before the promise settles, the result of the promise is discarded."
- **Root invoke:** actors on the root "will be active for the lifetime of their parent machine actor."

#### 4. re-frame (day8.github.io)
URLs read: https://day8.github.io/re-frame/a-loop/, https://day8.github.io/re-frame/EffectfulHandlers/, https://day8.github.io/re-frame/subscriptions/

- **Six dominoes:** "Each iteration of the re-frame loop has 6 stages." In order: event dispatch, event handling, effect handling, query, view, DOM.
- **Domino 4:** "a novel and efficient de-duplicated `Signal Graph`" that runs query functions on app state.
- **Domino 5:** view functions "automatically re-run in response to changes in the Signal Graph."
- **Domino 6:** "handled for you by Reagent/React."
- **Effects as data:** "a pure function which **returns a description of the side-effects required**." A `reg-event-fx` handler returns a map with `:db` for "a change to application state" and `:dispatch` for "a further event."
- **Effects and coeffects:** effects are "what your event handler does to the world"; coeffects are "the data your event handler requires from the world."
- **Log replay:** "the value in app-db is the result of performing a reduce over the entire collection of events."
- **Subscriptions graph:** `app-db` is "at the root of a Directed Acyclic Graph (DAG) called the Signal Graph." Nodes are pure functions, and "a handler's output is different to the 'last time' it ran" before propagating.
- **Registration:** "Registering a handler only says how to create a Signal Graph node when and if it is needed."
- **Layers:** layer 2 extractors take data from `app-db`, and layer 3 materialized views take data from other subscriptions.
- **reg-sub:** signals function, then computation function, e.g. `:<- [:a]`.

#### 5. Brick (Haskell TUI)
- **GitHub guide:** https://github.com/jtdaugherty/brick/blob/master/docs/guide.rst returned HTTP 503 twice, so I could not read `appDraw`, `appHandleEvent` or `BChan` from it.
- **Hackage:** https://hackage.haskell.org/package/brick (HTTP 200) has only the README. It says: "you write a pure function that describes how your user interface should be drawn based on your current application state."
- **Event handling:** the README says "you provide a state transformation function to handle events." It does not give the `appHandleEvent` type or describe `BChan`.
- **Status:** the guide content is still unverified. Retrying later may work.

#### 6. Electric Clojure, TLA+ and glitches
- **Hyperfiddle:** https://www.hyperfiddle.net (HTTP 200) describes the company's platform. It does not mention `e/watch` or expression-level re-runs. It calls Hyperfiddle "a Clojure SDK" and mentions "the Electric protocol" in passing. The Electric semantics are not confirmed.
- **TLA+:** I did not fetch https://tla.msr-inria.inria.fr. TLA+ is a specification language, not a reactive language, so it may be the wrong link.
- **Wikipedia glitches:** https://en.wikipedia.org/wiki/Reactive_programming has a "Glitches" section in the verbatim text. It gives the example `t = seconds + 1` and `g = (t > seconds)`, and says "This is called a _glitch_." Its fix: "This is usually achieved by topologically sorting expressions and updating values in topological order."
- **Trade-off:** that same section says topological ordering "can, however, have performance implications." The tool's model summary claimed the glitch section was missing. The verbatim text shows otherwise, so I relied on the verbatim text.

## Addresses requested

- https://overreacted.io/algebraic-effects-for-the-rest-of-us/
- https://acko.net/blog/react-the-missing-parts/
- https://stately.ai/docs/machines
- https://stately.ai/docs/invoke
- https://day8.github.io/re-frame/a-loop/
- https://day8.github.io/re-frame/EffectfulHandlers/
- https://github.com/jtdaugherty/brick/blob/master/docs/guide.rst
- https://www.hyperfiddle.net
- https://en.wikipedia.org/wiki/Reactive_programming
- https://day8.github.io/re-frame/subscriptions/
- https://hackage.haskell.org/package/brick
