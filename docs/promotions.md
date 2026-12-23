# Promotions

Every decision about where a type, helper, binding or screen lives: the kit (`crates/conversation-*`), Chat (`crates/chat`), or neither (a request to the host). The test: could Agents, an in-app assistant or the Activity tab use it? Newest first. Entries before 27 November 2026 are in `promotions-archive.md`.

## 2026-12-23 · Chats back after a restart

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| Reading again at the start (`shell/reads.rs`) | `crates/chat` | Chat | It fills Chat's own sidebar, pins and settings; the kit's view already follows a session again |

## 2026-12-23 · Components in the real app

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `Offer`, `ConversationHost::offer`, the found group of `components` | `crates/conversation-model` `catalog.rs`, `crates/conversation-host` | Kit | Which components a model can call is the host's to say; what it is told follows, in every app |
| `ConversationView::{pointed_gate, show_gate}`, `gate_frame_id`, `StatusButton::Show` | `crates/conversation-ui` `view/pointer.rs` | Kit | Every app whose gates go in the turn needs a way back to one scrolled away |
| The component stories and their runner | `crates/conversation-ui/tests/stories` | Kit | They test what every app draws; nothing in them names a product |
| The plain card's answers (`view/plain.rs`) | `crates/conversation-ui` | Kit | The fallback for an ask is the same everywhere and must be deny-safe |

## 2026-12-14 · Typed and batch approvals, streamed calls, the widget tier and tokens

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `Approval::{confirm, calls, typed, is_batch, covers}` | `crates/conversation-model` `tools.rs` | Kit | How a gate must be confirmed and what it covers is the host's, read from the log; every app draws it the same deny-safe way |
| `Writing`, `partial_input`, `Turn::writing` | `crates/conversation-model` `writing.rs` | Kit | Any view of a conversation draws a component while its call is written; nothing acts on it |
| `ComponentAction`, `Turn::action`, `Thread::action_on` | `crates/conversation-model` `actions.rs` | Kit | The message an action is and the frozen state it leaves are the engine's rules, the same in every app |
| `UserActionToken`, `ActionTarget`, `UserActions`, `ConversationHost::{takes_actions, act}` | `crates/conversation-host` | Kit, the minting is the host's | Only the window can mint a token; the kit asks for it inside the person's input and sends it. `SdkHost` waits on the wire (`docs/requests.md` O33) |
| `GateShape::{Typed, Batch}`, `TypedGate`, `BatchGate` | `crates/conversation-ui` `gates/confirm.rs` | Kit | A stricter gate must never fall back to a one-click card, whatever an app's registry holds |
| `show_cards`, `show_recommendation`, `ask_review` bindings; `WidgetContext::{writing, on_action, taken}` | `crates/conversation-ui` `widgets/`, `asks/review.rs` | Kit | Widgets of the engine's tier, offered to any app that mounts the kit |
| `cross` | `crates/conversation-sdk` `wire.rs` | Kit, for now | Only while the SDK carries an older schema revision; it goes when the SDK moves |

## 2026-12-13 · Registries and zones

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `Zone`, `Zones`, `Placement`, `Resolved`, `resolve` | `crates/conversation-model` `placement.rs` | Kit | Every app that mounts the kit has a layout with some of the same zones; the binding decides where a component goes, the app only says which zones it has. Nothing the model writes names a zone |
| `InstanceState`, `Ask::instance`, `ToolUse::instance`, `Approval::instance`, `NoAnswer` | `crates/conversation-model` `instance.rs`, `asks.rs` | Kit | One set of states for every ask, show and gate, read from the log, so history draws the same in every app; an answered card is frozen for good |
| `components`, `COMPONENT_RULES`, `COMPONENTS_LIMIT` | `crates/conversation-model` `catalog.rs` | Kit | What the model is told is the same for every app that draws the same components; only shows and asks are sent |
| `NewSession::components`, `ConversationHost::takes_components` | `crates/conversation-host` | Kit, waiting on the host | Mirrors the `components` that `sessions.create` is to take; off until the wire has it (`docs/requests.md` O30) |
| `AskRegistry`, `AskBinding`, `AskCard`, `AskContext` and the five bindings (form, decisions, time slot, period, amount) | `crates/conversation-ui` `asks.rs`, `asks/` | Kit | Replaces the match in the view; an app may add or replace a card through `ConversationView::set_ask_registry` |
| `GateRegistry`, `GateBinding`, `GateShape`, `PermissionGate`, `ApprovalGate` | `crates/conversation-ui` `gates.rs` | Kit | Which card a gate gets is the same everywhere; a shape with no binding still gets the approval card, so no app can leave a gate undrawn |
| `ToolSurface`, `ToolBinding::offers`, `placement`, `surface` | `crates/conversation-ui` `bindings.rs` | Kit | A tool's live output, result and detail are the tool's, whoever mounts it; `read_file` opens its text as a detail |
| `ConversationView::set_zones`, `detail`, `toggle_detail`, `close_detail`, `ConversationEvent::DetailChanged` | `crates/conversation-ui` `view/zones.rs` | Kit | The view says what is open and where it goes; the app draws it in its panel or sheet |
| The second pane as the panel, a sheet when two panes do not fit (`conversation_zones`, `render_sheet`) | `crates/chat` `shell/zones.rs` | Only Chat | Chat's layout; it never decides what goes in them |

## 2026-12-06 · The two-pane shell

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| The frame (bar, rail, panels), the second pane's open state and fit | `crates/chat` `shell/panes.rs`, `bar.rs`, `rail.rs`, `layout.rs` | Only Chat | It arranges Chat's own routes and sidebar; a frame other apps could share is asked of Isonomic UI (O28), not built in the kit |

## 2026-12-06 · The version 1 batch

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| Folding waiting updates together (`metrics::UPDATE_BATCH`, `view/follow.rs`) | `crates/conversation-ui` | Kit | Every app that opens a long session needs it; nothing in it names a product |
| The performance measures (`tests/perf.rs`) | `crates/conversation-ui` | Kit | They time the kit's view on recorded and scripted sessions; an app's own shell adds its own on top |
| `ReasoningDisplay::row_id` | `crates/conversation-ui` `reasoning.rs` | Kit | The view's own row ids |
| `GeneralSettings::over`, `ChatShell::settings_page`, the one `SettingsPage` (General, Inference, Chats) | `crates/chat` `settings.rs`, `shell/general.rs`, `shell/screens.rs` | Chat | Chat's settings and screens |

## 2026-12-05 · The coordinator's thread

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `Workspace::thread`, `WorkersEvent::OpenThread`, `WorkersView::open_thread`, `WorkersCopy::thread` | `crates/conversation-host` `workers.rs`, `crates/conversation-ui` `workers.rs`, `workers/render.rs` | Kit | Any app that hands out work (Agents, the Activity tab) talks to whoever hands it out; the thread is a plain session on the source's host, drawn by the conversation view |
| `ScriptedHost::standing_reply`, `ScriptedHost::play_sends_through` | `crates/conversation-host` `scripted/ask.rs`, `scripted/host.rs` | Kit | Demo and test hosts only |
| The thread's route, header title and composer words | `crates/chat` `shell/screens.rs`, `copy.rs` | Chat | Chat's screens and words |

## 2026-12-05 · The assistant panel

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `AssistantPanel`, `AssistantCopy`, `AssistantEvent` | `crates/conversation-ui` `assistant.rs`, `assistant/render.rs` | Kit | The in-app assistants in Docs, Tables and Canvas mount it; built from Isonomic UI and the kit's own view, with the app's words |
| `ClientTool`, `ClientOutcome`, `ClientChannel` | `crates/conversation-ui` `assistant.rs`, `assistant/client.rs` | Kit | Any app whose model calls its own tools; the channel mirrors the SDK's `tools.register_client` and `tools.result`. It lives beside the panel so the host trait stays as it is; it may move to `conversation-host` with the SDK adapter |

## 2026-12-05 · Dashboard words and actions; several repositories

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `WorkerSource::controls`, `WorkerControl::fits`, `WorkerControl::ALL` | `crates/conversation-host` `workers.rs` | Kit | Agents and the Activity tab show only what their source can do, by the same rule |
| `WorkerStatus` (and its dashboard state), `WorkersView::press`, `answer`, `WorkersEvent::Answer`, `WorkersCopy::queued` and `asks` | `crates/conversation-ui` `workers/tiles.rs` | Kit | Any app that watches work maps its workers onto the dashboard the same way and answers a question from its transcript; nothing in it names a product. `WorkerAction`, `actions`, `act` and the status and action words went on 6 Dec: the dashboard decides both until O23 |
| `WorkerBrief::repositories`, `WorkerBrief::after`; the form's checkboxes (`set_repository`, `set_after`) | `crates/conversation-host` `workers.rs`, `crates/conversation-ui` `workers/start.rs` | Kit | The coordinator's task takes several repositories and the tasks it starts after; ordering them stays the coordinator's |
| Answer opening the transcript | `crates/chat` `shell/screens.rs` | Chat | Chat's navigation only |

## 2026-12-05 · General settings and the turn context

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `ReasoningDisplay`, `ConversationView::set_reasoning` | `crates/conversation-ui` `reasoning.rs`, `view/reasoning.rs` | Kit | Every surface that shows a conversation (Agents, an in-app assistant, the Activity tab) lets the person choose how reasoning shows; built on Isonomic UI's thinking indicator (`default_expanded`) |
| `TurnContext`, `TurnContextSource`, `SdkHost::with_turn_context` | `crates/conversation-sdk` `lib.rs` | Kit | Any app that sends turns adds the person's date, language, style and location opt-in the same way; no product terms |
| `GeneralSettings`, `Style`, the locale to language tag, `turn_context` | `crates/chat` `settings.rs` | Chat | Chat's own settings from the spec; another app picks its own |
| The General page | `crates/chat` `shell/general.rs` | Chat | Built from Isonomic UI's setting page, dropdowns and switch only |
| Storing the settings | `crates/chat` `store.rs` (a `settings` table in Chat's schema) | Chat | Only Chat means them; the window's settings store is in memory until the engine keeps settings |
| The style in a reply, changing a session's location opt-in | the SDK and the engine | Host | Requests O25 |

## 2026-12-04 · New worker and live status

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| A worker's question (`Worker::question`), answering in a read-only view (`ConversationView::set_answers_questions`, `may_answer`) | `crates/conversation-host` `workers.rs`, `crates/conversation-ui` `view/read_only.rs` | Kit | Any app that watches work done for the person (Agents, the Activity tab) lets them answer what it asks without taking over its session; approvals stay undecidable there (deny-safe) |
| The memory source's transcript host clearing an answered question (`MemoryWorkers::answered_in`), `ScriptedHost::play_through` | `crates/conversation-host` `workers/answers.rs`, `scripted/ask.rs` | Kit | Demo and test sources only; a real coordinator clears the question itself and reports it |
| `Placement`, `WorkerBrief`, `WorkerChange`, `WorkerChanges`; `WorkerSource::placements`, `start`, `changes` | `crates/conversation-host` `workers.rs` | Kit | Agents and the Activity tab start and follow the same work; shaped on the engine coordinator's task, no product terms |
| The new-worker form, `StartField`, live following | `crates/conversation-ui` `workers/start.rs`, `live.rs`, `render.rs` | Kit | Built only from Isonomic UI; the app supplies the words |
| Which remote cell a worker gets; when a worker's dependencies let it start | the coordinator | Host | Placement and scheduling are the coordinator's; the kit asks only local or remote, and names the workers to start after |
| The project words and the `Started` event | `crates/chat` `copy.rs`, `shell/screens.rs` | Chat | Chat's words only |

## 2026-12-04 · Follow-ups

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `ConversationView::set_read_only` | `crates/conversation-ui` `view/read_only.rs` | Kit | Agents and the Activity tab show sessions someone else runs; nothing in it names a worker |
| The unsent-message notice and `composer_text` | `crates/conversation-ui` `view/notice.rs` | Kit | Any surface that starts a session on its first send has the same race |
| `MissingField`, `inference::NAME` | `crates/conversation-host` `inference.rs` | Kit | Every surface that saves an endpoint names the missing field the same way |
| Deleting an empty session | the host | Host | The kit archives it; a delete is the host's policy (no `ConversationHost` call) |

## 2026-12-04 · Inference settings and the coordinator's view

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `InferenceSource`, `ApiKey`, `Platform`, `CredentialField`, `Endpoint`, `EndpointDraft`, `MemoryInference` | `crates/conversation-host` `inference.rs` | Kit | Agents and an in-app assistant pick models from the same endpoints. Storage and secrets stay the host's: the kit hands a key over once and only learns that it is set |
| `WorkerSource`, `Workspace`, `Repository`, `Worker`, `Cell`, `WorkerControl`, `MemoryWorkers` | `crates/conversation-host` `workers.rs` | Kit | Agents and the Activity tab show the same work; "workspace" because kit names carry no product terms |
| `InferenceSettings`, `WorkersView` and their copy | `crates/conversation-ui` | Kit | Built only from Isonomic UI (cards, labelled fields, inputs, buttons, tags, status badges, the dashboard); the app supplies the words |
| The platforms offered natively, and their credential fields | the source (the engine's gateway) | Host | The kit and Chat name no platform; the gateway says what it can reach |
| Settings, Projects and the transcript route; the example sources | `crates/chat` `shell/screens.rs`, `demo.rs` | Chat | Chat's navigation and words only |

## Inventory of existing Chat code in isonomic-desktop

Read at `main` `c3c745b` (15 Nov 2026), plus the open pull requests #4 (xtask, draft) and #5 (CI).

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| Chat screens, models or bindings | none | nothing to move | The desktop has no Chat code yet: its crates are `ui`, `engine-link` and `shell` (rail, Home tab, menu bar icon, lifecycle). Chat appears only as a milestone in the desktop's plan |
| Agent loop, tools or session storage | none | nothing to drop | None exist in the desktop; the engine's host owns them |
| The rail and its items (`AppRailItem`) | `crates/shell` | stays in the desktop | The rail is the window's, not Chat's |
| One `ui` crate re-exporting the component library | `crates/ui` | pattern reused | This repo's `crates/ui` follows it, pointed at Isonomic UI |

## Decisions

| What | Where it went | Why |
| --- | --- | --- |
| Re-export of Isonomic UI and its conversation components | `crates/ui` | One crate names the library and GPUI, so a UI pin bump touches one place. Kit and Chat both use it; it moves with the kit |
| Shell layout: sidebar, header, context panel and their sizes | `crates/chat` `shell/` | A screen and its layout: Chat only |
| Static session list in the sidebar | `crates/chat` `shell/`, temporary | Replaced by the kit's `SessionList` binding once it exists; the list mechanism (grouping, pinning, rename, search) goes in the kit because Agents and the Activity tab list sessions too |
| Greeting, starter suggestions and empty state | `crates/chat` `home/` | Copy and defaults: Chat only |
| Composer on home and in the thread | Isonomic UI's `PromptComposer`; home's thin wrapper in `crates/chat` `composer.rs`, the thread's in the kit's `ConversationView` | Home only adds its placeholder, the starters' draft and the model pick for new chats. Attachments, mentions and commands go in the kit's composer-model when they come |
| Context panel content | `crates/chat` `shell/`, static | Rows become the kit's `ContextItem` binding (Isonomic UI request #208); which sections show and when the panel opens stay in Chat |
| Static demo data (session titles, connections, user name, model label) | `crates/chat` `demo` module | Development data for the shell and home; replaced by the host's data, never shipped as defaults |
| Copy: greeting by part of day, starter prompts, titles from the first message | `crates/chat` `copy` module | Chat's words and defaults. The title heuristic is a stand-in: titles come from the preset's post-turn step run by the host (story 4) |
| Layout sizes (sidebar, context panel, content width, header height) | `crates/chat` `metrics` module | Chat's layout; colours and type stay in the theme |
| Icons Chat draws | `crates/chat` `icons` module, with `ALL` for the host | One place to map roles to Isonomic UI icons |
| Rename and delete of the open chat | `crates/chat` `shell` (header and its menu) | Chat owns rename in the header; persistence moves to the host's session registry through the kit |
| Key bindings: new chat, toggle sidebar, toggle context panel | `crates/chat` `init` | App navigation: Chat only |
| Offscreen screenshots | `crates/chat/tests/screenshots.rs` | Chat's states only; `xtask screenshots` will cover the gallery and every binding |
| Session list and archive (`SessionEntry`, `SessionQuery`, `list`, `archive`) | `crates/conversation-host` | Any app with sessions lists them the same way; mirrors `sessions.list` and `sessions.archive` |
| Pins and the `chat` schema (`store.rs`) | `crates/chat` | Only Chat pins chats; storage is Chat's own schema through the SDK |
| Archiving several sessions at once (`archive_many`) | `crates/conversation-host`, a default method over `archive` | Any app that clears its sessions needs it; a host with a batch call can override it. Chat's Delete all chats uses it, and clears its pins with `Store::clear_pins` in its own schema |
| The component catalog (`CATALOG`, `ComponentKind`, `instructions()`) | `crates/conversation-model` `catalog.rs`; kept in step with the registries by `conversation-ui/tests/catalog.rs` | Every app that mounts the kit shows the same components, so the model learns them once. No app sends model instructions today: the session's instructions come from its preset in the host. The host should append `instructions()` to the preset's system text for presets that offer these tools (a request to the harness, not filed yet) |
| The stress suite and its rig (`Rig`, waits that fail instead of hanging) | `crates/conversation-sdk/tests/stress` | It exercises the kit's host and model with no product terms. The preset is a parameter (`STRESS_PRESET`, defaulting to the in-memory engine's built-in one), so any app that mounts the kit can run it against its own. Test code only: nothing ships |
| The ask tools the kit draws (`ASK_TOOLS_DRAWN`, `ask_tool_specs`, `ConversationView::set_ask_tools`) | `crates/conversation-ui` | Any app that mounts the kit draws the same cards, so it offers the same tools, from the engine's own specs. Chat only calls `set_ask_tools` |
| Skill rows (`skill_view`, `skill_search`, `skill_save`) | `crates/conversation-ui` `bindings/skills.rs`, in `ToolRegistry::standard()` | Skills are the engine's, offered to any app's sessions |
| The selection eval (prompts, loop, scores, marks) | `crates/selection-eval`, beside the kit | It tests the kit's catalog text, not Chat's screens; no app builds against it, so it is a tool and not a kit crate |
