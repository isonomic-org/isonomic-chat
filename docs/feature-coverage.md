# Feature coverage

Every Chat feature, down to the smallest, and what covers it. The list comes from the code (`crates/chat`, the kit crates), `docs/spec.md` and its stories. Each scenario names the ids it covers in its doc comment.

## How to read it

- **e2e**: a scenario drives it through the kit's host (`SdkHost`) and model (`Thread`), the SDK's client and protocol, to an engine's session host and models: in every workspace test run on the in-memory engine, and on a real engine when one is given.
- **e2e-mem**: the same, but its scenario needs what only the in-memory engine gives: a scripted model (a refusal, an output cut, reasoning), or a clock moved by hand. On a real engine it says it was skipped.
- **e2e-real**: written to run on a real engine only (its catalogue, its connections, its restart, its database); on the in-memory engine it says it was skipped.
- **view**: no engine call of its own, or one behind a source no backend offers yet; covered by the view and shell tests named.
- **none**: no test yet.
- **n/a**: not offered on a backend yet (no engine call carries it); tested on its example source only.

Places: a bare `module::scenario` is in `crates/conversation-sdk/tests/features`; `store` is `crates/chat/tests/store_engine.rs`, `stress` is `crates/conversation-sdk/tests/stress`, `sdk` is `crates/conversation-sdk/tests`, `chat` is `crates/chat/tests`, `ui` is `crates/conversation-ui/tests`, `model` is `crates/conversation-model` and `host` is `crates/conversation-host`.

## Summary

| | Features |
| --- | --- |
| Listed | 135 |
| End to end, run here on the in-memory engine (e2e, e2e-mem) | 64 |
| End to end, written for a real engine only (e2e-real) | 14 |
| View and shell tests only (view) | 37 |
| No test (none) | 10 |
| Not offered on a backend (n/a) | 10 |

End to end through the SDK: 78 of the 125 features offered on a backend have a scenario; 64 of them run in every workspace test run, on the in-memory engine. With the view tests, 115 of 135 features are covered by a test.

On a real engine (2026-12-07, `docs/real-engine-run.md`): the 66 e2e and e2e-real features ran, and **61 passed**. The 5 that failed are engine faults: `approvals.allow` (isonomic-capsule #117) and the four `asks.*` (isonomic-capsule #118), marked as known failures. The 12 e2e-mem features need a scripted model and ran in memory only.

## Sessions and the sidebar

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `sessions.create` | A new chat creates a session on Chat's preset | e2e | `turns::every_model_answers`, `sessions::*` |
| `sessions.list-order` | Chats listed newest activity first; a turn moves one up | e2e | `sessions::new_sessions_are_listed…` |
| `sessions.list-paging` | Every page of the list is read; a limit is honoured | e2e | `sessions::the_list_pages_through…` |
| `sessions.list-text` | The list's text filter finds a chat by title | e2e | `sessions::a_renamed_session_is…` (Chat filters locally today) |
| `sidebar.versions-one-row` | Versions of a chat are one row, as new as its newest version | view | chat `app.rs` `a_chat_is_listed_by_its_newest_version`; forks listed with their parent: versions rows |
| `sidebar.groups` | Pinned (oldest pin first) then Recents; empty groups hidden | view | chat `shell.rs` `pinning_moves_a_chat_to_pinned…` |
| `sidebar.untitled` | A chat with no title reads New chat | none | — |
| `sidebar.started-before-list` | A chat started before the list arrives stays on top | none | — |
| `sidebar.selected` | The open chat's row is highlighted | none | screenshots only |
| `sidebar.running-dot` | A dot, and words for screen readers, while a reply is written | none | — |
| `sidebar.row-menu` | Each row's menu: Open, Pin or Unpin, Rename, Delete | view | chat `ids.rs` |
| `sidebar.pin` | Pin and unpin, kept in Chat's schema | e2e | store `pins_are_written…`, `on_a_real_engine_pins…`; chat `app.rs` `pinning_writes_to_chats_schema` |
| `sidebar.pin-refused` | A refused pin is undone and says so | e2e | store `a_store_the_engine_refuses_says_why`; chat `reload.rs` |
| `sidebar.pins-unreadable` | An unreadable store keeps the pins shown | view | chat `reload.rs` |
| `sessions.rename` | Rename in the bar; Enter or leaving keeps a new non-empty title, Escape cancels | e2e | `sessions::a_renamed_session`; chat `shell.rs`, `panes.rs` |
| `sessions.rename-refused` | A refused rename shows the host's title again | e2e | `sessions::ids_that_do_not…`; chat `reload.rs` |
| `sessions.auto-title` | The host titles a chat after its first turn; a local title stands in until then | e2e | `sessions::the_first_turn_gives…`; chat `copy.rs` unit |
| `sessions.archive` | Delete asks first, then archives the chat and clears its pin | e2e | `sessions::an_archived_session_leaves…`; chat `confirm.rs`, `shell.rs` |
| `sessions.unarchive` | An archived chat can come back | e2e | `sessions::an_archived_session…can_come…` |
| `sidebar.delete-refused` | A refused delete brings the chat back | e2e | `sessions::ids_that_do_not…`; chat `reload.rs` |
| `sidebar.delete-stays-deleted` | A list answer after a delete never brings it back | view | chat `reload.rs` |
| `sidebar.delete-unnamed` | A chat deleted before the host named it is archived once named | view | chat `delete_all.rs` |
| `sidebar.local-id` | A new chat runs under a local id until the host's id arrives | e2e-mem | chat `app.rs` `a_chat_sent_from_home_runs_a_real_turn_and_takes_the_hosts_id` |
| `sidebar.empty` | With no chats the sidebar says where they will be | none | — |
| `sidebar.list-failed` | A list that failed says why and offers Try again | view | chat `reload.rs` |
| `sidebar.save-failed` | A change that could not be saved says so until one is | view | chat `reload.rs` |
| `search.palette` | Search chats by title, with ages; Enter opens, Escape closes | view | chat `shell.rs`, `panes.rs`, `frame.rs`, `ids.rs`; `copy.rs` unit |
| `sessions.delete-all` | Delete all chats archives each and clears every pin | e2e | `sessions::deleting_every_session`; store clear; chat `delete_all.rs` |
| `sessions.delete-all-partial` | Refused chats come back with their pins; the rest are gone | e2e | `sessions::deleting_every_session…names_what…`; chat `delete_all.rs` |
| `delete-all.disabled` | With no chats there is nothing to ask | view | chat `delete_all.rs` |
| `sidebar.step` | Alt-Up and Alt-Down open the chat above or below | view | chat `keys.rs` |
| `sessions.unknown-ids` | Calls on a chat that does not exist are refused with a code | e2e | `sessions::ids_that_do_not…` |

## Home and the composer

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `home.greeting` | A greeting by part of the day | view | chat `copy.rs` units, `shell.rs` |
| `home.composer` | The composer has focus on open and New chat; empty text never sends | view | chat `shell.rs` |
| `home.send` | Sending from home starts a titled chat and runs its turn | e2e | `turns::every_model_answers`; chat `shell.rs`, `app.rs` |
| `home.model-picker` | The picker lists chat models with a note each | e2e | `models::the_catalog_offers_chat…`; chat `ids.rs` |
| `home.model-pick` | A picked model runs the next chat and carries on | e2e | `models::a_chat_runs_on…`, `sessions::a_session_lists_the…`; chat `shell.rs` |
| `home.model-install` | Picking a model not installed asks the window to install it | view | chat `shell.rs`, `app.rs` (a window request, not an engine call) |
| `home.no-model` | With no model that can answer, home offers to install one | view | chat `shell.rs` |
| `models.watch` | Downloading clears the moment the model is ready | e2e-mem | chat `install.rs` |
| `home.models-failed` | Models that could not load say so, with Try again | none | — |
| `composer.thread` | Under a chat the composer reads Reply to…, with no model menu | none | — |
| `home.disclaimer` | The note under a chat that answers can be wrong | none | — |
| `composer.attachments` | Text attachments (story 5) | n/a | not in version 1: the attach button is hidden until Omar decides (feature-gaps 9) |

## The thread

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `thread.open-history` | A stored chat opens with its history, on the version last worked on | e2e | `recovery::an_app_that_starts…`; chat `shell.rs`; ui `versions.rs` |
| `thread.optimistic` | The prompt shows at once and is taken over by the host's turn | view | model `fixtures.rs` |
| `thread.stream` | The reply streams in; only the tail re-renders | e2e | `turns::a_reply_streams_before…`; ui `stream.rs`, `view.rs` |
| `thread.replay` | A reply reads the same live and replayed | e2e | `turns::every_model_answers…replayed`; stress `threads` |
| `thread.queue` | A message sent while a turn runs follows it in order | e2e | `turns::a_message_sent_while…` |
| `thread.stop` | Stop ends the turn and keeps what was written; safe to repeat or with nothing running | e2e | `turns::a_stop_ends_the…`; stress `stops` |
| `thread.continue` | A stopped reply continues in the same turn | e2e | `turns::a_stopped_reply_continues` |
| `thread.length-cut` | A reply cut at the output limit offers Continue | e2e-mem | `turns::a_stopped_reply_continues` (scripted); ui `view.rs` |
| `thread.continue-refused` | A finished reply cannot continue; the refusal shows on the turn | e2e-mem | `turns::a_stopped_reply_continues`; ui `view.rs` |
| `versions.regenerate` | Try again forks before the turn and sends the prompt again | e2e | `versions::trying_a_reply_again`; ui `versions.rs` |
| `versions.selected-path` | Only the selected version's path is sent to the model | e2e-mem | `versions::*` (reads the model's request) |
| `versions.edit` | Edit a prompt: a fork with reason edit runs the new words | e2e | `versions::an_edited_prompt`; ui `versions.rs` |
| `versions.branch` | A branch after a turn keeps it and goes its own way | e2e | `versions::a_branch_after_a…` |
| `versions.fork-refused` | A fork at a turn that does not exist is refused | e2e | `versions::a_fork_at_a…` |
| `versions.pager` | The 2/3 pager switches versions; later turns follow their version | view | ui `versions.rs`; model `versions.rs` units |
| `thread.copy` | Copy the reply, the prompt or a code block | none | — |
| `thread.reasoning` | Reasoning kept apart from the answer and timed | e2e-mem | `turns::reasoning_is_kept_apart`; ui `thought.rs` |
| `thread.tools` | A row per tool call with its result | e2e | `approvals::*`, `connectors::*`; ui `tools.rs`, `bindings.rs` |
| `thread.widgets` | Charts, metrics, steps and tables under the reply | view | ui `widgets.rs` |
| `approvals.allow` | An allowed call runs and the reply follows | e2e | `approvals::an_allowed_call_runs` |
| `approvals.deny` | A denied call is not run | e2e | `approvals::a_denied_call_is…` |
| `approvals.deny-safe` | Only a clear allow allows | e2e | `approvals::a_denied_call`; the decision type has only allow and deny |
| `approvals.remember` | An allow is remembered for the chat or always, as far as offered | e2e | `approvals::an_allow_for_the…`; ui `permissions.rs` |
| `approvals.token` | Without the window's token the answer is refused | e2e | `approvals::without_the_windows_token` |
| `approvals.stop-denies` | A stop while a call waits denies it | e2e | `approvals::a_stop_while_a…` |
| `approvals.timeout` | An approval nobody answers is denied when its time is up | e2e-mem | `approvals::an_approval_nobody_answers` |
| `asks.choice` | A question answered with a choice goes on with it | e2e | `asks::a_question_answered_with…`; ui `asks.rs` |
| `asks.skip` | A skipped question is sent as no answer | e2e | `asks::a_skipped_question` |
| `asks.moved-on` | A new message instead of an answer leaves it unanswered | e2e | `asks::a_new_message_instead` |
| `asks.answer-twice` | A second answer is refused | e2e | `asks::a_question_answered_twice` |
| `thread.refusal` | A refused reply ends the turn with the model's words | e2e-mem | `turns::refusals_and_model_errors`; ui `view.rs` |
| `thread.model-errors` | A model error fails the turn, a passing one is retried, what was written is kept | e2e-mem | `turns::refusals_and_model_errors`; stress `errors` |
| `thread.error-words` | Errors in plain words; Try again where it helps | view | ui `view.rs`, `failures.rs`; model `fixtures.rs` |
| `thread.status-bar` | Working, waiting for you, and each ending's action | view | ui `status.rs` |
| `thread.compaction` | A summary of older messages is a quiet divider | view | ui `view.rs`; stress `threads` (summaries on the way) |
| `thread.unknown` | Unknown events and blocks show as a generic block | view | model `fixtures.rs`; ui `bindings.rs` |
| `thread.send-returned` | A send overtaken by another load goes back to the composer | view | ui `late.rs` |
| `thread.late-answers` | Answers for an earlier load are not shown on a later one | view | ui `late.rs` |
| `thread.load-failed` | A chat that cannot load says so, with Reload | view | ui `status.rs` |
| `thread.long-message` | A long message arrives whole | e2e | `turns::a_long_message_arrives…`; stress `payloads` |
| `thread.many-at-once` | Several chats write at once, each its own reply; a stop ends only its own | e2e-real | `load::several_chats_asking_at_once…`; stress `sessions` |

## Models

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `models.chat-only` | Chat models only, the recommended one first | e2e | `models::the_catalog_offers_chat…` |
| `models.display-name` | Names without their file tags | view | model `models.rs` unit |
| `models.availability` | Each model says whether it can answer now | e2e | `models::each_model_says` |
| `models.unknown` | An unknown model is refused at create and in availability | e2e | `models::a_chat_on_a…`, `each_model_says…` |
| `models.every-catalogue` | Every chat model of the catalogue is installed and answers | e2e-real | `install::every_chat_model_of_the_catalogue…`; `models::every_chat_model_in…` with `ISONOMIC_FEATURE_MODELS=all` |
| `models.unavailable-in-thread` | A thread whose model is unavailable asks the window to install it | none | — |
| `models.download` | A model picked before it is installed downloads with progress, then answers | e2e-real | `install::a_cancelled_download…` |
| `models.download-cancel` | A cancelled download leaves nothing half installed; the next one finishes | e2e-real | `install::a_cancelled_download…` |
| `models.install-refusals` | A model nobody has, or a removal with no file, is refused | e2e-real | `install::installing_a_model_nobody_has…` |

## Settings

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `settings.pages` | General, Inference and Chats, opened on the page asked for | view | chat `settings.rs`, `panes.rs` |
| `settings.default-model` | The default model, kept in Chat's schema | e2e | store `settings_are_kept…`, `on_a_real_engine…`; chat `settings.rs` |
| `settings.reasoning` | Reasoning collapsed, expanded or hidden, in every open chat | e2e | store; chat `settings.rs`; ui `thought.rs` |
| `settings.location` | Share my location: off by default, sent when a chat is created | e2e | `context::the_location_goes_only…`; store |
| `context.date-language` | The date and language go with every turn | e2e | `context::*` |
| `context.location-kept` | A chat keeps the choice it started with | e2e | `context::*` |
| `settings.errors` | Unreadable settings keep the defaults; a refused write says so | e2e | store `a_store_the_engine_refuses…`; chat `settings.rs` |
| `settings.inference` | Inference endpoints: add, test, save, remove | n/a | not offered on a backend yet; ui `inference.rs` on the example source |

## Projects

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `projects.view` | Workspaces, repositories and workers with their state | n/a | chat `screens.rs`, `threads.rs`; ui `workers*` |
| `projects.controls` | Pause, Resume and Stop where they fit | n/a | as `projects.view` |
| `projects.new-worker` | The new worker form | n/a | as `projects.view` |
| `projects.live` | Workers change live | n/a | as `projects.view` |
| `projects.transcript` | A worker's transcript, read only | n/a | as `projects.view` |
| `projects.answer` | A worker's question answered from its transcript | n/a | as `projects.view` |
| `projects.thread` | The projects' own thread, written in | n/a | as `projects.view` |
| `projects.source-swap` | A new source closes the old one's views | n/a | as `projects.view` |

## Shell, keys and the app

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `bar.title-menu` | The bar shows the chat's title and its menu | view | chat `panes.rs` |
| `bar.sidebar-toggle` | Collapse and expand the sidebar | view | chat `frame.rs`, `shell.rs` |
| `pane.second` | A second pane beside the conversation | view | chat `panes.rs`, `frame.rs` |
| `layout.narrow` | The sidebar closes in a narrow window and comes back | view | chat `shell.rs`, `frame.rs` |
| `rail` | The rail: the window's header, app switcher and Settings | view | chat `rail.rs`, `frame.rs`, `app.rs` |
| `keys` | New chat, sidebar, search, second pane, rename and dialog keys | view | chat `shell.rs`, `keys.rs`, `frame.rs`, `panes.rs`, `confirm.rs` |
| `keys.focus` | Every row and tool call can be reached by keyboard | view | ui `bindings.rs` |
| `app.manifest` | Chat asks for agents, local models and its own schema | view | chat `app.rs` |
| `assistant.panel` | The assistant panel hands client calls to an app's tools | view | ui `assistant.rs` (kit only, not mounted by Chat) |

## Persistence, connection loss and restarts

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `persist.chats` | Chats, titles and history come back when the app starts again | e2e | `recovery::an_app_that_starts…` |
| `persist.pins-settings` | Pins and settings survive a new connection | e2e-real | store `on_a_real_engine_pins_and_settings…` |
| `recovery.follow-from-last` | A dropped stream is followed again from the last event: nothing missed or doubled | e2e | `recovery::following_again`; ui `view.rs`; stress `reconnects` |
| `recovery.offline` | Calls fail at once while the engine is away, and work after | e2e-mem | `recovery::calls_fail_at_once` |
| `recovery.gap` | A gap ends the stream so the view follows again | e2e-mem | sdk `turn.rs` `a_gap_ends_the_stream…` |
| `recovery.purge` | A purged chat ends its stream and cannot continue | e2e | `recovery::a_purged_session`; sdk `turn.rs` |
| `recovery.awaiting-client` | Waiting for an app the chat needs to come back | view | model `fixtures.rs` (the in-memory engine cannot reach it: stress S6) |
| `recovery.engine-restart` | After the engine restarts, chats are whole and go on; an open turn is ended | e2e-real | `recovery::after_the_engine_restarts`; stress `restarts` (the session host over its store) |
| `recovery.model-died` | A model server that dies mid-reply: the host tries again, the next turn answers | e2e-real | `recovery::a_model_server_that_dies…` |
| `recovery.engine-crash` | The same after the engine is killed outright | e2e-real | `recovery::after_the_engine_restarts` with a restart command that kills it |

## Tool server connections

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `connectors.row` | A call through a connection names it and its operation | e2e-mem | `connectors::a_call_through_a…` |
| `connectors.list-read` | Every ready connection is listed and read without asking | e2e-real | `connectors::every_ready_connection` |
| `connectors.act` | Acting through a connection asks first; a denial does nothing | e2e-real | `connectors::acting_through_a_connection` |
| `connectors.add` | A local tool server added comes ready and lists its tools | e2e-real | `servers::a_local_server_is_added…` |
| `connectors.failed` | A server that cannot start fails in plain words; it can be removed | e2e-real | `servers::a_server_that_cannot_start…` |
| `connectors.restart` | Connections come back, ready, after the engine restarts | e2e-real | `servers::connections_come_back…` |

## Running on a real engine

How to run the scenarios on a real engine, and what the last run found: `docs/real-engine-run.md`.

## Known breakages

Under load: `docs/stress-report.md`. On a real engine: `docs/real-engine-run.md`. Each has its issue.
