# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-24 · Tests on both kinds of Mac

- **What:** `mac.yml` runs every test on an Apple silicon and an Intel Mac after each merge, in place of the nightly tests on Windows. Until now none but the speed test ran on a Mac. `build.yml` also builds for Apple silicon.
- **Fixed on the way:** a stress test still waited for one question for each call. Since the SDK moved, the engine asks once for all calls of a step to one tool. No scheduled run has started yet, so nobody saw it fail.
- **Not covered:** the built app is not started here; the window's own runs do that. The performance targets still wait for the reference Mac.

## 2026-12-24 · Stop, right after a new chat's first message

- **The fault:** while the engine was still making the chat there was no session to stop, so the press was dropped and the reply was written to its end. The window's tests found it.
- **Now:** the press is kept, and the reply is stopped as soon as the engine has the message. The turn ends as stopped, like any other. The same holds while a first message waits for what it carries.
- **Tests:** `conversation-ui/tests/late/early_stop.rs`.

## 2026-12-24 · Install a model, again after Not now

- **The fault:** the button on "Install a model to start" said Downloading and stood still for a minute after it was pressed, whether or not anything was downloading. Whoever chose Not now had to wait. A story in the window's own suite found it.
- **Now:** it says Downloading only while the model is, and can be pressed again at once otherwise.
- **Tests:** `chat/tests/shell.rs`.

## 2026-12-24 · Files kept on a project

- **On its page:** files picked with Add or dropped there are read as a message's are, and kept with the project: up to 200, each under a name of its own, with a button that takes it out. One longer than 240,000 characters is kept up to there, and its row says so.
- **On a model on this computer** a new chat's first message carries their names and sizes, about 300 tokens at most. The model reads one with `read_project_file`, 8,000 bytes at a time, or lists them.
- **On a hosted model** it also carries the texts, in their order, each that still fits in 400,000 bytes (about 100,000 tokens). The page marks the others "Read when needed", and says that files are sent.
- **Never silent:** when the files can't be had, the message is not sent and says why; the next try carries them.
- **Kept by the app:** `project_files` (migration 5) and Chat's blobs. Taking a file out, or deleting the project, deletes the bytes; a chat that began with it keeps its own copy.
- **Not yet:** a chat moved into a project after it began is not told of its files, though its model can list them; nor is one whose first message was refused before Chat quit; no preview; PDFs and pictures can't be read; no search over many files.
- **Tests:** chat `project_files.rs`, `store_engine.rs` (passed on the pinned engine and on its newer `main`), host `library`, and one new screen at every size.

## 2026-12-24 · Archived chats, and what each chat waits for

- **Archive** is in a chat's menus, beside Delete: the chat leaves the sidebar with everything in it, and a notice offers Undo. "Archived" at the end of the sidebar opens the archived ones, each with Restore. What the chat was doing goes on.
- **Kept by the app:** which chats the person archived, in Chat's schema (migration 4). Delete archives in the engine too (`docs/requests.md` O36), so a deleted chat is told from an archived one there.
- **One mark a row:** a spinner while a reply is written, a dot while the chat waits for an answer or an approval, another for a reply not seen yet. The window's rail counts the chats that wait. At the start, the twenty newest chats are asked whether one was left waiting, and so is a chat that comes back.
- **Deleting** a chat takes its note off first, one chat after another, so a deleted chat is never listed there. "Delete all" and deleting a project with its chats leave the archived ones, and the first says so. A link to an archived chat opens the Archived screen.
- **Fifty rows** at a time, then Show more; the open chat is always among them.
- **Not yet:** an archived chat can't be read before it is restored; a new reply's dot is not kept over a restart; no Artifacts row, since there is no list of them yet.
- **Tests:** chat `archive.rs`, `store_engine.rs`, and four new screens at every size.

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
