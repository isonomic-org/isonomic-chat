# Design differences

Every visible difference between the version 0.2 design (`docs/design/v0.2/`) and what this repository draws, from the audit of 16 Nov 2026, updated for Isonomic UI `2b8a583` (isonomic-ui #381, #385, the `Wordmark`). Each row has one verdict:

- **Fixed**: matched, with existing components or the options isonomic-ui #381 added.
- **Needs UI**: Isonomic UI's component cannot do it; the ask is in the row.
- **Accepted**: Isonomic UI's tokens, type and icons, or outside version 1.

Screenshots: `SCREENSHOT_DIR=… cargo test -p isonomic-chat --features test-support --test screenshots` (light and dark). The keyboard path and accessible names are in `docs/accessibility.md`. The superseded 0.1 tables are in `docs/design-diffs-v01.md`.

## Shell (`app-shell.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| A1 | Rail 56 wide | Isonomic UI's icon rail, 48 | Accepted (component width) |
| A2 | Rail padding 12 top, 8 sides; expanded header pt 10, px 12; content px 8 | Same (`header_padding`, `content_padding`) | Fixed |
| A3 | Rail items centred; toggle, 16, then 28 × 28 nav buttons 4 apart | Same | Fixed |
| A4 | Rail shows no selected item | Same | Fixed |
| A5 | Toggle is a 28 × 28 icon button | Same | Fixed |
| A6 | Wordmark serif semibold 20 / 28, beside the toggle | The window's shell header in the sidebar's top row (`hosts_shell_header`): its product wordmark, "Isonomic" in IBM Plex Sans Regular and "Chat" in Light, beside the toggle; collapsed, the app's icon above it. The window's own rail is gone. Without a window (tests, screenshots) Chat draws the same wordmark | Follows Omar's brand rule, not the reference: the wordmark is never in the serif |
| A7 | Account row and rail avatar; Projects, Artifacts, Scheduled, Customize | Left out | Accepted (version 1; no account ID yet) |
| A8 | Scrim `gray/900` at 25 % | Theme `overlay` | Accepted (token) |
| A9 | Narrow windows not shown | Below 1,040 the sidebar collapses to its rail | Accepted (collapse rule) |

## Sidebar (`sidebar.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| B1 | Rows 8 from the edge, 271 wide | Same: New chat and Search too, the same width as the chat rows (they sat at 12 and 18) | Fixed |
| B2 | Nav and chat rows 32 high, 1 apart | Same; rows are Tab stops with a focus ring (Enter, Space, Up, Down) | Fixed |
| B3 | Row padding 10 left (chats 6 right), icon to label 10 | Same | Fixed |
| B4 | A selected chat row keeps regular weight | Same | Fixed |
| B5 | Group label 30 high, pt 10, pb 4, with a caret that collapses Pinned | Same; Pinned folds | Fixed |
| B6 | Groups 1 apart | Same | Fixed |
| B7 | A row's More shows on hover only | Always shown | Accepted (rows now take focus, but More stays visible so its menu is found without hovering) |
| B8 | Status dot in a 20 × 20 box, More 10 after it | Same | Fixed |
| B9 | Dots: running, unread, attention | Running only | Accepted (version 1) |
| B10 | On home, New chat stays selected under the palette | Same; Search is never shown selected | Fixed |
| B11 | Empty and failed list not drawn | Footer note "Start a chat and Isonomic will keep track of it here." (the `EmptyState` wording); failed list with its reason and a Try again that hugs its label | Fixed (wording, button) / Accepted (placement: a 360 empty state does not fit 288) |
| B12 | Selected `gray/200`, hover `gray/100`, `gray/50` background | Sidebar tokens | Accepted (tokens) |

## Header (`app-shell.md` session header)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| C1 | Title button 28 high, 14 / 20 medium; no rule under the header (`app-shell.md`) | Same: medium (the bundled Medium face), no rule | Fixed |
| C2 | Long titles: no rule | The title truncates with an ellipsis and keeps its caret | Fixed |
| C3 | Inline rename field 300 × 32 | Same, named "Chat title"; Escape cancels | Fixed |
| C4 | Title menu (page undecided) | Pin or Unpin, Rename, separator, Delete, with icons, 220 wide; the same order as a row's menu | Fixed (order, icons, width) |
| C5 | Device, running pill, side panel, Share; incognito on home | Left out | Accepted (version 1) |
| C6 | Delete asks first (dialog 440 × 240) | Isonomic UI's alert dialog, 440 wide, centred: "Delete chat?", the chat's title in the body ("… will be permanently deleted. This can't be undone."), close button, Cancel and Delete in the danger tone; Enter deletes, Escape keeps. From a row's menu and the title menu. The body drops "and its files" (version 1 chats have no files); the danger button is Isonomic UI's tone, not the reference's solid red; the footer keeps the dialog's padding where the frame has none | Fixed (issue #49) / Accepted (tokens) |

## Search palette (`search-and-menus.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| D1 | 640 wide, centred | Same, on the window; at 1,100 wide it overlaps the 288 sidebar by 58 | Fixed (the reference centres on the window) |
| D2 | Placeholder "Search or ask…" | Same | Fixed |
| D3 | Esc key chip in the input; input 53 high, 16 / 24 | Same (large input); the chip reads "Esc" on every platform (isonomic-ui `2b8a583`) | Fixed |
| D4 | Rows 36 high, 16 px icon, meta such as "2h" on the right | Same: chat icon, and how long ago each chat was active, from its newest version | Fixed |
| D5 | Chats under "Recents", then "Actions" | Same | Fixed |
| D6 | New chat shows its shortcut | Same | Fixed |
| D7 | Typed query: results grouped "Chats" | Groups kept while filtering ("Recents", "Actions") | Fixed |
| D8 | Footer hints as key chips plus label | "↑↓ Navigate", "↵ Open" as plain text | Fixed (words) / Needs UI: hints as key chips |
| D9 | Nothing selected until the person types or presses an arrow | Same | Fixed |
| D10 | No-results state not drawn | "No chats match." | Fixed |
| D11 | Tabs, filters, compose mode, groups by status | Left out | Accepted (version 1 searches titles) |
| D12 | Radius 14, `shadow/2xl` | Theme radius and shadow | Accepted (tokens) |

## Menus (`sidebar.md` pinned item menu, `search-and-menus.md` menu)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| E1 | 220 wide | Same | Fixed |
| E2 | Open, Pin or Unpin, Rename, Delete, each with a 16 icon | Same | Fixed |
| E3 | Delete in the destructive tone | Same | Fixed |
| E4 | Open in new tab, Add to project | Left out | Accepted (version 1) |

## Home (`home.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| H1 | Greeting: four-point sparkle with a plus, display serif | The theme's sans, 34 / 42, regular; `Beacon`, a four-point star, at 32: the set has no sparkle with a plus (`Sparkles` draws a wand) | Follows Omar's brand rule, not the reference: the serif is for long-form reading only / Accepted (closest icon in the set; Omar may choose another) |
| H2 | Greeting names the person | No name on a live backend | Accepted (the window does not hand over the name) |
| H3 | Column: greeting, 20, composer, 20, a 28 footer; bottom padding 140 | Same; the footer keeps its 28 when empty | Fixed |
| H4 | 16 at each side on narrow windows | Same | Fixed |
| H5 | Footer padding 8 at the sides | Same | Fixed |
| H6 | Footer always names a model | No picker while the catalog is empty; "Models couldn't load." with Try again when listing failed | Fixed |
| H7 | Project, effort, mode and Apps in the footer; usage banner | Left out | Accepted (version 1) |

## Composer (`composer.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| K1 | 720 × 96; padding 14 / 12 / 10 / 16; 14 above a 32 toolbar | Same: 96 high empty, home and thread (isonomic-ui `2b8a583`) | Fixed |
| K2 | Send and stop: round 32, filled `gray/900` | Same | Fixed |
| K3 | Empty shows voice; plus; context ring | No voice, no plus (attaching off), no ring | Accepted (version 1) |
| K4 | The composer never turns blue: light 1 px border, focused or not | Same: quiet focus on both composers (`set_quiet_focus`) | Fixed |
| K5 | Placeholders and disclaimer | Match exactly | — |

## Model picker (`model-picker.md`, design B)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| M1 | Menu 380 wide | Same | Fixed |
| M2 | Menu header "Model" | Same | Fixed |
| M3 | Trigger is the model's name only | Same; rows have no tile | Fixed |
| M4 | Trailing check slot; chosen row filled | Same | Fixed |
| M5 | Rows 8 / 10 padding, 12 gap | Same | Fixed |
| M6 | No footer | Same | Fixed |
| M7 | Rows are named for assistive technology | List box options, named by model and note | Fixed |
| M8 | Taglines, ratings, settings | Notes only: Recommended, Not installed, Downloading, Unavailable | Accepted (version 1: honest data only) |
| M9 | Choosing a model that is not installed installs it | Only Not installed asks the window; Downloading and Unavailable do nothing | Fixed |

## Empty and error states (`first-run-and-system-states.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| N1 | `EmptyState` 360 wide, padding 28 / 24, gap 8; tile 44, icon 22; text wraps at 300; primary button with an icon | Same, with the download icon | Fixed |
| N2 | Wording "Nothing here yet" | "Install a model to start" / "Install Medium" | Accepted (content) |
| N3 | After the button: not drawn | The button says "Downloading" and stands still; home leaves it the moment the model is ready | Fixed |
| N4 | Errors as a toast with Retry | In place: the sidebar foot, home's footer and the status bar, each with Try again; a failed save is a quiet line | Accepted (version 1 keeps errors where they happen) |
| N5 | Page not found | Not built; a deleted chat returns home | Accepted (no route reaches it) |

## Thread (`thread.md`, `thread-states.md`, `thread-states-part-2.md`, `message-content.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| T1 | Column min(720, width − 64); 32 above and below; 24 between turns | Same (the scroller's own insets removed) | Fixed |
| T2 | Bubble 16 / 24, padding 16 / 10, wraps at 560; fill `gray/100`, radius 18 | Same; fill the theme's `accent` neutral (5 %, the closest to `gray/100`; `muted`, 3 %, nearly vanished on white), radius 18 | Fixed (fill: token) |
| T3 | Hover row: 28 buttons, gap 2, hidden but keeping its space | Same: 28 buttons with 16 icons; it also shows while one of its buttons has focus | Fixed |
| T4 | Hover row holds time, retry, edit, copy | Copy and Edit | Accepted (try again sits on the reply; turns carry no time) |
| T5 | One heading level, 18 / 28 | Every level 18 | Fixed |
| T6 | Bullets: marker 4 in, text 21 in; numbers: marker 4 in, text 28 in; `gray/500` markers; text 16 / 24 | Same, measured at 2x: a bullet's box about 4.5 in, its text 21.5; "1." about 4.5 in, its text 28; markers the theme's muted colour; 16 / 24 | Fixed (colour: token) |
| T7 | Code block: no header, padding 14 / 12, radius 10 | The text view's fence with a copy button | Accepted (fences stay the text view's; isonomic-ui #375) |
| T8 | Reply actions: copy, read aloud, votes, retry, time; 28 buttons with 16 `gray/500` icons, 2 apart | Copy and Try again, 28 buttons with 16 icons; mid grey until pointed at, then the text colour (the bar's quiet mode); the pager quiet, its arrows and numbers at 12 in the muted colour | Fixed / Accepted (version 1: no read aloud, votes or times) |
| T9 | Pager before the actions, 8 apart | Same | Fixed |
| T10 | Retry is called as the app says ("Try again") | Same ("Try again", "Copy") | Fixed |
| T11 | Thinking row: orb, label, seconds, expands | Isonomic UI's thinking indicator; once words come, a light bulb with "Thought for N seconds" that opens to the reasoning. The time runs from the turn's start to the reply, so it includes writing; no running seconds while it thinks | Fixed (isonomic-ui `6e0c4a5`) / Accepted (no clock in the view yet for running seconds) |
| T12 | Stream cursor block | The text view's fade | Accepted |
| T13 | Stopped note in the reply | The last turn says it in the status bar with Continue; earlier turns keep the note | Accepted (the bar is the one stop and error bar) |
| T14 | Run status bar: Stop while running; Dismiss, Retry, Resume when stopped; Dismiss, Retry on an error; Steer | Isonomic UI's aligned run status bar at `66e93d3`, the same buttons; cut short has Dismiss and Continue; Steer left out | Fixed / Accepted (no steering in version 1) |
| T15 | Edit box: input 16 / 24 at the padding edge; 34 high buttons; small shadow | Same (buttons 32: token) | Fixed |
| T16 | Composer dock 720, disclaimer 8 below, 12 bottom padding | Same | — |

## Display widgets (Session Lifecycle 0.2, "Display Widgets")

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| W1 | Widgets at full column width under the reply text of their step | Under the whole reply's words, in call order | Accepted (the turn keeps one text; per-step placement later) |
| W2 | Charts in black | Isonomic UI's first chart colour (green) | Recorded (tokens win until Omar decides) |
| W3 | Table without a selection column | The sortable table's checkboxes show, doing nothing | Recorded (isonomic-ui #413) |
| W4 | Current step with its detail as a status line | The detail as the step's first sub-step | Recorded (isonomic-ui #428) |

## Ask widgets and icons

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| Q1 | Answered question: a two-line row, the question then the answer (`Ask/AnsweredRow`) | Isonomic UI's tool call row: question and answer on one line, in the row's mono face | Recorded (isonomic-ui #440) |
| P1 | Permission prompt for a tool kit's approval | Isonomic UI's permission prompt; an edit's change as an inline diff in its preview; the decided call's row says how long it was allowed | Fixed |
| P2 | A write row opens to its diff; a command row to its output | The row opens to the tool's result text | Recorded (isonomic-ui #474) |
| Q2 | Question card: Skip; multiple picks; no own-words field when the question wants none | Not now only; one pick; the field always shows | Recorded (isonomic-ui #425, #426) |
| I1 | Carbon icons throughout (chosen by Omar, 28 Nov) | Isonomic UI's current set (Phosphor drawings), in Chat and inside every component | Recorded (isonomic-ui #436); Chat switches its own picks through `IconName` once it lands |

## Settings and Projects (`Settings · General`, node 172:44623; Projects has no frame yet)

| # | Design | Built | Verdict |
| --- | --- | --- | --- |
| C1 | Worker states Queued, Running, Paused, Done, Failed | Isonomic UI's `MultiAgentDashboard`, in its own words: Working, Waiting, Paused, Failed, Done. A queued worker shows as Waiting with "Queued" first on its line; a worker that asks the person shows as Waiting | Needs UI (O23: caller words, a queued state) |
| C2 | Only the actions a source supports | The dashboard's buttons per state (pause, stop, open; resume), icon only. One the source does not take is refused in the source's words when pressed; Open on a worker with no transcript says so | Needs UI (O23: a caller-chosen action list) |
| C3 | Local or remote cell as its own mark | Written in the tile's task line ("engine · Remote: build-eu-1") | Recorded |
| C4 | Projects frame | None in the Figma file (its Projects section draws folders of chats, not workers); laid out with Isonomic UI's dashboard, tags and cards on theme tokens | Recorded (for the design file) |
| C5 | A worker's transcript | No frame; the conversation view read-only: no composer, approval cards without buttons, Back to projects above | Recorded (for the design file) |
| C7 | Starting a worker | No frame; a card under the workspace's dashboard, opened from "New worker" beside its repositories: Repositories as checkboxes (one or more), Starts after as checkboxes of the workspace's workers not done (optional; shown when there are any), Runs on as a radio group, the brief as a textarea, Cancel and Start worker; a "Live" status badge above the workspaces while changes are followed | Recorded (for the design file) |
| C8 | A worker that asks the person | No frame; its tile shows Waiting with "Asks you: …" in its line, and the tile's Open opens its transcript, read-only, with the question card above where the composer would be. The dashboard has no Answer button | Needs UI (O23) / Recorded (for the design file) |
| C9 | A project's coordinator thread | No frame; "Coordinator thread" beside the workspace's repositories opens the conversation view, written in, with no model menu (the model is the coordinator's), "Back to projects" above and "Coordinator thread" as the header's title | Recorded (for the design file) |
| C6 | A message that could not go out | No frame; the status bar's Stopped look with the notice and Dismiss, the words back in the composer | Recorded (for the design file) |
| C10 | Delete all chats | No frame; a Chats page in Settings with one item, Delete all chats, and a destructive Delete all button (disabled with no chats). It asks with the same 440-wide dialog as one chat’s delete: "Delete all chats?", how many go, Cancel and Delete all | Recorded (for the design file) |
| C11 | The assistant panel | No frame; a header with the title and two ghost icon buttons (new conversation, close) over the conversation view, at whatever width the app gives it | Recorded (for the design file) |
| S1 | Settings sidebar 236 wide, pages with their icons, each group of settings on a filled card | Same: `Settings::sidebar_width`, `SettingPage::icon` (General, Inference, Chats), `GroupBoxVariant::Fill` | Fixed |
| S2 | "Settings" (16 / 24 semibold) above the sidebar's search; the search reads "Search" | No title; the search reads "Search..." | Needs UI (O26) |
| S3 | Pages in labelled sections (Personal, Engine, Integrations, Coding) | Three pages, no sections | Needs UI (O26); Chat has three pages |
| S4 | The page is a centred column 720 wide, 40 from the top | The page fills the panel | Needs UI (O26) |
| S5 | Page title 24 / 32 semibold, no rule; group title 16 / 24 medium above its card | Page title at the body size over a rule; the one group has no title | Needs UI (O26) |
| S6 | A group has a fill and a border, radius 8; rows padded 12 / 16 with a line between them | Fill only; rows 16 apart without lines | Needs UI (O26) |
| S7 | The selected page is a white row with a border; others `gray/700` | The theme's selected fill | Needs UI (O26) / Accepted (token) |
| S8 | General holds permissions, folder, language, menu bar and more | Default model, Reasoning and Share my location: what version 1 has and the SDK carries. No Style until the SDK carries it (O25) | Accepted (version 1) |

## Shell · two panes (nodes 230:74210 and 172:44228, added after the audit)

These frames redraw the shell and differ from the `AppSidebar` and `SidebarSessionRow` components on the same page, which the rows above follow. Recorded for Omar to decide; nothing was changed for them.

| # | Frame | Built | Verdict |
| --- | --- | --- | --- |
| W1 | Sidebar 236 wide inside a rounded panel beside an app rail of 52 | 288 wide, no rail (the window's) | Recorded (Omar; the window owns the rail) |
| W2 | The sidebar's first row is New chat with a pencil, then a bell and a search button | New chat (plus) and Search as rows; no notifications | Recorded (Omar) |
| W3 | Chat rows have no icon; group labels 13 / 19 in `#b8b8b8` | Rows carry the chat icon as `SidebarSessionRow` draws them; labels in the theme's muted colour | Recorded (Omar: the frame and the component disagree) |
| W4 | Projects, Artifacts and Scheduled in the sidebar, a Projects group of folders, a right drawer with tabs | Projects only, as the workers' dashboard | Accepted (version 1) |
| W5 | The composer sits on a footer strip: Work in a folder, Connect apps | Home's footer holds the model picker only | Accepted (version 1) |
