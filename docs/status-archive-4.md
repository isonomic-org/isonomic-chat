# Status archive 4

Older entries of `status.md`, newest first. Earlier ones are in `status-archive-3.md`.

## 2026-12-04 · A worker's questions, answered from Chat

- **The kit:** `Worker::question` is what a worker waits on the person for. Its tile shows Waiting (when running or queued) with "Asks you: …" in its line (`WorkersCopy::asks`). `ConversationView::set_answers_questions` lets a read-only view still show the question card and send the person's answer, and nothing else: no message, stop, decision or new version (`may_answer`).
- **Chat:** a worker's transcript opens read-only and answers questions, so the person answers a worker from Projects › Open. The demo's "Update the wire docs" worker asks which version the docs describe; its transcript waits on the question, and once answered, the reply finishes (`ScriptedHost::play_through`) and the tile stops waiting: `MemoryWorkers::with_transcripts` wraps the host so an answer the host takes clears that worker's question and reports it, as a coordinator would.
- **Not yet:** on a backend the source is still not offered (O22, which now asks for `question` on each worker). Approvals in a worker's transcript stay without buttons. The dashboard has no Answer action (O23); Open does it (design-diffs C8).
- Tests: `conversation-ui/tests/read_only.rs` (a read-only view that answers sends only the answer), `conversation-host/tests/worker_questions.rs` (an answer clears and reports the question; a refused one leaves it), `chat/tests/screens.rs` (a worker's question answered from its transcript). Screenshots: `projects` (the asking tile), new `projects-worker-question`.

## 2026-12-04 · New worker flow: review fixes

- **Try again, read-only:** `ConversationView::retry` does nothing in a read-only view; before, it took the refused message out of the thread before the send was turned away.
- **A form on its way:** while a start is on its way, the form takes no edits: `pick_repository`, `pick_placement` and `fill_brief` change nothing, the radios are disabled and the brief's textarea is disabled until the source answers. A refusal opens it again.
- **Reads coalesce:** a `Stale`, or a worker in a workspace not read yet, while a read is on its way no longer drops that read for a new one; it asks for one more read once it lands, however many came. A worker started during a read is laid over that read's answer.
- Tests: `conversation-ui/tests/read_only.rs` (a refused message stays on Try again), `tests/new_worker.rs` (no edits while starting), `tests/new_worker/reads.rs` (Stale during a read, unknown workspaces during a read, a start landing during a read). Each but the last fails without its change. The test source moved to `tests/new_worker/held.rs`.

## 2026-12-04 · A new worker from a project, and live worker status

- **Review fixes first.** A secret field is trimmed, and spaces only is no key: a required one is missing (`draft_problem`, in the form and the host alike) and an edit keeps the stored one (`MemoryInference` never stores a blank key). A save from a closed form tells another form open on the same endpoint which secrets are stored now, and the words in their empty fields (`InferenceSettings::secret_kept`). A new worker source closes the transcript the old one opened and goes back to Projects. A message given back in a read-only view is not put in the hidden composer: the notice shows it ("Your message wasn't sent because another conversation opened: “…”"), and it goes to the composer once the view can be typed in.
- **New worker (kit).** Each workspace in `WorkersView` has a "New worker" button when its source can place workers (`WorkerSource::placements`). The form, built from Isonomic UI's card, labelled fields, radio groups and textarea, asks for the repository (chosen for the person when there is one), where it runs (this machine or a remote cell, the first offered chosen) and the brief. Nothing starts until each is chosen and the brief has words; a start already on its way is not asked for twice. `WorkerSource::start(WorkerBrief)` answers the queued worker, which the workspace shows first; a refusal shows on its own form, or on the view once that form is closed (`WorkersEvent::Started` tells the owner).
- **Live status (kit).** `WorkerSource::changes` is a stream of `WorkerChange`: `Updated` (a worker's state, cell, progress, steps, spend) or `Stale` (read again). The view follows it from the start, shows a "Live" badge while it does, and lays a change that landed during a read over that read's answer. `MemoryWorkers` places workers, reports every start, control and `report`, and says `Stale` on `set`.
- **The engine's coordinator interface** (isonomic-agents `feat/workstreams-2`, `4fdc86e`): `WorkerBrief` is shaped on `Coordinator::add_task(Task { brief, repositories, placement })`, and `Placement` is the engine's (local or remote, no cell name: the worker's `Cell` says which remote cell it got). It is still in-process only, so Chat's real source waits on the SDK calls: `coordinator.start` and `coordinator.changes` are added to O22. On a backend, Projects still says it is not offered.
- **Chat:** the words ("New worker in {name}", the brief's hint) and the `Started` event; the demo's projects start workers locally or remotely. Screenshot `projects-new-worker`.
- **Deviations:** the form has no frame in the design file (design-diffs C7). The engine's brief takes several repositories and dependencies (`after`); the form asks for one repository and none.
- Tests: `conversation-ui/tests/new_worker.rs` (seven: choices, checks, the trimmed brief, a start asked twice, refusals, live changes, a change during a read), `conversation-host/tests/workers.rs` (two), `chat/tests/screens.rs` (a worker started from a project and followed live; a new source closes the transcript), `conversation-ui/tests/inference/review.rs` (two), `tests/late/returned.rs`, `conversation-host/tests/inference.rs` (blank keys).

## 2026-12-04 · Follow-ups: unsent messages, field labels, read-only transcripts; the engine's interfaces

- **A message whose new session lost the race:** when another load began while the first send's session was being made, the session is archived (the host has no delete, so archive is the clean-up), the words go back into the composer ahead of anything typed since, and the status bar says why ("Your message wasn't sent because another conversation opened. It's back where you type.") with Dismiss, until the next send or load (`ConversationView::notice`, `composer_text`).
- **Field labels in refusals:** `draft_problem` answers a `MissingField` (id for the form, label for words); `MemoryInference` refuses with "Base URL is required.", never `base_url`.
- **Read-only transcripts:** the kit's `ConversationView::set_read_only` hides the composer and the question card, draws approval cards without buttons, keeps only Dismiss and Try again (load) in the status bar, and sends nothing: no message, answer, decision, stop, continue, edit or new version. Versions can still be browsed. A worker's transcript opens read-only.
- **Workers:** the view redraws when a pause, resume or stop starts waiting and when it is answered.
- **The engine's interfaces (isonomic-agents `feat/initial-import`, `74604b8`), not wired:** the coordinator (`Coordinators`, `Coordinator::status`, `Project`, `Task`, `TaskState`) and the gateway's settings (`providers_remote::settings::InferenceSettingsService`) are in-process libraries the engine links; that repository says apps reach them only through the SDK, whose calls do not exist yet (its requests to isonomic-sdk 1 and 2, our O22). Linking them here would put the engine (tokio, a sibling checkout of isonomic-inference by path) inside the app and bypass the host. `MemoryInference` and `MemoryWorkers` stay demo-only; the gaps between the engine's types and the kit's traits are in O22.
- Tests: `conversation-ui/tests/late.rs` (the session is archived, the words come back, the notice shows and is dismissed), `tests/read_only.rs` (three), `tests/workers.rs` (redraws), `conversation-host/tests/inference.rs` (labels, not ids), `chat/tests/screens.rs` (a transcript opens read-only).

## 2026-12-04 · Late answers, second pass: in-flight saves and stale refusals

- **Inference settings:** a save while the form's own is on its way does nothing (Save shows loading; Enter goes through the same check); a save that lands after its endpoint was removed brings nothing back; removing the endpoint being edited drops the form's test with the form; a read that began before a save or a removal keeps both when it lands.
- **Workers:** a refusal (or "no transcript") shown while a read is on its way stays; only a read started after it clears it.
- **Conversation view:** a refused send, fork, stop, continue, reply or decision asked for before another load began is not shown on what that load put up, like a late success.
- Tests: `conversation-ui/tests/inference/late.rs`, `tests/late.rs`, `tests/workers.rs` (each fails without its change).

## 2026-12-04 · Late and side-by-side answers

- **Workers:** each pause, resume or stop runs in its own task, keyed by when it was asked for, so a later one (on the same worker or another) never drops an earlier one; each leaves once answered (`pending_controls`).
- **Inference settings:** each form opened gets a number, and a save's answer closes or marks only the form it came from; the list still takes the saved endpoint. Saves run side by side. A removal's failure is the section's `notice`, kept apart from a failed read and cleared by the next successful removal or save; asking to remove an endpoint already being removed does nothing. Finished removals, saves and saved-endpoint tests leave their maps, and a save drops a test still running on the settings it replaced.
- **Conversation view:** sends, stops, continues, forks, approval decisions and replies to questions each run in their own task and leave once answered (`pending_requests`); before, one handle was shared, so a stop could drop a send on its way, and decisions were kept forever. A new session created, or a fork made, for a view loaded on something else since is no longer shown on it.
- Tests: `conversation-ui/tests/inference/races.rs` (the tested model list, late saves, removal notices, pruning, a test a save replaced), `workers.rs` (actions side by side, filters, how long ago), `permissions.rs` (a stop beside a send, requests leaving).

## 2026-12-04 · Settings › Inference and Projects: review fixes

- **Inference settings:** a save, the form's test and each removal run in their own tasks, so starting one no longer cancels another. A test belongs to the draft it ran on: a field changed after it (or while it runs) clears it, and a save keeps it for the endpoint only when nothing changed since. A saved endpoint's test that lands after its removal is dropped.
- **Workers:** a real `Paused` state. Pause holds a running or queued worker; Resume queues a paused or failed one; Stop ends a running, queued or paused one.
- **Demo only in demo mode:** the example sources are mounted only without a backend; on a backend, Settings › Inference and Projects say the connection does not offer them yet until `set_inference_source` or `set_worker_source`. The example workers carry their own scripted transcript host (`demo::worker_transcripts`) and never open on a backend.
- **Keys:** the copy no longer promises a secret store; where keys are stored is the host's to decide (O24).
- Tests: `conversation-ui/tests/inference.rs` (side-by-side requests, stale tests), `workers.rs` (pause and resume); `chat/tests/screens.rs` (no example source on a backend, the demo's own transcript host). Screenshots: `projects-transcript` now on the demo's host, new `settings-not-offered`.

## 2026-12-04 · Settings › Inference and the projects' workers

- **The kit:** `InferenceSource` and `WorkerSource` (`conversation-host`), with in-memory sources; `InferenceSettings` and `WorkersView` (`conversation-ui`), built only from Isonomic UI. Chat mounts them on new routes (`Settings`, `Projects`, `Transcript`) from two new sidebar entries, and supplies their words. Until the platform has these sources, Chat reads the example sources in `demo.rs`; `ChatShell::set_inference_source` and `set_worker_source` swap them. The interface asked of the agents repository and the SDK is O22.
- **No platform is named:** the compatible endpoint (base URL, key, models) is the kit's one built-in kind; every native platform, its name and its credential fields come from the source. The example source names three generic cloud platforms. A key goes to the source once; edits left empty keep it.
- **Deviations:** the worker transcript opens in the full conversation view, composer included (no read-only mode yet). The dashboard's words and actions are fixed (O23, design-diffs C1 to C4).
- Tests: `conversation-ui/tests/inference.rs`, `workers.rs`; `chat/tests/screens.rs`. Screenshots: `settings-inference`, `-test`, `-platform`, `projects`, `projects-narrow`, `projects-transcript`.

## 2026-11-29 · The component catalog

- `conversation-model` gains `CATALOG`: every agentic component the kit draws, as `CatalogEntry` (id, `ComponentKind`, when to use it, when to avoid it, what shows instead). It lists the four display widgets, `ask_user`, the files kit's seven tool rows, the approval card and the permission prompt, the event bindings (tool call, thought, run status, refusal, compaction, unknown content) and Markdown replies. `instructions()` renders it as a short "Components you can use" section for the model.
- Nothing in Chat sends model instructions (the preset does, in the host), so the kit exposes `instructions()` and `docs/promotions.md` says where the host should append it.
- `conversation-ui/tests/catalog.rs` fails when a registered widget, tool row or ask (`ASKS_DRAWN`) is missing from the catalog, when a listed display, ask or tool row has no binding, when an entry lacks a use or a fallback, or when the instructions grow past 4 KB.

## 2026-11-29 · Tool kits' approvals: the permission prompt, and how long an allow stands (#58, part 1)

- **A tool kit's approval** (one that names a scope, shows a preview or offers to remember) asks with Isonomic UI's permission prompt instead of the plain approval card. It shows what the call touches, each preview value whole, and an edit's change as an inline diff. It offers only the choices the request's `remember` allows: once; once or this chat; once, this chat or always. A destructive call (`reversible: false`) is never offered "always", and no key allows by default (`deliberate_allow` on for every kit prompt).
- **The answer:** `ConversationHost::decide_remembering` carries how long an allow stands (`Session` for this chat, `Always`), never longer than offered. A denial and "once" remember nothing, and a timed choice counts as once. `SdkHost` sends it on `approvals.decide` (`remember`). Hosts that cannot remember answer once.
- **Decided:** the call's row says how it was allowed ("Design/brief.md · Allowed for this chat"). The model keeps the decision's `remember` (`Approval::remembered`).
- **Write rows:** `write_file`, `edit_file`, `move_path` and `trash_path` get rows ("Write file", "Edit file", "Move" with from → to, "Move to Trash").
- **Not yet:** command output waits on the harness shell kit. The diff inside a write row waits on isonomic-ui #474 (a detail slot on the tool call card). The entry point that asks the window to link a folder waits on the window's folder picker and `permissions.request`.
- Pins: SDK `7206373` (isonomic-sdk #69), whose `UI_REF` `cf92803` has the permission prompt's changes (isonomic-ui #423).
- Tests: `conversation-ui/tests/permissions.rs`: a kit approval shows the permission prompt and not the plain card; an allow for this chat is remembered and recorded; a denial remembers nothing; the write fixture's rows and approval fields. Unit tests in `permission.rs`: the choices offered equal the request's `remember`, and only a clear allow allows, never for longer than offered.

## 2026-11-28 · Built-in tools' rows: the files kit (#57)

- **Tool bindings in the kit.** `ToolRegistry` maps a built-in tool's name to a `ToolBinding`, which names the call in the app's words and says what it touched. `ToolRegistry::standard()` binds the files kit's read tools: `list_dir` ("List folder", the folder or "Linked folders"), `read_file` ("Read file", the path, and the line it read from after the first page) and `search_files` ("Search files", the query in its folder). The view uses it by default; `ConversationView::set_tool_rows` swaps it. A tool it does not know keeps the generic row.
- A refused call opens its row, so its reason shows at once ("Paths cannot step out with `..`; ..."). Rows are the tool call card's: focusable, announcing the tool, the target and the outcome.
- The model keeps a result's `meta` (`ToolUse::meta`, `meta_text`) and an approval's `scope`, `preview`, `reversible` and `remember`, ready for #58.
- Pins: the harness moves to `67c2c14` (tool-kit frame, files kit; schema revision 1). `SDK_REF` moves to `7206373` (isonomic-sdk #69: the permissions interface, harness `67c2c14`, `UI_REF` `cf92803`). Chat's manifest declares no kits yet (`AgentsAccess::default()`): the window's folder picker comes first.
- Tests: `conversation-ui/tests/bindings.rs` (each of `kits-files-read`'s ten calls: label, target and outcome; the four refusals carry their message and open; an unknown tool keeps the generic row; every row is in the window). The gallery plays `kits-files-read` in light and dark.

## 2026-11-28 · Questions the model asks the person (#65, part 1)

- **`ask_user` on the question card.** A question the model asks (`question` event) shows Isonomic UI's question card above the composer, with its choices and a field for the person's own words; the status bar says "Waiting for your answer" with Stop. A pick or words go back through `ConversationHost::answer` (`questions.answer`); the card leaves, and the asked call's row in the thread shows the question and the answer (or "Not answered").
- **Never for the person:** nothing is sent without their input. A choice the question never offered, empty words, or an approve or decline the card reports are not answers: nothing is sent and the card asks again. "Not now" folds the card and sends nothing.
- **A new message while a question waits** goes back as moved on (`skipped`), and the message is held and sent once that turn ends. Stop while it waits sends no answer.
- **Coming back:** an open question is rebuilt from the log, so reopening the conversation shows its card again. A recording answers nothing (`read_only`).
- The kit: `Ask`, `AskState`, `Reply` and `Turn::asks`, `open_ask`, `ask_for` (`conversation-model`); `ConversationHost::answer` (SDK, scripted, fixture hosts); `ScriptedTool::question` and `ScriptedHost::answers` for tests; `ConversationView::open_ask`, `answer`, `status_message`.
- **Deviations:** the card always shows the own-words field and offers one pick, even for a question that asks for several or for none (isonomic-ui #425); there is no Skip on the card yet (isonomic-ui #426), so Skip is "Not now" or a new message; the held message is not shown until it is sent; the answered row is one line, question then answer, in the tool row's face (design Q1, isonomic-ui #440).
- Tests: `conversation-ui/tests/asks.rs` (a pick goes back; a new message moves on, then sends; stop sends nothing; a recorded answer shows and a recording refuses); `view::asks` unit test (only a clear answer is sent). The gallery's `approval` fixture shows the answered question.
