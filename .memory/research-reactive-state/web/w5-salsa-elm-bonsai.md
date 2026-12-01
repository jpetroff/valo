# Salsa, Elm subscriptions and http, Bonsai terminal

Web reading by a subagent, 2026-11-29, recorded as returned (headings one level lower). "Summary" in it = the fetch tool's summary, not read word for word.

## Task

Read and report precise semantics with short quotes and URL per claim (say plainly what a page does not state):
1. https://salsa-rs.github.io/salsa/reference/algorithm.html : red-green validation, dependency order re-check, backdating (equal value cutoff), revisions.
2. https://guide.elm-lang.org/effects/time and https://guide.elm-lang.org/effects/http : subscriptions as function of model (Model -> Sub Msg), Cmd returned from update, results as messages.
3. https://docs.solidjs.com/v2/reference/reactivity/create-effect : compute phase vs effect phase, cleanup.
4. https://github.com/janestreet/bonsai_term or https://github.com/janestreet/bonsai : what it is, state machines, terminal.

## Report

Report on the four sources. Pages were non-preapproved, so quotes are kept short and paraphrase is marked. Fetched URLs: salsa-rs.github.io/salsa/reference/algorithm.html, guide.elm-lang.org/effects/time, guide.elm-lang.org/effects/http, github.com/janestreet/bonsai_term. The Solid URL failed (404, see item 3).

1. Salsa red-green algorithm (https://salsa-rs.github.io/salsa/reference/algorithm.html)
- Revisions: "The Salsa database always tracks a single revision. Each time you set an input, the revision is incremented." Inputs also record the revision in which they last changed.
- Red-green / re-check: when a tracked function is invoked in a new revision, Salsa "check[s] whether any of the inputs to this function have changed in that new revision. If not, we can just return our cached value." If they have changed "(or may have changed)", the function re-executes. Each result records the other tracked functions it depends on and the revisions when their values last changed.
- Dependency order: the page says that when a dependency changed, the dependent is re-executed. Its backdating example lists "First re-execute parse_module, since its input changed." It does NOT give a formal, general statement of the order in which dependencies are checked (for example, a recursive walk in dependency order). It also does not use the term "red-green" in a formal definition beyond naming the algorithm.
- Backdating (equal-value cutoff): "If it's the same as last time, we can backdate the result, meaning that we say that, even though the inputs changed, the output didn't." The example is a parse whose AST is unchanged after a comment is added.
- Durability (same page): per-durability revision tracking lets Salsa skip edge-by-edge traversal when only low-durability inputs changed and the function depends only on high-durability inputs.
- Not stated: the page does not spell out the exact validation algorithm in pseudocode, the handling of cycles, or the eviction policy. It links to a "maybe changed after" page and a "Derived queries flowchart" that I did not fetch.

2a. Elm time subscriptions (https://guide.elm-lang.org/effects/time)
- Signature: "subscriptions : Model -> Sub Msg", with the body "Time.every 1000 Tick". The page describes subscriptions as a function of the model: "It lets you look at the Model and decide if you want to subscribe to certain information."
- Messages: "A function that turns the current time into a Msg. So every second, the current time is going to turn into a Tick <time> for our update function."
- Commands from init: the page uses "Task.perform AdjustTimeZone Time.here" as a command. It is not a subscription.
- Not stated: the page does not say explicitly that subscriptions are re-evaluated after each update or how the runtime diffs them. It only states the function shape.

2b. Elm HTTP (https://guide.elm-lang.org/effects/http)
- Cmd from update: "we are also producing some command of what we want to do immediately." In update: "we are also free to issue new commands." update has type "update : Msg -> Model -> (Model, Cmd Msg)".
- Results as messages: "when we get a response, it should be turned into a GotText message". The Msg type is "GotText (Result Http.Error String)". Example values are "GotText (Ok ...)", "GotText (Err Http.NetworkError)", and "GotText (Err (Http.BadStatus 404))".
- The command's result arrives later as a message: "That command will eventually produce a Msg that gets fed into the update function."
- Not stated: the page does not describe the runtime's scheduling, cancellation, or retries (it says retries are possible in principle, "retry the request ... if we got a timeout", but does not implement them).

3. SolidJS create-effect (https://docs.solidjs.com/v2/reference/reactivity/create-effect)
- The fetch returned HTTP 404 Not Found. The body was not retrieved. This is a permanent failure, so requesting the URL again would fail the same way. I did not try variants.
- Compute vs effect phase and cleanup timing: NOT REPORTED. I have no content for this page. Information from the page cannot be given without another source.

4. Jane Street bonsai_term (https://github.com/janestreet/bonsai_term)
- What it is: "Bonsai_term is a library that lets you write Terminal UIs (TUIs) using OCaml. It uses the same programming model as the bonsai_web library."
- Build requirement: it uses OxCaml; install via opam with "opam install bonsai_term". The repo is MIT-licensed (about 236 stars on the fetch date). Related repos are bonsai_term_examples, bonsai_term_components, and bonsai_term_test.
- State machines: the README does not describe the state model, actions, or a state-machine API in detail. It says the "effect / state-fulness" and incrementality concepts from bonsai_web "should transfer" to bonsai_term, and points to bonsai_web docs (github.com/janestreet/bonsai_web docs/guide/00-introduction.md), which I did NOT fetch.
- API details: the README points to src/bonsai_term.mli as the place to learn the API. I did not fetch it, so the concrete API is unknown to me.
- Terminal: the page confirms the TUI purpose and shows demos (hello world, text box, clock, and others). It does not describe the terminal backend or rendering model.
- The Bonsai main repo (github.com/janestreet/bonsai) was not fetched since bonsai_term already answered the question.

Final URLs actually read: https://salsa-rs.github.io/salsa/reference/algorithm.html ; https://guide.elm-lang.org/effects/time ; https://guide.elm-lang.org/effects/http ; https://github.com/janestreet/bonsai_term. Failed: https://docs.solidjs.com/v2/reference/reactivity/create-effect (404).

## Addresses requested

- https://salsa-rs.github.io/salsa/reference/algorithm.html
- https://guide.elm-lang.org/effects/time
- https://guide.elm-lang.org/effects/http
- https://docs.solidjs.com/v2/reference/reactivity/create-effect
- https://github.com/janestreet/bonsai_term
