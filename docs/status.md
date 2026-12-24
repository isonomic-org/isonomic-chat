# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-24 · Install a model, again after Not now

- **The fault:** the button on "Install a model to start" said Downloading and stood still for a minute after it was pressed, whether or not anything was downloading. Whoever chose Not now had to wait. A story in the window's own suite found it.
- **Now:** it says Downloading only while the model is, and can be pressed again at once otherwise.
- **Tests:** `chat/tests/shell.rs`.

## 2026-12-24 · Files in a message

- **What:** files picked with the plus, dropped or pasted go with a message, from home, a project's page or a chat, with words or alone. Text, Markdown, code, CSV, JSON, HTML and `.docx` files are read; a PDF, a picture, a folder or an empty file says why it can't go.
- **How:** read off the main thread, three at a time, then kept in Chat's own blobs (the manifest now asks for `blobs`, up to 32 MB each: Desktop shows this when it pins). One still being read after a minute fails, with those behind it, and can be tried again, so Send is never stuck. One taken off, or never sent when the chat's view goes, is let go; one on a draft when Chat quits is not. 50 files a message.
- **Room:** the files of a message share 6,000 characters on a local model and 240,000 on a hosted one. A longer one is cut at the end of a line, or inside a first line longer than its room, and both the chip and the text the model reads say so.
- **In the chat:** chips over the message; one opens the text beside it (200 lines, then the rest when asked), from the session's log, so also after a restart. Editing or trying again keeps them.
- **Not yet:** files of a project; PDFs and pictures (the engine). Files on a draft are not kept when Chat closes.
- **On a real engine:** both the pinned one and its newer `main` take the files; a 2B local model finds one row of a 200-line table on each, and the file reads back from the log.
- **Tests:** `conversation-ui/tests/files.rs`, `chat/tests/files.rs`, `features/files.rs`, host `files`, and three new screens.

## 2026-12-24 · Time on the app's clock

- **What:** every time Chat shows (the greeting, how long ago a chat was active, a project's days, a worker's last report) is read from Isonomic UI's clock, which a UI test of the running app can stop and move. What is kept is still stamped with the computer's own.
- **Fixed on the way:** the greeting was chosen once, when Chat opened, so a window left open overnight still said good evening in the morning. It follows the day now, and a screen reader hears it as a heading.
- **Left to the window:** its test port answers with `ChatShell::facts` once Desktop is on this version of Chat.
- **Tests:** `chat/tests/clock.rs`.

## 2026-12-24 · Links open chats

- **What:** `isonomic://chat/s/<session>` opens that chat, `/p/<project>` a project's page, and `/new?text=` goes home with the text in the composer. A link never sends, and text typed there already stays above the link's.
- **Where:** `ChatShell::open_place` opens one, with a window and a context (`shell/links.rs`). `App::open_link` has neither, so it keeps the link until Chat is next drawn: the window should ask for a redraw after it. It now answers `false` to a link that names no place Chat has.
- **Not known yet:** a chat or a project made elsewhere, or a link that comes before the first list, waits for an answer asked for after the link was opened. One that is gone says "This chat isn't here any more." A person who went somewhere else or typed meanwhile is left there, and a list refused for good ends the wait.
- **Over the screen:** a link closes an open dialog (which answers it with no) and the search first, and gives the keyboard to no field when the person was in the middle of something, so an Enter on its way never sends the link's words. A late answer leaves alone whoever opened one since.
- **Not yet:** the caret starts before the link's words, since the kit's composer has no way to put it after them. `/a/<artifact>`: nothing makes such a link until there is a list of artifacts. A link to an earlier version of a chat finds no chat.
- **Tests:** chat `links.rs`, and `app.rs` through the window's own call.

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

## 2026-12-23 · One tool desk for an app's sessions

- **What:** `SessionTools` (`conversation-host/src/tools.rs`) offers an app's ask tools and the tools it runs itself together, since the engine keeps one set a session, and answers the calls of every session it was given, shown or not. Views only add to it. `AssistantPanel` runs on it. `SdkChannel` carries it over the SDK.
- **When it offers:** when the set changes, when a session opens (also while an earlier try waits) and after each reconnect. One registration at a time a session, so the last set stays.
- **Before a turn goes on:** every request a view sends (message, continue, action, decision, answer) goes through `SessionTools::first`, which offers the tools and waits for the engine to have them: an engine just back has none.
- **What it runs:** only calls still open once the whole log is read (`ConversationHost::head`): an old call looks open until its result is folded in, and its approval is in the log too.
- **Stops and restarts:** a call left open when the app stopped runs at the next start (`catch_up`, only in sessions with an open turn), so a tool that writes keys its row on the call's id.
- **Fixed on the way:** the ask tools could reach the engine after a new chat's first message.
- **Cost:** a session the desk follows is folded a second time beside its view. It follows only when the app runs tools of its own, and until the session is gone: an app that opens very many keeps them all.
- **Not yet:** Chat has no tool of its own, so its views still use a desk each; the shell keeps one for all with the first.
- **Tests:** the `session_tools` scenarios, `conversation-ui/tests/client_tools.rs`, and the panel's own, unchanged.

## 2026-12-23 · Every screen at every size

- **What:** `chat/tests/screen_stories.rs` opens each of Chat's screens and states at seven window sizes and checks names, cut text, contrast, the window's sides and the keyboard. `qa/inventory/chat.yaml` lists them, and a screen without a story fails. `docs/screen-stories.md` says what it can and cannot see.
- **Fixed:** the fields of the inference form had no names for a screen reader, and its buttons ran past the side of a narrow window with large text. A question taller than the window pushed the composer over the line under it; it now scrolls.
- **The artifact panel:** where the window has no room for it beside the chat it is a sheet, now 640 wide and not 350, which cut a table's titles and ran its pager past the side; a table of one page has no pager. Code and pages in it are not played yet: the kit's line numbers are too pale, and that is not on file.
- **Filed:** isonomic-ui-kit #616 to #623; the known gaps of the component stories have issues too (#624 to #628 there, #131 to #133 here, isonomic-harness #172), and a gap without one fails the run.
- **Schedules:** `nightly.yml` (a small window, the stress suite, Windows) and `weekly.yml` (four more sizes, speed on macOS against the numbers kept in `qa/perf`).

## 2026-12-23 · Does the model pick the right component, asked every night

- **The eval:** `crates/selection-eval` puts 269 prompts through the engine's own loop, with the catalog text a session gets, and scores what the model called from the log. `docs/selection-eval.md` has the groups, the marks and what was decided in scoring.
- **Every night:** `.github/workflows/selection-eval.yml` plays them on free machines with the small model a new user is offered. No hosted model, no key, not a required check. The first scores come with its first run.

## 2026-12-23 · The delete dialogs say what a delete does

- **What:** the two delete dialogs and the Settings line said a chat is permanently deleted. Chat archives it: it leaves Chat and cannot be brought back there, but its messages stay stored on the computer. The words now say so. How a delete works is unchanged; a real one needs a call an app may make (`docs/requests.md` O36).

## 2026-12-23 · A small run on a real engine

- **Passed:** a local model and a stand-in hosted one both answered, and Chat's own window, opened while the engine was away, showed its chat, history, pin, settings and models once it was back (`chat/tests/restart_engine.rs`), after an orderly stop and after a kill. A real hosted provider has not been run. Detail in `docs/real-engine-run.md`.

Older entries are in `status-history.md`.
