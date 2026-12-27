# Keyboard and accessible names

How a keyboard reaches every control in the version 1 screens, and what assistive technology hears for each control Chat or the conversation kit creates. Audited 16 Nov 2026 from the code; Tab follows paint order (Isonomic UI's root maps Tab and Shift-Tab to the next and previous focusable control).

## Shortcuts

Bound on Chat's root, so they work from any control inside it (`crates/chat/src/lib.rs`). On macOS Mod is Cmd; elsewhere Ctrl.

| Keys | Does |
| --- | --- |
| Mod-Shift-O | New chat: home, composer focused |
| Mod-Shift-K | Search: the palette, its field focused. Mod-K is the window's own search, so Chat leaves it alone |
| Mod-., Mod-B | Open or close the sidebar: both do the same, since on macOS Cmd-. also means cancel |
| Mod-\\ | Open or close the second pane; does nothing under 1,316 wide |
| Alt-Up, Alt-Down | Open the chat above or below the open one, in sidebar order (from home, Down opens the first); they work with focus in the composer (tested) |
| Cmd-[ and Cmd-] (Alt-Left and Alt-Right off macOS) | Back and forward through the screens gone to, on the kit's `History`; a deleted chat or project is passed over (tested) |
| Enter, Shift-Enter | In the composer: send, new line |
| Escape | Composer while a reply is written: stop. Palette: close, focus back where it was. Rename field and edit box: cancel |
| Enter (Shift-Enter for a new line) | Edit box: save, as in the composer |

## Path through each screen

- **Opening Chat:** focus starts in home's composer, so the first key typed is the prompt.
- **Headers:** in the conversation's header Tab reaches the sidebar's toggle, the open chat's title (its menu: Pin or Unpin, Rename, move to a project, Copy, Save, Archive, Delete), and the second pane's toggle while the pane is closed; in the second pane's header, its close button. Chat draws no rail: the window's own top bar holds its tabs and Settings.
- **Sidebar:** Search, New chat, Projects, Artifacts, then each chat row and its More button, then Settings at the foot. Rows show a focus ring; Enter or Space opens one; Up and Down move between rows. More's menu holds Open and then the title's menu.
- **Title:** in the conversation's header, a button with a chevron that opens the chat's menu. Rename puts a field where the title was, with focus in it: Enter keeps the new title, Escape leaves it as it was.
- **Search palette:** opens on its field with nothing selected; typing or an arrow selects; Enter opens, Escape closes; Tab stays inside while it is open. Focus returns to where it was.
- **Home:** composer, then Send once there is text, then the model picker. The picker opens with Enter or Space onto the chosen model; Up, Down, Home and End move; Enter picks. When models could not be listed, Try again sits where the picker would be. With no model installed, Tab reaches Install, which then reads Downloading and is disabled.
- **Thread:** the composer and its Send or Stop; the status bar's buttons (Stop while a question or approval waits; Dismiss, Retry, Resume; Dismiss, Try again); under each finished reply, Copy, Try again and the pager's arrows; under each prompt, Copy and Edit, which show while one of them has focus; each code block's Copy. Edit opens a field with focus in it; Tab reaches Cancel and Save.
- **Not reached:** turns scrolled out of the virtual list are not laid out, so their buttons are not Tab stops until scrolled into view.

## Accessible names

| Control | Where | Name |
| --- | --- | --- |
| Sidebar toggle | `shell/header.rs` | "Collapse sidebar" or "Expand sidebar", by state |
| Second pane toggle, close | `shell/header.rs` | "Open second pane" (disabled under 1,316 wide), shown while the pane is closed; "Close second pane" in the pane's header |
| Search, New chat, Projects, Artifacts, Settings | `shell/sidebar.rs` | Their labels |
| Chat row | `shell/sidebar.rs` | The title; "{title}, writing a reply" while one runs |
| Row More | `shell/sidebar.rs` | "More actions for {title}"; id `chat-row-menu-<session id>` |
| Row and title menu items | `shell/chat_menu.rs` | Open (rows only), Pin or Unpin, Rename, the projects, Copy, Save, Archive, Delete |
| List Try again | `shell/sidebar.rs` | "Try loading chats again" |
| Title | `shell/header.rs` | "{title}, chat options" |
| Rename field | `shell/header.rs` | "Chat title" |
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
| `chat-row-menu-<session id>-open`, `-pin`, `-rename`, `-copy`, `-save`, `-archive`, `-delete` | The row menu's items (`-pin` is Pin or Unpin; the project items come between Rename and Copy) | Chat (`PopupMenuItem::id`) |
| `chat-title`, `chat-title-menu`, `chat-title-rename` | The open chat's title in the conversation's header, the title's button with its chevron that opens the menu, the rename field | Chat |
| `chat-title-menu-pin`, `-rename`, `-copy`, `-save`, `-archive`, `-delete` | The title menu's items, the row menu's without Open (`shell/chat_menu.rs`) | Chat (`PopupMenuItem::id`) |
| `second-pane-toggle`, `second-pane-close`, `sidebar-toggle` | The second pane's toggle and its close button; the sidebar's toggle, which closes and opens it | Chat |
| `chat-search`, `chat-new`, `chat-projects`, `chat-artifacts`, `chat-settings` | The sidebar's rows: Search, New chat, Projects, Artifacts, and Settings at its foot | Chat |
| `chat_panel`, `chat_header`, `second_pane_header` | The first panel; the headers of the conversation and the second pane | Chat |
| `command-<session id>` | A chat's row in the search palette | Isonomic UI, from the command id |
| `command-<session id>-meta` | That row's last-active time | Isonomic UI |
| `command-action:new-chat` | The palette's New chat row | Isonomic UI |
| `model_picker::list_id("model-picker")` | The model picker's list (`("model-picker", "models")`) | Isonomic UI |
| `model_picker::row_id("model-picker", <model id>)` | A model's row (`("model-picker", "model-<id>")`); `selected` is true on the chosen one | Isonomic UI |
| `("model-picker", "trigger")` | The model picker's trigger | Isonomic UI |
