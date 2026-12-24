# Requests, archived

Requests out of this repository that are done or superseded, moved from `requests.md` on 6 Dec 2026. Newest first. O15 to O20 moved here on 13 Dec 2026, O14 on 23 Dec 2026, I1 to I3 and O27 on 24 Dec 2026.

### O33 · SDK: the harness at beefcda, and the tokens on answers and actions

**To:** isonomic-sdk. **Status:** done at isonomic-sdk `743bdb1` (#179, #182, #185), in use. Chat builds one harness, and a decision, an answer, a skip and a component action each go with the person's token, asked of the window as they click. Left:

- **Chat:** `conversation_sdk::cross` still passes values by their wire form, though both sides are one type now. It goes in a change of its own.
- **SDK, to file:** the test window (`isonomic_app::testing::TestHost`) mints no token for an ask card's answer or a component action (`call_action` answers `Unavailable`), and `user_input` stays open while the events an input set off are delivered, where the real window's gate is shut by then. `chat/tests/answers.rs` brings a gate of its own that behaves as the window's does.

### O27 · SDK: move UI_REF to isonomic-ui 07898bc

**To:** isonomic-sdk. **Status:** superseded: the kit commit has moved on since. As it was written: The SDK's `UI_REF` is still `cf92803`; Isonomic UI's main is 68 commits on (`07898bc`). Chat now carries its own `UI_REF` at `07898bc`, which the shared workflow reads before the SDK's; the SDK at `7206373` builds against it unchanged, and `Cargo.lock` needs no change. Asked: move the SDK's `UI_REF` to `07898bc` or later. Chat then moves `SDK_REF` and deletes its own `UI_REF`, so the window and Chat link one copy of Isonomic UI again (O4).

### O20 · SDK: an app asks the window for a user-action token

**To:** isonomic-sdk #64 (follows #25). **Status:** done in isonomic-sdk #65 (`d756838`); the kit asks inside the click from 28 Nov. Live once the window installs its token source. `approvals.decide` needs a token only the shell can mint (`approvals.user_action`), and no `AppContext` call lets an app ask the window for one when the person presses Allow or Deny in the app's view. Until it lands, Chat's approval card works on the testkit and is refused (`missing_user_action`) in the window. Asked: `AppContext::user_action(session, approval)`, answered only for a focused tab during an input event; the same in the test host, with a refusal to test; a stable refusal code.

### O19 · SDK: move UI_REF to isonomic-ui 6e0c4a5

**To:** isonomic-sdk #56. **Status:** done at isonomic-sdk `123d0b4` (#57), in use. Chat gets Isonomic UI only through the SDK; the stop glyph and the thought row need `6e0c4a5`. Chat moves `SDK_REF` to the resulting commit.

### O18 · Isonomic UI: thinking row with its time, expandable

**To:** isonomic-ui #417. **Status:** done at isonomic-ui `6e0c4a5`, in use through isonomic-sdk `123d0b4`. Design 0.2's `ThinkingRow` keeps "Thought for N seconds" once finished and expands to the reasoning; `ThinkingIndicator` has neither (design-diffs T11).

### O17 · Isonomic UI: the Stopped icon

**To:** isonomic-ui #416. **Status:** done at isonomic-ui `6e0c4a5` (no Chat change), in use through isonomic-sdk `123d0b4`. The run status bar's Stopped state draws an outlined square that reads as a checkbox; asked for a filled stop glyph or a caller-chosen icon.

### O16 · Isonomic UI: lists and the reply pager

**To:** isonomic-ui. **Status:** done at isonomic-ui `fa70c9b`, in use: `bullet_list_indent`, `bullet_list_marker_gap`, `ordered_list_indent`, `ordered_list_marker_gap`, `MessageActionBar::pager_quiet`.
- `TextView`: an indent per list kind. Design 0.2 sets bullet text 21 in and numbered text 28 in, both markers 4 in; one right-aligned marker column cannot give both (T6).
- `MessageActionBar`: the pager's "2 / 2" at 12 in the muted colour (T8).

### O15 · Isonomic UI: from the Mac comparison of 16 Nov

**To:** isonomic-ui. **Status:** done at isonomic-ui `2b8a583`, in use: quiet focus, the 96 high comfortable composer, "Esc" on every platform. The set has no sparkle with a plus; Chat uses `Beacon`, a four-point star, until that is decided. Each is a row marked "Needs UI" in `docs/design-diffs.md`:
- `PromptComposer`: a focus look without the ring colour (design 0.2 keeps the 1 px light border, focused or not; a slightly darker border for keyboard focus at most) (K4). In the comfortable size, a one-line text area, so the empty composer is 96 high; it is about 107 now (K1).
- Icons: the design's four-point sparkle with a small plus. The catalog's `Sparkles` draws a magic wand, and no icon is a four-point sparkle (H1).
- `CommandPalette::set_escape_hint`: the chip reads "Esc" on every platform; on macOS it draws a glyph (D3).

### O14 · Kit: a host that reports model changes

**To:** this repository (conversation kit). **Status:** done: `ConversationHost::availability` (over `models.info`), and Chat asks it every second while a model is downloading or asked of the window, stopping when it settles. The SDK has no models watch; if it gains one, the poll goes.

### O12 · Isonomic UI: a run status bar

**To:** isonomic-ui. **Status:** done at isonomic-ui `b4c9670` (`extra::run_status_bar`), in use; its nine differences from the design went back to isonomic-ui. Design 0.2 `RunStatusBar` (`thread-states-part-2.md`): a 720 x 44 bar above the composer with an icon, a message and buttons; statuses Running, Stopped, Error and Done. The kit draws a plain placeholder (`conversation-ui/src/status.rs`) on theme tokens until it lands.

### O11 · Isonomic UI: hide the prompt composer's attach button

**To:** isonomic-ui. **Status:** done at isonomic-ui `b4c9670` (`PromptComposer::set_attach`), in use. `PromptComposer` always shows its plus (attach) button; Chat has no attachments in version 1. Add a switch, like `set_dictation`, to leave it out.

### O10 · Isonomic UI: streamed answer with a Markdown body and no question

**To:** isonomic-ui. **Status:** filed as isonomic-ui #376, after version 1. `StreamedAnswer` renders a subset of Markdown and draws the question above the answer. Chat needs the full Markdown text view as its body and a mode without the question, since the prompt is already shown as a bubble. Until then replies use the text view.

### O9 · Isonomic UI: host-rendered code fences that stay tail-only

**To:** isonomic-ui. **Status:** filed as isonomic-ui #375, after version 1. To draw fences with `extra::code_block::CodeBlock`, the text view needs a fence renderer that keeps the streaming re-parse tail-only, with a test. Until then replies keep the text view's own fences, with a copy button in each fence's corner (`code_block_actions`).

### O8 · SDK: re-export the conversation components

**To:** isonomic-sdk. **Status:** done in isonomic-sdk #28 (`isonomic_app::extra`, feature `extra`); the direct path dependency is gone. `isonomic_app::ui` re-exports `isonomic-ui` but not `isonomic-ui-extra`, which holds the prompt composer, thinking indicator, approval card, tool call card and the rest of the conversation components. Add `pub use isonomic_ui_extra as extra;` next to `pub use isonomic_ui as ui;`, so apps take them from the SDK too. Until then `crates/ui` depends on `isonomic-ui-extra` directly, at the SDK's `UI_REF`.

### O7 · Harness: continue skips the title step

**To:** isonomic-harness. **Status:** done in isonomic-harness #37 (`f061211`); tested here. `harness-loop` `machine.rs` (around line 417) takes the turn's last `assistant` to decide whether a reply can be continued. On a session's first turn the title step's `assistant` (purpose `title`, stop `end`) comes after the reply's, so continuing a first reply cut off at the output limit or stopped is refused with "The reply is complete." Skip assistants from steps whose purpose is not `reply`.

### O6 · SDK: tokio's multi-thread runtime for `test-support`

**To:** isonomic-sdk. **Status:** done in isonomic-sdk #22; the workaround is gone. `isonomic-app`'s `testing::TestHost` calls `tokio::runtime::Builder::new_multi_thread()`, but `crates/app/Cargo.toml` enables `rt-multi-thread` only in its dev-dependencies. An app that turns on `isonomic-app/test-support` outside the SDK workspace fails to compile. Add: `test-support = ["dep:isonomic-testkit", "isonomic-ui/test-support", "tokio/rt-multi-thread"]`. Until then `isonomic-chat`'s `test-support` asks tokio for it.

### O5 · Isonomic UI: sidebar labels

isonomic-ui #210. Long `SidebarMenuItem` labels clip without an ellipsis.

### O4 · Desktop: icons and linking

**To:** isonomic-desktop. **Status:** open.

1. Chat draws icons from Isonomic UI's full catalog (`isonomic_ui::assets::IconName`), not only the default set. The window registers `isonomic_ui::assets::AllAssets`, or an asset source that includes the icons in `chat::icons::ALL`.
2. Chat depends on Isonomic UI through `../isonomic-ui`, pinned by `UI_REF`, like the SDK. Linking `chat` at a pinned revision works when the window and Chat resolve the same `isonomic-ui` checkout; otherwise GPUI is built twice and Chat's views cannot be placed in the window's tabs.

### O3 · Isonomic UI: stacked list item

isonomic-ui #208. For the kit's `ContextItem`.

### O2 · Isonomic UI: Thinking indicator

isonomic-ui #207, from proposal #14. For the kit's `ThinkingIndicator` (story 3).

### O1 · Isonomic UI: Prompt composer

isonomic-ui #206. For the kit's `PromptComposer` (home and thread).

### O0 · `ci.yml`

**Status:** done in #2. The branch `ci/shared-workflow` (issue #1) went into the Step 0 branch, and its call of the shared workflow gained two inputs: `ui: true` (Isonomic UI as a sibling checkout at `UI_REF`, which needs the `UI_DEPLOY_KEY` secret) and `features: --all-features --locked`. When `xtask` gains the product-term lint and the boundary check, `xtask: lint boundary` follows the same way.

### I3 · Window: know when a chat list reload has finished

**From:** isonomic-desktop, a scripted pass of the window on the Mac. **Status:** done. `ChatShell::is_reloading()` is true while a load of the list is on its way (the first or a reload), and `ChatShell::loads_finished()` counts the loads that finished, failed ones included: a reload has finished once it passes the count read when it began. `is_loaded()` still says only that the first load finished.

### I2 · Window: a reload must not bring back a deleted chat

**From:** isonomic-desktop, a scripted pass of the window on the Mac. **Status:** done. A list answer that arrived after a delete put the deleted chat back until the next reload. The shell now remembers the chats deleted in it and leaves them out of every list answer; a newer load still replaces an older one (its task is dropped). Chat has no archive of its own, so a delete covers it. Tested with a held list answer on the scripted host (`ScriptedHost::hold_lists`, `release_lists`) in `crates/chat/tests/reload.rs`.

### I1 · Desktop: a Chat app crate the window can mount

**From:** isonomic-desktop (issue #6). **Status:** done. Package `isonomic-chat` at `crates/chat`, type `isonomic_chat::Chat` implementing `isonomic_app::App` with id `com.isonomic.chat`. It pins isonomic-sdk (`SDK_REF`) and isonomic-ui (`UI_REF`) as sibling checkouts by path, the same pins as the window, and is tested with `isonomic_app::testing::TestHost`. Mount it with `isonomic_app::register::<isonomic_chat::Chat>()`. The window must call `ui::init` (Isonomic UI's init) before mounting it, as it does for every app. `open_link` takes `isonomic://chat/...`; `search` returns nothing yet. The manifest asks for no capabilities while Chat runs on static data; it gains `agents` once the SDK's agents interface ships.
