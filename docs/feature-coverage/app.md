# Feature coverage: models, settings and the app

Part of `docs/feature-coverage.md`, which says how to read the tables and sums them up.

## Models

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `models.chat-only` | Chat models only, the recommended one first | e2e | `models::the_catalog_offers_chat…` |
| `models.display-name` | Names without their file tags | view | model `models.rs` unit |
| `models.availability` | Each model says whether it can answer now | e2e | `models::each_model_says` |
| `models.unknown` | An unknown model is refused at create and in availability | e2e | `models::a_chat_on_a…`, `each_model_says…` |
| `models.every-catalogue` | Every chat model of the catalogue is installed and answers | e2e-real | `install::every_chat_model_of_the_catalogue…`; `models::every_chat_model_in…` with `ISONOMIC_FEATURE_MODELS=all` |
| `models.hosted` | A connected provider's models are listed beside the local ones, noted Hosted, and answer; new chats stay on a local model until one is picked | e2e | `providers::a_hosted_model_and_a_local_one…`; chat `hosted.rs` |
| `models.hosted-removed` | A removed provider's models leave, and a chat picked onto one starts on a listed model | e2e | `providers::a_hosted_model_and_a_local_one…`; chat `hosted.rs` |
| `models.unavailable-in-thread` | A thread whose model is unavailable asks the window to install it | none | — |
| `models.download` | A model picked before it is installed downloads with progress, then answers | e2e-real | `install::a_cancelled_download…` |
| `models.download-cancel` | A cancelled download leaves nothing half installed; the next one finishes | e2e-real | `install::a_cancelled_download…` |
| `models.install-refusals` | A model nobody has, or a removal with no file, is refused | e2e-real | `install::installing_a_model_nobody_has…` |

## Settings

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `settings.pages` | General, Inference and Chats, opened on the page asked for | view | chat `settings.rs`, `panes.rs` |
| `settings.default-model` | The default model, kept by the window in Chat's scope; one that is gone gives way to the recommended one | view | chat `settings.rs` |
| `settings.reasoning` | Reasoning collapsed, expanded or hidden, in every open chat at once | view | chat `settings.rs`; ui `thought.rs` |
| `settings.page` | Chat's page for the window's Settings, as data: it holds to the window's rules | view | chat `settings.rs` |
| `settings.moved` | What an earlier Chat kept in its schema moves to the window once, never over a newer choice | e2e | store `what_an_earlier_chat…`; chat `settings.rs`, `restart.rs` |
| `settings.delete-all` | The window's Delete all, also when it opens Chat only for that | view | chat `settings.rs` |
| `settings.instructions` | Instructions for every chat: kept when the box is left, in the system prompt of new chats, gone when cleared | e2e-mem | chat `instructions.rs` |
| `presets.versions` | A chat keeps the instructions it began with, also after a restart of an engine that stores presets (the pinned one does not) | e2e | `presets::a_session_keeps…`, `an_engine_that_forgot…` |
| `presets.refused` | A preset the engine refuses is offered once and stops no chat | e2e | `presets::a_preset_the_engine_refuses…` |
| `presets.windows` | Two windows starting together keep one version | e2e | `presets::two_windows…` |
| `presets.store-away` | With Chat's store out of reach, chats run the engine's own preset | e2e | `presets::a_store_out_of_reach…`, `presets_lost…` |
| `context.date-language` | The date and language go with every turn | e2e | `context::*` |
| `context.no-location` | No turn offers a location: the engine has no source for one | view | chat `settings.rs`; the kit's opt-in `context::*` |
| `settings.errors` | Settings that cannot be read keep the defaults; a change the window did not keep says so | view | chat `settings.rs` |
| `settings.inference` | Inference endpoints: add, test, save, remove | n/a | not offered on a backend yet; ui `inference.rs` on the example source |

## Projects

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `chat.links` | A link opens a chat, a project or an artifact, also one not listed yet, and says when it is gone | view | chat `links.rs`, `app.rs` |
| `chat.links-new` | A link fills the new chat's composer and never sends | view | chat `links.rs` |
| `chat.projects` | A project is made, a chat begins in it on its own preset, and both are there when Chat starts again | view | chat `projects.rs` |
| `chat.projects-instructions` | A project's instructions, written on its page | view | chat `projects.rs` |
| `chat.projects-list` | Search, sort, pin, archive and restore | view | chat `projects.rs` |
| `chat.projects-move` | A chat moved into a project and out of it, also before the host has named it | view | chat `projects.rs` |
| `chat.projects-delete` | Deleting one keeps its chats, or removes them when the person picks that | view | chat `projects.rs` |
| `chat.projects-artifacts` | Chats in one project read what the others made, while they are in it | view | chat `projects.rs` |
| `chat.artifacts-page` | All the artifacts by kind and title, each opened beside the list, from a link too, and back to its chat | view | chat `artifacts/page.rs` |
| `chat.artifacts-trash` | One renamed, copied, put in the trash, taken out, and deleted for good after a question | view | chat `artifacts/page.rs` |
| `chat.artifacts-refused` | A change the database refused does not stay on screen | view | chat `artifacts/page.rs` |
| `chat.artifacts-many` | Five hundred, drawn a part at a time | view | chat `artifacts/page.rs` |
| `chat.artifacts-elsewhere` | One trashed or deleted in another window: words being written stay in sight, a link says it is gone, nothing is written in the trash | view | chat `artifacts/elsewhere.rs` |
| `chat.artifacts-new` | New puts the start of a message in a new chat and sends nothing | view | chat `artifacts/elsewhere.rs` |
| `kept.all` | Listing, renaming, copying, the trash and deleting; no model reaches one in the trash | view | host `kept/` |
| `store.artifacts-list` | The same in the database, read from another window; 500 listed in under 300 ms | e2e-real | store `on_a_real_engine_pins_and_settings…` |
| `chat.projects-files` | Files kept on a project's page, carried by its new chats, read by the model, let go with it | view | chat `project_files.rs`; host `library` |
| `store.projects` | Projects and their chats in the database, read from another window | e2e-real | store `on_a_real_engine_pins_and_settings…` |
| `store.project-files` | A project's files and their texts in the database, read from another window | e2e-real | store `on_a_real_engine_pins_and_settings…` |
| `presets.asked-as` | Two presets that say opposite things: each session runs the one it asks for, and the usual one when that is refused | e2e | `presets::a_session_runs_the_preset_it_asks_for` |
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
| `chat.copy-markdown`, `chat.save-markdown` | A chat copied or saved as Markdown, open or not | view | chat `written.rs` |
| `home.first-run`, `home.hosted-note` | From no model to the first answer by keyboard; where a hosted model's messages go, on home and in a chat | view | chat `first_run.rs` |
| `thread.jump-to-latest` | Back to the end of a chat scrolled up | view | chat `first_run.rs` |
| `bar.sidebar-toggle` | Collapse and expand the sidebar | view | chat `frame.rs`, `shell.rs` |
| `pane.second` | A second pane beside the conversation | view | chat `panes.rs`, `frame.rs` |
| `layout.narrow` | The sidebar closes in a narrow window and comes back | view | chat `shell.rs`, `frame.rs` |
| `rail` | The rail: the window's header, app switcher and Settings | view | chat `rail.rs`, `frame.rs`, `app.rs` |
| `app.search` | The window's own search gets the chats whose titles have the words, with their links | view | chat `app.rs` |
| `keys` | New chat, sidebar, search, second pane, rename and dialog keys | view | chat `shell.rs`, `keys.rs`, `frame.rs`, `panes.rs`, `confirm.rs` |
| `keys.focus` | Every row and tool call can be reached by keyboard | view | ui `bindings.rs` |
| `app.manifest` | Chat asks for agents, local models and its own schema | view | chat `app.rs` |
| `assistant.panel` | The assistant panel hands client calls to an app's tools | view | ui `assistant.rs` (kit only, not mounted by Chat) |

## Persistence, connection loss and restarts

| Id | Feature | Status | Covered by |
| --- | --- | --- | --- |
| `persist.chats` | Chats, titles and history come back when the app starts again | e2e | `recovery::an_app_that_starts…` |
| `persist.pins-settings` | Pins and settings survive a new connection | e2e-real | store `on_a_real_engine_pins_and_settings…` |
| `persist.engine-late` | Chat opened before the engine is back shows chats, history, pins, settings and models once it is | view | chat `restart.rs` |
| `persist.engine-restart` | On a real engine: Chat opened while it restarts shows the chat, its history, its pin, the settings and the models once it is back | e2e-real | chat `restart_engine.rs` |
| `persist.database-late` | Pins and settings show once the engine's database is up; the chats do not wait | view | chat `restart.rs` |
| `flow.ask-stop-quit-find` | Ask, answer what is asked back, stop, quit, start, and find the chat again, using only what the window shows | view | chat `flow.rs` |
| `flow.quit-mid-reply` | A quit or a dropped connection mid-reply loses and repeats nothing once the reply ends | view | chat `flow.rs` (until then it reads from its middle, O39) |
| `facts.state` | Chat says to a UI test which chat is open, whether it is streaming, what it waits for, whether the engine is there and the model, and no words of the person's | view | chat `flow.rs` |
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
