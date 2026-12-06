# Requests

What this repository needs from others, and what others asked of it. Newest first. Each entry says exactly what to add.

## Out

### O29 · SDK: the rail's slots for the window

**To:** isonomic-sdk. **Status:** to file. Chat now draws a rail under its bar and places `shell_header` at its top, always in the `Sidebar::Collapsed` form; `shell_inset` is taken as the room above it, less the bar's 44. Asked: (1) say in the `Shell` docs that an app with a rail may keep the header collapsed for good; (2) a second slot for the rail's foot (updates, the account), so the window can fill it as it fills the top; (3) the inset as a size (width and height of the window's controls), so the bar can clear them at the left instead of starting at a fixed 88.

### O28 · Isonomic UI: the shell's frame, its tabs and the sidebar's labels

**To:** isonomic-ui, as issues labelled `request`. **Status:** to file. Chat lays the two-pane shell out with plain containers and Isonomic UI's `Sidebar`, `Button`, `TabBar` and `Empty` (`crates/chat/src/shell/panes.rs`, `bar.rs`, `rail.rs`). Asked:

- A shell frame: a bar, a rail and rounded panels with the gaps between them, taking the app's content per slot, so apps stop laying it out by hand. Until then: plain containers on theme tokens.
- `TabBar`: a variant whose tab is a bordered tile with no track behind it, and a shortcut chip slot on `Tab`. Until then: the segmented variant, no chip.
- `SidebarGroup`: the label's text size settable (13 / 19). Until then: the component's 12 / 16.
- `PromptComposer`: a tray under the card for context controls. Until then: no tray.
- A second pane's content (a page view, a drawer with tabs): nothing yet; Chat shows a labelled placeholder (`Empty`).

### O27 · SDK: move UI_REF to isonomic-ui 07898bc

**To:** isonomic-sdk. **Status:** not filed yet (this job could not file in other repositories); for the orchestrator. The SDK's `UI_REF` is still `cf92803`; Isonomic UI's main is 68 commits on (`07898bc`). Chat now carries its own `UI_REF` at `07898bc`, which the shared workflow reads before the SDK's; the SDK at `7206373` builds against it unchanged, and `Cargo.lock` needs no change. Asked: move the SDK's `UI_REF` to `07898bc` or later. Chat then moves `SDK_REF` and deletes its own `UI_REF`, so the window and Chat link one copy of Isonomic UI again (O4).

### O26 · Isonomic UI: Settings as the design draws it

**To:** isonomic-ui, as a `request` issue. **Status:** not filed yet; for the orchestrator. The design file now has `Settings · General` (node 172:44623). `component::setting::Settings` gives its 236 sidebar, page icons and filled groups, which Chat uses. Asked, each a row in `docs/design-diffs.md` (S2 to S7): a title above the sidebar's search ("Settings", 16 / 24 semibold); labelled sections of pages in the sidebar ("Personal", "Engine"); the page as a centred column 720 wide; the page title at 24 / 32 semibold with no rule under it, and a group's title at 16 / 24 medium; a group with fill and border together, its rows 12 / 16 padded and a line between them; the selected page as a white row with a border.

### O25 · SDK: the response style, and a turn's own date and language

**To:** isonomic-sdk (and the engine behind `sessions.*`). **Status:** not filed yet; for the orchestrator. Asked: (1) a `style` on `CreateSession` or `SendInput` (normal, concise, detailed), which the preset turns into its instructions; (2) a call that changes a session's location opt-in, so turning it on or off applies to chats already started, not only new ones; (3) optionally, `date` and `language` on `SendInput` for an app whose language differs from the system's. The SDK carries only `CreateSession::location_opt_in`, which `SdkHost` sends; the engine adds the date, time zone and language itself. Until (1) exists Chat has no Style setting at all: it is not shown, stored or sent, since a setting that changes no reply is not offered. It comes back with the field. (2) and (3) are `TODO(isonomic-sdk, requests O25)` in `crates/conversation-sdk/src/lib.rs`; a chat keeps the opt-in it was created with, and the setting's words say so.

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

**To:** isonomic-ui, as a `request` issue. **Status:** not filed yet; for the orchestrator. The kit draws workers on `MultiAgentDashboard` as it is at `07898bc`, which fixes its state words and the buttons per state. Asked: (1) caller words for each state, and a queued state (the kit shows a queued worker as Waiting, with "Queued" on its line); (2) a caller-chosen action list per tile, so a tile offers only what its source takes (`WorkerSource::controls`) and no Open before there is a transcript; today a button the source does not take is refused in words when pressed; (3) an Answer action, with an icon, for a worker that asks the person something; today Open answers; (4) the title of the dashboard's summary ("N running now") and its stat labels from the caller. Design-diffs C1, C2, C8.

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

Older requests, O0 to O12, done or with their repositories (O4 is still open): `requests-archive.md`.

## In

### I3 · Window: know when a chat list reload has finished

**From:** the window worker's scripted pass on the Mac. **Status:** done. `ChatShell::is_reloading()` is true while a load of the list is on its way (the first or a reload), and `ChatShell::loads_finished()` counts the loads that finished, failed ones included: a reload has finished once it passes the count read when it began. `is_loaded()` still says only that the first load finished.

### I2 · Window: a reload must not bring back a deleted chat

**From:** the window worker's scripted pass on the Mac. **Status:** done. A list answer that arrived after a delete put the deleted chat back until the next reload. The shell now remembers the chats deleted in it and leaves them out of every list answer; a newer load still replaces an older one (its task is dropped). Chat has no archive of its own, so a delete covers it. Tested with a held list answer on the scripted host (`ScriptedHost::hold_lists`, `release_lists`) in `crates/chat/tests/reload.rs`.

### I1 · Desktop: a Chat app crate the window can mount

**From:** isonomic-desktop (issue #6). **Status:** done. Package `isonomic-chat` at `crates/chat`, type `isonomic_chat::Chat` implementing `isonomic_app::App` with id `com.isonomic.chat`. It pins isonomic-sdk (`SDK_REF`) and isonomic-ui (`UI_REF`) as sibling checkouts by path, the same pins as the window, and is tested with `isonomic_app::testing::TestHost`. Mount it with `isonomic_app::register::<isonomic_chat::Chat>()`. The window must call `ui::init` (Isonomic UI's init) before mounting it, as it does for every app. `open_link` takes `isonomic://chat/...`; `search` returns nothing yet. The manifest asks for no capabilities while Chat runs on static data; it gains `agents` once the SDK's agents interface ships.
