# Design differences

Every visible difference between the version 0.2 design (`docs/design/v0.2/`) and what this repository draws, from the audit of 16 Nov 2026, updated for Isonomic UI `2b8a583` (isonomic-ui #381, #385, the `Wordmark`). Each row has one verdict:

- **Fixed**: matched, with existing components or the options isonomic-ui #381 added.
- **Needs UI**: Isonomic UI's component cannot do it; the ask is in the row.
- **Accepted**: Isonomic UI's tokens, type and icons, or outside version 1.
- **Superseded**: now follows Chat Figma 0.1, as the row says.

Screenshots: `SCREENSHOT_DIR=… cargo test -p isonomic-chat --features test-support --test screenshots` (light and dark). The keyboard path and accessible names are in `docs/accessibility.md`. The superseded 0.1 tables are in `docs/design-diffs-v01.md`.

## Shell: bar, rail and panes

The rows marked Superseded follow Chat Figma 0.1 now (design QA CHAT-01, CHAT-02, CHAT-14, CHAT-15), not version 0.2.

| # | Part | Built | Verdict |
| --- | --- | --- | --- |
| A1 | Sizes | No bar or rail of Chat's own; sidebar 272 inside the first panel, 8 from the window's edges; a 300 second pane, which a detail shares the width with | Superseded |
| A2 | Headers | Inside the panels: the conversation's has the sidebar's toggle, the title and the second pane's toggle; the second pane's has its name and close | Superseded |
| A3 | Title | In the conversation's header, a button with a chevron that opens the chat's menu | Superseded |
| A4 | Second pane's header | Isonomic UI's AppBar with a close button; "Detail" over a call's or a file's detail, none over an artifact's panel, which has its own; no tab | Superseded |
| A5 | Rail | None: the window's top bar holds the apps and Settings; Chat's Settings sits at the sidebar's foot until the window shows Chat's page | Superseded |
| A6 | Second pane | A placeholder that says nothing opens there yet, until the person opens a call's detail | Accepted (version 1) |
| A8 | Detail on a narrow window | Isonomic UI's drawer from the right, titled "Detail" (untitled over an artifact's panel), in place of the second pane. The drawer's close still shows above an artifact's own; ask: a drawer without its title bar | Needs UI |
| A9 | Open under a row | A small ghost "Open" (then "Close") under a call that has a detail, not inside the folded card | Accepted (the card's own slot shows only when it is open) |
| A10 | Settled asks | An answered or unanswered ask shows as its row with the answer or why, not as the card frozen | Needs UI (O31) |
| A11 | The amount card | The stepper with its label above and Skip and Send under it | Needs UI (O31) |
| A7 | Narrow windows | Under 1,316 the second pane closes and its toggle is off; under 1,008 the sidebar closes and the header's toggle opens it again | Superseded |

## Sidebar

| # | Part | Built | Verdict |
| --- | --- | --- | --- |
| B1 | First rows | Search, then New chat, as rows (a search field waits on the kit) | Superseded |
| B2 | Navigation | Projects and Artifacts | Accepted (version 1) |
| B3 | Group labels | Isonomic UI's group label: 12 / 16, medium, the theme's muted colour | Accepted (component and token; O28) |
| B4 | Chat rows | The chat icon on every row, at the kit's defaults; rows are Tab stops with a focus ring | Superseded |
| B5 | A row's More | Always shown, so its menu is found without hovering | Accepted |
| B6 | Status dots | Running only | Accepted (version 1) |
| B7 | Empty and failed list | Nothing under the nav when there are no chats; a failed list with its reason and Try again | Superseded |
| B8 | Selected and hover fills | Sidebar tokens | Accepted (tokens) |

## Title, rename and delete

| # | Part | Built | Verdict |
| --- | --- | --- | --- |
| C21 | Rename | An inline field, 300 × 32, in the bar where the title was, named "Chat title"; Escape cancels | Fixed |
| C22 | The title's menu | Behind More: Pin or Unpin, Rename, separator, Delete, with icons, 220 wide; a row's menu has the same order after Open | Fixed |
| C23 | Delete | Asks first, in Isonomic UI's alert dialog, 440 wide: "Delete chat?", the chat's title in the body, Cancel and Delete in the danger tone; Enter deletes, Escape keeps. The body does not mention files (version 1 chats have none); the footer keeps the dialog's padding | Fixed (issue #49) / Accepted (tokens) |
| C24 | Composer | No tray under it; home's footer holds the model picker only | Accepted (version 1; O28) |

## Search palette (`search-and-menus.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| D1 | 640 wide, centred | Same, on the window; at 1,100 wide it overlaps the 288 sidebar by 58 | Fixed (the reference centres on the window) |
| D2 | Placeholder "Search or ask…" | Same | Fixed |
| D3 | Esc key chip in the input; input 53 high, 16 / 24 | No chip: a button that clears the words. The list's own field | Needs UI: a palette that says what is typed, so that Chat can look for it (`name-map.md`) |
| D4 | Rows 36 high, 16 px icon, meta such as "2h" on the right | Same: chat icon, and how long ago each chat was active, from its newest version | Fixed |
| D5 | Chats under "Recents", then "Actions" | Same | Fixed |
| D6 | New chat shows its shortcut | Same | Fixed |
| D7 | Typed query: results grouped "Chats" | Chats, Projects, Artifacts, Actions; a group with nothing is left out. A line under a chat's title where the words were said, and then every row is 52 high | Recorded (the design has no lines) |
| D8 | Footer hints as key chips plus label | "↑↓ Navigate", "↵ Open" as plain text | Fixed (words) / Needs UI: hints as key chips |
| D9 | Nothing selected until the person types or presses an arrow | Same | Fixed |
| D10 | No-results state not drawn | Only "New chat about" the words is left | Recorded |
| D11 | Tabs, filters, compose mode, groups by status | Left out | Accepted (version 1) |
| D13 | No find in a chat | A bar over the turns: a field, "2 of 5", previous, next, close; a line around the turn | Recorded (no design yet) |
| D12 | Radius 14, `shadow/2xl` | Theme radius and shadow | Accepted (tokens) |

## Menus (`sidebar.md` pinned item menu, `search-and-menus.md` menu)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| E1 | 220 wide | Same | Fixed |
| E2 | Open, Pin or Unpin, Rename, Delete, each with a 16 icon | Same | Fixed |
| E6 | No way to take a chat out | Copy as Markdown and Save as Markdown before Archive | Accepted (the version 1 plan asks for them) |
| E5 | No Archive | Archive between Rename and Delete; "Archived" and "Show more" end the sidebar's list | Accepted (the version 1 plan asks for them) |
| E3 | Delete in the destructive tone | Same | Fixed |
| E4 | Open in new tab, Add to project | "Move to project" with the projects beside it; no new tab | Accepted (version 1) |

## Home (`home.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| H1 | Greeting: four-point sparkle with a plus, display serif | The theme's sans, 34 / 42, regular; `Beacon`, a four-point star, at 32: the set has no sparkle with a plus (`Sparkles` draws a wand) | Follows the brand rule, not the reference: the serif is for long-form reading only / Accepted (closest icon in the set; another may be chosen) |
| H2 | Greeting names the person | No name on a live backend | Accepted (the window does not hand over the name) |
| H3 | Column: greeting, 20, composer, 20, a 28 footer; bottom padding 140 | Same; the footer keeps its 28 when empty | Fixed |
| H4 | 16 at each side on narrow windows | Same | Fixed |
| H5 | Footer padding 8 at the sides | Same | Fixed |
| H6 | Footer always names a model | No picker while the catalog is empty; "Models couldn't load." with Try again when listing failed | Fixed |
| H7 | Project, effort, mode and Apps in the footer; usage banner | Left out | Accepted (version 1) |

## Composer (`composer.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| K1 | 720 × 96; padding 14 / 12 / 10 / 16; 14 above a 32 toolbar | Isonomic UI's default size, which Chat Figma 0.1 draws (28 tools, 10 padding at the end) | Superseded |
| K2 | Send and stop: round 32, filled `gray/900` | Isonomic UI's default: a 28 rounded square, quiet grey while empty | Superseded |
| K3 | Empty shows voice; plus; context ring | No voice, no ring | Accepted (version 1) |
| K4 | The composer never turns blue: light 1 px border, focused or not | Isonomic UI's composer as it comes, its own focus ring (CHAT-29) | Superseded |
| K5 | Placeholders and disclaimer | Chat Figma 0.1's: "How can I help?", "Reply to Isonomic", and "Runs on this Mac. Isonomic can make mistakes, so check important answers." A hosted model's note takes the first sentence's place; a model not known yet gets neither | Superseded |
| K6 | Disclaimer: 12 / 16, muted | Set in Chat (`text_xs`, `muted_foreground`): Isonomic UI has no caption part. Ask: a caption or footnote text part | Needs UI |

## Model picker (`model-picker.md`, design B)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| M1 | Menu 380 wide | Same | Fixed |
| M2 | Menu header "Model" | Same | Fixed |
| M3 | Trigger is the model's name only | Isonomic UI's trigger as it comes; rows have no tile until the kit's tile letter meets contrast (isonomic-ui-kit #745) | Superseded |
| M4 | Trailing check slot; chosen row filled | Isonomic UI's picker rows as they come (CHAT-29) | Superseded |
| M5 | Rows 8 / 10 padding, 12 gap | Isonomic UI's row padding and gap (CHAT-29) | Superseded |
| M6 | No footer | Isonomic UI's footer as it comes (CHAT-29) | Superseded |
| M7 | Rows are named for assistive technology | List box options, named by model and note | Fixed |
| M8 | Taglines, ratings, settings | Two groups, On this computer and Hosted, with one line each: a state, that it runs here, or the provider it is sent to | Accepted (version 1: honest data only) |
| M9 | Choosing a model that is not installed installs it | Only Not installed asks the window; Downloading and Unavailable do nothing | Fixed |
| M10 | No search field | One past 10 models: a provider can list hundreds and the menu does not scroll (O35) | Needs UI |

## Empty and error states (`first-run-and-system-states.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| N1 | `EmptyState` 360 wide, padding 28 / 24, gap 8; tile 44, icon 22; text wraps at 300; primary button with an icon | Same, with the download icon | Fixed |
| N2 | Wording "Nothing here yet" | "Chat needs a model to answer" / "Install Medium" | Accepted (content) |
| N3 | After the button: not drawn | The button says "Downloading" and stands still; home leaves it the moment the model is ready | Fixed |
| N4 | Errors as a toast with Retry | In place: the sidebar foot, home's footer and the status bar, each with Try again; a failed save is a quiet line | Accepted (version 1 keeps errors where they happen) |
| N5 | Page not found | Not built; a deleted chat returns home | Accepted (no route reaches it) |

## Thread (`thread.md`, `thread-states.md`, `thread-states-part-2.md`, `message-content.md`)

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| T1 | Column min(720, width − 64); 32 above and below; 24 between turns | Same column; 16 between a turn's parts, as Chat Figma 0.1 draws | Superseded (gap) |
| T2 | Bubble 16 / 24, padding 16 / 10, wraps at 560; fill `gray/100`, radius 18 | Isonomic UI's muted bubble as it comes (14 text, its own padding, fill and radius), which Chat Figma 0.1 draws | Superseded |
| T3 | Hover row: 28 buttons, gap 2, hidden but keeping its space | Isonomic UI's buttons at their own size; it also shows while one of its buttons has focus. Chat Figma 0.1 has 16 from bubble to reply, which the kept space prevents. Ask: `Message` hover actions that take no room, or a slot beside the bubble | Needs UI |
| T4 | Hover row holds time, retry, edit, copy | Copy and Edit | Accepted (try again sits on the reply; turns carry no time) |
| T5 | One heading level, 18 / 28 | Isonomic UI's text view headings as they come | Superseded |
| T6 | Bullets: marker 4 in, text 21 in; numbers: marker 4 in, text 28 in; `gray/500` markers; text 16 / 24 | Isonomic UI's text view at its own size and list spacing, as Chat Figma 0.1 draws the prompt and reply alike; its serif face is the theme's to give | Superseded |
| T7 | Code block: no header, padding 14 / 12, radius 10 | The text view's fence with a copy button | Accepted (fences stay the text view's; isonomic-ui #375) |
| T8 | Reply actions: copy, read aloud, votes, retry, time; 28 buttons with 16 `gray/500` icons, 2 apart | Copy and Try again on Isonomic UI's action bar as it comes: its own sizes, look and pager (CHAT-29) | Superseded |
| T9 | Pager before the actions, 8 apart | Where Isonomic UI's bar puts it (CHAT-29) | Superseded |
| T10 | Retry is called as the app says ("Try again") | Same ("Try again", "Copy") | Fixed |
| T11 | Thinking row: orb, label, seconds, expands | Isonomic UI's thinking indicator; once words come, a light bulb with "Thought for N seconds" that opens to the reasoning. The time runs from the turn's start to the reply, so it includes writing; no running seconds while it thinks | Fixed (isonomic-ui `6e0c4a5`) / Accepted (no clock in the view yet for running seconds) |
| T12 | Stream cursor block | The text view's fade | Accepted |
| T13 | Stopped note in the reply | The last turn says it in the status bar with Continue; earlier turns keep the note | Accepted (the bar is the one stop and error bar) |
| T14 | Run status bar: Stop while running; Dismiss, Retry, Resume when stopped; Dismiss, Retry on an error; Steer | Isonomic UI's aligned run status bar at `66e93d3`. No bar while merely working, as Chat Figma 0.1 draws: the composer's Stop ends the reply (CHAT-06). It shows with Stop while a question or approval waits, and with the same buttons when a reply ends; cut short has Dismiss and Continue; Steer left out | Fixed / Accepted (no steering in version 1) |
| T15 | Edit box: input 16 / 24 at the padding edge; 34 high buttons; small shadow | Same (buttons 32: token) | Fixed |
| T16 | Composer dock 720, disclaimer 8 below, 12 bottom padding | Same | — |
| T17 | No way back to a waiting card scrolled away | The status bar has Show while one waits in the turn | Accepted (no design yet) |
| T18 | Queued messages: drag to order, one menu a row | Isonomic UI's tray: Send now, Edit and Remove on each row, no drag. One that may have gone already starts with "Not sent ·"; files show as their names after the words | Accepted (the kit's tray) |

## Settings and Projects (Settings › General is designed; the workers' dashboard has no design yet)

| # | Design | Built | Verdict |
| --- | --- | --- | --- |
| P1 | A project card with an icon of its own | Every card has the folder icon | Recorded (later) |
| P2 | A project's page has files, a folder, memory and scheduled rows beside its chats | Its instructions, and its files listed under their row | Recorded (the folder needs O40) |
| P3 | A project's page may set its model | Chats start on the model home shows | Recorded (later) |
| C1 | Worker states Queued, Running, Paused, Done, Failed | Isonomic UI's `MultiAgentDashboard`, in its own words: Working, Waiting, Paused, Failed, Done. A queued worker shows as Waiting with "Queued" first on its line; a worker that asks the person shows as Waiting | Needs UI (O23: caller words, a queued state) |
| C2 | Only the actions a source supports | The dashboard's buttons per state (pause, stop, open; resume), icon only. One the source does not take is refused in the source's words when pressed; Open on a worker with no transcript says so | Needs UI (O23: a caller-chosen action list) |
| C3 | Local or remote cell as its own mark | Written in the tile's task line ("engine · Remote: build-eu-1") | Recorded |
| C4 | Projects screen | Laid out with Isonomic UI's dashboard, tags and cards on theme tokens | Recorded |
| C5 | A worker's transcript | No frame; the conversation view read-only: no composer, approval cards without buttons, Back to projects above | Recorded (not designed yet) |
| C7 | Starting a worker | No frame; a card under the workspace's dashboard, opened from "New worker" beside its repositories: Repositories as checkboxes (one or more), Starts after as checkboxes of the workspace's workers not done (optional; shown when there are any), Runs on as a radio group, the brief as a textarea, Cancel and Start worker; a "Live" status badge above the workspaces while changes are followed | Recorded (not designed yet) |
| C8 | A worker that asks the person | No frame; its tile shows Waiting with "Asks you: …" in its line, and the tile's Open opens its transcript, read-only, with the question card above where the composer would be. The dashboard has no Answer button | Needs UI (O23) / Recorded (not designed yet) |
| C9 | A project's coordinator thread | No frame; "Coordinator thread" beside the workspace's repositories opens the conversation view, written in, with no model menu (the model is the coordinator's), "Back to projects" above and "Coordinator thread" as the header's title | Recorded (not designed yet) |
| C6 | A message that could not go out | No frame; the status bar's Stopped look with the notice and Dismiss, the words back in the composer | Recorded (not designed yet) |
| C10 | Delete all chats | No frame; a Chats page in Settings with one item, Delete all chats, and a destructive Delete all button (disabled with no chats). It asks with the same 440-wide dialog as one chat’s delete: "Delete all chats?", how many go, Cancel and Delete all | Recorded (not designed yet) |
| C11 | The assistant panel | No frame; a header with the title and two ghost icon buttons (new conversation, close) over the conversation view, at whatever width the app gives it | Recorded (not designed yet) |
| S1 | Settings sidebar 236 wide, pages with their icons, each group of settings on a filled card | Same: `Settings::sidebar_width`, `SettingPage::icon` (General, Inference, Chats), `GroupBoxVariant::Fill` | Fixed |
| S2 | "Settings" (16 / 24 semibold) above the sidebar's search; the search reads "Search" | No title; the search reads "Search..." | Needs UI (O26) |
| S9 | Instructions for every chat | No frame; a text box under Reasoning, its line saying when it counts and how long it is | Recorded (not designed yet) |
| S3 | Pages in labelled sections (Personal, Engine, Integrations, Coding) | Three pages, no sections | Needs UI (O26); Chat has three pages |
| S4 | The page is a centred column 720 wide, 40 from the top | The page fills the panel | Needs UI (O26) |
| S5 | Page title 24 / 32 semibold, no rule; group title 16 / 24 medium above its card | Page title at the body size over a rule; the one group has no title | Needs UI (O26) |
| S6 | A group has a fill and a border, radius 8; rows padded 12 / 16 with a line between them | Fill only; rows 16 apart without lines | Needs UI (O26) |
| S7 | The selected page is a white row with a border; others `gray/700` | The theme's selected fill | Needs UI (O26) / Accepted (token) |
| S8 | General holds permissions, folder, language, menu bar and more | Default model, Reasoning and the instructions: what version 1 has and the SDK carries. The same rows are Chat's page in the window's Settings; this page goes once the window draws that one. No Style until the SDK carries it (O25) | Accepted (version 1) |

## A reply's text

| # | Design | Built | Status |
| --- | --- | --- | --- |
| R1 | An image or a link of any kind in a reply | An image is left out, and a link that is not to the web or to mail is plain words: loading or opening them would reach outside at the model's word | Accepted (safety) |

Display widgets, ask widgets, artifacts and view previews: `design-diffs-widgets.md`.
