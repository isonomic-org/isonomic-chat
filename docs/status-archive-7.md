# Status archive 7

Older entries of `status.md`, newest first. Earlier ones are in `status-history.md`.

## 2026-12-24 · On the newest SDK, with the person's token on every answer

- **Pins:** `SDK_REF` to `743bdb1`, and one harness, `beefcda`, where Chat built two. `UI_REF` is unchanged.
- **Tokens:** the engine now takes an answer, a skip, an ask card's values and a component action only with a token the window gives while the person clicks or presses a key. The cards report an answer through an event, which comes after the window's gate has shut, so the view asks as the input reaches the card and keeps the token until that input is over (`conversation-ui/src/view/input.rs`, `ConversationHost::hold_action`). Asked for outside their input, nothing is sent, the card comes back, Chat says to try again, and a message meant to follow goes back to the composer.
- **An engine that stops in order** now ends its streams with a reason. A chat that was deleted or that Chat may no longer read closes; any other follows again once the engine is back (`next.rs`, `view/follow.rs`).
- **Skills:** the manifest asks for none, so nothing changes there yet.
- **On a real engine that asks for the tokens:** decisions, answers, skips, ask cards, presets, and Chat's window across a stop and a kill. One scenario did not finish (`turns::a_message_sent_while_a_turn_runs…`): the small model asked a question back, which its script does not answer.
- **Tests:** `chat/tests/answers.rs` (real clicks and keys, against a gate that shuts as the window's does), `refusals.rs`, `confirm.rs`, `conversation-sdk/tests/mint`, `components.rs`, and the suites that answer.

## 2026-12-24 · Projects: chats kept together, with instructions of their own

- **What:** the Projects page lists the person's projects: New project, search, sort, pin, archive, rename and delete. A project's page has a composer that starts a chat in it, its chats, and its instructions. A chat moves in or out from its row's menu and its title's.
- **Its own instructions:** each project not put away has presets of its own (`isonomic-chat-p-…`), Chat's usual ones with its name, line and instructions after the person's. A chat runs the instructions it began with: moving one says that only new chats get the new project's.
- **Asked by name:** `PresetDraft::asked_as` is new, so an app can keep several presets beside its usual one. A preset the engine refuses, or one just deleted, falls back to the usual one. The projects are read again before a chat begins in one, since another window may have changed them.
- **Kept by the app:** in Chat's schema (migration 3): the projects, and which chat is in which. No id of the person's account or computer is in them.
- **Artifacts:** a chat now reaches what the other chats in its project made, looked up at each call, so not after either is moved out.
- **Deleting one** keeps its chats, unless the person picks to remove them too; then the chats are put away first, and the project stays if that fails.
- **Limits:** a name of 80 characters, a line of 220, instructions of 1,300. A local model reads the first 400 tokens of them, and the page says so when there are more. Every version of a preset is kept and none is taken away; they are read a page at a time. The projects are read in one answer of at most 1 MiB: several hundred with full instructions.
- **The workers' dashboard** shows only when an app gives Chat a worker source; until now the Projects entry said projects were not offered.
- **Not yet:** files of a project's own (they come with files in a message), and a folder linked to one (`docs/requests.md` O40).
- **Fixed on the way:** leaving a screen whose field had the keyboard, or deleting a chat from its menu with the keys, left Tab reaching nothing; the keyboard goes back to Chat (`chat/tests/focus.rs`).
- **Tests:** chat `projects.rs`, `store_engine.rs`; the `presets` scenarios, with two presets that tell the model different things. On two real engines each session answered from its own, a new one also after a restart, and both databases pass the same steps. 673 pass, 14 ignored. Its screens hold at the seven sizes of `docs/screen-stories.md`. Not compared with a design yet.

Older entries are in `status-archive-7.md`, then `status-history.md`.

## 2026-12-24 · Hebrew and Arabic wrap in reading order

- **What:** `UI_REF` to `f086d9a` (Isonomic UI Kit). A second patch, `gpui-pre`, takes the kit's copy of the framework, which wraps right-to-left paragraphs in reading order, and `bidi-direction` is on. The kit also places carets and clicks by where each character is drawn.
- **For an app that builds Chat:** its own `Cargo.toml` needs `gpui-pre = { path = "../isonomic-ui/vendor/gpui-pre" }` under `[patch.crates-io]`, at the same kit commit. Without it the build fails.
- **Looks that changed with the kit:** tool rows are white cards with a hairline and a plain state glyph; the composer has rounder corners, a paler hint and no grey disc behind an idle Send; the frame around stat cards is thinner.
- **Faults:** two more colour pairs under isonomic-ui-kit 620 and 621, both the kit's colours on its new surfaces.
- **Checked:** long Hebrew and Arabic drawn on Linux at two widths.
- **Not yet:** right-to-left paragraphs stay aligned to the left, with list markers and quote bars on the left. The kit's `gpui-fast` backend and paragraphs holding inline images are not covered. Views and the editor still name older kit commits; both build against `f086d9a` here.

## 2026-12-24 · Breaking Chat on purpose

- **What:** `qa/break-it.yaml` lists 24 ways to break Chat, each with a verdict and the tests that say so; `cargo xtask check` fails on a row without one and on a test that is not there. New stories: `chat/tests/break_it.rs`, `hostile.rs` and `keyboard.rs`. `qa/charters/` has six charters for sessions of looking for more.
- **Fixed, reaching outside:** drawing a reply loaded every image in it, so the address, with whatever the model wrote there, went to someone else. A link of any kind opened on a click, a file or another app's too. Everything the model writes is now drawn `contained` (`conversation-ui`): no image is loaded, and only web and mail links are links.
- **Fixed, lost words:** a window made narrower or wider threw away a half-written answer to an ask. The card now stays.
- **Fixed, a dead keyboard:** after Stop, an answer or a decision, and after Alt-Up or Alt-Down to another chat, nothing had the keyboard, so neither Tab nor Chat's own keys did anything until a click. What is on screen takes it back.
- **Gap:** no test can compose text in the composer as an input method does (B05).
- **Not yet:** what needs a real engine, disk, sleep or eight hours is for the desktop app.

## 2026-12-24 · Ready to be tested inside the real app

- **What:** `ChatShell::facts` says which chat is open, whether it is streaming, what it waits for, whether the engine is there and the model, and nothing a person wrote. `chat/tests/flow.rs` goes the whole way with ids and keys only: ask, answer, deny, stop, quit, start, find the chat; quit mid-reply; a connection dropped mid-reply. The screen stories now ask an id of every control and a role of what can be clicked.
- **Kept now:** a chat in the sidebar knows the model it was started on (`SessionSummary::model`).
- **Found:** a chat opened while its reply is being written shows it from its middle until it ends (O39).
- **Not yet:** the window's port to these facts, then the same steps in Desktop.

## 2026-12-24 · Artifacts: documents, code, tables and pages kept beside a chat

- **What:** the model puts a long document, code, a table or a page in an artifact with three tools of Chat's own: `make_artifact`, `change_artifact` and `read_artifact`. A card in the turn opens it in the second pane, with every version, Copy, Save as a file and Restore. A page is shown as its source, and a document's images are not loaded: nothing the model writes is run or fetched here. Images in a reply still go to the window's loader, as before.
- **Kept by the app:** in Chat's schema (migration 2). The rules are in `conversation-host` (`kept`), the SQL in `conversation-sdk` (`artifacts`), the card and the panel in `conversation-ui` (`shelf`).
- **One version a turn:** what the model changes twice in one turn is one version. The person's Restore is a new version, and nothing is ever taken away.
- **Nothing twice:** each write has a number and the id of the call it answers, both unique in the database. A call that runs again after a restart is answered with what it wrote, and a write made from an older reading is made again from the newer one. When the connection drops before the answer, the desk runs the call again (`AppTool::runs_again`) rather than telling the model it failed. The calls of one step write one after another.
- **Who may reach one:** the chat it was made in and the chats forked from it, since an edited message goes on in a fork. Another chat is told it is not there.
- **One desk for all chats:** the shell keeps one `SessionTools`, so a chat off screen uses the tools too, and a call left open when Chat stopped is answered at the next start, from the shell's own first list.
- **Fixed on the way:** sorting a `show_table` column that mixes words and numbers could stop the app, since such cells have no one order; a text column now sorts as text (`one_order`).
- **Limits:** 200 KB a version; the model reads at most 8,000 bytes at a time and is told where to go on from. A table over 20,000 cells or 100 columns is shown as its text.
- **Cost:** the tools take about 280 more of a local model's 8,192 tokens, now 2,220 with the engine's own.
- **Not yet:** renaming or deleting one, a list of them, and full screen.
- **Tests:** `conversation-host/tests/kept`, the `artifacts` scenario, chat `artifacts.rs` and `store_engine.rs`. A small local model made one and changed it in its next turn on two real engines, and both databases pass the same steps. 644 pass, 14 ignored. The panel was not compared with a design or drawn to a picture yet.

## 2026-12-24 · Instructions for every chat, on Chat's own presets

- **What:** Settings › General has "Instructions for every chat". They reach new chats through two presets of Chat's own, one for models on this computer and one for hosted ones, made from the engine's `chat` with a longer reply and a day to answer an approval. A chat keeps the instructions it began with, also after the engine restarts if the engine stores presets.
- **Kept by the app:** `KeptPresets` (`conversation-sdk`) keeps every version in Chat's schema and gives the engine back what it lacks before any request about a session: at the pinned version an engine forgets an app's presets when it restarts. One window at a time does so.
- **A refused preset** is offered once and never again, since the engine keeps it as that preset's newest. New chats then run the engine's own, and General says so.
- **Not at the pinned engine:** it opens stored chats as it starts, before Chat can give their presets back, so after a restart an old chat goes on with the engine's own text and limits, and at its next message loses the instructions. The newer engine stores presets, and the same scenario passes there.
- **Settings in two windows:** a save writes only what changed in its window over what the store holds now, so one window no longer undoes the other.
- **Tables:** Chat's schema has numbered migrations now (`store/migrations.rs`), each made once and as a whole.
- **Also:** a stop goes out behind the message it stops; a message that waits for the tools is freed if the desk's work is dropped; a tool set the engine refuses for good is told once.
- **Found:** the tools the engine offers take 1,900 of a local model's 8,192 tokens, about twice their share.
- **Tests:** the `presets` scenarios, in memory and on two real engines across a restart; chat `instructions.rs`, `store_engine.rs`; `conversation-host/tests/tool_desk.rs`.
