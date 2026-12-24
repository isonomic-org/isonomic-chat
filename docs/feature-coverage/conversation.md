# Feature coverage: the conversation

Part of `docs/feature-coverage.md`, which says how to read the tables and sums them up.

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
| `sidebar.running-dot` | A spinner, and words for screen readers, while a reply is written | view | chat `archive.rs` |
| `sidebar.needs-you` | A dot on a chat that waits for an answer or an approval, also one left waiting at the last start; the window is told how many | view | chat `archive.rs` |
| `sidebar.unread` | A dot on a chat whose reply came while another screen was open | view | chat `archive.rs` |
| `sidebar.fifty` | Fifty rows, and Show more | view | chat `archive.rs` |
| `sidebar.row-menu` | Each row's menu: Open, Pin or Unpin, Rename, Archive, Delete | view | chat `ids.rs` |
| `sidebar.pin` | Pin and unpin, kept in Chat's schema | e2e | store `pins_are_written…`, `on_a_real_engine_pins…`; chat `app.rs` `pinning_writes_to_chats_schema` |
| `sidebar.pin-refused` | A refused pin is undone and says so | e2e | store `a_store_the_engine_refuses_says_why`; chat `reload.rs` |
| `sidebar.pins-unreadable` | An unreadable store keeps the pins shown | view | chat `reload.rs` |
| `sessions.rename` | Rename in the bar; Enter or leaving keeps a new non-empty title, Escape cancels | e2e | `sessions::a_renamed_session`; chat `shell.rs`, `panes.rs` |
| `sessions.rename-refused` | A refused rename shows the host's title again | e2e | `sessions::ids_that_do_not…`; chat `reload.rs` |
| `sessions.auto-title` | The host titles a chat after its first turn; a local title stands in until then | e2e | `sessions::the_first_turn_gives…`; chat `copy.rs` unit |
| `sessions.archive` | Delete asks first, then archives the chat and clears its pin | e2e | `sessions::an_archived_session_leaves…`; chat `confirm.rs`, `shell.rs` |
| `sessions.unarchive` | An archived chat can come back: with Undo, or Restore on the Archived screen | e2e | `sessions::an_archived_session…can_come…`; chat `archive.rs`; store `on_a_real_engine…` |
| `sidebar.archive-refused` | A refused archive brings the chat back | view | chat `archive.rs` |
| `sidebar.delete-refused` | A refused delete brings the chat back | e2e | `sessions::ids_that_do_not…`; chat `reload.rs` |
| `sidebar.delete-stays-deleted` | A list answer after a delete never brings it back | view | chat `reload.rs` |
| `sidebar.delete-unnamed` | A chat deleted before the host named it is archived once named | view | chat `delete_all.rs` |
| `sidebar.local-id` | A new chat runs under a local id until the host's id arrives | e2e-mem | chat `app.rs` `a_chat_sent_from_home_runs_a_real_turn_and_takes_the_hosts_id` |
| `sidebar.empty` | With no chats the sidebar says where they will be | none | — |
| `sidebar.list-failed` | A list that failed says why and offers Try again | view | chat `reload.rs` |
| `sidebar.save-failed` | A change that could not be saved says so until one is | view | chat `reload.rs` |
| `search.palette` | Search chats by title, with ages; Enter opens, Escape closes | view | chat `shell.rs`, `panes.rs`, `frame.rs`, `ids.rs`; `copy.rs` unit |
| `search.words` | A chat is found by what was said in it, also archived or from before, and opens at the turn; a deleted one is not | e2e-real | store `on_a_real_engine…`; host `found/`; chat `search.rs` |
| `search.everything` | Projects and artifacts are found; the words can start a chat | view | chat `search.rs` |
| `find` | Words are found in the open chat, turn by turn, by key and button | view | ui `find.rs`; chat `search.rs` |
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
| `composer.draft` | What was written and not sent, with its files, is back after a restart: home, a project's page, a chat | view | chat `unsent/`; `store` `on_a_real_engine_pins_and_settings…` |
| `composer.attachments` | Files picked, dropped or pasted into both composers | view | ui `files.rs`; chat `files.rs` |

## The thread

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `thread.open-history` | A stored chat opens with its history, on the version last worked on | e2e | `recovery::an_app_that_starts…`; chat `shell.rs`; ui `versions.rs` |
| `thread.optimistic` | The prompt shows at once and is taken over by the host's turn | view | model `fixtures.rs` |
| `thread.stream` | The reply streams in; only the tail re-renders | e2e | `turns::a_reply_streams_before…`; ui `stream.rs`, `view.rs` |
| `thread.replay` | A reply reads the same live and replayed | e2e | `turns::every_model_answers…replayed`; stress `threads` |
| `thread.queue` | Messages sent while a turn runs wait on this computer and go in order; each can be sent now, edited or taken out; after a stop they wait for the person | e2e | `turns::a_message_sent_while…` (the engine's order); chat `unsent/` |
| `thread.queue-kept` | What waits outlives a restart, goes once from two windows, and is not sent by itself when it may have gone | view | chat `unsent/`; `store` `on_a_real_engine_pins_and_settings…` |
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
| `thread.skill-rows` | A skill loaded, searched for or proposed for saving names the skill and where it came from | view | ui `skills.rs` (with the recorded `skills-basic` session) |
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
| `asks.tool-given` | An ask tool (a form, decisions, a time slot, a period) answered goes on with the person's values | e2e | `ask_tools::an_ask_tool_answered…`; ui `ask_tools.rs`; model `asks.rs` |
| `asks.tool-skip` | An ask tool skipped, or left for a new message, is sent as no answer | e2e | `ask_tools::an_ask_tool_skipped…`; ui `ask_tools.rs` |
| `asks.tool-cards` | Each ask tool shows its own card; an input the kit cannot read asks in words | view | ui `ask_tools.rs` |
| `asks.amount` | `ask_amount` shows the amount stepper; Send returns the number shown, Skip sends no answer | view | ui `placement.rs` |
| `asks.frozen` | An answered, skipped, moved-on or expired ask is frozen with why; it is never answered twice | view | ui `placement.rs`; model `asks.rs` |
| `components.on-create` | A new session is told the shows and asks the view draws, only those its engine lets the model call | e2e-mem | sdk `components.rs`; ui `placement.rs`, `catalog.rs` |
| `components.stories` | Every catalog entry: valid, malformed, arriving, unknown, answered, denied, late, narrow, restarted | view | ui `stories.rs` (`docs/component-stories.md`) |
| `components.act` | What the person does on a component goes back as their message | e2e-mem | sdk `components.rs`; ui `components.rs` |
| `asks.plain-review` | A review no binding draws is approved or rejected on the plain card; no draft, no Approve | view | ui `pointer.rs`, `view/plain.rs` |
| `tools.desk-both` | An app's own tool and an ask in one turn both work | e2e-mem | `session_tools::an_app_tool_and_an_ask…` |
| `tools.desk-off-screen` | A session no view shows uses the app's tools | e2e-mem | `session_tools::a_session_no_view…` |
| `tools.desk-app-killed` | An app killed between a tool's work and its answer leaves one result | e2e-mem | `session_tools::an_app_killed…` |
| `tools.desk-engine-back` | The tools are offered again once the engine is back | e2e-mem | `session_tools::the_tools_are_offered…` |
| `tools.desk-deny-safe` | A tool that acts waits for the person; a denied one never runs | e2e-mem | `session_tools::a_tool_that_acts…` |
| `tools.desk-history` | A session opened again runs no call already answered, approved ones included | e2e-mem | `session_tools::a_session_opened_again…` |
| `tools.desk-after-outage` | A session opened after an outage has its tools before the next message | e2e-mem | `session_tools::a_session_opened_after…` |
| `tools.desk-first` | A message waits for the newest tools, also right after an outage | e2e-mem | `session_tools::a_message_waits…`, `restart::a_message_after…` |
| `tools.first-message` | A new chat offers its tools before its first message | e2e-mem | `restart::a_new_chat_offers…` |
| `tools.desk-refused` | A failed tool gives its reason, and a refused offer is told | e2e-mem | `session_tools::a_failed_tool…` |
| `gates.pointer` | Show in the status bar brings a waiting card into sight and focuses it, and decides nothing | view | ui `pointer.rs` |
| `gates.always-drawn` | A gate gets the approval card whatever gate bindings the app gives | view | ui `placement.rs` |
| `detail.panel` | A call's detail opens beside the conversation only when the person opens it; in a sheet when two panes do not fit; in the turn with no room | view | ui `placement.rs`; chat `zones.rs` |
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

## Files in a message

| Id | Feature | Kind | Covered by |
| --- | --- | --- | --- |
| `files.send` | A table of 200 lines is answered from, and is still there when the session is read back | e2e | `files::a_table_of_200…` |
| `files.let-go` | A file taken off a message is let go, also while it is being kept | e2e | `files::a_large_file…`; ui `files.rs` |
| `files.cut` | A long file is cut to what the model has room for, and says so | view | host `files`; ui `files.rs`; chat `files.rs` |
| `files.refused` | A PDF, a picture, a folder, an empty or a damaged file says why and holds nothing up | view | host `files`; ui `files.rs` |
| `files.again` | A file that failed, or took over a minute, can be tried again | view | ui `files.rs` |
| `files.versions` | A new version of a turn keeps its files | view | ui `files.rs` |
| `files.open` | A sent file opens its text beside the chat | view | ui `files.rs` |

## Artifacts

| Id | Feature | Kind | Covered by |
| --- | --- | --- | --- |
| `kept.model` | The model makes one and changes it in its next turn: one version a turn | e2e | `artifacts::the_model_makes…` |
| `kept.make` | Made with its kind, title and text | view | host `kept`; on a real database, `store` |
| `kept.change` | Changed by edits, more at its end, or a whole new text | view | host `kept`; on a real database, `store` |
| `kept.restore` | An older version brought back as the newest | view | host `kept`; on a real database, `store` |
| `kept.replay` | A call made again changes nothing and has the same answer | view | host `kept`; on a real database, `store` |
| `kept.edits` | An edit that does not fit exactly once changes nothing and says why | view | host `kept` |
| `kept.limits` | A text over 200 KB is refused | view | host `kept` |
| `kept.bad-input` | A call it cannot read is told what is wrong | view | host `kept` |
| `kept.read` | A long text is read a part at a time | view | host `kept` |
| `kept.two-windows` | A write made meanwhile is read before ours | view | host `kept` |
| `kept.reach` | A chat reaches its own and those of the chats it was forked from | view | host `kept` |
| `kept.lost-answer` | A write whose answer was lost is made once and told as made | view | host `kept/lost.rs` |
| `kept.one-step` | Many changes in one step are all made, in order | view | host `kept/lost.rs` |
| `kept.by-hand` | A change by hand is one version, outlives the model's next change, and is not written over unread | view | host `kept` |
| `kept.by-hand-lost` | One whose answer was lost is gone on from | view | host `kept/lost.rs` |
| `kept.by-hand-unread` | A whole new text needs all of the person's version read first | view | host `kept` |
| `chat.artifacts-by-hand-caret` | The text is not changed under the person's caret | view | chat `artifacts/edits.rs` |
| `chat.artifacts-by-hand-lost` | What was taken back is not kept after a late or lost answer | view | chat `artifacts/edits.rs` |
| `chat.artifacts-by-hand-text` | A document the block editor cannot hold is changed as text | view | chat `artifacts/edits.rs` |
| `chat.artifacts-by-hand` | Written in the panel and kept as it is written; Done | view | chat `artifacts/edits.rs` |
| `chat.artifacts-by-hand-both` | When both wrote, both are shown and the person chooses | view | chat `artifacts/edits.rs` |
| `chat.artifacts-by-hand-close` | Closing the panel keeps the rest; by keyboard | view | chat `artifacts/edits.rs` |
| `chat.artifacts-table` | A click on a column sorts the table | view | chat `artifacts/` |
| `chat.artifacts` | The card, the panel, its versions, Restore, and all of it after Chat starts again; a call left open is answered then | view | chat `artifacts/` |
