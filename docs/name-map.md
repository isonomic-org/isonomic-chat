# Name map

Every component Chat's screens are made of, the Isonomic UI component that draws it, and the kit binding or Chat layout that owns it.

Verified 15 Nov 2026 against isonomic-ui `main` at `4cf5571` (the commit in `UI_REF`). "UI" means a module of `isonomic-ui` (`component::…`) or `isonomic-ui-extra` (`extra::…`). Requests are issues in isonomic-ui labelled `request`.

## Conversation components

| Component | Isonomic UI component | Kit binding or owner | Status |
| --- | --- | --- | --- |
| `ChatMessage` (role × state: Thinking, Streaming, Complete) | `component::text::TextView` (Markdown) for bodies; `extra::streamed_answer::StreamedAnswer` for a reply with sources; `component::avatar::Avatar` | `Message` (user, assistant, system, error, refusal) | on main |
| `PromptComposer` (state: Empty, Filled, Streaming) | `extra::prompt_composer::PromptComposer` | the kit's `ConversationView` (thread) and Chat's `Composer` (home) | on main: home and thread use the same component; the model menu shows the catalog |
| `MessageActions` (role: Assistant, User) | `extra::message_action_bar::MessageActionBar` (copy, regenerate, version switch, rating) | `MessageActions` registry, `BranchSwitcher` | on main |
| `ThinkingIndicator` | Proposal #14 (orbs and shimmer label), not queued | `ThinkingIndicator` | **missing**: request #207; placeholder is a plain muted label |
| `ThinkingOrb`, `AgentOrb` | Proposal #14 | used inside `ThinkingIndicator` | **missing**: request #207 |
| Thinking panel (reasoning shown apart from the answer) | `extra::reasoning_steps_panel::ReasoningStepsPanel` | `ThinkingPanel` | on main |
| Tool call | `extra::tool_call_card::{ToolCallCard, ToolCallGroup}` | `ToolCallCard` and its renderer registry | on main |
| Approval | `extra::approval_card::ApprovalCard`, `extra::permission_prompt::PermissionPrompt` | `ApprovalCard`, `ApprovalSheet` | on main; the Sev 1 keyboard issue #168 is closed |
| Question | `extra::question_card::QuestionCard` | `QuestionCard` | on main |
| Citations | `extra::sourced_answer::SourcedAnswer` | `CitationMarker`, `SourcesPanel` | on main (web citations are out of scope for M0) |
| Messages that wait | `extra::prompt_composer::PromptComposer`'s queue tray (`QueuedPrompt`) | the kit's `ConversationView` (`view/waiting.rs`) | on main |
| Attachments | `extra::prompt_composer::PromptComposer`'s chips; `component::attachment`; `extra::code_block::CodeBlock` | the kit's `Attachments` (`files.rs`) and the chips of a sent message (`files/sent.rs`) | on main: a refused file is a card above the field, and the opened text has no line numbers (O41) |
| Code in messages | `extra::code_block::CodeBlock` | used inside `Message` | on main |
| `ModelSelector` | `extra::model_picker::ModelPicker` | `ModelSelector` | on main |
| Usage | `extra::usage_meter::UsageMeter`, `extra::context_usage_grid::ContextUsageGrid` | `UsageMeter` | on main |
| `ContextItem` | none yet; `component::list::ListItem` composed as a placeholder | `ContextItem` (files, connections, tools in scope) | **missing**: request #208 |
| Long threads | `component::message_scroller`, `component::VirtualList` | `ConversationView` | on main |

## Chat layouts and generic parts

| Component or layer | Isonomic UI component | Owner | Status |
| --- | --- | --- | --- |
| `ChatSidebar` | `component::sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem, SidebarToggleButton}` | Chat `shell::sidebar` layout; the list inside becomes the kit's `SessionList` | on main |
| `chat_item` (row, pin, selected) | `SidebarMenuItem` (`active`, `suffix`, `context_menu`) | kit `SessionList` | on main; long labels clip without an ellipsis: request #210 |
| `ChatHeader` (state: Untitled, Titled) | plain text for the title; `component::button::Button` (ghost, icon) with `component::menu` for More | Chat `shell::bar` | on main |
| `ChatGreeting` | text with theme tokens; the Isonomic mark from the icon set | Chat `home` | on main |
| `SuggestionChips` | `Button` (outline, small, with icon) in a row | Chat `home` (content); the row is plain layout | on main |
| `ContextSidebar` | `component::tab::{TabBar, Tab}` (underline, icon as prefix) | Chat `shell::context_panel` | on main |
| `IconButton` (state: Default, Hover) | `Button` with `icon` and `ghost` | none | on main |
| `Avatar` (kit instance) | `component::avatar::Avatar` | `Message` | on main |
| `disclaimer` (under the docked composer) | text with theme tokens | Chat copy | on main |
| `AppRailItem`, `app_rail` | none | the desktop shell | not Chat's |

## The shell's frame

Asked of Isonomic UI in `docs/requests.md` O28; until each lands, Chat uses the placeholder named here.

| Part | Isonomic UI component | Owner | Status |
| --- | --- | --- | --- |
| Shell frame (bar, rail, rounded panels and their gaps) | none yet; plain containers on theme tokens | Chat `shell::panes`, `shell::bar`, `shell::rail` | **missing**: O28; placeholder is plain layout |
| Bar and rail buttons | `component::button::Button` (ghost, icon) | Chat `shell::bar`, `shell::rail` | on main |
| The second pane's tab (bordered tile, shortcut chip) | `component::tab::{TabBar, Tab}`, segmented | Chat `shell::bar` | **missing**: O28; placeholder is the segmented tab, no chip |
| The second pane's content | `component::empty::Empty`; a call's detail the person opened (Registries and zones) | Chat `shell::panes` | **missing**: O28; placeholder is a labelled empty state |
| The composer's tray | none yet | Chat `home` | **missing**: O28; no tray is drawn |
| Search: its field, groups and rows | `component::list::{List, ListItem}` in a frame of Chat's | Chat `shell/search/` | placeholder: Isonomic UI's `CommandPalette` filters by title itself and does not say what is typed, and its rows have no second line. Request not filed yet |
| Find in a chat: the bar | `component::input::Input`, `component::button::Button` | kit `view/find.rs` | on main |
| Archived chats: their rows, the notice with Undo | `extra::media_list_row::MediaListRow`, `component::button::Button`, `component::notification::Notification` | Chat `shell::archive` | on main |
| A chat's mark in the sidebar | `component::spinner::Spinner`; the dots are the sidebar row's suffix, in the theme's colours | Chat `shell::marks` | on main |
| Sidebar group labels at 13 / 19 | `component::sidebar::SidebarGroup` | Chat `shell::sidebar` | **missing**: O28; the component's 12 / 16 |

## Registries and zones

Where the kit's registries put a component, and what stands in until Isonomic UI Kit can draw it (`docs/requests.md` O31).

| Component | Isonomic UI component | Kit binding or owner | Status |
| --- | --- | --- | --- |
| `ask_amount`'s card | `extra::amount_stepper::AmountStepper`, `component::button::Button` (Skip, Send) | the kit's `AskRegistry` (`asks/amount.rs`) | on main; Send and Skip are plain buttons under the stepper until the component has them (O31) |
| An answered, skipped, moved-on or expired ask in history | `extra::tool_call_card::ToolCallCard` (the row, with the answer or why none came) | `tools.rs`, from `InstanceState` | **missing**: a read-only answered state on each ask and gate card (O31); placeholder is the row |
| A call's input still arriving | `writing(true)` on the result carousel and the recommendation card | the kit's `WidgetRegistry::render_writing`, from `Turn::writing` | on main for `show_cards` and `show_recommendation`; the starter shows and the ask cards are not drawn while written yet |
| A typed approval (a call that cannot be undone) | `extra::typed_confirm_dialog::TypedConfirmDialog`, in place at its call | the kit's `GateRegistry` (`gates/confirm.rs`, `TypedGate`) | on main; read-only or while deciding, the approval card without buttons |
| One approval over several calls | `extra::approval_card::ApprovalCard`, one detail line a call | `BatchGate`, `tools.rs` `batch_card` | on main; the confirmation card draws money totals, which a batch has none of |
| `ask_review`'s card | `component::text::TextView`, `component::input::Textarea`, `component::button::Button` | the kit's `AskRegistry` (`asks/review.rs`) | **missing**: isonomic-ui-kit #600; plain placeholder |
| A call's detail beside the conversation | the second pane's panel; `extra::code_block::CodeBlock` for a file read | the kit's `ToolSurface::Detail`, Chat `shell::zones` | on main |
| A call's detail on a narrow window | `component::drawer::Drawer` | Chat `shell::zones` | on main |
| An artifact's card, its panel, a table's rows | `component::attachment::Attachment`; `extra::artifact_panel::ArtifactPanel`; `extra::sortable_table::SortableTable`, `extra::code_block::CodeBlock` | the kit's `ArtifactShelf` (`shelf.rs`) | on main; the panel has no full screen, no version times and no place for Edit |
| An artifact in the editor | the block editor (`isonomic-editor`) for a document, `component::input::Editor` for the rest | the kit's `shelf/editing.rs` | on main |
| All the artifacts | `extra::card::Card`, `component::tab::TabBar`, `component::empty::Empty` | `crates/chat` `shell/artifacts/` | on main |
| Open and Close under a call's row | `component::button::Button` (ghost, small) | `tools.rs` | on main |

## Pieces Chat does not build

| Layer | Why |
| --- | --- |
| `saved_prompts`, `models_group` in the sidebar | Not in Milestone 0; recorded in `design-diffs.md` |
| `projects_group` in the sidebar | Projects have a page of their own; the sidebar's groups come later |
| `Chat / Content / Growth Analysis`, `Chat/Conversation Heading/Two Actions` (hidden, Components page) | Reference instances from the kit, not Chat components |

## Display widgets (the kit's `WidgetRegistry`)

| Display tool | Isonomic UI component | Binding | Status |
| --- | --- | --- | --- |
| `show_table` | `extra::sortable_table::SortableTable` | `widgets/table.rs` | on main; the selection column shows until isonomic-ui #413 (read-only mode) |
| `show_steps` | `extra::step_trail::StepTrail` | `widgets/steps.rs` | on main; a step's detail is its first sub-step until isonomic-ui #428 (status line without a timer) |
| `show_metrics` | `extra::stat_grid::StatGrid` | `widgets/metrics.rs` | on main |
| `show_chart` | `component::chart::{BarChart, LineChart, AreaChart}` | `widgets/chart.rs` | on main; the title is a plain label above the chart |
| `show_cards` | `extra::result_carousel::ResultCarousel` | `widgets/cards.rs` | on main; the subtitle or description is the quieter line, the meta the price, the pick the badge until isonomic-ui-kit #601 |
| `show_recommendation` | `extra::recommendation_card::RecommendationCard` | `widgets/recommendation.rs` | on main where it can be accepted; elsewhere its text and an "Accepted" line until isonomic-ui-kit #599 |
| `show_sources` (next) | none yet | — | **missing**: isonomic-ui #414 (source list) |

## Built-in tools (the kit's `ToolRegistry`)

| Tool | Isonomic UI component | Binding | Status |
| --- | --- | --- | --- |
| `list_dir`, `read_file`, `search_files` | `extra::tool_call_card::ToolCallCard` | `bindings/files.rs` | on main |
| File writes, commands (#58) | `ToolCallCard`, `extra::inline_diff_review`, `extra::terminal_output` | — | next |
| Skill loads (#59) | `ToolCallCard` | — | after harness skills |

## Settings and Projects (the kit's `InferenceSettings`, `WorkersView`)

| Piece | Isonomic UI component | Binding | Status |
| --- | --- | --- | --- |
| Settings screen, Inference page | `component::setting::{Settings, SettingPage, SettingGroup, SettingItem}` | Chat `shell/screens.rs` | on main |
| Settings screen, General page: default model, reasoning, style, location | `component::setting::{SettingPage, SettingGroup, SettingItem, SettingField}` (`scrollable_dropdown`, `dropdown`, `switch`), `component::input::Textarea` for the instructions | Chat `shell/general.rs` | `feat/general-settings` |
| How a written reply's reasoning shows | `extra::thinking_indicator::ThinkingIndicator` (`default_expanded`) | `conversation-ui/src/turn.rs` (`ReasoningDisplay`) | `feat/general-settings` |
| A saved endpoint | `extra::card::Card`, `extra::status_badge::StatusBadge`, `component::tag::Tag`, `component::button::Button` | `conversation-ui/src/inference/render.rs` | on main |
| The endpoint form, its fields and the masked key | `extra::labelled_field::LabelledField`, `component::input::Input` (`mask_toggle`) | same | on main |
| The projects: their cards, a project's page, its dialogs, its files, moving a chat | `extra::card::Card`, `component::empty::Empty`, `component::breadcrumb::Breadcrumb`, `extra::media_list_row::MediaListRow`, `extra::labelled_field::LabelledField`, `component::radio::RadioGroup`, `component::menu::PopupMenu` | Chat `shell/projects/` | this branch |
| A project's workers, by status, with their actions | `extra::multi_agent_dashboard::MultiAgentDashboard` (`FleetAgent`, `FleetState`, `FleetAction`) | `conversation-ui/src/workers/render.rs`, `tiles.rs` | on main at `07898bc`; its words and buttons are its own until O23 (design-diffs C1, C2, C8) |
| A project's repositories | `component::tag::Tag` | same | on main |
| The new-worker form | `extra::card::Card`, `extra::labelled_field::LabelledField`, `component::checkbox::Checkbox` (repositories, workers to start after), `component::radio::RadioGroup` (placement), `component::input::Textarea`, `component::button::Button` | `conversation-ui/src/workers/render.rs` | on main |
| Live status | `extra::status_badge::StatusBadge` (`live`) | same | on main |
| A project's coordinator thread: the button, and the thread | `component::button::Button`; the kit's conversation view | `conversation-ui/src/workers/render.rs`, Chat `shell/screens.rs` | this branch |
| A message given back in a read-only view | the run status bar (its notice) | `conversation-ui/src/view/notice.rs` | on main |

## Requests filed

| Issue | For |
| --- | --- |
| isonomic-ui #378 | Run status bar: done at isonomic-ui `b4c9670`, used by `conversation-ui/src/status.rs`; alignment with the design in progress |
| isonomic-ui #206 | Prompt composer |
| isonomic-ui #207 | Thinking indicator (from proposal #14) |
| isonomic-ui #208 | Stacked list item, for `ContextItem` |
| isonomic-ui #210 | Sidebar menu item: ellipsis for long labels |
| isonomic-ui-kit #599, #600, #601 | The widget tier: the recommendation card read-only and accepted, a review card for any draft, the carousel's description line and chosen card |
| isonomic-ui #413, #414, #428 | Display widgets: read-only sortable table, source list, step status line without a timer |
