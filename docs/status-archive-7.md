# Status archive 7

Older entries of `status.md`, newest first. Earlier ones are in `status-history.md`.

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
