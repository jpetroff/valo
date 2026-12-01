# Immediate mode, Compose identity and skipping, select, truth values, React memo

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read these and report precise semantics with short quotes and URL per claim; say plainly what is not stated:
1. https://github.com/ocornut/imgui/wiki/About-the-IMGUI-paradigm : definition of immediate mode GUI, who retains state, misconception about redraw.
2. https://medium.com/androiddevelopers/under-the-hood-of-jetpack-compose-part-2-of-2-37b2c20c6cdd : slot table / gap buffer, positional memoization, skipping when parameters equal, recompose scopes. If blocked, https://developer.android.com/develop/ui/compose/lifecycle for call-site identity and skipping rules.
3. https://go.dev/ref/spec#Select_statements : select waits on several cases, one chosen.
4. https://docs.python.org/3/library/stdtypes.html#truth-value-testing : __bool__ coercion.
5. https://react.dev/reference/react/memo : skipping re-render when props unchanged, Object.is, function props break memo.

## Report

Results for the five requests. Quotes are verbatim from the fetched pages unless marked as coming from a model-extracted summary.

1. IMGUI paradigm (https://github.com/ocornut/imgui/wiki/About-the-IMGUI-paradigm, HTTP 200, read in full; page is marked "THIS IS WIP/DRAFT")
- Definition: the page gives no one-line definition. Its working definition is "IMGUI refers to the API: literally the interface between the application and the UI system." It adds that "IMGUI does NOT refer to the implementation."
- Quoted from a Hacker News comment it reproduces: "Immediate mode is a style of API where important state is kept in user code instead of being retained inside the API implementation."
- Who retains state: the application. The page says an IMGUI API "favors the application code owning its data and being the single source of truth for it." It also says the library may keep internal state: "It is perfectly normal for an immediate mode library to retain various types of internal state for efficiency or other reasons."
- Redraw misconceptions. The page lists what IMGUI does not mean: "IMGUI does not mean it needs a continuous loop nor need to refresh continuously." and "IMGUI does not mean that stuff are drawn immediately or looks a certain way." It also says "IMGUI does not mean it needs to refresh all-or-nothing." It names the misconception that IMGUI "are forbidden from retaining any internal state at all."
- Not stated: the page does not give a single canonical definition, and it says the term is contested ("Do we need a definition?" section).

2. Jetpack Compose internals
- Medium article (https://medium.com/androiddevelopers/under-the-hood-of-jetpack-compose-part-2-of-2-37b2c20c6cdd): HTTP 403 Forbidden on fetch. This is a permanent refusal, so I did not retry. Slot table, gap buffer, positional memoization and recompose scopes are therefore unverified from the article.
- Fallback read: https://developer.android.com/develop/ui/compose/lifecycle (HTTP 200).
  - Call site identity: "The instance of a composable in Composition is identified by its call site." and "The Compose compiler considers each call site as distinct."
  - Same call site, repeated calls: "the execution order is used in addition to the call site in order to keep the instances distinct." This is the closest match to positional memoization on this page.
  - Keys: "Use the key composable to help Compose identify composable instances in Composition."
  - Skipping eligibility: a composable is eligible "unless" it has "a non-Unit return type", is annotated "@NonRestartableComposable" or "@NonSkippableComposable", or has "A required parameter is of a non-stable type".
  - Skip rule: "Compose skips the recomposition of a composable if all the inputs are stable and haven't changed. The comparison uses the equals method."
  - Stability: "All function types (lambdas)" and strings are treated as stable. Interfaces are "generally treated as not stable" unless marked "@Stable".
  - Not stated on this page: slot table, gap buffer, and "recompose scope" as a term. Those names do not appear in the text I read.

3. Go select (https://go.dev/ref/spec#Select_statements). The Select section sits in the last part of the page, which I read only through a model-extracted summary. The verbatim text was not seen, so treat these as paraphrase-level quotes from the summary.
- "If one or more of the communications can proceed, a single one that can proceed is chosen via a uniform pseudo-random selection."
- "Otherwise, if there is a default case, that case is chosen."
- "If there is no default case, the "select" statement blocks until at least one of the communications can proceed."
- Evaluation: "For all the cases in the statement, the channel operands of receive operations and the channel and right-hand-side expressions of send statements are evaluated exactly once, in source order, upon entering the "select" statement."
- "There can be at most one default case and it may appear anywhere in the list of cases."

4. Python truth value testing (https://docs.python.org/3/library/stdtypes.html#truth-value-testing, read verbatim)
- Default: "By default, an object is considered true unless its class defines either a __bool__() method that returns False or a __len__() method that returns zero, when called with the object."
- Exceptions: "If one of the methods raises an exception when called, the exception is propagated and the object does not have a truth value."
- Built-in false values, per the page: "constants defined to be false: None and False", "zero of any numeric type", "empty sequences and collections".
- Boolean operators: "Important exception: the Boolean operations or and and always return one of their operands."
- Not stated: the page does not describe __bool__ lookup rules beyond the sentence above. The __bool__ vs __len__ precedence is not stated in this section.

5. React memo (https://react.dev/reference/react/memo, read verbatim)
- Skipping: "memo lets you skip re-rendering a component when its props are unchanged." It also says "memoization is a performance optimization, not a guarantee."
- Comparison: "By default, React will compare each prop with Object.is." Also "Note that Object.is(3, 3) is true, but Object.is({}, {}) is false."
- Functions and objects: "if you create a new function when rendering the parent component, React will consider it to have changed even if the function has the same definition."
- Custom comparator: "If you provide a custom arePropsEqual implementation, you must compare every prop, including functions."
- Object-valued props: "memo is completely useless if the props passed to your component are always different, such as if you pass an object or a plain function defined during rendering."
- Not stated: the page does not say what happens to hook state under memo (it says state changes still re-render).

Pages read: https://github.com/ocornut/imgui/wiki/About-the-IMGUI-paradigm; https://developer.android.com/develop/ui/compose/lifecycle; https://go.dev/ref/spec#Select_statements (read through an offset of 139950 plus summary); https://docs.python.org/3/library/stdtypes.html#truth-value-testing; https://react.dev/reference/react/memo. Not read: https://medium.com/androiddevelopers/under-the-hood-of-jetpack-compose-part-2-of-2-37b2c20c6cdd (403, permanent).

## Addresses requested

- https://github.com/ocornut/imgui/wiki/About-the-IMGUI-paradigm
- https://medium.com/androiddevelopers/under-the-hood-of-jetpack-compose-part-2-of-2-37b2c20c6cdd
- https://go.dev/ref/spec#Select_statements
- https://docs.python.org/3/library/stdtypes.html#truth-value-testing
- https://react.dev/reference/react/memo
- https://developer.android.com/develop/ui/compose/lifecycle
