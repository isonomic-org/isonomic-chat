# Requests

What this repository needs from others, and what others asked of it. Newest first. Each entry says exactly what to add.

## Out

### O36 · SDK, harness and engine: delete one chat for good

**To:** isonomic-sdk, isonomic-harness and isonomic-capsule. **Status:** to file. Chat's Delete only archives (`sessions.archive`): the messages stay stored on the computer, and the delete dialogs say so. `sessions.purge` removes them, but only the window may call it, for a whole app. Asked: a `sessions.delete` an app may call for its own sessions, which stops a running turn, removes each session's events, row and host-made files, covers its forks (or refuses and names them), and keeps the app's usage meter and audit record.

### O35 · Isonomic UI Kit: a long model picker

**To:** isonomic-ui-kit, #614. **Status:** open. A hosted provider can list hundreds of models and `ModelPicker`'s menu grows with them, past the window's edge. Asked: a greatest height with the rows scrolling inside it, the lit row kept in view as the arrows move. Until then Chat turns on `searchable` past 10 models.

### O33 · SDK: the harness at beefcda, and the tokens on answers and actions

**To:** isonomic-sdk. **Status:** to file. The kit folds the harness schema at `beefcda` (typed and batch approvals, streamed calls, the widget tier); the SDK pins `25a19d8`, so Chat builds both and crosses every value between them by its wire form (`conversation_sdk::cross`). Asked:

- Move the harness pin to `beefcda` or later. The test engine does not build against it yet: `answer_question` and `client_tool_result` take a fifth argument (the token), `CreateOptions` has `components`, `Input` has `user_action`, and `HostError` has `PresetMissing` and `Memory`. Chat then drops `cross` and spells the harness as the SDK does again.
- Carry `confirm` and `calls` on `approval.request`, and `call`, `tool` and the `tool_output` kind on live deltas (they come with the pin).
- A user-action token on `tools.result` (an ask's answer with values) and on `sessions.send` (`user_action`, for a component action), minted by the window for `Result` and `Action` targets as it mints one for an approval. `SdkHost` then mints them through its `UserActions` and sends them; until then answers and actions go without one.
- A way for an app to mint `Question`, `Result` and `Action` tokens: `AppContext` mints approval tokens only, while the SDK's main already refuses `questions.answer` without one. `SDK_REF` stays at `7615cf3` until then, or `ask_user` would stop working.
- `batch` in `components` on `sessions.create`, with isonomic-sdk #162, so the engine asks one decision over several calls of an app that draws them.

### O34 · Isonomic UI Kit: the widget tier's cards

**To:** isonomic-ui. **Status:** filed as isonomic-ui-kit #599 (the recommendation card read-only, and accepted from history), #600 (a review card for a draft of any kind: approve, edit or reject) and #601 (the result carousel's description line and a chosen card). Until they land the kit draws the placeholders in `docs/name-map.md`.

### O30 · Harness and SDK: the components text, the ask cap and how asks end

**To:** isonomic-harness and isonomic-sdk. **Status:** to file. The kit builds the text that tells the model which shows and asks the app draws (`conversation_model::components`: four rules, then one line per show and ask, at most 4,096 bytes; tool rows, events and approvals are no longer in it) and puts it on `NewSession::components`. `SdkHost` sends it. It leaves out what the chat preset does not list: `ask_amount`, and the widget tier (`show_cards`, `show_recommendation`, `ask_review`), which waits on `find_widget` and the preset's `found` list. Asked:

- **SDK:** done (isonomic-sdk #162): `components` on `sessions.create`; `SdkHost` sends it.
- **Harness:** take `components` on creation and put it in the session's system text after the preset's sections; the rules on asking (ask only when blocked, two to four options and no "other", never for consent) in the chat preset's tools section, since they hold for `ask_user` on every model.
- **Harness:** the interactive ask cap from 4 to 5, and `ask_amount` in the chat preset's `[ask] tools`. The kit draws it now (Isonomic UI Kit's amount stepper) and Chat offers it; the engine keeps only the preset's list, so the model does not see it yet.
- **Harness:** per-turn limits in the preset, `display.max_per_turn` 3 and `ask.max_per_turn` 2, with the fallback text or "Ask in words instead" past them.
- **Harness and SDK:** `questions.answer` cannot say a question was moved on from, only skipped; a `moved_on` reason beside `skipped` (additive), so a question's row says why it ended as an ask tool's does.

### O31 · Isonomic UI Kit: answered cards, and placeholders at final size

**To:** isonomic-ui, as issues labelled `request`. **Status:** to file. The kit now records where every ask and gate stands (open, answered, skipped, moved on, expired, withdrawn) and never draws a settled one live again; until the cards can show it, a settled ask is its row in the turn with the answer or the reason (`docs/name-map.md`, Registries and zones). Asked:

- A read-only answered state on `FormCard`, `QuickDecisionList`, `TimeSlotPicker`, `PeriodPicker`, `AmountStepper`, `QuestionCard`, `ApprovalCard` and `PermissionPrompt`: the card drawn frozen with the person's choice marked, taking no input, so history can show the card itself. The pickers have a not-answered note (`unanswered`) but no answered one; `AmountStepper` has `set_disabled`, which reads as unavailable, not answered.
- Expired and withdrawn notes beside `Unanswered::Skipped` and `MovedOn`, never worded as the person's denial.
- A loading placeholder for each show and ask card at its final size (from the props known so far), for a call whose input is still arriving, so nothing moves when it lands.
- `AmountStepper`: a Send and a Skip in the component, as the pickers have Skip; the kit adds plain buttons under it for now.

### O32 · Views: what a conversation may draw

**To:** isonomic-views. **Status:** to file, for the artifact panel. The kit resolves a binding's zone (inline, shelf, dock, status, panel, sheet, modal) and Chat's second pane is now the panel; a view document opens there next. Asked: a conversation tier of the catalog that admits chosen agent components and never a gate or anything that looks like one; and a view host that forwards a declared view action to the session under a person's action token, instead of refusing every request.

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

**To:** isonomic-sdk. **Status:** not filed yet. The SDK's `UI_REF` is still `cf92803`; Isonomic UI's main is 68 commits on (`07898bc`). Chat now carries its own `UI_REF` at `07898bc`, which the shared workflow reads before the SDK's; the SDK at `7206373` builds against it unchanged, and `Cargo.lock` needs no change. Asked: move the SDK's `UI_REF` to `07898bc` or later. Chat then moves `SDK_REF` and deletes its own `UI_REF`, so the window and Chat link one copy of Isonomic UI again (O4).

### O26 · Isonomic UI: Settings as the design draws it

**To:** isonomic-ui, as a `request` issue. **Status:** not filed yet. The design now has a Settings › General page. `component::setting::Settings` gives its 236 sidebar, page icons and filled groups, which Chat uses. Asked, each a row in `docs/design-diffs.md` (S2 to S7): a title above the sidebar's search ("Settings", 16 / 24 semibold); labelled sections of pages in the sidebar ("Personal", "Engine"); the page as a centred column 720 wide; the page title at 24 / 32 semibold with no rule under it, and a group's title at 16 / 24 medium; a group with fill and border together, its rows 12 / 16 padded and a line between them; the selected page as a white row with a border.

### O25 · SDK: the response style, and a turn's own date and language

**To:** isonomic-sdk (and the engine behind `sessions.*`). **Status:** not filed yet. Asked: (1) a `style` on `CreateSession` or `SendInput` (normal, concise, detailed), which the preset turns into its instructions; (2) a call that changes a session's location opt-in, so turning it on or off applies to chats already started, not only new ones; (3) optionally, `date` and `language` on `SendInput` for an app whose language differs from the system's. The SDK carries only `CreateSession::location_opt_in`, which `SdkHost` sends; the engine adds the date, time zone and language itself. Until (1) exists Chat has no Style setting at all: it is not shown, stored or sent, since a setting that changes no reply is not offered. It comes back with the field. (2) and (3) are `TODO(isonomic-sdk, requests O25)` in `crates/conversation-sdk/src/lib.rs`; a chat keeps the opt-in it was created with, and the setting's words say so.

### O24 · Host: where endpoint keys are stored

**To:** isonomic-agents and isonomic-sdk (the host behind O22). **Status:** not filed yet. Key storage belongs to the host, not to Chat or the kit: the kit hands an `ApiKey` to `InferenceSource::save` and only reads back which fields are set. No host stores one yet (`MemoryInference` keeps keys in memory, demo mode only), so the copy says only that a saved key is never shown again, not where it is kept. Asked: the host stores `secrets` from `inference.endpoints.save` in its secret store, removes them on `inference.endpoints.remove`, never returns them, and says in `inference.platforms` (or a capability) that it does; Chat's copy then names the secret store again.

### O22 · Agents and SDK: the sources behind Settings › Inference and Projects

**To:** isonomic-agents and isonomic-sdk. **Status:** not filed yet. Until these exist, Chat mounts `MemoryInference` and `MemoryWorkers` in demo mode only; on a backend, Settings › Inference and Projects say the connection does not offer them yet. Asked, as wire methods the SDK client exposes:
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

**To:** isonomic-ui, as a `request` issue. **Status:** not filed yet. The kit draws workers on `MultiAgentDashboard` as it is at `07898bc`, which fixes its state words and the buttons per state. Asked: (1) caller words for each state, and a queued state (the kit shows a queued worker as Waiting, with "Queued" on its line); (2) a caller-chosen action list per tile, so a tile offers only what its source takes (`WorkerSource::controls`) and no Open before there is a transcript; today a button the source does not take is refused in words when pressed; (3) an Answer action, with an icon, for a worker that asks the person something; today Open answers; (4) the title of the dashboard's summary ("N running now") and its stat labels from the caller. Design-diffs C1, C2, C8.

### O21 · Isonomic UI: the chosen icon set

**To:** isonomic-ui #436. **Status:** open. A new icon set was chosen for everything (28 Nov). Asked: the icon set and the icons inside components in that set, behind `IconName`, matching the design's icons. Chat then moves its own picks (the greeting mark, the stop glyph, row actions) to its names; it never bundles icons of its own.

### O13 · Isonomic UI: asks from the design audit

**To:** isonomic-ui. **Status:** open, not filed yet. Each is a row marked "Needs UI" in `docs/design-diffs.md`:
- `Sidebar`: header, content and footer padding and content gap settable (A2, B1, B6). `SidebarMenuItem`: row height after its defaults, focusable with Enter, Space and arrows (B2, keyboard). `SidebarMenu`: gap settable. `SidebarGroup`: padding and a collapsible group (B5).
- `Button`: label truncation that keeps the dropdown caret (C2). `PopupMenuItem::destructive()` (E3).
- `CommandPalette`: width, placeholder, input suffix and size, row icon and meta and 36 height, groups kept while filtering, settable footer hints, no cursor on open, empty text, focus held inside (D1 to D10).
- `PromptComposer`: comfortable size (padding 14 / 12 / 10 / 16, 14 gap, 32 toolbar) and a round 32 send or stop, stop filled (K1, K2).
- `ModelPicker`: header without columns, `tile(false)` and `caret(false)`, a trailing check slot and a chosen-row fill, row padding and gap, `footer(false)`, list box roles and names on rows (M2 to M7).
- `TextViewStyle`: list indent, marker gap and marker colour (T6).
- `MessageActionBar`: button size, pager position, label overrides (T8 to T10).

Older requests, O0 to O12 and O14 to O20, done or with their repositories (O4 is still open): `requests-archive.md`.

## In

### I3 · Window: know when a chat list reload has finished

**From:** isonomic-desktop, a scripted pass of the window on the Mac. **Status:** done. `ChatShell::is_reloading()` is true while a load of the list is on its way (the first or a reload), and `ChatShell::loads_finished()` counts the loads that finished, failed ones included: a reload has finished once it passes the count read when it began. `is_loaded()` still says only that the first load finished.

### I2 · Window: a reload must not bring back a deleted chat

**From:** isonomic-desktop, a scripted pass of the window on the Mac. **Status:** done. A list answer that arrived after a delete put the deleted chat back until the next reload. The shell now remembers the chats deleted in it and leaves them out of every list answer; a newer load still replaces an older one (its task is dropped). Chat has no archive of its own, so a delete covers it. Tested with a held list answer on the scripted host (`ScriptedHost::hold_lists`, `release_lists`) in `crates/chat/tests/reload.rs`.

### I1 · Desktop: a Chat app crate the window can mount

**From:** isonomic-desktop (issue #6). **Status:** done. Package `isonomic-chat` at `crates/chat`, type `isonomic_chat::Chat` implementing `isonomic_app::App` with id `com.isonomic.chat`. It pins isonomic-sdk (`SDK_REF`) and isonomic-ui (`UI_REF`) as sibling checkouts by path, the same pins as the window, and is tested with `isonomic_app::testing::TestHost`. Mount it with `isonomic_app::register::<isonomic_chat::Chat>()`. The window must call `ui::init` (Isonomic UI's init) before mounting it, as it does for every app. `open_link` takes `isonomic://chat/...`; `search` returns nothing yet. The manifest asks for no capabilities while Chat runs on static data; it gains `agents` once the SDK's agents interface ships.
