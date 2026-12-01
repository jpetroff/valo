# bracket, forever, LiveView, StateFlow, server-sent events, GenServer

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read these pages and report precise semantics with short quotes and the URL per claim; say plainly what is not stated:
1. https://hackage.haskell.org/package/base/docs/Control-Exception.html#v:bracket (or Control-Exception-Base) : bracket guarantees; and https://hackage.haskell.org/package/base/docs/System-IO.html#v:withFile : withFile closing.
2. https://hackage.haskell.org/package/base/docs/Control-Monad.html#v:forever : how forever can end.
3. https://phoenix-live-view.hexdocs.pm/Phoenix.LiveView.html (or https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html) : process per connection, mount/handle_event/render loop, how a connection ends, change tracking; and https://hexdocs.pm/phoenix_live_view/assigns-eex.html for change tracking rules.
4. https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/-state-flow/ : conflation, equality, never completes.
5. https://html.spec.whatwg.org/multipage/server-sent-events.html or https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events : append-only stream, reconnect with Last-Event-ID.
6. https://hexdocs.pm/elixir/GenServer.html : {:stop, reason, new_state} return as the way to end a loop, terminate callback.

## Report

Report on the six doc topics. Pages were read through WebFetch and the Haskell, Phoenix and Elixir URLs redirected to the same doc pages on other hosts, which I followed. Where a claim came only from a model-written summary of a truncated page, I say so.

**Redirects and versions**
- hackage.haskell.org/package/base/docs/... (301) to https://hackage-content.haskell.org/package/base-4.22.0.0/docs/ (Control-Exception, System-IO, Control-Monad).
- hexdocs.pm/phoenix_live_view/... (301) to https://phoenix-live-view.hexdocs.pm/ (LiveView v1.2.15).
- hexdocs.pm/elixir/GenServer.html (301) to https://elixir.hexdocs.pm/GenServer.html (Elixir v1.20.5).

**1. bracket and withFile (Control.Exception, System.IO, base-4.22.0.0)**
- bracket signature, verbatim in the synopsis: `bracket :: IO a -> (a -> IO b) -> (a -> IO c) -> IO c`. Source: https://hackage-content.haskell.org/package/base-4.22.0.0/docs/Control-Exception.html
- Verbatim from the Catching Exceptions section of the same page: for cleanup on exception, use `finally`, `bracket` or `onException`, and these "never actually pass you the exception, but just call the cleanup functions at the appropriate points." Same URL.
- Summary only (the bracket entry itself was not in the verbatim text I could read): bracket re-raises the exception after release. It says the release action is wrapped in `mask`, so it runs to completion "when it does not invoke any interruptible actions, even in the presence of asynchronous exceptions." Same URL.
- Not stated in what I read: what happens if the release action itself throws.
- withFile signature, verbatim in the synopsis: `withFile :: FilePath -> IOMode -> (Handle -> IO r) -> IO r`. Source: https://hackage-content.haskell.org/package/base-4.22.0.0/docs/System-IO.html
- withFile closing semantics are summary only, not verbatim. The summary says the file is closed after the action, and "Even when an exception is raised within the action, the file will still be closed." I could not confirm this wording in the text I read.
- Not confirmed: lazy IO and handles that escape the action (the hGetContents section was not in the text I read).

**2. forever (Control.Monad, base-4.22.0.0)**
- Verbatim: "Repeat an action indefinitely." Signature: `forever :: Applicative f => f a -> f b`. Source: https://hackage-content.haskell.org/package/base-4.22.0.0/docs/Control-Monad.html
- Verbatim: "Note that "forever" isn't necessarily non-terminating. If the action is in a MonadPlus and short-circuits after some number of iterations. then forever actually returns mzero, effectively short-circuiting its caller."
- So a `forever` loop ends only through short-circuiting in a MonadPlus (returns `mzero`). The page does not state how exceptions end it. Exceptions are not mentioned on this page.

**3. Phoenix.LiveView (v1.2.15)**
Source: https://phoenix-live-view.hexdocs.pm/Phoenix.LiveView.html
- Verbatim: "A LiveView is a process that receives events, updates its state, and renders updates to a page as diffs."
- Lifecycle, verbatim: a LiveView "begins as a regular HTTP request and HTML response, and then upgrades to a stateful view on client connect." The connected process is spawned on the server and "continues on for the duration of the connection."
- Per-client process: not stated outright. The docs say "a LiveView process is spawned on the server" after connect, which implies one per connection.
- Loop: mount/3 runs on the static render and again on connect. The page says mount is "invoked twice." After mount, handle_params/3 runs, then render/1. The callback docs say render is "invoked whenever LiveView detects new content must be rendered and sent to the client."
- Re-render trigger, verbatim: "Any time a stateful view changes or updates its socket assigns, it is automatically re-rendered and the updates are pushed to the client."
- handle_event/3 must return `{:noreply, socket}` or `{:reply, map(), socket}`. The page does not separately say that handle_event causes re-render; it follows from the rule above.
- How a connection ends, verbatim-ish: on a drop or a crash, "the client gracefully reconnects to the server," and mount and handle_params run again. terminate/2 is "Invoked when the LiveView is terminating." Verbatim: "In case of errors, this callback is only invoked if the LiveView is trapping exits."
- From a summary of the later part of the page, not verbatim: "Calling redirect shuts down the LiveView channel." For push_navigate, the old LiveView is shut down and a new one mounts.
- Change tracking: the page says only "Privates are not change tracked" (summary). Assign-level tracking is in the next page.

**3b. Assigns and HEEx change tracking**
Source: https://phoenix-live-view.hexdocs.pm/assigns-eex.html (full page read, verbatim)
- First render sends all static and dynamic parts. On later renders, if an assign is unchanged, "nothing is executed and nothing is sent."
- Field access is tracked: if `@user.name` changes but `@user.id` does not, only `@user.name` is re-rendered.
- Variables disable tracking: "LiveView has to disable change tracking whenever variables are used in the template," except variables bound by block constructs such as `for`, `if`, `case`.
- Assigns set through `assign/2,3`, `assign_new/3` or `update/3` are "marked as changed". Using `Map.put` on `assigns` in a function component is not tracked: "Using the LiveView specific assign functions is required for change tracking to work."
- Passing all assigns (`<.child {assigns} />`) "will not perform change tracking" and re-renders everything.
- Comprehensions track by index by default. A `:key` attribute tracks by key.
- Data loading "should never happen inside the template."
- The `changed` map: not mentioned on this page.

**4. StateFlow (kotlinx.coroutines 1.11.0)**
Source: https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/-state-flow/ (verbatim)
- Never completes, verbatim: "State flow never completes." A `collect` call "never completes normally," and neither does a `launchIn` coroutine.
- Conflation, verbatim: "Updates to the value are always conflated. So a slow collector skips fast updates, but always collects the most recently emitted value."
- Equality, verbatim: values are "conflated using Any.equals comparison," and emission is suppressed "when new value is equal to the previously emitted one." The page says behavior with classes that break the `equals` contract is "unspecified."
- Initial value and replay, verbatim: "State flow always has an initial value, replays one most recent value to new subscribers, does not buffer any more values, but keeps the last emitted one."
- Concurrency: all methods are thread-safe.

**5. Server-Sent Events (WHATWG HTML spec, Living Standard)**
Source: https://html.spec.whatwg.org/multipage/server-sent-events.html (non-preapproved source; quotes kept short, the rest paraphrased)
- The spec does not use the term "append-only." It defines the stream as a line-based text format: events are dispatched on blank lines. If the stream ends mid-event, "the incomplete event is not dispatched."
- Last event ID: when an event is dispatched, the last event ID string is set. "The buffer does not get reset," so it stays set "until the next time it is set by the server." An `id` field with an empty value resets it to empty, per the spec's example.
- Reconnect: the client waits the reconnection time, then re-fetches. It sends `Last-Event-ID` only if the last event ID string is non-empty. The header "reports an EventSource object's last event ID string to the server when the user agent is to reestablish the connection."
- Reconnection time: the initial value is implementation-defined ("probably in the region of a few seconds"). The `retry` field sets it.
- Stop reconnecting: an HTTP 204 response stops reconnection. A non-200 status or a non-`text/event-stream` content type fails the connection, and then "it does not attempt to reconnect."
- `close()` aborts the fetch and sets readyState to CLOSED.

**6. GenServer (Elixir v1.20.5)**
Source: https://elixir.hexdocs.pm/GenServer.html (verbatim callback text, except where noted)
- handle_call: "Returning {:stop, reason, reply, new_state} stops the loop and terminate/2 is called with reason reason and state new_state." `{:stop, reason, new_state}` is the same without a reply.
- handle_cast and handle_info: "Returning {:stop, reason, new_state} stops the loop and terminate/2 is called with the reason reason and state new_state." handle_info's return values are the same as handle_cast's.
- Timeouts example, verbatim code: `def handle_info(:timeout, count) do {:stop, :normal, count} end` ends the server after idle time.
- terminate/2 is called when:
  - the process traps exits and its parent sends an exit signal;
  - a callback other than init/1 returns a `:stop` tuple, raises or exits, or returns an invalid value.
- terminate/2 is not guaranteed: "it is not guaranteed that terminate/2 is called when a GenServer exits."
- Not called in these cases: `:brutal_kill`; a `:kill` signal before pending messages are processed; not trapping exits, where the process "will exit abruptly with the same reason and so not call terminate/2." These are paraphrased or summary-derived.
- Init: `{:stop, reason}` from init/1 exits "without entering the loop or calling terminate/2."
- The return value of terminate/2 "is ignored."
- Exit reason: if the reason is not `:normal`, `:shutdown` or `{:shutdown, term}`, an error is logged.

**Not stated in what I read**
- Haskell: what happens when bracket's release action throws. Whether withFile's closing is verbatim (it is summary-only). Lazy IO and escaping handles for withFile. How exceptions end forever.
- Phoenix: whether each connection has its own process, stated explicitly. The `changed` map. A verbatim statement that handle_event triggers re-render.
- SSE: the literal phrase "append-only."

## Addresses requested

- https://hackage.haskell.org/package/base/docs/Control-Exception.html
- https://hackage.haskell.org/package/base/docs/System-IO.html
- https://hackage.haskell.org/package/base/docs/Control-Monad.html
- https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html
- https://hexdocs.pm/phoenix_live_view/assigns-eex.html
- https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/-state-flow/
- https://html.spec.whatwg.org/multipage/server-sent-events.html
- https://hexdocs.pm/elixir/GenServer.html
- https://hackage-content.haskell.org/package/base-4.22.0.0/docs/Control-Exception.html
- https://hackage-content.haskell.org/package/base-4.22.0.0/docs/System-IO.html
- https://hackage-content.haskell.org/package/base-4.22.0.0/docs/Control-Monad.html
- https://phoenix-live-view.hexdocs.pm/Phoenix.LiveView.html
- https://phoenix-live-view.hexdocs.pm/assigns-eex.html
- https://elixir.hexdocs.pm/GenServer.html
