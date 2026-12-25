# Keyboard and accessible names

How a keyboard reaches every control in the version 1 screens, and what assistive technology hears for each control Chat or the conversation kit creates. Audited 16 Nov 2026 from the code; Tab follows paint order (Isonomic UI's root maps Tab and Shift-Tab to the next and previous focusable control).

## Shortcuts

Bound on Chat's root, so they work from any control inside it (`crates/chat/src/lib.rs`). On macOS Mod is Cmd; elsewhere Ctrl.

| Keys | Does |
| --- | --- |
| Mod-Shift-O | New chat: home, composer focused |
| Mod-K | Search: the palette, its field focused |
| Mod-., Mod-B | Open or close the sidebar: both do the same, since on macOS Cmd-. also means cancel |
| Mod-\\ | Open or close the second pane; does nothing under 1,280 wide |
| Alt-Up, Alt-Down | Open the chat above or below the open one, in sidebar order (from home, Down opens the first); they work with focus in the composer (tested) |
| Enter, Shift-Enter | In the composer: send, new line |
| Escape | Composer while a reply is written: stop. Palette: close, focus back where it was. Rename field and edit box: cancel |
| Mod-Enter | Edit box: save |

## Path through each screen

- **Opening Chat:** focus starts in home's composer, so the first key typed is the prompt.
- **Bar and rail:** Tab reaches the sidebar's toggle, the open chat's More (Pin or Unpin, Rename, Delete), the second pane's tab and its close button when the pane is open, the second pane's toggle, then on the rail the window's shell header (with more than one app, its switcher button), with the sidebar closed New chat, Search and Projects, and Settings.
- **Sidebar:** New chat, Search, Projects, then each chat row and its More button. Rows show a focus ring; Enter or Space opens one; Up and Down move between rows. More's menu holds Open, Pin or Unpin, Rename and Delete.
- **Title:** in the bar, plain text and not a Tab stop; More beside it holds Pin or Unpin, Rename and Delete. Rename puts a field where the title was, with focus in it: Enter keeps the new title, Escape leaves it as it was. More is hidden while the field is open.
- **Search palette:** opens on its field with nothing selected; typing or an arrow selects; Enter opens, Escape closes; Tab stays inside while it is open. Focus returns to where it was.
- **Home:** composer, then Send once there is text, then the model picker. The picker opens with Enter or Space onto the chosen model; Up, Down, Home and End move; Enter picks. When models could not be listed, Try again sits where the picker would be. With no model installed, Tab reaches Install, which then reads Downloading and is disabled.
- **Thread:** the composer and its Send or Stop; the status bar's buttons (Stop; Dismiss, Retry, Resume; Dismiss, Try again); under each finished reply, Copy, Try again and the pager's arrows; under each prompt, Copy and Edit, which show while one of them has focus; each code block's Copy. Edit opens a field with focus in it; Tab reaches Cancel and Save.
- **Not reached:** turns scrolled out of the virtual list are not laid out, so their buttons are not Tab stops until scrolled into view.

## Accessible names

| Control | Where | Name |
| --- | --- | --- |
| Sidebar toggle | `shell/bar.rs` | "Collapse sidebar" or "Expand sidebar", by state |
| Shell header | The window, placed by `shell/rail.rs` | The window's: the app's icon, or its app switcher |
| Settings | `shell/rail.rs` | "Settings" |
| New chat, Search, Projects on the rail | `shell/rail.rs` | Their labels; shown while the sidebar is closed |
| Second pane toggle, tab close | `shell/bar.rs` | "Open second pane" or "Close second pane", by state (disabled under 1,280 wide); "Close tab" |
| New chat, Search, Projects | `shell/sidebar.rs` | Their labels |
| Chat row | `shell/sidebar.rs` | The title; "{title}, writing a reply" while one runs |
| Row More | `shell/sidebar.rs` | "More actions for {title}"; id `chat-row-menu-<session id>` |
| Row and title menu items | `shell/sidebar.rs`, `shell/bar.rs` | Open, Pin or Unpin, Rename, Delete |
| List Try again | `shell/sidebar.rs` | "Try loading chats again" |
| Title More | `shell/bar.rs` | "{title}, chat options" |
| Rename field | `shell/bar.rs` | "Chat title" |
| Palette rows | Isonomic UI | The chat's title, or New chat |
| Composer, Send, Stop | Isonomic UI | "Message", "Send", "Stop the answer" |
| Model picker | Isonomic UI | "Model: {name}"; rows are list box options named by model and note |
| Install | `home.rs` | "Install {model}", then "Downloading" |
| Models Try again | `home.rs` | "Try again" |
| Prompt Copy, Edit | `conversation-ui/turn.rs` | "Copy prompt", "Edit" |
| Edit field, Cancel, Save | `conversation-ui/turn.rs` | "Edit message", "Cancel", "Save" |
| Code block Copy | `conversation-ui/turn.rs` | "Copy code" |
| Reply Copy, Try again, pager | Isonomic UI's action bar | "Copy", "Try again", "Previous version", "Next version" |
| Status bar | Isonomic UI's run status bar | Role status, named by its words; its action by its label |

## Requests to Isonomic UI

The four asks from the audit (focusable sidebar rows, focus held in the palette, named picker rows, action bar labels) landed in isonomic-ui #381 and are in use.

## Test ids

Stable ids for automated tests. Found with the test window's `try_find`; tested in `crates/chat/tests/ids.rs`, `panes.rs` and `frame.rs`.

| Id | Control | Set by |
| --- | --- | --- |
| `chat-row-<session id>` | A chat row in the sidebar | Chat (`SidebarMenuItem::id`) |
| `chat-row-menu-<session id>` | A chat row's More button | Chat |
| `chat-row-menu-<session id>-open`, `-pin`, `-rename`, `-delete` | The row menu's items (`-pin` is Pin or Unpin) | Chat (`PopupMenuItem::id`) |
| `chat-title`, `chat-title-menu`, `chat-title-rename` | The open chat's title in the conversation's header, the title's button with its chevron that opens the menu, the rename field | Chat |
| `chat-title-menu-pin`, `-rename`, `-delete` | The title menu's items (`-pin` is Pin or Unpin) | Chat (`PopupMenuItem::id`) |
| `second-pane-toggle`, `second-pane-close`, `sidebar-toggle` | The second pane's toggle and its close button; the button that opens a closed sidebar | Chat |
| `chat-search`, `chat-new`, `chat-projects`, `chat-artifacts`, `chat-settings` | The sidebar's rows: Search, New chat, Projects, Artifacts, and Settings at its foot | Chat |
| `chat_panel`, `chat_header`, `second_pane_header` | The first panel; the headers of the conversation and the second pane | Chat |
| `command-<session id>` | A chat's row in the search palette | Isonomic UI, from the command id |
| `command-<session id>-meta` | That row's last-active time | Isonomic UI |
| `command-action:new-chat` | The palette's New chat row | Isonomic UI |
| `model_picker::list_id("model-picker")` | The model picker's list (`("model-picker", "models")`) | Isonomic UI |
| `model_picker::row_id("model-picker", <model id>)` | A model's row (`("model-picker", "model-<id>")`); `selected` is true on the chosen one | Isonomic UI |
| `("model-picker", "trigger")` | The model picker's trigger | Isonomic UI |
