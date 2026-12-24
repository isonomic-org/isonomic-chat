# Status history

Older entries of `status.md`, newest first. Earlier ones are in `status-archive-5.md`.

## 2026-12-10 · A turn's prompt in its own module

- **What:** the prompt's bubble and its edit field moved from `conversation-ui/src/turn.rs` to `turn/prompt.rs`, unchanged, so the turn's file has room again (14.6 KB). Nothing visible changes.
- **Tests:** 418 pass, 14 ignored.

## 2026-12-10 · View documents drawn live in the thread

- **What:** a turn's `artifact` events are kept on the turn (`Turn::artifacts`, each at its latest version). A view document (`application/vnd.isonomic.view`) is drawn live under the reply of the turn that last wrote it, in a frame with the word Preview and its title. Its body is read from the host (`ConversationHost::artifact`, `artifacts.get` through the SDK). A new version replaces the source of the same pane, so the state of nodes still there is kept. The view's host refuses everything but the clock (data, queries, calls, links, images, slots, notices, questions, dialogs), and its popups stay inside the frame; the frame says what kind of request was refused (never the names the view wrote) and how many problems the document has. A read that fails says so, and Show preview tries it again. At most four previews draw live in a conversation; the older ones offer Show preview. Views is linked at `v1.0.0-rc.5` through `ui::views`; it needs nothing newer of Isonomic UI than `UI_REF`, and `Cargo.lock` holds one `isonomic-ui`.
- **Not yet:** no engine writes view documents yet, so this runs against the scripted host only. Choosing between variants of a view waits on an ask the engine does not offer yet. Views are drawn once their call ends, not while they are written. The clock is in UTC.
- **Tests:** `crates/conversation-ui/tests/previews.rs`: a view drawn in its frame, a new version keeping the view's state, nothing reached outside the frame (the view's own button is refused and nothing opens), a broken document's problems, the live cap and Show preview, and the conversation opened again reading only the newest version, a failed read tried again when asked. 418 pass, 14 ignored (with the gap tests above).

## 2026-12-10 · A turn with events passed over is marked incomplete

- **What:** when the host passes over an event it can never deliver (too large to send, or malformed), the kit now gets a gap update in its place instead of nothing. The thread marks the turn open at that point as incomplete, and the turn shows a note that part of the response couldn't be loaded. Following again starts after the gap. A lost `turn.end` is closed by the next turn's start, and a lost `turn.start` is made up for by the turn's own events, adopting a prompt that was waiting, so the composer is not left busy. Text that streamed for a reply whose `assistant` event was passed over stays on show. A tool card with no result once its turn has ended now says no result came back, and a question still open when its turn ended shows as not answered.
- **Lost starts:** a lost `turn.start` is taken as the start of a prompt waiting to be confirmed; else, when the last turn can be continued and the first event seen is not a prompt, as its continuation; else as a new turn with no prompt yet. A version read fails, as before, only when the events at and just after its fork point were never sent.
- **Breaking:** `Update` has a new kind, `Gap`, and is now open for later kinds: a `match` on it outside the kit needs a `_` arm.
- **Known limits:** a lost `turn.end` on the last turn, with no turn after it, still leaves that turn running: nothing in the log says the turn is over. A gap reported live only once the next event came may mark a prompt just sent as incomplete. A lost start of a woken or delegated turn while a prompt waits is taken as that prompt's turn.
- **Tests:** `crates/conversation-model/tests/gaps.rs` folds fixture logs with one event passed over (a reply, a tool result, a turn's start and end). `crates/conversation-ui/tests/gaps.rs` reopens conversations through the scripted host, which can now pass over events on a read, including a continued reply whose start was lost and version reads with a gap before or at their fork point. 411 pass, 14 ignored.

## 2026-12-09 · SDK and harness moved

- **What:** `SDK_REF` moved to `73d0aae` and the harness pins to `2a3109c`; the shared checks to `6fb5f4d`. `UI_REF` and the editor pin are unchanged.
- **Errors:** the SDK's error kinds are open to additions now. The new ones (a value the wire cannot carry, a request over the frame limit, no answer in time, an overflowed stream) each have their own code; a later kind shows its own text under `client`.
- **A stream that falls behind:** the SDK closes a session stream that holds as much as it keeps unread and says where it stopped. `SdkHost` opens it again from there at once, so the view misses no event and shows no reconnect. If that subscribe fails, the stream ends and the view follows again as after a dropped connection. `tests/behind.rs` covers it with 150 long turns on an unread stream.
- **Timeouts:** the SDK now gives up on a call that goes unanswered. A follow that times out is tried again, as after a dropped connection, rather than shown as a refusal.
- **Tests:** 393 pass, 14 ignored (the known stress breakages).

## 2026-12-09 · Isonomic UI renames

- **What:** `UI_REF` moved to `c10e09e`. The copy control is now `CopyButton` (was `Clipboard`); `turn.rs` uses it for the prompt and code-block copy actions. Chat links no key-hint or drawer component, so nothing else changed. `Cargo.lock` is unchanged (Isonomic UI is a path dependency) and holds one `isonomic-ui`; the editor patch still builds. No visual change.

## 2026-12-07 · Chat's features on a real engine

- **What:** every end-to-end scenario ran against a real engine (isonomic-capsule `main` at `773817d`) with its database, cache, vector database and model server, all 30 catalogue chat models, four local tool servers, an orderly restart, a `SIGKILL` and a model server killed mid-reply. The run, scenario by scenario, is `docs/real-engine-run.md`.
- **Result:** 61 of the 66 features run there pass; 26 of 30 catalogue chat models install and answer. The five failures are engine faults: client tools are not served (isonomic-capsule #117) and `ask_user` is never offered (#118). Both are still on the engine's `main` at `a583709`; the five scenarios are marked as known failures with their issue, so a real-engine run passes while they stand and fails once they are fixed, to have the mark removed.
- **Filed:** isonomic-capsule #117, #118, #119 (titles), #121 (a failed download keeps its part); isonomic-harness #85 (any number of calls in one step); isonomic-inference #57 (a catalogue file that changed). Added to inference #56 and #58, which another report had opened for the same models. The 14 stress breakages were already filed (sdk #78 to #83, harness #74 to #81) and are still open.
- **New scenarios:** `install` (downloads, a cancel, refusals, the whole catalogue in turn), `servers` (a local server added, one that cannot start, connections after a restart), `load` (chats asking at once, a stop in one), and a model server that dies mid-reply. All are opt-in on top of `ISONOMIC_ENGINE_SOCKET`; in a workspace run they say they were skipped.
- **Fixed in the scenarios:** the client tool's schema had no properties, so a real model could write only `{}`; a stop could land before a real model's first word; the list may trail the title event; a read asked for the operation meant for acting; a wait that runs out now prints where the thread stood. The whole-catalogue check in `models` runs only with `ISONOMIC_FEATURE_MODELS=all`.
- **Coverage:** `docs/feature-coverage.md` lists 135 features (10 new: downloads, local servers, crash and model-server recovery, chats at once, attachments as not offered); its real-engine section moved to `docs/real-engine-run.md` to keep the file under the size limit.
- **Not run:** remote models (the engine has none yet, isonomic-capsule #100), connections that need an account, and timings on the reference Intel Mac.

## 2026-12-07 · Builds of every merge

- **The workflow:** `.github/workflows/build.yml` runs on every push to main and on a manual run of main. It builds `examples/dev` in release mode for macOS (Intel), Linux and Windows with the pinned toolchain and the same sibling checkouts as the checks, and packages each one. Each package holds the program, named `isonomic-chat`, and the licence.
- **Private, decided:** the program includes isonomic-harness, the SDK and Isonomic UI, whose sources are private, and this repository is public, where anyone signed in can download a run's artifacts. So nothing is kept as an artifact of the run or published as a release, and there is no other way to get a build: a leg that cannot upload fails. Signed releases come later.
- **The macOS leg:** runs on every merge, for Intel only (it builds for `x86_64-apple-darwin`). A newer push cancels the push build before it; a manual run has its own group, so it neither cancels a push build nor is cancelled by one. If it runs too often, move it to a schedule or a manual run.
- **The pins:** Isonomic UI's commit is read as the checks read it, `UI_REF` here while the file exists, else the SDK checkout's; a missing or empty pin (either sibling's, or the toolchain's) fails the build instead of building a default branch.
- **Windows:** a release build of `examples/dev` is a window program (`windows_subsystem`), so it opens no console. Isonomic UI leaves the application manifest to the host program and `examples/dev` embeds none, so it may start without per-monitor scaling until it does.
- **Not checked here:** only the Linux build and the packaging were run before merge. The workflow runs only on main, so the macOS and Windows legs and the first upload run on the merge; a failure there fails this workflow alone, not the required checks. The builds are unsigned, so macOS and Windows warn on first open.

## 2026-12-07 · Feature coverage, end to end

- **What:** `docs/feature-coverage.md` lists every Chat feature (125) with its status and what covers it. `crates/conversation-sdk/tests/features` drives each one the platform carries through `SdkHost` and `Thread`, over the SDK's client and protocol, to an engine's session host and models; `crates/chat/tests/store_engine.rs` does the same for Chat's pins and settings in its own schema.
- **Where it runs:** on the in-memory engine with a scripted model, in every `cargo test --workspace` (45 scenarios, under a second, and 4 for the store). With `ISONOMIC_ENGINE_SOCKET` the same scenarios run on a real engine: on every chat model it lists (`ISONOMIC_FEATURE_MODELS=all`), its connections (`ISONOMIC_FEATURE_CONNECTORS`) and its restart (`ISONOMIC_ENGINE_RESTART`), asking for tool calls and questions in plain words. Real-engine scenarios run one at a time. The real-engine path is checked in every run over a Unix socket in front of the test engine.
- **Coverage:** 64 of 125 end to end here, 5 more written for a real engine only (the whole catalogue, connections read and acted through, an engine restart, the store on a real database), 37 by view tests only, 10 with no test, 9 not offered on a backend (Projects, Settings › Inference).
- **Found:** nothing new on the in-memory engine. A client tool's approval offers no remembering, so "for this chat" is held to once there; the scenario follows what each request offers.
- **Not run:** no engine, model server or tool server runs here, so nothing ran on a real engine yet.
- **Stress suite, fixes:** the target is built and linted with the workspace again and its scenarios run with `ISONOMIC_STRESS=1` (each says it was skipped otherwise); the memory scenarios wait for every turn before they purge or read the resident size, which now fails loudly when it cannot be read; `STRESS_PRESET` names the preset; the report keeps S1, S2 and H1 to what is seen and wanted, with the detail in their issues.
- **Deviation:** `isonomic-chat` gained `tokio` as a dev-dependency for the real-engine store scenario (one `Cargo.lock` edge).

Older entries are in `status-history.md`.

## 2026-12-06 · The stress suite

- **What:** `crates/conversation-sdk/tests/stress`, a test target built with the workspace whose scenarios run on request: `ISONOMIC_STRESS=1 cargo test -p conversation-sdk --release --test stress -- --test-threads=1`. `STRESS_SCALE` multiplies every size. It drives the session host, the client and the engine's interfaces through `SdkHost` and `Thread` against the SDK's in-memory engine. No UI changed.
- **Holds (23 scenarios, 14 s):** 10,518 events in one thread; 300 sessions at once; 8 clients on 8 threads; racing sends, stops and continues; 200 stops mid-stream; 100 reconnects; a restart with a turn open; payloads to 900 KB; 60 approvals, and 50 answers racing for one; a model that keeps failing; memory flat over create and purge.
- **Breaks (14, each an ignored test that asserts what should happen):** `docs/stress-report.md`, S1 to S6 (isonomic-sdk #78 to #83) and H1 to H8 (isonomic-harness #74 to #81). The high ones: a message or a reply over 1 MiB takes the connection with it (S1, S2); one stalled model request fails the session for good (H1).
- **Not reached:** isonomic-inference. Nothing here runs a model server; the report says what that would take.
- **Chat's own, not changed here:** the catalog asks `models.info` once per model; a turn whose events can never arrive shows as running. Both are in the report.
- **Deviation:** the restart scenarios build the session host themselves over a store that outlives it (`restarts.rs`), since the in-memory engine cannot restart its host; `conversation-sdk` gained `isonomic-testkit` as a dev-dependency for the engine's fault switches (`Cargo.lock` gained that one edge).
- Tests: the suite itself; nothing else changed.

## 2026-12-06 · The two-pane shell

- **Frame:** a 44 bar, a 52 rail and two rounded panels. The first joins the sidebar (236) and the conversation; the second pane sits beside it, as wide as the conversation. `shell/panes.rs` draws the frame, `bar.rs` the bar, `rail.rs` the rail.
- **Bar:** the sidebar's toggle, the open chat's title with More for its menu (pin, rename, delete), the second pane's tab and its toggle. The header inside the panel is gone.
- **Rail:** the window's shell header in its narrow form at the top (Chat tells the window `Collapsed` for good), Settings at the foot. It stays when the sidebar closes, and then carries New chat, Search and Projects as icon buttons, so a narrow window still reaches them by pointer.
- **Sidebar:** New chat with Search beside it, Projects, then Pinned and Recents; chat rows carry no icon and the selected one is medium. No wordmark; Pinned no longer folds.
- **Second pane:** closed until asked for (the bar's toggle, `ToggleSecondPane`); it closes under 1,280, where its toggle is disabled and nothing opens it. Mod-\\ toggles it. It is exactly as wide as the conversation, and the bar's columns start and end with the panels under them (a panel's borders and a column's padding no longer skew the shares). Nothing opens in it yet, so it shows a labelled placeholder.
- **Names:** the sidebar's and the second pane's toggles carry accessible names, by state. The placeholders are tracked in `docs/name-map.md` (the shell's frame).
- **Differences:** `docs/design-diffs.md` A1 to A7 (shell), B1 to B8 (sidebar), C21 to C24 (title, rename, delete, the composer).
- **Asked of others:** what Isonomic UI and the SDK lack for the shell is O28 and O29.
- **Isonomic UI:** `UI_REF` moved to main (`99445bd`); the components Chat links did not change and `Cargo.lock` did not move.
- Tests: `chat/tests/panes.rs` (the frame, the second pane's toggle, tab and fit, narrow windows and the first frame, the bar's title and its menu's pin, rename and delete), `rail.rs` (the header's box, the room under the bar, an app switcher in the box), `frame.rs` (the panes' equal widths, the bar's columns over the panels, the rail's buttons with the sidebar closed, the toggles' names, the second pane's key), `app.rs` (the header on the rail); screenshot state `two-panes`, and `SCREENSHOT_ONLY` to draw named states.

## 2026-12-06 · The version 1 batch, second round: Isonomic UI only, fixes

- **Isonomic UI at main:** a `UI_REF` here (`07898bc`) pins Isonomic UI ahead of the SDK's (`cf92803`); the shared workflow reads it first, the SDK at `7206373` builds against it unchanged and `Cargo.lock` did not move. It goes once the SDK moves its own (O27). Locally the sibling checkout sits at `UI_REF`.
- **Workers on the dashboard:** the hand-built board of tiles is gone; workers draw on Isonomic UI's `MultiAgentDashboard` again (`workers/tiles.rs`, `render.rs`). Its words and buttons are its own: a queued worker shows as Waiting with "Queued" on its line, Open on a worker that asks answers it, and a button the source does not take is refused in the source's words (`WorkersView::press`). `WorkerAction`, `actions`, `act` and the status and action words in `WorkersCopy` went with the board. What the dashboard lacks is O23 (design-diffs C1, C2, C8).
- **No Style setting:** Settings › General shows the default model, reasoning and the location opt-in. The response style is not shown, stored or sent until the SDK carries one (O25); `TurnContext` has no `style`. A `style` row an earlier build stored is skipped.
- **Deletes:** a chat still under its local id (`new-N`, started here and not yet named by the host) is never sent to the host. Deleted, alone or with all, its conversation is kept out of sight until the host names its session, which is then archived; one the host refused to create is only dropped (`shell/writes.rs`). When the host refuses some of a delete all, the chats it did archive lose their pins and the rest keep theirs, on either store: no store call is made before its turn.
- **Reasoning:** a change of the display measures every row again, not only the last.
- **Settings** (General): the settings' sidebar is 236 wide, its pages carry icons and each group sits on a filled card. What the component cannot do is S2 to S7 and O26. The two-pane shell's differences are A1 to A7, B1 to B8 and C21 to C24.
- **Not yet:** O23, O25, O26 and O27 are written in `requests.md` but not filed yet.
- Tests: `chat/tests/delete_all.rs` (pins after a refused archive; a chat the host never named; one deleted before it was named, alone and with all), `conversation-ui/tests/workers/tiles.rs` (statuses on the dashboard's states, Open answering, buttons reaching the source, a source that takes none), `thought.rs` (a change of display on replies off screen; it does not tell the old measuring from the new, which shows only in the list's extent).
