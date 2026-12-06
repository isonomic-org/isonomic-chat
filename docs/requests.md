# Requests

What this repository needs from others, and what others asked of it. Newest first. Each entry says exactly what to add.

## Out

### O25 · SDK: the response style, and a turn's own date and language

**To:** isonomic-sdk (and the engine behind `sessions.*`). **Status:** not filed yet; for the orchestrator. Chat's Settings › General keeps a response style (normal, concise, detailed) and the location opt-in, and Chat reads the person's date and language for each turn (`conversation_sdk::TurnContext`). The SDK carries only `CreateSession::location_opt_in`, which `SdkHost` now sends; the engine adds the date, time zone and language itself from the person's locale (`harness_host::Locale`). Missing, each a `TODO(isonomic-sdk, requests O25)` in `crates/conversation-sdk/src/lib.rs`: (1) a `style` on `CreateSession` or `SendInput`, which the preset turns into its instructions; (2) a call that changes a session's location opt-in, so turning it on or off applies to chats already started, not only new ones; (3) optionally, `date` and `language` on `SendInput` for an app whose language differs from the system's. Until then the style is stored and shown but changes no reply, and a chat keeps the opt-in it was created with (the setting's words say so).

### O24 · Host: where endpoint keys are stored

**To:** isonomic-agents and isonomic-sdk (the host behind O22). **Status:** not filed yet; for the orchestrator. Key storage belongs to the host, not to Chat or the kit: the kit hands an `ApiKey` to `InferenceSource::save` and only reads back which fields are set. No host stores one yet (`MemoryInference` keeps keys in memory, demo mode only), so the copy says only that a saved key is never shown again, not where it is kept. Asked: the host stores `secrets` from `inference.endpoints.save` in its secret store, removes them on `inference.endpoints.remove`, never returns them, and says in `inference.platforms` (or a capability) that it does; Chat's copy then names the secret store again.

### O22 · Agents and SDK: the sources behind Settings › Inference and Projects

**To:** isonomic-agents and isonomic-sdk. **Status:** not filed yet (this session could not file in other repositories); for the orchestrator. Until these exist, Chat mounts `MemoryInference` and `MemoryWorkers` in demo mode only; on a backend, Settings › Inference and Projects say the connection does not offer them yet. Asked, as wire methods the SDK client exposes:
- `inference.platforms` → the platforms the gateway reaches natively: `id`, `label`, credential `fields` (`id`, `label`, `hint`, `secret`, `required`).
- `inference.endpoints.list` → saved endpoints with plain values and `secrets_set` (field ids only), never a secret.
- `inference.endpoints.save` (draft with `secrets` as redacted secrets, as `connections.add` sends its `ConnectionSecret`; empty keeps the stored one), `inference.endpoints.remove`, `inference.endpoints.test` (draft → `reachable` with models, or `failed` with plain words), all through the gateway.
- `coordinator.workspaces` → workspaces with repositories (`name`, `branch`) and workers (`id`, `task`, `repository`, `state` queued, running, paused, done or failed, `cell` local or remote with its name, `session`, `error`, `progress`, `steps`, `spent_cents`, `reported_at`, `question`: the words of a question the worker waits on the person for, cleared once it has the answer), with a subscription for changes. The person answers on the worker's session through `questions.answer`; the engine's `TaskState` waiting is the nearest it has.
- `coordinator.control` (`pause` from running or queued to paused, `resume` from paused or failed to queued, `stop` from running, queued or paused to failed) and read access to a worker's session for its transcript.
- `coordinator.placements` → where the app may place a new worker (`local`, `remote`); `coordinator.start` (`workspace`, `repositories`, one or more by name, `after`, worker ids of the same workspace, possibly none, `placement`, `brief`) → the worker as queued, refusals in plain words; the engine maps it onto `Coordinator::add_task` (a `Task` with its repositories and `after`). `coordinator.controls` (or a field on each worker) → the controls the source takes for a worker now, so the app shows only those. `coordinator.changes` → a subscription of `updated` (workspace id and the worker as it is now) and `stale` (read again), in order; the engine has none yet (only `status` and `progress` to poll).
- `thread` on each workspace from `coordinator.workspaces`: the coordinator's session for the project, on the same host as the workers' transcripts, which the person writes in (`session.send`) and the coordinator reports to (its "report to thread" tool, W6). The engine runs coordinator turns as harness sessions but records no session per project yet.

What the engine has today (isonomic-agents `feat/initial-import`, `74604b8`), and the gaps the SDK calls must close. Both are in-process libraries the engine links; no app can call them, so nothing is wired here yet.
- **Workers** (`coordinator`: `Coordinators::get`, `Coordinator::status` → `(Task, TaskState)`): `Project` gives a workspace's `id` and `name`; `Repository { url, default_branch }` gives a repository, but by URL and always with a branch; `Task.brief` is the task; `TaskState` has queued, running (with a cell id), done and failed (with a reason), plus starting and waiting, which the kit has no word for. Missing: a paused state and per-worker pause, resume and stop (only `Worker::cancel` of a turn and `Coordinators::close` of a whole project); the remote cell's name (`Placement` is only local or remote); the worker's session id on the task (`Worker::session` exists but is not recorded); progress, steps, spend in cents (`UsageBook` counts tokens per project, not per worker) and when it last reported; a subscription for changes; a host for transcripts.
- **Inference** (`providers_remote::settings::InferenceSettingsService`: `providers`, `add_provider`, `edit_provider`, `remove_provider`, `test_connection`): a provider is keyed by name and is one of four fixed kinds, a compatible endpoint among them; keys go to the vault as `KeyEntry` keep, new or remove, as the kit's draft does. Missing: a list of platforms with their credential fields (the kinds are fixed in the engine's enum); an id apart from the name, and the saved entry in the answer to a save; which secrets are set; testing a draft before it is saved, and a test that lists the models offered (`test_connection` sends one request to a registered model and answers ok or one of three failures). The engine's registered models and fallback routes have no place in `InferenceSource` yet; the kit adds them when the SDK carries them.

### O23 · Isonomic UI: the dashboard's words and actions

**To:** isonomic-ui, as a `request` issue. **Status:** not filed yet; for the orchestrator. `MultiAgentDashboard` fixes its state words and the actions per state (design-diffs C1, C2). Asked: caller words for each state and a caller-chosen action list per tile, with an Answer action (and an icon for it). Until then the kit draws a placeholder board from Isonomic UI's cards, status badges, progress bars, buttons and segmented switcher (`conversation-ui/src/workers/board.rs`, name-map).

### O21 · Isonomic UI: the icon set in Carbon

**To:** isonomic-ui #436. **Status:** open. Omar chose Carbon icons everywhere (28 Nov). Asked: the icon set and the icons inside components in Carbon, behind `IconName`, matching the design file's Carbon set. Chat then moves its own picks (the greeting mark, the stop glyph, row actions) to the Carbon names; it never bundles icons of its own.

### O20 · SDK: an app asks the window for a user-action token

**To:** isonomic-sdk #64 (follows #25). **Status:** done in isonomic-sdk #65 (`d756838`); the kit asks inside the click from 28 Nov. Live once the window installs its token source. `approvals.decide` needs a token only the shell can mint (`approvals.user_action`), and no `AppContext` call lets an app ask the window for one when the person presses Allow or Deny in the app's view. Until it lands, Chat's approval card works on the testkit and is refused (`missing_user_action`) in the window. Asked: `AppContext::user_action(session, approval)`, answered only for a focused tab during an input event; the same in the test host, with a refusal to test; a stable refusal code.

### O19 · SDK: move UI_REF to isonomic-ui 6e0c4a5

**To:** isonomic-sdk #56. **Status:** done at isonomic-sdk `123d0b4` (#57), in use. Chat gets Isonomic UI only through the SDK; the stop glyph and the thought row need `6e0c4a5`. Chat moves `SDK_REF` to the resulting commit.

### O18 · Isonomic UI: thinking row with its time, expandable

**To:** isonomic-ui #417. **Status:** done at isonomic-ui `6e0c4a5`, in use through isonomic-sdk `123d0b4`. Design 0.2's `ThinkingRow` keeps "Thought for N seconds" once finished and expands to the reasoning; `ThinkingIndicator` has neither (design-diffs T11).

### O17 · Isonomic UI: the Stopped icon

**To:** isonomic-ui #416. **Status:** done at isonomic-ui `6e0c4a5` (no Chat change), in use through isonomic-sdk `123d0b4`. The run status bar's Stopped state draws an outlined square that reads as a checkbox; asked for a filled stop glyph or a caller-chosen icon.

### O16 · Isonomic UI: lists and the reply pager

**To:** isonomic-ui (filed by the orchestrator). **Status:** done at isonomic-ui `fa70c9b`, in use: `bullet_list_indent`, `bullet_list_marker_gap`, `ordered_list_indent`, `ordered_list_marker_gap`, `MessageActionBar::pager_quiet`.
- `TextView`: an indent per list kind. Design 0.2 sets bullet text 21 in and numbered text 28 in, both markers 4 in; one right-aligned marker column cannot give both (T6).
- `MessageActionBar`: the pager's "2 / 2" at 12 in the muted colour (T8).

### O15 · Isonomic UI: from the Mac comparison of 16 Nov

**To:** isonomic-ui (filed by the orchestrator). **Status:** done at isonomic-ui `2b8a583`, in use: quiet focus, the 96 high comfortable composer, "Esc" on every platform. The set has no sparkle with a plus; Chat uses `Beacon`, a four-point star, until Omar decides. Each is a row marked "Needs UI" in `docs/design-diffs.md`:
- `PromptComposer`: a focus look without the ring colour (design 0.2 keeps the 1 px light border, focused or not; a slightly darker border for keyboard focus at most) (K4). In the comfortable size, a one-line text area, so the empty composer is 96 high; it is about 107 now (K1).
- Icons: the design's four-point sparkle with a small plus. The catalog's `Sparkles` draws a magic wand, and no icon is a four-point sparkle (H1).
- `CommandPalette::set_escape_hint`: the chip reads "Esc" on every platform; on macOS it draws a glyph (D3).

### O13 · Isonomic UI: asks from the design audit

**To:** isonomic-ui (for the orchestrator to file). **Status:** open. Each is a row marked "Needs UI" in `docs/design-diffs.md`:
- `Sidebar`: header, content and footer padding and content gap settable (A2, B1, B6). `SidebarMenuItem`: row height after its defaults, focusable with Enter, Space and arrows (B2, keyboard). `SidebarMenu`: gap settable. `SidebarGroup`: padding and a collapsible group (B5).
- `Button`: label truncation that keeps the dropdown caret (C2). `PopupMenuItem::destructive()` (E3).
- `CommandPalette`: width, placeholder, input suffix and size, row icon and meta and 36 height, groups kept while filtering, settable footer hints, no cursor on open, empty text, focus held inside (D1 to D10).
- `PromptComposer`: comfortable size (padding 14 / 12 / 10 / 16, 14 gap, 32 toolbar) and a round 32 send or stop, stop filled (K1, K2).
- `ModelPicker`: header without columns, `tile(false)` and `caret(false)`, a trailing check slot and a chosen-row fill, row padding and gap, `footer(false)`, list box roles and names on rows (M2 to M7).
- `TextViewStyle`: list indent, marker gap and marker colour (T6).
- `MessageActionBar`: button size, pager position, label overrides (T8 to T10).

### O14 · Kit: a host that reports model changes

**To:** this repository (conversation kit). **Status:** done: `ConversationHost::availability` (over `models.info`), and Chat asks it every second while a model is downloading or asked of the window, stopping when it settles. The SDK has no models watch; if it gains one, the poll goes.

### O12 · Isonomic UI: a run status bar

**To:** isonomic-ui. **Status:** done at isonomic-ui `b4c9670` (`extra::run_status_bar`), in use; its nine differences from the design went back to the UI worker. Design 0.2 `RunStatusBar` (`thread-states-part-2.md`): a 720 x 44 bar above the composer with an icon, a message and buttons; statuses Running, Stopped, Error and Done. The kit draws a plain placeholder (`conversation-ui/src/status.rs`) on theme tokens until it lands.

### O11 · Isonomic UI: hide the prompt composer's attach button

**To:** isonomic-ui. **Status:** done at isonomic-ui `b4c9670` (`PromptComposer::set_attach`), in use. `PromptComposer` always shows its plus (attach) button; Chat has no attachments in version 1. Add a switch, like `set_dictation`, to leave it out.

### O10 · Isonomic UI: streamed answer with a Markdown body and no question

**To:** isonomic-ui. **Status:** filed as isonomic-ui #376, after version 1. `StreamedAnswer` renders a subset of Markdown and draws the question above the answer. Chat needs the full Markdown text view as its body and a mode without the question, since the prompt is already shown as a bubble. Until then replies use the text view.

### O9 · Isonomic UI: host-rendered code fences that stay tail-only

**To:** isonomic-ui. **Status:** filed as isonomic-ui #375, after version 1. To draw fences with `extra::code_block::CodeBlock`, the text view needs a fence renderer that keeps the streaming re-parse tail-only, with a test. Until then replies keep the text view's own fences, with a copy button in each fence's corner (`code_block_actions`).

### O8 · SDK: re-export the conversation components

**To:** isonomic-sdk. **Status:** done in isonomic-sdk #28 (`isonomic_app::extra`, feature `extra`); the direct path dependency is gone. `isonomic_app::ui` re-exports `isonomic-ui` but not `isonomic-ui-extra`, which holds the prompt composer, thinking indicator, approval card, tool call card and the rest of the conversation components. Add `pub use isonomic_ui_extra as extra;` next to `pub use isonomic_ui as ui;`, so apps take them from the SDK too. Until then `crates/ui` depends on `isonomic-ui-extra` directly, at the SDK's `UI_REF`.

### O7 · Harness: continue skips the title step

**To:** isonomic-harness. **Status:** done in isonomic-harness #37 (`f061211`); tested here. `harness-loop` `machine.rs` (around line 417) takes the turn's last `assistant` to decide whether a reply can be continued. On a session's first turn the title step's `assistant` (purpose `title`, stop `end`) comes after the reply's, so continuing a first reply cut off at the output limit or stopped is refused with "The reply is complete." Skip assistants from steps whose purpose is not `reply`.

### O6 · SDK: tokio's multi-thread runtime for `test-support`

**To:** isonomic-sdk. **Status:** done in isonomic-sdk #22; the workaround is gone. `isonomic-app`'s `testing::TestHost` calls `tokio::runtime::Builder::new_multi_thread()`, but `crates/app/Cargo.toml` enables `rt-multi-thread` only in its dev-dependencies. An app that turns on `isonomic-app/test-support` outside the SDK workspace fails to compile. Add: `test-support = ["dep:isonomic-testkit", "isonomic-ui/test-support", "tokio/rt-multi-thread"]`. Until then `isonomic-chat`'s `test-support` asks tokio for it.

### O5 · Isonomic UI: sidebar labels

isonomic-ui #210. Long `SidebarMenuItem` labels clip without an ellipsis.

### O4 · Desktop: icons and linking

**To:** isonomic-desktop. **Status:** open.

1. Chat draws icons from Isonomic UI's full catalog (`isonomic_ui::assets::IconName`), not only the default set. The window registers `isonomic_ui::assets::AllAssets`, or an asset source that includes the icons in `chat::icons::ALL`.
2. Chat depends on Isonomic UI through `../isonomic-ui`, pinned by `UI_REF`, like the SDK. Linking `chat` at a pinned revision works when the window and Chat resolve the same `isonomic-ui` checkout; otherwise GPUI is built twice and Chat's views cannot be placed in the window's tabs.

### O3 · Isonomic UI: stacked list item

isonomic-ui #208. For the kit's `ContextItem`.

### O2 · Isonomic UI: Thinking indicator

isonomic-ui #207, from proposal #14. For the kit's `ThinkingIndicator` (story 3).

### O1 · Isonomic UI: Prompt composer

isonomic-ui #206. For the kit's `PromptComposer` (home and thread).

### O0 · `ci.yml`

**Status:** done in #2. The master session's branch `ci/shared-workflow` (issue #1) was merged into the Step 0 branch, and two inputs were added to its call of the shared workflow through the web editor: `ui: true` (Isonomic UI as a sibling checkout at `UI_REF`, which needs the `UI_DEPLOY_KEY` secret) and `features: --all-features --locked`. When `xtask` gains the product-term lint and the boundary check, `xtask: lint boundary` follows the same way.

## In

### I3 · Window: know when a chat list reload has finished

**From:** the window worker's scripted pass on the Mac. **Status:** done. `ChatShell::is_reloading()` is true while a load of the list is on its way (the first or a reload), and `ChatShell::loads_finished()` counts the loads that finished, failed ones included: a reload has finished once it passes the count read when it began. `is_loaded()` still says only that the first load finished.

### I2 · Window: a reload must not bring back a deleted chat

**From:** the window worker's scripted pass on the Mac. **Status:** done. A list answer that arrived after a delete put the deleted chat back until the next reload. The shell now remembers the chats deleted in it and leaves them out of every list answer; a newer load still replaces an older one (its task is dropped). Chat has no archive of its own, so a delete covers it. Tested with a held list answer on the scripted host (`ScriptedHost::hold_lists`, `release_lists`) in `crates/chat/tests/reload.rs`.

### I1 · Desktop: a Chat app crate the window can mount

**From:** isonomic-desktop (issue #6). **Status:** done. Package `isonomic-chat` at `crates/chat`, type `isonomic_chat::Chat` implementing `isonomic_app::App` with id `com.isonomic.chat`. It pins isonomic-sdk (`SDK_REF`) and isonomic-ui (`UI_REF`) as sibling checkouts by path, the same pins as the window, and is tested with `isonomic_app::testing::TestHost`. Mount it with `isonomic_app::register::<isonomic_chat::Chat>()`. The window must call `ui::init` (Isonomic UI's init) before mounting it, as it does for every app. `open_link` takes `isonomic://chat/...`; `search` returns nothing yet. The manifest asks for no capabilities while Chat runs on static data; it gains `agents` once the SDK's agents interface ships.
