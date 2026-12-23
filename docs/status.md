# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-23 · Does the model pick the right component, asked every night

- **The eval:** `crates/selection-eval` puts 269 prompts through the engine's own loop, with the catalog text a session gets, and scores what the model called from the log. `docs/selection-eval.md` has the groups, the marks and what was decided in scoring.
- **Every night:** `.github/workflows/selection-eval.yml` plays them on free machines with the small model a new user is offered. No hosted model, no key, not a required check. The first scores come with its first run.
- **A hosted model:** `selection-eval-hosted.yml` asks one the 79 sample prompts, by hand only and never past $2.50 (`budget.rs`). Not run yet.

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

## 2026-12-13 · Registries and zones

- **Where a component goes:** each binding declares a `Placement` (a zone it goes in, the zones it takes instead, whether it holds the run); the app says which `Zones` its layout has; `conversation_model::resolve` picks the zone, in a fixed order: the panel becomes a sheet, then the turn; the shelf goes in the turn; the dock stays; nothing ever falls into a modal. Nothing the model writes names a zone.
- **Ask cards through a registry:** `AskRegistry` replaces the match in the view. Its five bindings are the form card, quick decisions, the time slot, the period and, new, `ask_amount` with Isonomic UI Kit's amount stepper, Skip and Send. A binding whose card would go where the view draws none, or that cannot read the input, leaves the ask to the question card, so an ask is never left undrawn. Chat offers the five; the engine keeps only the four its preset lists until it lists `ask_amount` (`docs/requests.md` O30).
- **Gate cards through a registry:** `GateRegistry` picks the permission prompt or the approval card by the gate's shape; a shape with no binding still gets the approval card, so an app cannot leave a gate undrawn. The status bar's "waiting for approval" is the gate's pointer in the dock.
- **Tool surfaces:** a tool binding may add live output, a result and a detail beside its row. `read_file` offers its text as a detail. With a panel or a sheet in the layout, the row shows Open, and only that click opens it; Chat's second pane is the panel while two panes fit, and Isonomic UI's drawer is the sheet when they do not. With neither, the detail shows in the turn.
- **Instance states:** every ask, show and gate has an `InstanceState` read from the log (pending, open, shown, answered, skipped, moved on, expired, withdrawn, fallback; writing waits for input fragments). Only an open one takes input; a settled ask's row says why it ended ("Skipped", "Not answered: you wrote instead", "No answer in time"). The card itself frozen waits on Isonomic UI Kit (O31).
- **What the model is told:** `conversation_model::components` builds the rules and one line per show and ask the view draws, at most 4,096 bytes; tool rows, events and approvals are left out. The full catalog, with `ask_amount`, no longer fits that limit, which is why. The view puts the text on a new session's `components` when its host takes it; the SDK's does not until `sessions.create` has the field (O30). The catalog's "use when" lines are countable now (3 or more items, 2 to 6 numbers).
- **Docs:** older entries of `promotions.md` and done requests O15 to O20 moved to their archives, to keep the files small.
- **Tests:** placement and its fallbacks (model), instance states over the recorded asks session (model), the amount card, a frozen ask, the components text and its host check, a gate with no bindings, a detail in the panel, the sheet and the turn (`conversation-ui/tests/placement.rs`, `chat/tests/zones.rs`).

## 2026-12-13 · Platform at its latest; ask tools and skill rows

- **Pins:** `SDK_REF` to `66c95cf` (SDK main; only its shared checks changed, which now take a time limit, left at 45 minutes), `UI_REF` to `5fabddf` (Isonomic UI Kit main), the editor to its 1.0.0 release commit (`df84658`: rc.10's code, not yet tagged), and the shared checks to the SDK's newest workflow. The harness stays at `25a19d8`, the SDK's pin: Chat must spell it as the SDK does, or two copies are built. Views stays at `v1.0.0-rc.6`, its newest release. `Cargo.lock` holds one `isonomic-ui`; only the editor's crates moved. Isonomic UI Kit's newer commits remove its former component names (`Kbd`, `Sheet`, `Clipboard`), which Chat never used, and add text roles, a call to action and the mark.
- **Real engine:** the five known-failure marks are removed: isonomic-capsule #117 and #118 are fixed on the engine's main. Not run on a real engine since (`docs/real-engine-run.md`).
- **The app's ask tools** (#71, finished here): a call to `ask_form`, `ask_decisions`, `ask_time_slot` or `ask_period` shows Isonomic UI Kit's form card, quick decision list, time slot picker or period picker above the composer; the person's answer goes back as the call's result in the envelope every ask answer shares. Each card offers Skip, sent as no answer; skipping one decision skips the list, since its answer is keyed by every decision. A new message moves on; an input the kit cannot read shows the plain question card. Chat offers the four tools (`conversation_ui::ask_tool_specs`, from the engine's own specs) to every chat it starts or opens; a host that does not take them leaves the model asking in words, and nothing is shown. The time slot's booked starts are read as the spec names them, `booked_minutes`.
- **Skill rows** (#70, finished here): `skill_view` names the skill and its root, `skill_search` its query, `skill_save` the skill's name; a refused save opens with its reason. The harness's skills tools and its recorded `skills-basic` session are at the pinned harness, though harness #51 is still open.
- **Not yet:** a period's earliest and latest dates (the picker has no bounds); `ask_amount` (shown as the plain card, and not offered); the moved-on state on the cards themselves (the card goes once the ask is answered).
- **Tests:** the asks fixture folded through the model (`conversation-model/tests/asks.rs`); the view tests' inputs and answers checked against the engine's ask specs; the ask tools end to end through `SdkHost` (`features/ask_tools.rs`); every skill call of `skills-basic` gets its row; the catalog lists the new tools. 433 pass, 14 ignored.

## 2026-12-10 · Editor v1.0.0-rc.9

- **What:** the editor moved to `v1.0.0-rc.9`. It still needs Isonomic UI at `ef4cf32`, which `UI_REF` is, so that pin and both of the library's patches stay as they were; `Cargo.lock` holds one `isonomic-ui`, and only the editor's crates change version.
- **Breaking in the editor:** pipe tables in Markdown now load as tables; in an editor that submits on Enter, Enter in a table cell submits; `@` opens the mention menu at once, so `@` then Enter puts in a date; a command's edit that only moves the selection now applies, and running it returns false. Chat links the editor but draws neither its composer nor its replies with it: the composer is Isonomic UI's prompt composer, and replies are its Markdown text view. No command, mention or table of the editor's is used here, so nothing changed and no behaviour of Chat's moved.
- **Tests:** 418 pass, 14 ignored.

## 2026-12-10 · Views v1.0.0-rc.6

- **What:** Views moved to `v1.0.0-rc.6`. It still builds on Isonomic UI `8d32204`, which `UI_REF` (`ef4cf32`) contains, so that pin stays; `Cargo.lock` holds one `isonomic-ui`. The release makes its open types safe to grow: the one change here is that the preview's clock is made with `Time::new`. The preview matches no Views enum and builds no other of its types, so nothing else changed. Also new for previews: links in a view's text take the keyboard focus, capped containers scroll, and a streamed change costs only what it changed.
- **Tests:** 418 pass, 14 ignored.

## 2026-12-10 · A turn's prompt in its own module

- **What:** the prompt's bubble and its edit field moved from `conversation-ui/src/turn.rs` to `turn/prompt.rs`, unchanged, so the turn's file has room again (14.6 KB). Nothing visible changes.
- **Tests:** 418 pass, 14 ignored.

## 2026-12-10 · View documents drawn live in the thread

- **What:** a turn's `artifact` events are kept on the turn (`Turn::artifacts`, each at its latest version). A view document (`application/vnd.isonomic.view`) is drawn live under the reply of the turn that last wrote it, in a frame with the word Preview and its title. Its body is read from the host (`ConversationHost::artifact`, `artifacts.get` through the SDK). A new version replaces the source of the same pane, so the state of nodes still there is kept. The view's host refuses everything but the clock (data, queries, calls, links, images, slots, notices, questions, dialogs), and its popups stay inside the frame; the frame says what kind of request was refused (never the names the view wrote) and how many problems the document has. A read that fails says so, and Show preview tries it again. At most four previews draw live in a conversation; the older ones offer Show preview. Views is linked at `v1.0.0-rc.5` through `ui::views`; it needs nothing newer of Isonomic UI than `UI_REF`, and `Cargo.lock` holds one `isonomic-ui`.
- **Not yet:** no engine writes view documents yet, so this runs against the scripted host only. Choosing between variants of a view waits on an ask the engine does not offer yet. Views are drawn once their call ends, not while they are written. The clock is in UTC.
- **Tests:** `crates/conversation-ui/tests/previews.rs`: a view drawn in its frame, a new version keeping the view's state, nothing reached outside the frame (the view's own button is refused and nothing opens), a broken document's problems, the live cap and Show preview, and the conversation opened again reading only the newest version, a failed read tried again when asked. 418 pass, 14 ignored (with the gap tests above).

Older entries are in `status-history.md`.
