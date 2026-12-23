# Status archive 5

Older entries of `status.md`, newest first. Earlier ones are in `status-archive-4.md`.

## 2026-12-06 · The version 1 batch: six branches together, fixes, the performance gate's measures (gap 18)

- **Together:** `feat/agents-chat-next` (#78) and six other branches (delete all chats, the assistant panel, dashboard states, General settings and two documentation branches) are merged into one branch on main. Settings has three pages, General, Inference and Chats (`SettingsPage`, one enum in `shell/general.rs`); `open_settings` opens General, `open_settings_page` the page asked for, each opening afresh (`settings_page` says which). The coordinator's thread shows reasoning as set, like the chats and the transcript. Design-diffs C9 stays the thread; delete all is C10 and the assistant panel C11.
- **Fixes:** a setting changed before the stored ones were read (a failed or late read) is laid over what the store holds (`GeneralSettings::over`) instead of writing the defaults over it. A worker that finished after it was ticked is left out of a new worker's `after`. A workspace with no workers no longer says "No workers with this status" unless a filter is on. A change of the reasoning display shows on replies already drawn (an expanded row has its own id, `ReasoningDisplay::row_id`). `tests/app.rs` expects the settings read; `tests/settings.rs` asserts the page opened.
- **Gap 18:** `conversation-ui/tests/perf.rs` (opt-in, offscreen like the gallery, release only) times opening the 10,000-event thread (budget 300 ms), the slowest frame while wheeling up it (16.7 ms) and switching between two 1,000-message conversations (150 ms); `PERF_GATE=1` fails a measure over budget. It found the open at 16.5 s: every update was folded in and announced on its own. Updates that already wait are now folded in together, up to `metrics::UPDATE_BATCH` (`view/follow.rs`, the architecture notes' F3 in part): 249 ms here, on Linux's software renderer; scrolling 3 ms a frame, the first switch 36 ms, later ones 3 ms. The fixture tests went from 41 s to 9 s. The reference Intel Mac's numbers are still the gate's: the command is in `PROGRESS.md`.
- **Not yet:** a turn's date and language are still not sent (O25); only the location opt-in goes with a new session. A setting that could not be saved says so but is not tried again. Delete all archives one request per chat on the SDK host (no batch call). `WorkerSource::controls` is empty unless a source says otherwise, so a real source must name its controls (O22). Gap 9 (attachments) waits on a product decision; gap 19 needs designs for those screens.
- Tests: `conversation-ui/tests/fixtures.rs` (updates that wait together are folded in together), `thought.rs` (a change of display on a drawn reply), `new_worker.rs` (a worker done since it was chosen), `chat/tests/settings.rs` (a change after a failed read keeps the rest as stored; the three pages).

## 2026-12-05 · The coordinator's thread (W8)

- **The kit:** `Workspace::thread` names the coordinator's session for a workspace: where the person and the coordinator talk about its work. `WorkersView` shows a button for it beside the repositories (`WorkersCopy::thread`) and asks its owner to open it (`WorkersEvent::OpenThread`, `open_thread`); a workspace with none shows no button, and asking does nothing.
- **Chat:** Projects › Coordinator thread opens it in the kit's conversation view on the workers' host (`Route::Thread`, `ChatShell::coordinator_thread`), written in, not read-only, with no model menu and "Write to the coordinator" in the composer. A new worker source closes it, as it closes a transcript. The demo's engine project has a thread with the coordinator's plan; whatever the person writes, it answers at once (`ScriptedHost::standing_reply`; `play_sends_through` plays the sent session's reply through, apart from `play_through`, which plays only an answered session).
- **Not yet:** on a backend the source is still not offered (O22 now asks for `thread` on each workspace). The coordinator's own reports into the thread arrive as session events, so nothing more is needed here once the engine records the session. The thread's look is not settled yet (design-diffs C9).
- Tests: `conversation-host/tests/threads.rs` (a workspace names its thread; a standing reply, played through or pumped), `conversation-ui/tests/threads.rs` (opening it, none, a thread on a later read), `chat/tests/threads.rs` (opened written in, the coordinator answers; a new source closes it). Screenshot: new `projects-thread`.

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

## 2026-12-05 · The assistant panel, with a fake client tool (gap 10)

- **The kit:** `AssistantPanel` (`conversation-ui/src/assistant.rs`) is a conversation an app keeps beside its own work: a header (title, new conversation, close; Isonomic UI's ghost icon buttons) over the kit's `ConversationView`, unchanged. The app hands it its client tools (`ClientTool`: a `ToolBinding` for the row, the `ToolSpec` and `run`) and a `ClientChannel` (the SDK's `tools.register_client` and `tools.result`). The panel registers the tools when a session starts or opens, hands each client call of the open turn to its tool once, and sends the answer back; it reads the folded thread and nothing else, so the conversation model, the host trait and the view did not change.
- **Deny-safe:** a call that declares effects, or whose tool does, runs only once an approval for that very call was allowed; a pending or refused one never runs it. A call to a tool the app does not have is answered `tool.unknown`, never guessed at. The person still decides on the view's own approval card; the panel decides nothing.
- **Not yet:** no SDK adapter implements `ClientChannel`; the SDK client already has `register_client_tools` and `tool_result`, so it is a thin mapping. `ClientChannel` may move into `conversation-host` once that adapter exists (a kit change, so later). No app mounts the panel yet.
- Tests: `conversation-ui/tests/assistant.rs` (nine, against a fake host whose model calls the fake `add_note` tool and waits: registration, one run per call, an answer that goes back, approval allowed and denied, effects without an approval, an unknown tool, a failing tool, reopening a session with a call waiting, new conversation and close). Screenshots: `cargo test -p conversation-ui --features test-support --test assistant_shots` draws `assistant-empty`, `assistant-answered` and `assistant-approval`, light and dark.

## 2026-12-05 · Settings › General and the turn context (gaps 6 and 8)

- **Settings › General (Chat):** a page before Inference, of Isonomic UI's setting rows: Default model (Recommended, or a listed model; the next chat runs on it), Reasoning (Collapsed, Expanded, Hidden), Style (Normal, Concise, Detailed) and Share my location (off until turned on). `ChatShell::set_general_settings` applies and keeps them; `open_settings_page` opens a page (Settings opens on General). They live in Chat's store, a `settings` table in its own schema (`Store::settings`, `save_settings`); a store that cannot be read keeps the defaults and the page says so, as it does for a refused write. A late read never undoes a change made meanwhile.
- **Reasoning (kit):** `ReasoningDisplay` and `ConversationView::set_reasoning`. Expanded opens the thought row from the start (the thinking indicator's `default_expanded`); Hidden leaves it out once the words come, and while thinking the row says only "Thinking". Chat applies it to every open chat and transcript.
- **The turn context (kit, gap 8):** `SdkHost::with_turn_context` reads a `TurnContext` (date, language, style, location opt-in) for each create and send. Chat's comes from its settings, the local date and the system locale (`settings::turn_context`). `sessions.create` now sends `location_opt_in` as set; before, always false.
- **Deviations:** the SDK has no field for the style, nor for a turn's own date and language (the engine adds its own date and language from the person's locale), and no call changes a chat's opt-in once created: each is a `TODO(isonomic-sdk, requests O25)` in `conversation-sdk/src/lib.rs`, and O25 asks for them. So the style is stored and shown but changes no reply yet, and the opt-in applies to new chats (its words say so). The page is not in the design (design-diffs C4).
- Tests: `conversation-ui/tests/thought.rs` (closed by default, open, hidden), `conversation-sdk/tests/context.rs` (the engine's context shares a location only with the opt-in), `chat/tests/settings.rs` (store, start, change, refusals, the context read per turn, locales). Screenshot: new `settings-general`; the Inference scenes open their page by name.
