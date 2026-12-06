# Status archive 4

Older entries of `status.md`, newest first. Earlier ones are in `status-archive-3.md`.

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
