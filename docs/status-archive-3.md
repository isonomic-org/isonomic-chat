# Status archive 3

Older entries of `status.md`, newest first. Earlier ones are in `status-archive-2.md`.

## 2026-11-25 · Engine errors part way through a reply

- A reply the engine gives up on part way keeps the words it had written on show, above the error, with Try again (before, they vanished and only the error remained). The words are display only, as the session schema says of an errored attempt's content; they are not sent to the model. Fixed in `conversation-model` (the errored attempt's content is committed to the turn).
- A passing error the engine tries again clears the first try's words and streams the answer from the start, once, with the "Trying again" note meanwhile; nothing is doubled.
- The scripted host can now fail part way (`ScriptedReply::fail_after`, `retry_after`), writing what the engine writes: an errored attempt with what streamed, then a fresh try or a failed step and turn (`scripted/fail.rs`).
- Tested in `conversation-ui/tests/failures.rs`; the keep-the-words test fails without the fix.

## 2026-11-25 · Pins survive a store that cannot be read

- When Chat's store cannot be read during a list load, the chats already shown as pinned stay pinned, in their order, instead of every pin being dropped. The store's next good answer wins. Tested in `crates/chat/tests/reload.rs` (it fails without the change); test hook `MemoryStore::refuse_reads` / `accept_reads`.
## 2026-11-25 · Delete asks first

- Deleting a chat from its row's menu or the title menu opens Isonomic UI's alert dialog (design 0.2 `SessionMenu/05_DeleteConfirm`, decided in issue #49): 440 wide, centred, "Delete chat?", the chat's title in the body, Cancel and a danger-tone Delete. Enter deletes; Escape, Cancel and the close button keep the chat. `ChatShell::confirm_delete` asks; `delete_session` still deletes at once for callers that already asked.
- Tested in `crates/chat/tests/confirm.rs`; screenshot state `delete-confirm`. C6 in `docs/design-diffs.md` is Fixed.
- "Delete all chats" asks the same way once Settings exists; there is no Settings screen yet.

## 2026-11-16 · The window's header in Chat's sidebar

- `SDK_REF` moves to `c849f9d` (`UI_REF` `fa70c9b`); harness unchanged. `Cargo.lock` needs no change.
- Chat hosts the window's shell header (`hosts_shell_header`), so the window draws no rail beside it. Expanded, the toggle and then the header (the product wordmark) top the sidebar; collapsed, the header (the app's icon) and then the toggle. Chat tells the window on every fold and open (`set_sidebar`) and leaves the window's inset above the row. Chat draws its own wordmark only with no window around it (tests, the demo, the screenshot harness), the same one the window places. Tested with the SDK's test host.
- Lists: bullets 4 in with their text 21 in; numbers 4 in with their text 28 in (`bullet_list_indent`, `ordered_list_indent`), measured in `thread-markdown` and `thread-mac`. The reply pager is quiet: arrows and numbers at 12 in the muted colour.
## 2026-11-16 · Writes that fail (non-visual hardening)

- A rename, delete or pin that the host or the store refuses says why (`save_error`), and the chat list loads again, so the sidebar shows what they hold rather than the change that did not land. A chat whose delete was refused comes back; one archived but not unpinned stays deleted (an archived chat is not listed). A later write that goes through clears the error.
- Tested in `crates/chat/tests/reload.rs`: a refused delete, rename and pin, and a failed list that loads on Try again. The delete and pin tests fail without the reload.
- A fork the host refuses, on try again or on an edited prompt, leaves the thread and its versions as they were and reports the error; the next attempt goes through (`conversation-ui/tests/refusals.rs`).
- Test hooks: `ScriptedHost::refuse_next_write` (rename, archive, fork) and `MemoryStore::refuse_writes` / `accept_writes`.

## 2026-11-16 · First run, versions on a real engine, keys, and the aligned status bar

- **First run:** home leaves Downloading the moment the model is ready, with no restart. The kit host gains `availability(model)` over `models.info`; Chat asks it every second while a model is downloading or has been asked of the window, and stops when it settles (or, if the window never starts the download, after a minute, offering Install again). Tested against the SDK test engine with a scripted download held at a gate.
- **Versions on a real engine:** the SDK adapter pages through the session list until it is complete (the engine sends 50 at a time; tested with 60), and Chat lists every session. Opening a chat reads each earlier session only up to its fork point, for at most ten seconds; a log that ends early or stalls shows "This chat couldn't load." with Try again, never an endless load (tested with a stalled log).
- **Keys:** Mod-B toggles the sidebar too (Mod-. stays, the design's key; on macOS Cmd-. means cancel). Alt-Up and Alt-Down step through chats with focus in the composer (tested).
- **SDK at `aea8ba1`** (`UI_REF` `66e93d3`): the status bar is the aligned run status bar as the design draws it: Stop while running; Dismiss, Retry and Resume when stopped; Dismiss and Try again on an error; Dismiss and Continue when cut short. Steer is left out. Dismiss hides it until the turn changes. Tests find its buttons with `ConversationView::status_button`.
## 2026-11-16 · Audit of the version 1 screens against design 0.2

- Every screen and state was read against `docs/design/v0.2/` in both themes; the result is `docs/design-diffs.md` (one table per screen, each row fixed, needs Isonomic UI, or accepted) and `docs/accessibility.md` (keyboard path and accessible names). The 0.1 tables moved to `docs/design-diffs-v01.md`.
- Fixed: the thread's spacing (the scroller's own insets doubled the gaps), the prompt bubble (16 / 24, 16 / 10 padding, 560), one heading size, the prompt's Copy and Edit reachable by Tab and shown on focus, the edit box (16 px text, 32 buttons, shadow, Escape cancels, named). Home's footer height and padding, the picker at 380, an empty state to the design's sizes with an icon, Downloading after Install, a failed model list with Try again, a chosen model that is downloading or unavailable no longer asks for an install. The rail centred with a 28 toggle and no selection, row padding, regular weight for a selected chat, the status dot box, menus with Open and icons at 220, the title button and rename field (300, Escape cancels), the palette centred with Recents and the New chat shortcut, focus back after search.
- Keyboard: Chat opens on the composer; toggle sidebar moves to Mod-. (the design's key); Alt-Up and Alt-Down step through chats. Names: the toggle by state, More by chat, running chats, the title button, the rename and edit fields, code-block copy.
- Screenshot states added: thinking before text, Markdown blocks, a failed send with Try again (19 states).
