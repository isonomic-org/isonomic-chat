# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-10 · Editor v1.0.0-rc.9

- **What:** the editor moved to `v1.0.0-rc.9`. It still needs Isonomic UI at `ef4cf32`, which `UI_REF` is, so that pin and both of the library's patches stay as they were; `Cargo.lock` holds one `isonomic-ui`, and only the editor's crates change version.
- **Breaking in the editor:** pipe tables in Markdown now load as tables; in an editor that submits on Enter, Enter in a table cell submits; `@` opens the mention menu at once, so `@` then Enter puts in a date; a command's edit that only moves the selection now applies, and running it returns false. Chat links the editor but draws neither its composer nor its replies with it: the composer is Isonomic UI's prompt composer, and replies are its Markdown text view. No command, mention or table of the editor's is used here, so nothing changed and no behaviour of Chat's moved.
- **Tests:** 418 pass, 14 ignored.

## 2026-12-10 · Views v1.0.0-rc.6

- **What:** Views moved to `v1.0.0-rc.6`. It still builds on Isonomic UI `8d32204`, which `UI_REF` (`ef4cf32`) contains, so that pin stays; `Cargo.lock` holds one `isonomic-ui`. The release makes its open types safe to grow: the one change here is that the preview's clock is made with `Time::new`. The preview matches no Views enum and builds no other of its types, so nothing else changed. Also new for previews: links in a view's text take the keyboard focus, capped containers scroll, and a streamed change costs only what it changed.
- **Tests:** 418 pass, 14 ignored.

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

## 2026-12-09 · SDK at adfdc03, harness at 25a19d8

- **What:** `SDK_REF` moved to `adfdc03` and the harness pins to `25a19d8`. Neither changes the wire or anything an app must do. The harness adds an undo the person confirms after a conflict, which overwrites outside changes and moves what was there to the Trash. Undo is not offered to apps, so nothing here changed. Chat reads no model usage, so the usage meter question does not arise; the meter is not part of version 1. `UI_REF`, the editor pin and the shared checks stay as they were.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · Editor v1.0.0-rc.8

- **What:** the editor moved to `v1.0.0-rc.8`. It still needs Isonomic UI at `ef4cf32`, which `UI_REF` is, so that pin and both of the library's patches stay as they were. `Cargo.lock` holds one `isonomic-ui`, and the replication crates are unchanged at the versions the editor pins.
- **Breaking in the editor:** the extension API's preview feature is gone, and what it gave is always built. Blocks, positions, cell keys and the extension types are open for later fields and cases. Chat never named the feature, and builds or matches on none of these types, so nothing here changed.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · Editor v1.0.0-rc.7

- **What:** the editor moved to `v1.0.0-rc.7`. It needs Isonomic UI at `ef4cf32`, which `UI_REF` already is, so that pin and both of the library's patches stay as they were. `Cargo.lock` holds one `isonomic-ui`, and the replication crates are unchanged at the versions the editor pins.
- **Breaking in the editor:** its content, selection and affinity enums are open for later cases, and table row and column IDs are 128-bit. Chat links the editor but matches on none of these and uses no table IDs, so nothing here changed. The extension API stays off.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · SDK at 263987f, harness at ffbc903

- **What:** `SDK_REF` moved to `263987f` and the harness pins to `ffbc903`. Neither changes the wire or anything an app must do. The file service can now refuse an undo whose places were changed another way since; undo is not offered to apps or called by any tool, so Chat never sees it. A file change approved as one that can be undone may now be refused when its place changed since; that comes back as an ordinary tool error with the engine's message, so nothing here needed a change. The shared checks stay at `6fb5f4d`: the newer workflow only adds `.jsonl` files to the size check, and Chat has none.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · Chat's manifest names the files kit

- **What:** Chat's manifest now names the files kit, and no other kit, so the shell can link a folder for Chat. Before, the engine refused such a grant because the manifest named no kit. Chat's sessions are offered file tools only in folders the person has linked for Chat.
- **Tests:** `crates/chat/tests/folders.rs` links a folder for Chat against the test engine, and checks that the same grant is refused under a manifest without the kit. 397 pass, 14 ignored.

## 2026-12-09 · Editor v1.0.0-rc.6 and Isonomic UI at ef4cf32

- **What:** the editor moved to `v1.0.0-rc.6` and `UI_REF` to `ef4cf32` (Isonomic UI's main, the commit the editor needs). The editor still uses the library's old address; the new one is patched to the same sibling checkout too, and the build workflow checks the library out by its new name. `Cargo.lock` holds one `isonomic-ui`, and the replication crates are at the versions the editor pins.
- **Blocks of unknown types:** the editor now draws a block of a type that is not registered as one read-only row. Chat links the editor but edits no documents with it yet, so nothing here changes. The extension API stays off.
- **Tests:** 395 pass, 14 ignored.

## 2026-12-09 · A tool with no result ends with its turn

- **What:** a tool call whose result never came (passed over as a gap, #105) kept its card running after the turn had ended. The card now shows the existing failed state once its turn is no longer open; while the turn is open, or after it is continued, it shows running as before. No new text or component.
- **Tests:** 395 pass, 14 ignored.

## 2026-12-09 · A gap in a session's events is passed over

- **What:** an event the engine can never send (too large for one frame, or malformed) used to end the session stream, and the view followed again from just before it, met the same gap and kept reconnecting, so nothing after it showed (#103). `SdkHost` now passes over a gap and reads on, as the SDK's stream does: the view keeps following, and later turns arrive.
- **Chosen:** skipping past the gap rather than showing the conversation as incomplete with a reload. Reading the session again from the start meets the same gap, so a reload brings nothing back, and an incomplete marker would need a new component. The event is still in the session log.
- **Tests:** 394 pass, 14 ignored. `tests/gaps.rs` sends a reply over the frame limit and checks that every other event arrives, the next turn arrives on the same stream, and only one subscribe is made.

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
