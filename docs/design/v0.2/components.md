# Version 0.2 components

Every component on the design's "Components 0.2" page, where version 0.2 uses it, and whether version 1 (plain streamed chat) needs it.

Marks:

- **V1**: needed for version 1 plain chat.
- **V1?**: shown on a version 1 screen, but the feature behind it may be out of scope; the build decides and records it.
- **Out**: shown in the design, outside version 1. Recorded so nothing is lost.
- **Old**: carried over from version 0.1; only the "Start a Basic Chat 0.2" page uses it.

"Repo today" is the nearest entry in `docs/name-map.md`. Layout detail for each component is in the screen file named in the last column. Picture names (`components-*.png`) are listed per section; the pictures are not kept in this repository.

## Shell

| Component | Variants | Mark | Repo today | Detail |
| --- | --- | --- | --- | --- |
| `AppSidebar` | one (288 x 900) | V1 | `ChatSidebar` layout over the sidebar module | `screens/app-shell.md` |
| `AppSidebarRail` | one (56 x 900) | V1 | none (new) | `screens/app-shell.md` |
| `SidebarNavItem` | state: Default, Hover, Selected | V1 | sidebar menu item | `screens/sidebar.md` |
| `SidebarGroupLabel` | one (collapsible label with caret) | V1 | sidebar group | `screens/sidebar.md` |
| `SidebarSessionRow` | state: Default, Hover, Selected x status: None, Running, Unread, Attention | V1 | `chat_item` | `screens/sidebar.md` |
| `SidebarAccount` | one | V1? | none; repo says the desktop shell owns the account | `screens/sidebar.md` |
| `SessionHeader` | kind: Session, Home | V1 | `ChatHeader` (Untitled, Titled) | `screens/app-shell.md` |
| `PageHeader` | one | Out | none | projects and scheduled pages |
| `ShortcutRow` | one | V1? | none | `screens/search-and-menus.md` |

## Home, composer and model picker

| Component | Variants | Mark | Repo today | Detail |
| --- | --- | --- | --- | --- |
| `HomeGreeting` | one | V1 | `ChatGreeting` | `screens/home.md` |
| `Composer` | state: Empty, Filled, Working | V1 | `PromptComposer` (request #206) | `screens/composer.md` |
| `ComposerFooter` | one (project, model, effort, apps) | V1 (model part); rest Out | none (new) | `screens/composer.md` |
| `MenuItemDetail` | selected: True, False x state: Default, Hover | V1 | model picker rows | `screens/model-picker.md` |
| `ModelOption` | selected: True, False | V1? (second picker design) | model picker rows | `screens/model-picker.md` |
| `SettingRow` | control: Toggle, Select, Button | V1? (inside the second picker design); else Out | none | `screens/model-picker.md` |
| `ContextRing` | level: Normal, Warn | V1? (shown in the docked composer) | usage meter | `screens/composer.md` |
| `UsageBanner` | one | V1? (limit warning) | usage meter | `screens/first-run-and-system-states.md` |
| `ModeSwitch` | value: Chat, Work | Out | none | `screens/composer.md` |
| `MenuToggleItem` | enabled: True, False | Out | none | `screens/composer.md` |
| `AttachmentThumb` | state: Default, Hover | Out | attachment chip | `screens/attachments.md` |
| `DropzoneFile` | state: Uploading, Done, Error | Out | file dropzone | `screens/attachments.md` |
| `AutonomyDial` | value: Ask, Edits, Full | Out | none | `screens/run-control-and-approvals.md` |
| `SetupTask` | state: Todo, Done | Out | none | `screens/home.md` |
| `PromptTemplateCard` | one | Out | none | prompt library screen |

## Thread and messages

| Component | Variants | Mark | Repo today | Detail |
| --- | --- | --- | --- | --- |
| `UserMessage` | state: Default, Hover x size: Short, Long | V1 | `ChatMessage` (user) | `screens/thread.md` |
| `ReplyActions` | one (copy, read aloud, up, down, retry, time) | V1 | `MessageActions`, message action bar | `screens/thread.md` |
| `ThinkingRow` | see the screen file | V1 (the wait before the first words) | `ThinkingIndicator` (request #207) | `screens/thread-states.md` |
| `ThinkingState` | see the screen file | V1? (reasoning shown apart from the reply) | reasoning steps panel | `screens/thread-states.md` |
| `RunStatusBar` | status: Running, Stopped, Error, Done | V1? (Stopped and Error are the only stop and error bars in the design) | none | `screens/thread-states.md` |
| `Toast` | tone: Success, Info, Error | V1 | none named | `screens/first-run-and-system-states.md` |
| `EmptyState` | one | V1 | none named | `screens/first-run-and-system-states.md` |
| `QueuedMessage` | one | Out | none | `screens/thread-states.md` |
| `SteerNote` | one | Out | none | `screens/thread-states.md` |
| `ToolCallRow` | one | Out | tool call card | `screens/agent-work-and-side-panel.md` |

## Menus and small parts

| Component | Variants | Mark | Repo today | Detail |
| --- | --- | --- | --- | --- |
| `MenuItem` | state: Default, Hover x tone: Default, Destructive | V1 | context menu items | `screens/search-and-menus.md` |
| `MenuSeparator` | one | V1 | same | `screens/search-and-menus.md` |
| `MenuHeader` | one | V1 | same | `screens/search-and-menus.md` |
| `TextField` | state: Default, Focus | V1 | input | `screens/search-and-menus.md` |
| `Kbd` | one | V1 | none named | `screens/search-and-menus.md` |
| `Tooltip` | one | V1 | tooltip | `screens/search-and-menus.md` |
| `SearchPaletteRow` | state: Default, Highlighted | V1? (search is in the sidebar, not in the version 1 list) | none | `screens/search-and-menus.md` |
| `TabPill` | selected: False, True | V1? (search palette only) | none | `screens/search-and-menus.md` |

## Advanced agent components

All outside version 1 unless marked. Detail in `screens/agent-work-and-side-panel.md`, `screens/run-control-and-approvals.md`, `screens/context-memory-and-research.md`.

| Component | Variants | Mark | Repo today |
| --- | --- | --- | --- |
| `ToolCallCard` | state: Running, Done, Expanded, Error | Out | tool call card and group |
| `PermissionRequest` | see the screen file | Out | approval card, permission prompt |
| `PlanStep` | state: Todo, Running, Done, Failed | Out | none |
| `ProgressStep` | status: Done, Current, Pending | Out | none |
| `PanelSectionHeader` | one | Out | none |
| `PanelRow` | state: Default, Hover | Out | `ContextItem` (request #208) |
| `QuestionOption` | state: Default, Hover | Out | question card |
| `FileCard` | one | Out | file card |
| `ArtifactCard` | one | Out | none |
| `CheckpointRow` | state: Head, Past, Failed, Faded | Out | none |
| `LedgerRow` | state: Default, Undone | Out | none |
| `ContextWindowCard` | level: Normal, Warn, Compacting | Out | context usage grid |
| `MemoryItem` | state: Default, Pending, Paused | Out | none |
| `UsageMeterCard` | one | Out | usage meter |
| `RunningNowPill` | one | Out | none |
| `InlineDiffToken` | kind: Insert, Delete | Out | none |
| `CitationChip` | one | Out | citation marker |
| `LinkPreviewCard` | one | Out | none |
| `SourceRow` | one | Out | sources panel |

## Other feature areas (all outside version 1)

| Area | Components |
| --- | --- |
| Artifacts | `ArtifactTile` (Default, Hover), `TypeTile`, `ArtifactListRow` (Default, Hover), `ArtifactHeader`, `MetaChip`, `DocToolbar` |
| Inline widgets | `WidgetHeader`, `KpiTile`, `QuizOption` (Default, Selected, Correct, Wrong), `PlaceRow`, `ItineraryStop`, `StepItem` (Todo, Current, Done), `IngredientRow` |
| Projects | `ProjectCard` (Default, Hover), `ProjectRailRow`, `SessionListRow` (Default, Hover), `ContextFileRow` (Default, Hover, Selected) |
| Settings and customize | `ToolPermissionRow` (Allow, Ask, Block), `ConnectorRow` (Default, Hover), `DirectoryCard` |
| Scheduled | `ScheduledTaskCard` (Active, Paused, Failed) |

## Carried over from version 0.1

These sit at the top of the Components 0.2 page, outside any section. Only the "Start a Basic Chat 0.2" page instantiates them; every other 0.2 page uses the sections above. See `screens/basic-chat-page.md`.

| Old component | Variants | Replaced in the rest of 0.2 by |
| --- | --- | --- |
| `ChatSidebar` | one (272 wide, with a 40 px rail) | `AppSidebar` (288), `AppSidebarRail` (56) |
| `ContextSidebar` | one (320 wide) | no always-open panel; side panels open per task |
| `ChatHeader` | state: Untitled, Titled (848 x 54) | `SessionHeader` (52 high) |
| `PromptComposer` | state: Empty, Filled, Streaming (800 x 144) | `Composer` (720 x 96) and `ComposerFooter` |
| `ChatMessage` | role x state | `UserMessage` and unboxed reply text |
| `MessageActions` | role: Assistant, User | `ReplyActions`, hover actions on `UserMessage` |
| `ThinkingIndicator` | one | `ThinkingRow`, `ThinkingState` |
| `ThinkingOrb`, `AgentOrb` | several | not used on any 0.2 screen outside this page |
| `ChatGreeting` | one (340 x 36) | `HomeGreeting` (326 x 42) |
| `SuggestionChips` | one (505 x 34) | suggestion cards on the start page; none on the plain home |
| `IconButton` | state: Default, Hover | icon buttons inside each component |
