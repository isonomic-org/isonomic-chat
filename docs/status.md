# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-13 · Places drawn as a map in the thread

- **What:** a turn that returns places now shows them on a map under its reply, the way a view document shows. Places are an artifact of media type `application/geo+json` (`PLACES_MEDIA_TYPE`, `ArtifactRef::is_places`): a GeoJSON document whose points are drawn as dots with their `name` (else `title`), its lines and areas in the same colour. The map sits in the same frame as a view, with the word Map and the document's title, 320 tall at the column's width, with the map engine's zoom buttons. The camera shows every place once the map has its size (at most zoom 14, so one place keeps its surroundings). A new version moves the same map to the new places. A document that is not GeoJSON shows the frame with "These places couldn't be read." Maps share the four live previews with view documents: older ones show their title and Show preview, which also tries a failed read again. The colours are the theme's (muted ground, primary places, foreground names with a background halo) and follow light and dark. The map's view is named by the document's title for screen readers and takes the keyboard (arrows pan, `+` and `-` zoom).
- **Pins:** the map engine, isonomic-maps, at its main `5c72991` (0.10.0 and one fix; no 1.0 is tagged yet), linked through `ui::maps`. It takes Isonomic UI by git; the existing patch points that at the sibling checkout, so `Cargo.lock` still holds one `isonomic-ui` and the engine builds against `UI_REF`. `rustls` moved from 0.23.46 to 0.23.49, which the engine's web client needs. Every new crate's licence is on the shared allow-list. Its repository is private, so cargo fetches it over SSH (`ssh://git@github.com/isonomic-org/isonomic-maps.git`; locally that takes git access to it). The checks pass the read-only deploy key `MAPS_DEPLOY_KEY` in the shared workflow's one SSH key slot, the `harness` one, which is free because the harness is public and fetched over HTTPS; the release builds write the same key. Until that secret and its deploy key exist, the checks fail at the fetch.
- **Not yet:** no base map: Chat has no tile archive to read, so places are drawn on the theme's plain ground, without land, water or streets. No engine writes places yet, so this runs against the scripted host only. The wheel over a map zooms it rather than scrolling the thread. Clicking a place does nothing yet.
- **Tests:** `crates/conversation-ui/tests/maps.rs`: places a turn returned drawn as a map with every place in sight and named, a new version moving the same map, a document that is not GeoJSON, the shared live cap and Show preview, the conversation opened again reading only the newest version, a failed read tried again, and the map following light and dark. 440 pass, 14 ignored.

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

## 2026-12-10 · A turn with events passed over is marked incomplete

- **What:** when the host passes over an event it can never deliver (too large to send, or malformed), the kit now gets a gap update in its place instead of nothing. The thread marks the turn open at that point as incomplete, and the turn shows a note that part of the response couldn't be loaded. Following again starts after the gap. A lost `turn.end` is closed by the next turn's start, and a lost `turn.start` is made up for by the turn's own events, adopting a prompt that was waiting, so the composer is not left busy. Text that streamed for a reply whose `assistant` event was passed over stays on show. A tool card with no result once its turn has ended now says no result came back, and a question still open when its turn ended shows as not answered.
- **Lost starts:** a lost `turn.start` is taken as the start of a prompt waiting to be confirmed; else, when the last turn can be continued and the first event seen is not a prompt, as its continuation; else as a new turn with no prompt yet. A version read fails, as before, only when the events at and just after its fork point were never sent.
- **Breaking:** `Update` has a new kind, `Gap`, and is now open for later kinds: a `match` on it outside the kit needs a `_` arm.
- **Known limits:** a lost `turn.end` on the last turn, with no turn after it, still leaves that turn running: nothing in the log says the turn is over. A gap reported live only once the next event came may mark a prompt just sent as incomplete. A lost start of a woken or delegated turn while a prompt waits is taken as that prompt's turn.
- **Tests:** `crates/conversation-model/tests/gaps.rs` folds fixture logs with one event passed over (a reply, a tool result, a turn's start and end). `crates/conversation-ui/tests/gaps.rs` reopens conversations through the scripted host, which can now pass over events on a read, including a continued reply whose start was lost and version reads with a gap before or at their fork point. 411 pass, 14 ignored.

## 2026-12-09 · SDK at adfdc03, harness at 25a19d8

- **What:** `SDK_REF` moved to `adfdc03` and the harness pins to `25a19d8`. Neither changes the wire or anything an app must do. The harness adds an undo the person confirms after a conflict, which overwrites outside changes and moves what was there to the Trash. Undo is not offered to apps, so nothing here changed. Chat reads no model usage, so the usage meter question does not arise; the meter is not part of version 1. `UI_REF`, the editor pin and the shared checks stay as they were.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · Editor v1.0.0-rc.8

- **What:** the editor moved to `v1.0.0-rc.8`. It still needs Isonomic UI at `ef4cf32`, which `UI_REF` is, so that pin and both of the library's patches stay as they were. `Cargo.lock` holds one `isonomic-ui`, and the replication crates are unchanged at the versions the editor pins.
- **Breaking in the editor:** the extension API's preview feature is gone, and what it gave is always built. Blocks, positions, cell keys and the extension types are open for later fields and cases. Chat never named the feature, and builds or matches on none of these types, so nothing here changed.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · Editor v1.0.0-rc.7

- **What:** the editor moved to `v1.0.0-rc.7`. It needs Isonomic UI at `ef4cf32`, which `UI_REF` already is, so that pin and both of the library's patches stay as they were. `Cargo.lock` holds one `isonomic-ui`, and the replication crates are unchanged at the versions the editor pins.
- **Breaking in the editor:** its content, selection and affinity enums are open for later cases, and table row and column IDs are 128-bit. Chat links the editor but matches on none of these and uses no table IDs, so nothing here changed. The extension API stays off.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · SDK at 263987f, harness at ffbc903

- **What:** `SDK_REF` moved to `263987f` and the harness pins to `ffbc903`. Neither changes the wire or anything an app must do. The file service can now refuse an undo whose places were changed another way since; undo is not offered to apps or called by any tool, so Chat never sees it. A file change approved as one that can be undone may now be refused when its place changed since; that comes back as an ordinary tool error with the engine's message, so nothing here needed a change. The shared checks stay at `6fb5f4d`: the newer workflow only adds `.jsonl` files to the size check, and Chat has none.
- **Tests:** 397 pass, 14 ignored.

## 2026-12-09 · Chat's manifest names the files kit

- **What:** Chat's manifest now names the files kit, and no other kit, so the shell can link a folder for Chat. Before, the engine refused such a grant because the manifest named no kit. Chat's sessions are offered file tools only in folders the person has linked for Chat.
- **Tests:** `crates/chat/tests/folders.rs` links a folder for Chat against the test engine, and checks that the same grant is refused under a manifest without the kit. 397 pass, 14 ignored.

## 2026-12-09 · Editor v1.0.0-rc.6 and Isonomic UI at ef4cf32

- **What:** the editor moved to `v1.0.0-rc.6` and `UI_REF` to `ef4cf32` (Isonomic UI's main, the commit the editor needs). The editor still uses the library's old address; the new one is patched to the same sibling checkout too, and the build workflow checks the library out by its new name. `Cargo.lock` holds one `isonomic-ui`, and the replication crates are at the versions the editor pins.
- **Blocks of unknown types:** the editor now draws a block of a type that is not registered as one read-only row. Chat links the editor but edits no documents with it yet, so nothing here changes. The extension API stays off.
- **Tests:** 395 pass, 14 ignored.

## 2026-12-09 · A tool with no result ends with its turn

- **What:** a tool call whose result never came (passed over as a gap, #105) kept its card running after the turn had ended. The card now shows the existing failed state once its turn is no longer open; while the turn is open, or after it is continued, it shows running as before. No new text or component.
- **Tests:** 395 pass, 14 ignored.

## 2026-12-09 · A gap in a session's events is passed over

- **What:** an event the engine can never send (too large for one frame, or malformed) used to end the session stream, and the view followed again from just before it, met the same gap and kept reconnecting, so nothing after it showed (#103). `SdkHost` now passes over a gap and reads on, as the SDK's stream does: the view keeps following, and later turns arrive.
- **Chosen:** skipping past the gap rather than showing the conversation as incomplete with a reload. Reading the session again from the start meets the same gap, so a reload brings nothing back, and an incomplete marker would need a new component. The event is still in the session log.
- **Tests:** 394 pass, 14 ignored. `tests/gaps.rs` sends a reply over the frame limit and checks that every other event arrives, the next turn arrives on the same stream, and only one subscribe is made.

Older entries are in `status-history.md`.
