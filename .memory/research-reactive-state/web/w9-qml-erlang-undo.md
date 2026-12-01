# QML signals, Erlang receive, gen_statem, VB.NET Handles, Redux undo

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read these pages and answer with short exact quotes plus the URL for each answer; say clearly if a page could not be read.
1. QML: https://doc.qt.io/qt-6/qtqml-syntax-signals.html — how signals are declared on a type, `on<Signal>` handlers, property-change handlers `on<Property>Changed`, the Connections type, is a property change signal emitted when the value is equal?
2. Erlang receive: https://www.erlang.org/doc/system/expressions.html#receive — clauses tried in order, message not matching stays in mailbox, `after` timeout.
3. Erlang gen_statem: https://www.erlang.org/doc/apps/stdlib/gen_statem.html — state functions / handle_event returning next_state, state enter calls, state timeouts, terminate callback.
4. VB.NET: https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/modifiers/withevents and .../statements/handles-clause — class declares Event, variable WithEvents, method `Handles obj.Event`.
5. Redux undo history: https://redux.js.org/usage/implementing-undo-history — the past/present/future data shape, what happens to future on new action, ignoring unchanged state, memory remark.

## Report

All five pages were read (HTTP 200). Quotes are short and verbatim from the fetched text. Nothing was fetched beyond the five URLs.

**1. QML signals**: https://doc.qt.io/qt-6/qtqml-syntax-signals.html
- Declaration: "Signals can be added to custom QML types through the `signal` keyword." Syntax given: "signal <name>[([<parameter name> : <type>[, ...]])]"
- `on<Signal>`: "the object definition should declare a signal handler named _on<Signal>_, where _<Signal>_ is the name of the signal, with the first letter capitalized."
- Property change: "A signal is automatically emitted when the value of a QML property changes." Handler form: "_on<Property>Changed_".
- Connections: "the `QtQuick` module provides the Connections type for connecting to signals of arbitrary objects." Its `target` property selects the object.
- Equality question: NOT ANSWERED on this page. The page says only that a signal is emitted "when the value of a QML property changes". It has no text on whether an equal-value assignment emits it. I did not fill this from memory. A different Qt page (for example the property or QML reference) would be needed.

**2. Erlang receive**: https://www.erlang.org/doc/system/expressions.html#receive
- Clause order: "The patterns in the clauses are matched against a message from top to bottom."
- Unmatched messages: "All other messages in the message queue remain unchanged." Also "`receive` never fails. The execution is suspended, possibly indefinitely, until a message arrives".
- After: "`receive...after` works exactly as `receive`, except that if no matching message has arrived within `ExprT` milliseconds, then `BodyT` is evaluated instead." "`ExprT` is to evaluate to an integer, or the atom `infinity`." "With a zero value, the timeout occurs immediately if there is no matching message in the message queue."
- Note: the page is long and was split. The tool's model summary of the second half wrongly said this page has no `receive` section. The receive text is in the verbatim part of the page, and the quotes above come from there.

**3. gen_statem**: https://www.erlang.org/doc/apps/stdlib/gen_statem.html
- state_functions: "the state must be an atom and is used as the _state callback_ name". Also: "Note the fact that the callback function Module:terminate/3 makes the state name `terminate` unusable in this mode."
- handle_event_function: "the state can be any term and the _state callback_ name is `Module:handle_event/4`".
- Returning next_state: "`{next_state, NextState, NewData [, Actions]}` - The `gen_statem` does a _state transition_ to `NextState`". "If `NextState =/= CurrentState` the _state transition_ is a _state change_."
- State enter calls: "The `gen_statem` engine can automatically make a special call to the _state callback_ whenever a new state is entered".
- State timeouts: the verbatim text covers only event timeouts ("Any event that arrives cancels this time-out."). A state-timeout rule, "A _state change_ cancels this timer, if it is running.", came only from the tool's model summary of the later part of the page. Treat it as unverified.
- terminate/3: the callback table lists "Callback failure -----> Module:terminate/3". The page says "This function is called by a gen_statem when it is about to terminate." That sentence is also from the model summary. A callback that fails or returns a bad value makes the process terminate: "If a callback function fails or returns a bad value, the `gen_statem` terminates."

**4. VB.NET WithEvents**: https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/modifiers/withevents
- "Specifies that one or more declared member variables refer to an instance of a class that can raise events."
- "When a variable is defined using `WithEvents`, you can declaratively specify that a method handles the variable's events using the `Handles` keyword."
- "You can use `WithEvents` only at class or module level."
- Element type: "you cannot declare them as `Object`". Example: `Dim WithEvents app As Application`.

**4b. VB.NET Handles clause**: https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/statements/handles-clause
- Syntax: `proceduredeclaration Handles eventlist`.
- "The events must be raised by either the base class for the current class, or by an object declared using the `WithEvents` keyword."
- Example 1 declares `WithEvents Obj As New Class1` in `ContainerClass`. The nested `Class1` contains `Public Event Ev_Event()`. The handler is `Sub EventHandler() Handles Obj.Ev_Event`.
- The page does not state the "declared in a class" requirement as a standalone rule. The example shows it.

**5. Redux undo history**: https://redux.js.org/usage/implementing-undo-history
- Shape: "In general, it looks like this:" followed by `{ past: Array<T>, present: T, future: Array<T> }`.
- New action: "Insert the `present` at the end of the `past`." "Set the `present` to the new state after handling the action." "Clear the `future`."
- Undo: "Remove the _last_ element from the `past`." Redo: "Remove the _first_ element from the `future`."
- Unchanged state: the page has no prose on this. The only evidence is the code in the second reducer: `if (present === newPresent) { return state }`. It returns the same state object, so no history entry is added.
- Memory: the page has NO remark on memory usage. Nothing to quote.
- Note: an info box says the redux-undo repository "was archived in January 2026". It points to `history-adapter` as an alternative.

## Addresses requested

- https://doc.qt.io/qt-6/qtqml-syntax-signals.html
- https://www.erlang.org/doc/system/expressions.html#receive
- https://www.erlang.org/doc/apps/stdlib/gen_statem.html
- https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/modifiers/withevents
- https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/statements/handles-clause
- https://redux.js.org/usage/implementing-undo-history
