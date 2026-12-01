# Research: stateful context objects and `with` blocks

Background reading for [considerations-reactive-state.md](../considerations-reactive-state.md) (revision 5). That note has the proposal and the 20 open decisions (§11); S33 in
[decisions-syntax.md](../decisions-syntax.md) has what is locked. This folder keeps what the 15 research subagents returned, with an analysis and a reading list per topic.
Topic closed for now on 2026-12-01: nothing is implemented, all syntax except L1–L7 is PROVISIONAL.

| Topic | Analysis | Report | Web record |
|---|---|---|---|
| 1 Context passing | [§1](#1-context-passing) | [01-context](reports/01-context.md) | in the report |
| 2 Caching, io, marks | [§2](#2-caching-io-marks) | [02-cache-changes](reports/02-cache-changes.md) | in the report |
| 3 Recalculation | [§3](#3-recalculation) | [03-recalculation](reports/03-recalculation.md) | in the report |
| 4 State initialization | [§4](#4-state-initialization) | [04-init](reports/04-init.md) | in the report |
| 5 Interfaces | [§5](#5-interfaces) | [05-interfaces](reports/05-interfaces.md) | in the report |
| 6 Contradictions and gaps | [§6](#6-contradictions-and-gaps) | [06-review](reports/06-review.md) | none (no web reading) |
| 7 Reactivity models | [§7](#7-reactivity-models) | – | [w1](web/w1-signals-react.md) [w3](web/w3-language-reactivity.md) [w4](web/w4-elm-mobx-riverpod.md) [w5](web/w5-salsa-elm-bonsai.md) [w7](web/w7-imgui-slots-select.md) |
| 8 Terminal UI and effects | [§8](#8-terminal-ui-and-effects) | – | [w2](web/w2-tui-effects.md) [w3](web/w3-language-reactivity.md) [w5](web/w5-salsa-elm-bonsai.md) |
| 9 Blocks, loops, lifetimes, undo | [§9](#9-blocks-loops-lifetimes-undo) | – | [w6](web/w6-loops-streams.md) [w8](web/w8-ceu-trio-with.md) [w9](web/w9-qml-erlang-undo.md) |

How to read it
- The reports are **verbatim** (only temporary paths were shortened), and each ends with the summary its subagent returned. They were written one after another, so **later ones correct earlier ones**:
  6 corrects 1–5, and the note disagrees with 6 in places (its §11, marked `*`). Where they differ, the note is current.
- "The note §…" inside reports 1–6 means revision 4, kept as [00-note-rev4](reports/00-note-rev4.md). Also kept: the [common brief](reports/00-brief.md) and the [running summary](reports/00-running-summary.md) between passes.
- `p1/…` to `p6/…` in the reports are in `runs/`; `runs/v/` holds the coordinator's own re-runs. Run the Python models from inside their folder (`cd runs/p3 && python3 scenarios.py`).
  On 2026-12-01 all ten models ran again; the eight with a saved output gave the same output. Downloaded pages are not kept.
- Evidence words: *read* = that part of the page was read · *part* = only some of it · *search* / *summary* = only a search result or a tool's summary. The coordinator did not read the web sources again.
- **★** = start here. Every link answered on 2026-12-01 (HTTP 200); that the text still says the same was not checked. Links to a source repository follow its main branch and may move.

---

## 1. Context passing

**Question.** Functions called inside a `with` need its objects. Declared away from the signature, or passed as a parameter through every function?

**Finding.** Both, for different functions. A cached function that reads something outside its key shows old results, so it can only take parameters. What is never cached (arms, drawing, handlers) may use context.

| | explicit parameters | declared `@needs` | inferred |
|---|---|---|---|
| Mentions that only pass context on (5 functions) | 15 | 5 | 0 |
| A new context at the leaf | 6 places | 1 line | 0 |
| What a function depends on | signature | line above it | all bodies below it |
| What a call depends on | visible | hover only | nowhere |

**Analysis**
- Every statically checked design ends with a *visible requirement*; Kotlin and Scala fill it where a function is mentioned. That is why `map(xs, row)` can keep its type (S32).
- Every UI framework ends with "context at the top, plain values into memoised children". React says it literally.
- Bind by name, then check the type. By type is ambiguous with two boards, and with partial types an inner object that happens to fit is taken silently.
- Heap or registers does not matter to a reader. Three things do: can the value move under me, is the dependency visible, who chooses the object.
- Cost: 414–421 ns for a 4-level chain with a typed record, 369–377 ns for a leaf reading a global (a stand-in for heap context; `runs/v/ctx.py`, measured by the coordinator). Too small to decide anything.

**Changed later.** Report 1 has by-value needs and `live`. Report 6 drops `live`: *parameters are values, needs are open objects*. Report 6 also infers sends; the note lists them (`state->say`), Decision 1.
**Weak.** Names become a contract between libraries. The call-graph fixpoint was never prototyped.

**Read**
- ★ [Kotlin KEEP-0367, context parameters](https://github.com/Kotlin/KEEP/blob/main/proposals/KEEP-0367-context-parameters.md) (read): prefix clause, why receivers were dropped, why references are filled at once. Closest design to `@needs`
- ★ [React `memo`](https://react.dev/reference/react/memo) (part) and [passing data deeply](https://react.dev/learn/passing-data-deeply-with-context) (part): context against caching; when parameters are better
- ★ [Scala `CanThrow`](https://docs.scala-lang.org/scala3/reference/experimental/canthrow.html) (part): context through `map` without changing it, and the two holes
- [Effekt: captures](https://effekt-lang.org/tour/captures) · [effect polymorphism](https://effekt-lang.org/docs/concepts/effect-polymorphism) (read): open demand against fixed capability
- [Koka book, value operations](https://koka-lang.github.io/koka/doc/book.html) (part): declaring at every level is drilling in types
- [GHC implicit parameters](https://ghc.gitlab.haskell.org/ghc/doc/users_guide/exts/implicit_parameters.html) (read): a signature changes a result from 0 to 5, the trap to avoid
- [Rust contexts and capabilities](https://tmandry.gitlab.io/blog/posts/2021-12-21-context-capabilities/) (second half): by name with a bound
- [Compose CompositionLocal](https://developer.android.com/develop/ui/compose/compositionlocal) (read): the price of undeclared context
- [Swift SE-0311](https://github.com/swiftlang/swift-evolution/blob/main/proposals/0311-task-locals.md) (part) · [JEP 506](https://openjdk.org/jeps/506) (part): what ambient values are *not* for; against mutable ones
- [Go: contexts and structs](https://go.dev/blog/context-and-structs) (read) · ["Context should go away"](https://faiface.github.io/post/context-should-go-away-go2/) (opinion, part): cost of explicit-everywhere
- [Unison abilities](https://www.unison-lang.org/docs/language-reference/abilities-and-ability-handlers/) (part): the rejected alternative, requirements in function types
- [Odin implicit context](https://odin-lang.org/docs/overview/#implicit-context-system) (part): one fixed global bag
- [Vue provide/inject](https://vuejs.org/guide/components/provide-inject.html) · [Flutter InheritedModel](https://api.flutter.dev/flutter/widgets/InheritedModel-class.html) (part): changes stay with the provider; dependencies per field
- Summary only: [Kotlin docs](https://kotlinlang.org/docs/context-parameters.html) · [KEEP-0448](https://github.com/Kotlin/KEEP/blob/main/proposals/KEEP-0448-explicit-context-arguments.md) · [Scala using](https://docs.scala-lang.org/scala3/reference/contextual/using-clauses.html) and [context functions](https://docs.scala-lang.org/scala3/reference/contextual/context-functions.html) · [React `useContext`](https://react.dev/reference/react/useContext)

## 2. Caching, io, marks

**Question.** How is a function marked as cached, what is compared, how is io kept from running without need, and how does one read "what changed"?

**Finding.** `@cached` on pure functions without needs. Rendering is never cached and runs from one draw event. Io is never cached by its arguments: it stands in an arm, and the `on` line is its list of arguments. `on x from old:` replaces `@ref`.

**Analysis**
- `==` is the wrong test (run): two dicts with different key order are equal, but `keys()` differ; `0.0 == -0.0`, but `str` differs. Hence "no expression can tell them apart", pointer first.
- Drawing as state arms breaks L6 and is wrong on screen: if only the list is drawn again, it paints over the popup.
- Among the systems read, nobody reuses io by arguments alone. Either the outside is an input with a version (Bazel, HTTP validators, Shake oracles), or somebody bets on time (TanStack), or it always runs (Excel).
- Marks are a comparison of two immutable versions. Flags inside the value would break equality and caching.
- Show a change with `changed`, act on it with `from old`, save work with `@cached`. Using marks to skip a calculation is the trap: a function called only under an `if` misses changes.

| Simulated: `old` is … | lost |
|---|---|
| the value before the last transition | 50–75 % |
| the value at the last cycle | 50 % with a reader that skips, 5 % with failing arms |
| the value at the last run | 5 % with failing arms |
| **the value at the last successful run** | **0 %** (5 % repeated) |

| Simulated: reports lost by `changed` | draw | draw, 5 % failing | waiting | 10 % failing |
|---|---|---|---|---|
| per cycle | 0 | 4.2 % | 12.9 % | 8.1 % |
| per arm | 0 | 0 | 0 | 0 |

**Changed later.** Report 2 has marks per arm; report 6 and the note take per cycle (Decision 3). Choose per arm if "reliably" weighs more than "simple". The rates are invented, only the direction is solid.
**Weak.** Cache limits (64, 10 000) are guesses. `print` while debugging a cached function is an error.

**Read**
- ★ [Salsa: the algorithm](https://salsa-rs.github.io/salsa/reference/algorithm.html) (read; also [overview](https://salsa-rs.github.io/salsa/overview.html), [tuning](https://salsa-rs.github.io/salsa/tuning.html)): purity, and equal results stopping a change
- ★ [LiveView change tracking](https://hexdocs.pm/phoenix_live_view/assigns-eex.html) (two thirds) and its [source](https://github.com/phoenixframework/phoenix_live_view/blob/main/lib/phoenix_live_view/utils.ex) (part): the nearest thing to L5; without a previous state everything counts as changed
- ★ [React `useMemo`](https://react.dev/reference/react/useMemo) (part): a cache nobody may depend on
- ★ [Shake oracle source](https://github.com/ndmitchell/shake/blob/master/src/Development/Shake/Internal/Rules/Oracle.hs) (read): outside facts as inputs
- [React `cache`](https://react.dev/reference/react/cache) (part) · [purity rules](https://react.dev/reference/rules/components-and-hooks-must-be-pure) · [compiler](https://react.dev/learn/react-compiler/introduction) (part): the opposite of L6, and why closures break caches
- [Python: caching methods](https://docs.python.org/3/faq/programming.html#how-do-i-cache-method-calls) (read) · [`functools`](https://docs.python.org/3/library/functools.html) (summary): keys by argument order, kept references
- [Svelte `$derived`](https://svelte.dev/docs/svelte/$derived) (read) · [Incremental](https://github.com/janestreet/incremental/blob/master/src/incremental_intf.ml) (part) · [Compose strong skipping](https://developer.android.com/develop/ui/compose/performance/stability/strongskipping) (part): where equality stops a change
- Io: [Bazel](https://bazel.build/remote/caching) (part) · [Nix fixed outputs](https://nix.dev/manual/nix/latest/store/derivation/outputs/content-address) (part) · [RFC 9111](https://www.rfc-editor.org/rfc/rfc9111) (§2, §4.3) · [Excel recalculation](https://learn.microsoft.com/en-us/office/client-developer/excel/excel-recalculation) (read)
- Io in UI: TanStack [defaults](https://tanstack.com/query/latest/docs/framework/react/guides/important-defaults), [keys](https://tanstack.com/query/latest/docs/framework/react/guides/query-keys), [caching](https://tanstack.com/query/latest/docs/framework/react/guides/caching), [cancellation](https://tanstack.com/query/latest/docs/framework/react/guides/query-cancellation) (part) · [SWR](https://swr.vercel.app/docs/advanced/performance) (part)
- Marks: [Bevy `DetectChanges`](https://docs.rs/bevy_ecs/latest/bevy_ecs/change_detection/trait.DetectChanges.html) and [`MessageReader`](https://docs.rs/bevy_ecs/latest/bevy_ecs/message/struct.MessageReader.html) (source read) · [Ecto](https://hexdocs.pm/ecto/Ecto.Changeset.html) (part) · [Rails Dirty](https://api.rubyonrails.org/classes/ActiveModel/Dirty.html) (two thirds) · [Immer patches](https://immerjs.github.io/immer/patches) (part) · [EF Core](https://learn.microsoft.com/en-us/ef/core/change-tracking/change-detection) (skimmed)
- [Kafka design](https://kafka.apache.org/documentation/#design) (part): a position per reader, at least once
- Summary only: [Reselect FAQ](https://redux.js.org/reselect/faq/) · [comemo `evict`](https://docs.rs/comemo/latest/comemo/fn.evict.html) · [Shake manual](https://shakebuild.com/manual) · [Ratatui rendering](https://ratatui.rs/concepts/rendering/), [under the hood](https://ratatui.rs/concepts/rendering/under-the-hood/)

## 3. Recalculation

**Question.** `app()` draws header, body (changes state) and footer (changes state). Stop at the first change, or finish and bundle? And what if the state listens to a file or port meanwhile?

**Finding.** Finish the frame, then apply the changes as a bundle; never abandon it. In a frame a direct change is an error, `later state->pick(3)` waits for its end. Outside events are taken only between cycles.

| Two changes while drawing (simulated) | abandon | at once | silent bundle | forbid | **forbid + `later`** |
|---|---|---|---|---|---|
| Drawing runs | 3 | 2, first torn | 2 | 1 | 2, only the 2nd shown |
| Problem | hidden jump; the footer may never run | three versions in one picture | `->` means two things | needs other places | one more word |

**Analysis**
- No newer system lets a drawing function change shared state at once. Flutter, Svelte, Solid 2, SwiftUI, Signals and Elm forbid it; React handlers, Bevy and hardware defer it.
- Abandoning works only where running again does no harm (React's pure render, STM without io). Drawing in valo is an effect.
- Whoever defers needs an order and a limit: React 25/50, Vue 100, Svelte 1000, SQLite 1000. valo: 100 in a row (by precedent, not measured).
- Hardware languages needed two operators, "now" and "after this step". That is `->` and `later`.
- Internal events before external ones: SCXML and gen_statem do the same.

**Changed later.** Report 3 compares a state arm with its last *success*; report 6 found that undo after a refused port then leaves nothing listening. Due = differs from the last *attempt*, `old` = last success.
Report 3 sends input to all blocks; report 6 to the innermost that has an arm (a help popup otherwise types `axyqb` instead of `ab`, simulated).
**Weak.** The model has no peers, `while` or merging sources. Not read: Esterel, Lustre, the STM paper, the hardware standards.

**Read**
- ★ [React: queueing state updates](https://react.dev/learn/queueing-a-series-of-state-updates) and [state as a snapshot](https://react.dev/learn/state-as-a-snapshot) (read): the bundle, explained for readers
- ★ [Solid 2 RFC: batching](https://github.com/solidjs/solid/blob/next/documentation/solid-2.0/01-reactivity-batching-effects.md) (read): the strictest modern answer
- ★ [egui `context.rs`](https://github.com/emilk/egui/blob/main/crates/egui/src/context.rs), search for `request_discard` (part): drawing again, the first drawing never shown
- ★ [SCXML](https://www.w3.org/TR/scxml/), macrostep and `mainEventLoop` (part): one outside event and all it causes
- ★ [Delta cycles, Cambridge](https://www.cl.cam.ac.uk/teaching/1415/SysOnChip/SP4-rtl/zhpe7e4493ed.html) (read): the same rule in hardware, one slide
- [React `useState`](https://react.dev/reference/react/useState) (part) · [external stores](https://react.dev/reference/react/useSyncExternalStore) (part) · limits in [`ReactFiberHooks`](https://github.com/facebook/react/blob/main/packages/react-reconciler/src/ReactFiberHooks.js), [`ReactFiberWorkLoop`](https://github.com/facebook/react/blob/main/packages/react-reconciler/src/ReactFiberWorkLoop.js) (searched)
- Compose: [backwards writes](https://developer.android.com/develop/ui/compose/performance/bestpractices) · [cancelled recomposition](https://developer.android.com/develop/ui/compose/mental-model) (part) · [snapshots, source](https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime/src/commonMain/kotlin/androidx/compose/runtime/snapshots/Snapshot.kt) (comments)
- Forbidden: [Flutter source](https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/widgets/framework.dart) (part) · [Svelte errors](https://github.com/sveltejs/svelte/blob/main/packages/svelte/messages/client-errors/errors.md) · [TC39 Signals](https://github.com/tc39/proposal-signals) (part) · [SwiftUI](https://swiftui-lab.com/state-changes/) (third party; no Apple page found)
- [Vue watchers](https://vuejs.org/guide/essentials/watchers.html), [scheduler](https://github.com/vuejs/core/blob/main/packages/runtime-core/src/scheduler.ts) (read) · Elm [`Platform.js`](https://github.com/elm/core/blob/master/src/Elm/Kernel/Platform.js), [`Browser.js`](https://github.com/elm/browser/blob/master/src/Elm/Kernel/Browser.js) (read) · Redux [`createStore`](https://github.com/reduxjs/redux/blob/master/src/createStore.ts), [store](https://redux.js.org/api/store) (read)
- [Céu](https://ceu-lang.github.io/ceu/out/manual/v0.30/) (read): one reaction at a time, but nested internal events (not followed)
- [gen_statem](https://www.erlang.org/doc/apps/stdlib/gen_statem.html), [gen_server](https://www.erlang.org/doc/apps/stdlib/gen_server.html) (part) · [Bevy commands](https://github.com/bevyengine/bevy/blob/main/crates/bevy_ecs/src/system/commands/mod.rs) (part) · [ResizeObserver](https://github.com/w3c/csswg-drafts/blob/main/resize-observer-1/Overview.bs) (part) · [HTML event loop](https://html.spec.whatwg.org/multipage/webappapis.html) (part)
- PostgreSQL [trigger visibility](https://www.postgresql.org/docs/current/trigger-datachanges.html), [definition](https://www.postgresql.org/docs/current/trigger-definition.html) (read) · [SQLite limits](https://sqlite.org/limits.html) (read)
- Search only: [Esterel-like semantics](https://arxiv.org/pdf/1002.2868) · [STM](https://hackage.haskell.org/package/stm/docs/Control-Monad-STM.html)

## 4. State initialization

**Question.** There are no constructors. Does state need initialization when it enters `with`, and with what?

**Finding.** No construct and no hooks. The header holds a complete, checked value; opening gives it identity and changes no field. Initialization is an ordinary function: `with board::open(path)? as state:`.

| Data comes … | First frame | If it fails | Undo to before loading | Use |
|---|---|---|---|---|
| in the header | data | block does not start | impossible | **default** |
| in an entry arm `on file…` | data | `on ! e`, program lives | impossible | the same line follows changes |
| later, field `waiting \| list \| err` | "loading" | error in the state | possible: wrong | network, slow |
| inner `with` once it is there | "loading" | program lives | impossible | anything with undo |

**Analysis**
- Rust has the same convention without a construct (`File::open`). Constructor bodies cost half-built objects (Kotlin) or running twice (React Strict Mode, LiveView `mount`).
- Order in the header: sources, state, outputs. Subscribe, then load loses no change; the other order does.
- Version 0 is the value at the end of cycle 0. Editors that get this wrong let one undo empty the document (GitLab, CodeMirror).
- Run: a computed default goes stale on copy-update (`board(**b, path='zzz')` keeps the old title). A computed value should be a method. C# documents the same trap.
- Run: a distinct type `def port as int` still has a public constructor, so `port(0)` passes.
- No cleanup hook: the opener closes. OTP does not guarantee `terminate` either.

**Weak.** `?` covers evaluating and opening with one sign. One child per list element has no form yet (`on each` reserved). `os::args`, `os::env` and `board::validate` are missing.

**Read**
- ★ [Rust API guidelines: predictability](https://rust-lang.github.io/api-guidelines/predictability.html) (read; also [dependability](https://rust-lang.github.io/api-guidelines/dependability.html), [interoperability](https://rust-lang.github.io/api-guidelines/interoperability.html), [type safety](https://rust-lang.github.io/api-guidelines/type-safety.html)): constructors are a convention
- ★ [Elixir GenServer](https://hexdocs.pm/elixir/GenServer.html) (read) and [why `handle_continue`](https://elixirschool.com/blog/til-genserver-handle-continue) (read): why a slow init is bad
- ★ [GitLab issue 628277](https://gitlab.com/gitlab-org/gitlab/-/issues/628277) and [CodeMirror](https://discuss.codemirror.net/t/disable-ctrl-z-undo-for-the-very-first-change/4202) (read): undo before loading
- ★ [Parse, don't validate](https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/) (part): check at the boundary
- [Python `with`](https://docs.python.org/3/reference/compound_stmts.html#the-with-statement) · [`contextlib`](https://docs.python.org/3/library/contextlib.html) · [PEP 343](https://peps.python.org/pep-0343/) (read/part): order, closing, errors while closing
- [Subscribe, then query](https://elixirforum.com/t/subscription-catchup-state-delta/47459) (forum, part)
- [Elm flags](https://guide.elm-lang.org/interop/flags.html) and [http](https://guide.elm-lang.org/effects/http) (read) · [LiveView](https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html) and [AsyncResult](https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.AsyncResult.html) (read): loading as a value
- [Riverpod AsyncValue](https://pub.dev/documentation/riverpod/latest/riverpod/AsyncValue-class.html) (read) · [Solid `createResource`](https://github.com/solidjs/solid-docs/blob/main/src/routes/reference/basic-reactivity/create-resource.mdx) (read; its page on docs.solidjs.com is gone) · [Svelte await](https://svelte.dev/docs/svelte/await-expressions) (read): loading again keeps the old value
- Restore: XState [input](https://stately.ai/docs/input), [context](https://stately.ai/docs/context), [persistence](https://stately.ai/docs/persistence) (read) · [Redux initial state](https://redux.js.org/usage/structuring-reducers/initializing-state) (read) · [Compose state saving](https://developer.android.com/develop/ui/compose/state-saving) (part)
- Reload: [Flutter](https://docs.flutter.dev/tools/hot-reload) · [Next.js](https://nextjs.org/docs/architecture/fast-refresh) (read)
- Invariants: [JEP 468](https://openjdk.org/jeps/468), [JEP 395](https://openjdk.org/jeps/395) (read) · [Pydantic `model_copy`](https://docs.pydantic.dev/latest/concepts/models/) (read) · [C# `with`](https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/operators/with-expression) (read) · [Eiffel](https://www.eiffel.org/doc/eiffel/ET-_Design_by_Contract_%28tm%29%2C_Assertions_and_Exceptions) (read)
- [Kotlin classes](https://kotlinlang.org/docs/classes.html), [inheritance](https://kotlinlang.org/docs/inheritance.html) · [Effective Go](https://go.dev/doc/effective_go) · [typestate](https://cliffle.com/blog/rust-typestate/) (part) · [Rust `File`](https://doc.rust-lang.org/std/fs/struct.File.html): half-built objects, zero values, states in types, close errors
- [React `useState`](https://react.dev/reference/react/useState) · [gen_statem state enter](https://www.erlang.org/doc/apps/stdlib/gen_statem.html) · [SCXML data binding](https://www.w3.org/TR/scxml/) (read/part): initializers and their prohibitions

## 5. Interfaces

**Question.** `app()` needs `state.clipboard` on any broader state. Are interfaces needed?

**Finding.** Not in v1. *Values go in, values come out, the arm sends.* The clipboard is its own object. A partial interface is a path in the needs: `@needs(state.port: int)`.

**Analysis**
- What functions share across "any state" is a part, a value, or an effect on the caller. None of the three needs an interface.
- Undo decides the clipboard (simulated): as a field of an object with history, ctrl-c is an undo step and ctrl-z empties the clipboard.
- Where state is immutable and passed down (Elm, Redux, TCA, Xilem, Om, Compose, SwiftUI), the answer is a *path to a part*. Interfaces appear where behaviour is found from an unknown object (Go, Rust, Swift, Kotlin).
- Fields in interfaces: Go's main proposal was withdrawn and a later one is on hold for lack of cases; Rust postponed its RFC (bandwidth, complexity).
- The case that forces paths: two text inputs in one form, otherwise 24 forwarding lines.
- If interfaces come: structural (`has(…)`), checked on the object already chosen by name, so a shape never selects. `on` arguments must be the same type, because an event is both sent and listened to.
- Verified hole today: `fn f(s: board | editor) -> any = s->copy('a')` compiles although neither has `copy` (R0211 only when run). Checked unions would be closed interfaces without syntax. **Worth fixing now.**

**Changed later.** Report 5 postpones partial interfaces to v2; report 6 gives them in v1 as path needs (Decision 2). Live paths (`state.clip->copy(t)`) wait until after v1 (Decision 16).
Report 5's own example puts the search box in an object with history; report 6 corrects that (D8).
**Weak.** Long `@needs` lists with many parts. Not read: Elm's records page, Feldman's talk, Snoyman's ReaderT article.

**Read**
- ★ [Go code review: interfaces](https://go.dev/wiki/CodeReviewComments#interfaces) and [FAQ](https://go.dev/doc/faq#implements_interface) (read): do not define them before they are used
- ★ [Elm guide: structure](https://guide.elm-lang.org/webapps/structure) (read), [extensible records](https://discourse.elm-lang.org/t/using-extensible-records-in-type-aliases/5506) and [understanding them](https://discourse.elm-lang.org/t/understanding-extensible-records/4709) (forum, read): partial types only in signatures
- ★ [Om cursors](https://github.com/omcljs/om/wiki/Cursors) (read) and [Xilem `lens`](https://github.com/linebender/xilem/blob/main/xilem_core/src/views/lens.rs) (read): paths to a part, with their limits
- ★ [Go: fields in interfaces #23796](https://github.com/golang/go/issues/23796) (read; also [#48522](https://github.com/golang/go/issues/48522), [#51259](https://github.com/golang/go/issues/51259)): closest discussion to `state.clipboard`
- ★ [Mixins considered harmful](https://legacy.reactjs.org/blog/2016/07/13/mixins-considered-harmful.html) (part)
- [Rust RFC 1546](https://github.com/rust-lang/rfcs/pull/1546) and [draft](https://github.com/nikomatsakis/fields-in-traits-rfc) (part): fields in traits, postponed
- Structural: [TypeScript compatibility](https://www.typescriptlang.org/docs/handbook/type-compatibility.html), [objects](https://www.typescriptlang.org/docs/handbook/2/objects.html), [2.4](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-2-4.html), [2.6](https://www.typescriptlang.org/docs/handbook/release-notes/typescript-2-6.html) (read) · Flow [interfaces](https://flow.org/en/docs/types/interfaces/), [objects](https://flow.org/en/docs/types/objects/) (part) · [PEP 544](https://peps.python.org/pep-0544/), [typing spec](https://typing.python.org/en/latest/spec/protocol.html) (part)
- Rows: [OCaml objects](https://ocaml.org/manual/latest/objectexamples.html) (part) · [PureScript records](https://github.com/purescript/documentation/blob/master/language/Records.md) (read) · [GHC HasField](https://ghc.gitlab.haskell.org/ghc/doc/users_guide/exts/hasfield.html) (read) · [capability](https://tweag.io/blog/2018-10-04-capability/) (first half)
- Nominal: [Swift protocols](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/protocols/) (part) · [Elixir protocols](https://hexdocs.pm/elixir/protocols.html) (read) · [Gleam FAQ](https://gleam.run/frequently-asked-questions/) (read) · Roc [types](https://roc-lang.org/docs/main/langref/types/), [static dispatch](https://roc-lang.org/docs/main/langref/static-dispatch/) (part)
- Scala: [structural types](https://docs.scala-lang.org/scala3/reference/changed-features/structural-types.html), [self types](https://docs.scala-lang.org/tour/self-types.html), [`export`](https://docs.scala-lang.org/scala3/reference/other-new-features/export.html), [cake pattern](https://warski.org/blog/2011/04/di-in-scala-cake-pattern-pros-cons) (read)
- Forwarding: [Kotlin `by`](https://kotlinlang.org/docs/delegation.html) · [Go embedding](https://go.dev/doc/effective_go#embedding) · [Elm nested TEA](https://sporto.github.io/elm-patterns/architecture/nested-tea.html) (read)
- Paths: [TCA `Scope`](https://github.com/pointfreeco/swift-composable-architecture/blob/main/Sources/ComposableArchitecture/Reducer/Reducers/Scope.swift) · [SwiftUI Binding](https://developer.apple.com/documentation/swiftui/binding) · Redux [undo](https://redux.js.org/usage/implementing-undo-history), [combining](https://redux.js.org/usage/structuring-reducers/using-combinereducers) (read) · Compose [architecture](https://developer.android.com/develop/ui/compose/architecture), [hoisting](https://developer.android.com/develop/ui/compose/state-hoisting) (part)

## 6. Contradictions and gaps

Adversarial review of reports 1–5 (no web reading). It found no contradiction that breaks L1–L7, nine defects, and one large simplification (no `live`).

| | Defect | Shown by | Repair |
|---|---|---|---|
| D1 | Undo after a failed port leaves nothing listening | simulated | due = differs from the last attempt |
| D2 | `each` drops errs, so sent lines get lost | run | `send` queues; std needs `try_each` |
| D3 | Popups without a source end at once | reasoned | end by `while` or with the outer objects |
| D4 | Moving a block into a function stops the server | run in part | "last" = tail position, also through calls |
| D5 | `hosts \|> map(run)` in an arm is a fault | reasoned | only `with` waits, natives block |
| D6 | The err of a send vanishes | run | an err line fails the run |
| D7 | Drawing functions cannot be tested | run in part | draw in blocks without `on`; sources as parameters |
| D8 | Report 5's example contradicts report 5 | reasoned | search box is its own object |
| D9 | "Reads only what it lists" has a hole | run in part | warning instead of error |

**Coordinator's view.** Accepted except where sending is inferred: the priority "clear side effects" speaks for listing it (Decision 1). Neither form is built.
**Independent of this design, true in valo today:** members of unions are not checked · `each` drops errs · an unused next value of a method, or an unused err inside a function, is dropped silently.
**First step if the topic is opened again:** prototype the call-graph facts (needs, sends, draws, waits, io). About ten rules depend on them and nobody has tried.

Read in the report: §2 contradictions, §3 questions nobody asked, §4 the rule set on one page, §5 two programs, §6 decisions. Trace of the large program: [runs/p6/trace.txt](runs/p6/trace.txt).

## 7. Reactivity models

Read for revisions 1–3 (the `use` proposal, since replaced by `with`). Still useful as the reasons *against* hidden tracking.

**Analysis**
- React, MobX and Svelte agree: an effect is an escape hatch and a derived value is not an effect. React and MobX add that what an event causes belongs to the event.
- Tracking "whatever was read" fails silently after an `await` (Svelte) or through variables (LiveView). This is why `on` lines are written out.
- Elm and re-frame: one pure transition, effects as data. This became the class `on` line.
- React's `use` may stand in branches; hook order rules come from storage per call. `@ref` would have brought the same problem back.

**Read**
- ★ [You might not need an effect](https://react.dev/learn/you-might-not-need-an-effect) (read) · ★ [MobX reactions](https://mobx.js.org/reactions.html) (read)
- ★ [TC39 Signals](https://github.com/tc39/proposal-signals) (half; rest summary) · [React `use`](https://react.dev/reference/react/use) (read) · [components must be pure](https://react.dev/reference/rules/components-and-hooks-must-be-pure) (read)
- [Svelte `$effect`](https://svelte.dev/docs/svelte/$effect) (read) · [Riverpod refs](https://riverpod.dev/docs/concepts2/refs) (read): `watch` / `read` / `listen`
- [React: the missing parts](https://acko.net/blog/react-the-missing-parts/) (read) · [algebraic effects](https://overreacted.io/algebraic-effects-for-the-rest-of-us/) (read)
- re-frame [loop](https://day8.github.io/re-frame/a-loop/), [effects](https://day8.github.io/re-frame/EffectfulHandlers/), [subscriptions](https://day8.github.io/re-frame/subscriptions/) (read)
- XState [machines](https://stately.ai/docs/machines), [invoke](https://stately.ai/docs/invoke) (read): work that lives as long as its state
- Elm [effects](https://guide.elm-lang.org/effects/), [time](https://guide.elm-lang.org/effects/time), [http](https://guide.elm-lang.org/effects/http), [architecture](https://guide.elm-lang.org/architecture/) (read; first pages are short introductions) · [Salsa](https://salsa-rs.github.io/salsa/reference/algorithm.html) (read)
- [Glitches](https://en.wikipedia.org/wiki/Reactive_programming) (part) · [Compose lifecycle](https://developer.android.com/develop/ui/compose/lifecycle) (read): identity by call site, skipping
- Not readable then: [Farewell to FRP](https://elm-lang.org/news/farewell-to-frp) (no text without JavaScript; open it in a browser) · [Electric](https://github.com/hyperfiddle/electric) (README only, semantics unverified)

## 8. Terminal UI and effects

**Analysis**
- Ratatui draws everything again every frame and compares buffers. This is the model of the draw event.
- Immediate mode does not mean a continuous loop or no retained state (Dear ImGui): drawing again only when something changed is a valid form.
- Compose: an effect is restarted when its keys change and ends with its place. A state arm with a child block is the same idea with a visible block.
- Textual batches changes into one refresh and skips equal values.

**Read**
- ★ [Ratatui and The Elm Architecture](https://ratatui.rs/concepts/application-patterns/the-elm-architecture/) (read) · [component architecture](https://ratatui.rs/concepts/application-patterns/component-architecture/) (read) · [rendering](https://ratatui.rs/concepts/rendering/) (summary)
- ★ [About the IMGUI paradigm](https://github.com/ocornut/imgui/wiki/About-the-IMGUI-paradigm) (read)
- ★ [Compose side effects](https://developer.android.com/develop/ui/compose/side-effects) (read)
- [Textual reactivity](https://textual.textualize.io/guide/reactivity/) (half; compute and binding are summary) · [Mosaic](https://github.com/JakeWharton/mosaic) (README) · [Brick](https://hackage.haskell.org/package/brick) (README; its guide failed) · [bonsai_term](https://github.com/janestreet/bonsai_term) (README only)

## 9. Blocks, loops, lifetimes, undo

Read for revisions 3 and 4, where `with` took shape.

**Analysis**
- Python gives the block: several items are nested blocks, closing happens on every exit, in reverse.
- Céu gives the semantics: one reaction at a time, an event during a reaction waits, a block that ends aborts what was started in it.
- Trio: a block does not end before its children; switching only at checkpoints. In valo only `with` waits.
- Erlang `receive` and GenServer `{:stop, …}`: the end of a loop is a value, not an exception. This is `while COND`.
- QML and VB.NET name the handler after the event of another object (`on<Signal>`, `Handles obj.Event`). This is `on x->e(args):`.
- Redux: `{past, present, future}`; a new action clears `future`. valo keeps redo when the changes come from reactions to undo (Decision 15).

**Read**
- ★ [Céu manual](https://ceu-lang.github.io/ceu/out/manual/v0.30/) (read) and its [statements](https://ceu-lang.github.io/ceu/out/manual/v0.30/statements/) (two thirds)
- ★ [Python `with`](https://docs.python.org/3/reference/compound_stmts.html#the-with-statement) (read) · [context managers](https://docs.python.org/3/reference/datamodel.html#with-statement-context-managers) (summary)
- ★ [Trio core](https://trio.readthedocs.io/en/stable/reference-core.html) (first part; nurseries summary) · ★ [Redux undo](https://redux.js.org/usage/implementing-undo-history) (read)
- [Erlang `receive`](https://www.erlang.org/doc/system/expressions.html#receive) · [gen_statem](https://www.erlang.org/doc/apps/stdlib/gen_statem.html) · [GenServer](https://hexdocs.pm/elixir/GenServer.html) (read/part)
- [QML signals](https://doc.qt.io/qt-6/qtqml-syntax-signals.html) · VB.NET [`WithEvents`](https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/modifiers/withevents), [`Handles`](https://learn.microsoft.com/en-us/dotnet/visual-basic/language-reference/statements/handles-clause) (read)
- [StateFlow](https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.flow/-state-flow/) (read): never completes, merges updates · [server-sent events](https://html.spec.whatwg.org/multipage/server-sent-events.html) (read)
- Haskell [`bracket`](https://hackage.haskell.org/package/base/docs/Control-Exception.html), [`forever`](https://hackage.haskell.org/package/base/docs/Control-Monad.html) (part) · [Go `select`](https://go.dev/ref/spec#Select_statements) (summary) · [Python truth values](https://docs.python.org/3/library/stdtypes.html#truth-value-testing) (read; for an earlier idea of testing an object in `while`)
