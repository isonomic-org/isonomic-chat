# Status history

Older entries of `status.md`, newest first. Earlier ones are in `status-archive-6.md`.

## 2026-12-13 · Registries and zones

- **Where a component goes:** each binding declares a `Placement` (a zone it goes in, the zones it takes instead, whether it holds the run); the app says which `Zones` its layout has; `conversation_model::resolve` picks the zone, in a fixed order: the panel becomes a sheet, then the turn; the shelf goes in the turn; the dock stays; nothing ever falls into a modal. Nothing the model writes names a zone.
- **Ask cards through a registry:** `AskRegistry` replaces the match in the view. Its five bindings are the form card, quick decisions, the time slot, the period and, new, `ask_amount` with Isonomic UI Kit's amount stepper, Skip and Send. A binding whose card would go where the view draws none, or that cannot read the input, leaves the ask to the question card, so an ask is never left undrawn. Chat offers the five; the engine keeps only the four its preset lists until it lists `ask_amount` (`docs/requests.md` O30).
- **Gate cards through a registry:** `GateRegistry` picks the permission prompt or the approval card by the gate's shape; a shape with no binding still gets the approval card, so an app cannot leave a gate undrawn. The status bar's "waiting for approval" is the gate's pointer in the dock.
- **Tool surfaces:** a tool binding may add live output, a result and a detail beside its row. `read_file` offers its text as a detail. With a panel or a sheet in the layout, the row shows Open, and only that click opens it; Chat's second pane is the panel while two panes fit, and Isonomic UI's drawer is the sheet when they do not. With neither, the detail shows in the turn.
- **Instance states:** every ask, show and gate has an `InstanceState` read from the log (pending, open, shown, answered, skipped, moved on, expired, withdrawn, fallback; writing waits for input fragments). Only an open one takes input; a settled ask's row says why it ended ("Skipped", "Not answered: you wrote instead", "No answer in time"). The card itself frozen waits on Isonomic UI Kit (O31).
- **What the model is told:** `conversation_model::components` builds the rules and one line per show and ask the view draws, at most 4,096 bytes; tool rows, events and approvals are left out. The full catalog, with `ask_amount`, no longer fits that limit, which is why. The view puts the text on a new session's `components` when its host takes it; the SDK's does not until `sessions.create` has the field (O30). The catalog's "use when" lines are countable now (3 or more items, 2 to 6 numbers).
- **Docs:** older entries of `promotions.md` and done requests O15 to O20 moved to their archives, to keep the files small.
- **Tests:** placement and its fallbacks (model), instance states over the recorded asks session (model), the amount card, a frozen ask, the components text and its host check, a gate with no bindings, a detail in the panel, the sheet and the turn (`conversation-ui/tests/placement.rs`, `chat/tests/zones.rs`).

Older entries are in `status-history.md`.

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

## 2026-12-10 · A turn with events passed over is marked incomplete

- **What:** when the host passes over an event it can never deliver (too large to send, or malformed), the kit now gets a gap update in its place instead of nothing. The thread marks the turn open at that point as incomplete, and the turn shows a note that part of the response couldn't be loaded. Following again starts after the gap. A lost `turn.end` is closed by the next turn's start, and a lost `turn.start` is made up for by the turn's own events, adopting a prompt that was waiting, so the composer is not left busy. Text that streamed for a reply whose `assistant` event was passed over stays on show. A tool card with no result once its turn has ended now says no result came back, and a question still open when its turn ended shows as not answered.
- **Lost starts:** a lost `turn.start` is taken as the start of a prompt waiting to be confirmed; else, when the last turn can be continued and the first event seen is not a prompt, as its continuation; else as a new turn with no prompt yet. A version read fails, as before, only when the events at and just after its fork point were never sent.
- **Breaking:** `Update` has a new kind, `Gap`, and is now open for later kinds: a `match` on it outside the kit needs a `_` arm.
- **Known limits:** a lost `turn.end` on the last turn, with no turn after it, still leaves that turn running: nothing in the log says the turn is over. A gap reported live only once the next event came may mark a prompt just sent as incomplete. A lost start of a woken or delegated turn while a prompt waits is taken as that prompt's turn.
- **Tests:** `crates/conversation-model/tests/gaps.rs` folds fixture logs with one event passed over (a reply, a tool result, a turn's start and end). `crates/conversation-ui/tests/gaps.rs` reopens conversations through the scripted host, which can now pass over events on a read, including a continued reply whose start was lost and version reads with a gap before or at their fork point. 411 pass, 14 ignored.

## 2026-12-09 · SDK and harness moved

- **What:** `SDK_REF` moved to `73d0aae` and the harness pins to `2a3109c`; the shared checks to `6fb5f4d`. `UI_REF` and the editor pin are unchanged.
- **Errors:** the SDK's error kinds are open to additions now. The new ones (a value the wire cannot carry, a request over the frame limit, no answer in time, an overflowed stream) each have their own code; a later kind shows its own text under `client`.
- **A stream that falls behind:** the SDK closes a session stream that holds as much as it keeps unread and says where it stopped. `SdkHost` opens it again from there at once, so the view misses no event and shows no reconnect. If that subscribe fails, the stream ends and the view follows again as after a dropped connection. `tests/behind.rs` covers it with 150 long turns on an unread stream.
- **Timeouts:** the SDK now gives up on a call that goes unanswered. A follow that times out is tried again, as after a dropped connection, rather than shown as a refusal.
- **Tests:** 393 pass, 14 ignored (the known stress breakages).

## 2026-12-09 · Isonomic UI renames

- **What:** `UI_REF` moved to `c10e09e`. The copy control is now `CopyButton` (was `Clipboard`); `turn.rs` uses it for the prompt and code-block copy actions. Chat links no key-hint or drawer component, so nothing else changed. `Cargo.lock` is unchanged (Isonomic UI is a path dependency) and holds one `isonomic-ui`; the editor patch still builds. No visual change.
