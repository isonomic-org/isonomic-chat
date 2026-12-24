# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-24 · On the newest SDK, with the person's token on every answer

- **Pins:** `SDK_REF` to `743bdb1`, and one harness, `beefcda`, where Chat built two. `UI_REF` is unchanged.
- **Tokens:** the engine now takes an answer, a skip, an ask card's values and a component action only with a token the window gives while the person clicks or presses a key. The cards report an answer through an event, which comes after the window's gate has shut, so the view asks as the input reaches the card and keeps the token until that input is over (`conversation-ui/src/view/input.rs`, `ConversationHost::hold_action`). Asked for outside their input, nothing is sent, the card comes back, Chat says to try again, and a message meant to follow goes back to the composer.
- **An engine that stops in order** now ends its streams with a reason. A chat that was deleted or that Chat may no longer read closes; any other follows again once the engine is back (`next.rs`, `view/follow.rs`).
- **Skills:** the manifest asks for none, so nothing changes there yet.
- **On a real engine that asks for the tokens:** decisions, answers, skips, ask cards, presets, and Chat's window across a stop and a kill. One scenario did not finish (`turns::a_message_sent_while_a_turn_runs…`): the small model asked a question back, which its script does not answer.
- **Tests:** `chat/tests/answers.rs` (real clicks and keys, against a gate that shuts as the window's does), `refusals.rs`, `confirm.rs`, `conversation-sdk/tests/mint`, `components.rs`, and the suites that answer.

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
- **Not yet:** renaming or deleting one, a list of them, full screen, and reaching those of other chats in the same project.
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

## 2026-12-23 · Hosted models beside local ones

- **What:** Chat's manifest asks for hosted models too (`ModelAccess::remote`). A provider the person connects in the window lists its models in home's picker, noted Hosted with the provider's id, and in General › Default model. New chats stay on a local model until a hosted one is picked; with none installed, a connected provider is enough to start. A hosted model never stands in for a local one that crashed or could not be read (`ModelCatalog::choose`).
- **Current without a restart:** home and the settings ask for the list again when they are drawn and it is over five seconds old, since the SDK has no models watch. The list on screen stays if that fails.
- **The next chat's model** is the one home shows (`ChatShell::model_for_new_chat`): a pick whose provider was removed no longer reaches the engine and fails.
- **Long lists:** the picker has a search field past 10 models; its menu does not scroll yet (`docs/requests.md` O35). `SdkHost` does not ask for each hosted model's state: a listed one is ready.
- **Tests:** `chat/tests/hosted.rs` and the `providers` scenario, which also runs on a real engine. 575 pass, 14 ignored.

## 2026-12-23 · Chats back after a restart

- **The fault:** Chat read its chats, pins, settings and models once when it opened. The engine takes calls before its database is up, so right after a restart the pins and settings could fail to load, and stayed unpinned and at their defaults until the next start; with the engine itself still away, the chats stayed missing until Try again.
- **The fix:** a read the engine could not answer yet (`disconnected`, `timed_out`, `internal`) is made again, after a quarter second, then longer, at most every eight seconds (`shell/reads.rs`). The chats never wait for the pins, the words and Try again stay meanwhile, any other refusal is final, and a model picked before the settings arrive stays picked. Chat's store now keeps the engine's error code.
- **Tests:** `chat/tests/restart.rs`: Chat closed and opened again before the engine and before its database, with the chat, its history, its pin, the settings and the models back. The chats on disk across a restart of a real engine are `recovery::after_the_engine_restarts…`, not run here.

## 2026-12-23 · Every component's stories, played on each pull request

- **The stories:** 1,350, for all 32 catalog entries and the rules across them, in `conversation-ui/tests/stories`; how they are told and played, and the 18 known gaps, in `docs/component-stories.md`. They run in the workspace tests, so in the required check, in about 20 seconds and with no model.
- **Bugs they found, fixed:** input still arriving stopped reading at the first decimal number, showed a number cut short as if whole, and lost a string at an escape cut short; `ask_user` with no answer in time read as withdrawn, not expired; a settled ask could be settled again by a later event; a call that took too long did not say so.
- **Names:** a note under a reply, content this version cannot show, the divider and "Accepted" now have a role and a name for a screen reader (`spoken.rs`).

## 2026-12-23 · The components reach the model in the real app

- **Pin:** `SDK_REF` to `7615cf3` (`components` on `sessions.create`), not the SDK's main: a later change there needs a token on `questions.answer` that an app cannot mint yet (`docs/requests.md` O33).
- **The catalog:** `SdkHost` takes the components text, so a new session's model is told which shows and asks it can call. A host says how the model reaches each one (`ConversationHost::offer`: always, found on request, never), and the text leaves out what it cannot call: over the SDK, the widget tier (no `find_widget` yet) and `ask_amount` (not in the chat preset), O30.
- **Actions:** `SdkHost` sends a component action as the person's message, without a token until the SDK carries one (O33); an engine that needs one refuses it and the component can be used again.
- **The pointer:** when the card that holds the run is drawn in the turn, the status bar has Show, which scrolls to the first waiting card and puts the keyboard on it. It decides nothing, so it stays in read-only.
- **The plain card:** `ask_review` with no binding shows its draft with Approve and Reject; the person's own words send the draft back rejected with what they said, and with no draft there is no Approve. Whatever the plain card sends is checked against the ask's answer schema first.
- **Tests:** `conversation-sdk/tests/components.rs` (the text and an action through the SDK's test engine), `conversation-ui/tests/pointer.rs`, and unit tests beside the text and the plain card. 542 pass, 14 ignored.

## 2026-12-14 · Typed and batch approvals, streamed calls, the widget tier and user-action tokens

- **Pins:** `UI_REF` to `7c2f54f` (Isonomic UI Kit main: frozen states for every ask and gate card, and streaming cards that keep their final size). The harness schema the kit folds moves to `beefcda` (typed confirmation and batch approvals, calls streamed as they are written, the widget tier, tokens on answers and actions). The SDK still pins the harness at `25a19d8`, and its test engine does not build against `beefcda`, so both revisions are built until it moves (`docs/requests.md` O33): `harness-core` and the fixtures at `beefcda` for the kit, `harness-host` and `harness-log` at `25a19d8` for the tests that drive the SDK's test engine. `conversation_sdk::cross` carries every value between the two by its wire form; every newer field is optional, so nothing is lost on the way in, and what the SDK cannot carry yet stays behind on the way out.
- **Typed confirm:** an approval the host asks to be typed (`confirm: typed`, a call that cannot be undone) is drawn with Isonomic UI Kit's typed confirm dialog: Allow stays off until the call's name is typed; Cancel or Escape denies. A way of confirming from a newer revision is taken as typed. An app's gate registry without a binding for it still gets the dialog, never a one-click card.
- **Batch:** one decision over several calls (`calls`) is one approval card, after the first call, with a line for each call; the others' rows say they wait. Allow or deny decides once for all of them.
- **Streamed calls:** `tool_input` deltas that name their call and tool are read as far as they go (`conversation_model::partial_input`: a string being written ends where the text does; a key, number or word cut short waits). `show_cards` and `show_recommendation` are drawn while written, at their final size, taking no input; the recorded call replaces them. A delta that names neither is passed over, as before.
- **The widget tier:** `show_cards` on the result carousel, `show_recommendation` on the recommendation card, `ask_review` (approve, edit, reject or skip a draft). A card the person picks, or a suggestion they accept, goes to the session as their message with the component action; the component takes one and is frozen from then on, the pick marked. Actions are offered only where the host can send them (`ConversationHost::takes_actions`) and a message could go now.
- **User-action tokens:** an ask's answer with values and a component action go with a token minted for their call, asked for at once, inside the person's input (`conversation_host::{UserActionToken, ActionTarget, UserActions}`); a skip needs none. A token never shows in `Debug` or a log record. `SdkHost` sends answers without one and offers no actions until the SDK carries the tokens (O33). The scripted host mints, checks and records them as the engine does.
- **Logs:** structured records (`log` with key-values) for an action sent or refused (`conversation_ui::actions`), a typed gate opened and answered (`conversation_ui::gates`), a call's input reading further (`conversation_model::writing`), an answer sent without a token and a value that could not cross revisions (`conversation_sdk::*`). None holds a token or the person's words.
- **Not yet:** the recommendation card has no read-only state, so wherever it cannot take an answer the suggestion is its text with an "Accepted" line once accepted (isonomic-ui-kit #599); `ask_review` is a plain placeholder until a review card for a draft that goes to no one exists (#600); the carousel has no description line or chosen mark, so the subtitle or description takes its quieter line and the pick its badge (#601). The starter shows and the ask cards are not drawn while written yet. Running output (`tool_output` deltas) is not shown. The components text on `sessions.create` waits on isonomic-sdk #162.
- **Tests:** `conversation-model/tests/agentic.rs` (typed and batch approvals, streamed input, actions), `conversation-host/tests/actions.rs` and `gates.rs` (tokens minted, checked and recorded; batches decided once), and the view tests `confirm.rs`, `batch.rs`, `components.rs` and `review.rs` in `conversation-ui` (each card and widget, a show drawn while written, actions and answers with their tokens). 526 pass, 14 ignored.

Older entries are in `status-history.md`.
