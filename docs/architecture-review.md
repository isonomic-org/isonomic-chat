# Architecture review

5 December 2026, at `main` `88b68fb` (after #77). Read-only review: no product logic changed. Written for isonomic-research `<area>/architecture.md`; that repository is not checked out here, so it lives in this repository until it is copied over.

References are `path:line` at that commit. "The gate" is the Milestone 0 gate in `docs/spec.md`.

## 1. Current architecture

Six crates, one direction of dependency:

```
harness-core (schema, fixtures)        isonomic-sdk (app, client, proto, testkit) ── isonomic-ui (UI_REF)
        │                                         │
conversation-model ── conversation-host ── conversation-sdk          ui (the only re-export of Isonomic UI / GPUI)
        │                    │                    │                    │
        └──────── conversation-ui ────────────────┼────────────────────┘
                             │                    │
                           chat ──────────────────┘ ── examples/dev (the window)
xtask: boundary and product-term checks, run as tests
```

| Crate | Role | Size (src + tests) |
| --- | --- | --- |
| `conversation-model` | Headless fold: `Thread` turns events and deltas into `Turn`s; versions (`plan`), asks, tools, the component catalog. Depends only on harness-core and serde_json. | ~82 KB |
| `conversation-host` | The `ConversationHost` trait (14 methods), plus `WorkerSource`, `InferenceSource`, and the doubles `FixtureHost`, `ScriptedHost`, `MemoryWorkers`, `MemoryInference`. | ~122 KB |
| `conversation-sdk` | `SdkHost`: the trait mapped onto `isonomic-client` (one file, `src/lib.rs`, 13 KB). | ~46 KB |
| `conversation-ui` | GPUI bindings: `ConversationView`, tool and widget registries, permission and status bar, `InferenceSettings`, `WorkersView`. | ~440 KB |
| `ui` | `pub use isonomic_app::ui::*` and `extra`. One pin, one place. | 1 KB |
| `chat` | Shell, sidebar, header, home, settings and projects screens, pins store, copy, demo data. | ~227 KB |

### Module boundaries, as enforced

- **Kit never depends on Chat.** `xtask` reads every `crates/conversation-*` manifest for `isonomic-chat` (`xtask/src/main.rs:83`).
- **Chat never folds, matches events, renders tools or decides.** A list of forbidden patterns is matched against Chat's sources (`xtask/src/main.rs:20`). This is a text match: it catches the obvious spellings, not a re-export or a `use … as`.
- **No product terms in kit public names** (`chat`, `agent`, `project`), by a `pub` line scan.
- **Only `ui` names Isonomic UI or GPUI:** convention plus `extern crate ui as gpui`. No automated check yet.
- **Deny-safe approvals:** verified on every path. `SdkHost` maps anything but `Allow` to `Deny` and keeps `remember` only for an allow (`conversation-sdk/src/lib.rs:275-285`). `ScriptedHost` does the same (`scripted/tools.rs:213,231`), and cancel denies. `FixtureHost` refuses every decision. No binding defaults to allow.

### Data flow

1. **Production wiring.** `Chat::build` always builds an `SdkHost` and a `SqlStore` (`chat/src/app.rs:87-121`). Demo mode (`ChatShell::new(None, …)`) is reached only from tests, screenshots and the dev window.
2. **Session list.** The shell lists every session (`limit: 0` pages through all of them, `conversation-sdk/src/lib.rs:153-193`) and sorts them with pins.
3. **Open.** `ensure_thread` builds a `ConversationView` on first visit and caches it by id (`chat/src/shell/sessions.rs:315-336`). `ConversationView::load` lists every session again to find versions (`conversation-ui/src/view/versions.rs:71`). It folds the ancestors of a fork from their logs, then `follow`s from `last_seq`.
4. **Follow.** `subscribe(from_seq)` yields `Update`s. Each one is one `this.update(… apply …)` (`view.rs:447-466`). That folds the update into `Rc<RefCell<Thread>>`, calls `rows_changed` (append or reset the scroller, remeasure the last row, update the composer) and calls `cx.notify()`.
5. **Render.** `Replies::sync` walks every turn and keeps one `TextViewState` per reply (`view/replies.rs:36-66`). `MessageScroller` (a `ListState`) builds only visible rows through `render_turn`.
6. **Requests.** Send, stop, continue, fork, decide and answer each run in their own task, keyed in `Requests` and removed when answered. A `loads` counter drops answers that land after another load began.
7. **Reconnect.** A stream end or a `Gap` ends the stream. The view waits a growing backoff and resubscribes from `last_seq`. `Thread::apply_event` drops `seq <= last_seq`, so there are no gaps or duplicates.

## 2. Risks, ranked by impact

| # | Risk | Evidence | Impact |
| --- | --- | --- | --- |
| R1 | **Each token costs O(whole thread).** Every render, `Replies::sync` calls `turn.reply()` for every turn. That clones the committed text and appends the live text, then `.to_owned()`s it again and compares it with the cached copy. Visible rows rebuild `reply()` twice more and `thinking()` once (`turn.rs:93,270`). `Turn::revision` exists but the UI does not use it to skip unchanged turns. | `view/replies.rs:44-45`, `view/render.rs:180`, model `turn.rs:134-150` | Breaks spec kit §6, "earlier messages never re-render on a token". On a long thread this is the 60 fps risk on the Intel Mac. |
| R2 | **Opening a thread replays the log one entity update at a time.** 10,000 events mean 10,000 `apply` → `rows_changed` → `remeasure` → `notify` round trips on the foreground, plus a full `list` of sessions first. | `view.rs:447-453,508-530`; `versions.rs:71` | Puts the gate's "10,000-event thread opens in under 300 ms" at risk. Nothing measures it (see R4). |
| R3 | **Earlier rows keep stale heights.** Only the last row is remeasured. A widget sort, tool-row toggle, edit or decision on an earlier turn, or a load with the same turn count, changes a row without remeasuring it. | `view.rs:521-523`; `view/widgets.rs:142-157`; `versions.rs:64-67` | Overlap or clipping in long threads; scroll anchoring drifts. |
| R4 | **The performance targets in the gate are not measured.** The gallery prints its slowest frame but asserts no budget. There is no 10,000-event or 1,000-message fixture, and no open-time or switch-time timer. | `conversation-ui/tests/gallery.rs:90-101` | Regressions in R1 and R2 go unseen until the Mac run. |
| R5 | **Cached threads are never evicted.** Each opened chat keeps its view, its folded thread and a live subscription to the engine. The shell's `watch` subscriptions are pushed onto a `Vec` and never removed, not even on delete. | `chat/src/shell/mod.rs:71,333`; `shell/sessions.rs:401` | Memory and engine streams grow with every chat opened in a session. |
| R6 | **Demo code and test doubles ship in the public API, ungated.** `pub mod demo` contains a real first name, a LAN address and an `expect`. `ScriptedHost`, `FixtureHost`, `MemoryWorkers`, `MemoryInference` and `MemoryStore` are all `pub` with no feature. `demo::SessionSummary` is the production sidebar model, so the demo cannot just be cut. | `chat/src/lib.rs:22`, `demo.rs:70,114,158`; host `lib.rs:18-24`, no `[features]` | Binary size, and a personal name in a public crate. It also blurs the kit's real surface before it moves to its own repository at M4. |
| R7 | **A silent default hides lost behaviour.** `decide_remembering` drops `remember` by default. A host that forgets to override it loses "allow for this session" or "always" with no failing test (deny-safe, but wrong). `WorkerSource` has 5 of 6 methods defaulted, three of them silently empty. | host `lib.rs:172-181`; `workers.rs:199-231` | Feature loss on the next host (the coordinator, O22) with no signal. |
| R8 | **Kit scope is growing ahead of the gate.** Inference settings, workers and the coordinator views (~100 KB of kit UI and host) landed before the gate's AssistantPanel, composer-model and SDK-testkit stories. `composer-model` (spec kit §1) does not exist yet. | `docs/spec.md`; `conversation-ui/src/{inference,workers}*` | Gate items still open while maintained surface grows. Each source still waits on O22 and O24. |
| R9 | **Files are near the 20 KB limit:** `conversation-ui/src/view.rs` 19.9 KB, `turn.rs` 19.4 KB, `chat/src/shell/sessions.rs` 20.1 KB (limit 20,480 bytes), `shell/mod.rs` 18.3 KB, `tests/shell.rs` 18.5 KB, `tests/view.rs` 18.3 KB, `tests/late.rs` 17.8 KB. | `wc -c` | The next feature on any of them fails "file sizes and names" in CI. |
| R10 | **The boundary check is a text match.** `use conversation_model::schema::Event as E` or a glob import passes it. "Only `ui` names GPUI" is not checked at all. | `xtask/src/main.rs:20-45` | Rule 3 and rule 5 can erode silently. |
| R11 | **Temporary ids for new chats.** A new chat is keyed `new-N` until `SessionStarted` re-keys it. Rename, pin or delete in that window goes to an id the host does not know. | `shell/mod.rs:247`; `sessions.rs:380-391` | Rare lost rename or pin on a slow create. |
| R12 | **The docs have drifted.** `PROGRESS.md` says the 4 Dec branches are "committed, not pushed"; #73, #76 and #77 are merged. The host's module doc still says the SDK adapter has not landed (`conversation-host/src/lib.rs:9-11`). There are 76 remote branches, many probably merged. | `git log`, `git branch -r` | A resuming session starts from wrong facts. |

## 3. Performance opportunities, ranked by impact

1. **Skip unchanged turns in `Replies::sync` (R1).** Store `turn.revision` in each `Reply` and return early when it matches. Compare against the streaming tail only, without building a new `String`: give `Turn` a `reply_into(&mut String)` or a borrowed `reply_parts()`. Expected result: per-token cost O(last turn) instead of O(thread). It needs no API change outside the kit.
2. **Batch the initial replay (R2).** Fold the durable prefix the stream returns in one `update`: drain whatever is ready with `now_or_never` in a loop, or chunk by N updates or by one frame. Then call `rows_changed` and `notify` once per batch. For a cold open, fold with `Thread::from_events` off the foreground and `scroller.reset(count)` once.
3. **Reuse the shell's session list (R2).** Pass the shell's `SessionEntry`s (or `Branch`es) into `ConversationView::open` instead of a second `list(SessionQuery::default())`. Re-list only on `forked`.
4. **Remeasure the rows that changed (R3).** Compare per-turn revisions before and after an `apply`, or after any local UI change, and remeasure those indices, not just the last. This fixes heights and keeps remeasure work proportional to what changed.
5. **Bound the thread cache (R5).** Keep an LRU of N views (for example 8). Pause the follow of views not on screen: keep `last_seq` and resubscribe when shown. Tie each `watch` subscription to its thread entry so delete drops it. This keeps the gate's 150 ms switch for recent chats and bounds memory for the rest.
6. **Small per-frame costs:** parse widget props once per call, not in both `resolve` and `render` (`widgets.rs:131,147`). Compute `status_layout()` once per render (`render.rs:111-119`). Borrow the `Ask` in `open_ask` instead of cloning it on every update. Avoid `deciding().to_vec()` per frame.
7. **SDK host:** fetch `models.info` concurrently (`join_all`) instead of one call after another (`conversation-sdk/src/lib.rs:228-254`). On `Gap`, resubscribe at once rather than after the backoff.
8. **Store:** create the pins table once at open, not on every `pins()` (`chat/src/store.rs:108`). Use an id→index map for the pin sorts (`sessions.rs:55-60,78-82`).

## 4. Simplification opportunities, ranked by impact

1. **One `TaskSet` for keyed in-flight work.** The "map of tasks keyed by a counter, removed when answered" pattern exists four times: `Requests` (`view/requests.rs:18-36`), worker controls (`workers.rs:128,285-302`), worker starts (`workers/start.rs:209-218`) and inference saves (`inference.rs:172`, `inference/form.rs:299-308`). One kit helper (`spawn(key, fut)`, `len`, removed on completion) would replace all four with one set of tests.
2. **One `Epoch` guard for late answers.** `loads` checks (view.rs, versions.rs, asks.rs, approvals.rs) and form `generation` counters (inference/form.rs, workers/start.rs) are the same idea. `begin() -> Token` and `is_current(token)` would remove the inline comparisons that each past review found a new hole in.
3. **One "read in flight" helper** for the coalesced reads in `WorkersView` and `InferenceSettings` (`reading`, `landed`, `again`, `error_since`).
4. **Gate the doubles (R6).** Put `ScriptedHost`, `FixtureHost` and `Memory*` behind a `test-support` (or `demo`) feature on `conversation-host`, and `chat::demo` behind `chat`'s. Move `SessionSummary` out of `demo` first. Make the greeting name come from the host's profile.
5. **Make the host trait explicit (R7).** Fold `decide` into one required `decide(session, approval, decision, remember: Option<Remember>)`, and make `WorkerSource::transcripts` and `changes` required.
6. **Split before the limit (R9):**
   - `view.rs`: move send, resume and request out to `view/send.rs`, and follow, connected and lost to `view/follow.rs`.
   - `turn.rs`: move prompt and edit box out to `turn/prompt.rs`.
   - `shell/sessions.rs`: move the model watch out to `shell/models.rs`.
   - The large test files: split by story.
7. **`copy.rs` in both crates.** About 68 `SharedString` fields, their docs and a hand-written `Default` are three lists kept in step. Grouped sub-structs (prompt, reply, status, tools), or a small macro that declares the field, its doc and its default once, would halve them.

## 5. Follow-up tasks

Each fits one branch and one pull request. All are inside this repository except where marked.

| # | Task | Fixes | Size | Check that proves it |
| --- | --- | --- | --- | --- |
| F1 | Perf harness: a generated 10,000-event fixture and two 1,000-message sessions. A headless test times open, the token-to-frame cost and the switch, and fails over budget, Linux numbers as a guard. `xtask perf` prints the Mac command for the orchestrator. | R4 | M | the new test; the Mac command goes to the orchestrator |
| F2 | `Replies::sync` keyed by turn revision; a borrowed reply tail. | R1 | S | F1's token-to-frame time flat in thread length; a test that an untouched turn's state is not rebuilt |
| F3 | Batch replay on open and reuse the shell's list. | R2 | M | F1 open time; a test that open makes one `list` |
| F4 | Remeasure the changed rows. | R3 | S | a test: toggle a widget on turn 0 of 3 and it is remeasured |
| F5 | Thread LRU, paused follows, `watch` subscriptions owned by their entry. | R5 | M | a test: open 10 chats, at most N live subscriptions; delete drops its subscription |
| F6 | `TaskSet`, `Epoch` and the read-in-flight helper in the kit; migrate the four users. | Simplification 1–3 | M | the existing late-answer tests unchanged and green |
| F7 | Feature-gate the doubles and the demo; move `SessionSummary`; remove the personal name from source. | R6 | S | `cargo build -p isonomic-chat` without features has no `ScriptedHost` |
| F8 | One required `decide` with `remember`; required `WorkerSource` reads. Note: touches every host, not the SDK wire. | R7 | S | compile errors guide it; existing approval tests |
| F9 | Split `view.rs`, `turn.rs`, `shell/sessions.rs` and the three large tests. | R9 | S | file-size check with headroom ≥ 3 KB each |
| F10 | Harden `xtask`: parse `use` trees for forbidden paths, and reject `gpui` / `isonomic_ui` / `isonomic_app::ui` outside `crates/ui`. | R10 | S | xtask tests with a seeded violation |
| F11 | Docs: update `PROGRESS.md` and the host module doc; list merged remote branches for the orchestrator to close (deleting needs approval). | R12 | XS | — |
| F12 | Re-key new chats on create, or queue rename, pin and delete until `SessionStarted`. | R11 | S | a test: rename before the create answers |
| F13 | Gate first: AssistantPanel with a fake client tool, `composer-model`, stories 1–8 and 12 against the SDK testkit, before more Projects or Inference work. | R8 | L | the spec's gate list |
| F14 | SDK host: concurrent `models.info`; immediate resubscribe on `Gap`. | Perf 7 | XS | an SDK test with a forced gap |

**Suggested order:** F1, then F2–F4 (measured against F1), then F9 (it unblocks the files F2–F5 touch). After that, F7, F6, F5, F10, F8, F11, F12, F14. F13 is the orchestrator's call on priority against O22 and O24.

## 6. What is sound and should stay

- The fold is pure and well bounded. `Thread` dedups by `seq`, drops live text on commit, and rebuilds safely on resubscribe. Turn lookup is `rposition`, so effectively O(1) on the open turn.
- Virtualization is real: `MessageScroller` over `ListState`. Markdown is parsed once per ended reply and streamed with `set_text` while open.
- Deny-safety holds on every host, and `decide` is the single point that sends an allow.
- One UI pin (`crates/ui`) and one platform seam (`ConversationHost`) keep the M4 move a directory copy.
- Requests in their own tasks, and late answers dropped by load, are covered by targeted tests (`tests/late.rs`, `tests/inference/late.rs`, `tests/workers.rs`).
