# Design differences: widgets, artifacts and previews

The rest of `design-diffs.md`, with the same verdicts.

## Display widgets (Session Lifecycle 0.2, "Display Widgets")

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| W1 | Widgets at full column width under the reply text of their step | Under the whole reply's words, in call order | Accepted (the turn keeps one text; per-step placement later) |
| W2 | Charts in black | Isonomic UI's first chart colour (green) | Recorded (tokens win until decided) |
| W3 | Table without a selection column | The sortable table's checkboxes show, doing nothing | Recorded (isonomic-ui #413) |
| W4 | Current step with its detail as a status line | The detail as the step's first sub-step | Recorded (isonomic-ui #428) |
| W5 | `show_cards`: title, subtitle, description and meta on each card | The result carousel: the subtitle (else the description) as its quieter line, the meta as its price; a picked card carries the "Chosen" badge | Recorded (isonomic-ui-kit #601; no design yet) |
| W6 | `show_recommendation`: its points and its own action label | The card's reason and "Accept …"; the points as a list under it; where it cannot be accepted, its text with an "Accepted" line | Recorded (isonomic-ui-kit #599; no design yet) |
| W7 | A batch of calls under one decision | The approval card with one line a call, not the confirmation card, which totals money | Recorded (no design yet) |

## Ask widgets and icons

| # | Design 0.2 | Built | Verdict |
| --- | --- | --- | --- |
| Q1 | Answered question: a two-line row, the question then the answer (`Ask/AnsweredRow`) | Isonomic UI's tool call row: question and answer on one line, in the row's mono face | Recorded (isonomic-ui #440) |
| P1 | Permission prompt for a tool kit's approval | Isonomic UI's permission prompt; an edit's change as an inline diff in its preview; the decided call's row says how long it was allowed | Fixed |
| P2 | A write row opens to its diff; a command row to its output | The row opens to the tool's result text | Recorded (isonomic-ui #474) |
| Q2 | Question card: Skip; multiple picks; no own-words field when the question wants none | Not now only; one pick; the field always shows | Recorded (isonomic-ui #425, #426) |
| I1 | The newly chosen icon set throughout (chosen 28 Nov) | Isonomic UI's current set, in Chat and inside every component | Recorded (isonomic-ui #436); Chat switches its own picks through `IconName` once it lands |

## Artifacts

| # | Design | Built | Verdict |
| --- | --- | --- | --- |
| K1 | The card stands under the reply | In the turn's rows, where the call is, with Open beside it | Recorded (a tool's result goes with its call) |
| K2 | The panel has full screen, and opens the text in another app | Neither | Recorded (Isonomic UI's panel has no full screen; no other app takes one yet) |
| K3 | Versions with their time | Their number and their note | Recorded (the panel's versions take no time) |
| K4 | A box to ask for a change to this artifact | The composer | Recorded (later) |
| K5 | A table to sort | Isonomic UI's sortable table, with checkboxes that do nothing | Recorded (as W3) |
| K6 | The panel is beside the chat | In a window too narrow for two panes, a sheet over it, 640 wide at most | Recorded (no design for a narrow window) |
| K7 | Edit in the panel's own row of actions | A button over the panel | Recorded (the panel takes no action of the app's) |
| K8 | A changed artifact while the person writes | Both texts, one over the other, with two buttons | Recorded (no design yet) |
| K9 | Artifacts: tabs All, Documents, Pages, Diagrams, Code | Tables in place of Diagrams, and Trash at the end | Recorded (Chat makes no diagrams yet) |
| K10 | A tile's picture of what is in it | Its first six lines, as text; a table's as commas | Recorded (nothing the model writes is run) |

## View previews (no design yet)

| # | Part | Built | Verdict |
| --- | --- | --- | --- |
| V1 | Frame | A bordered panel at the column's width: a header with the word Preview and the document's title, the live view up to 640 tall (it scrolls beyond), and a line under it for what the view was refused or got wrong | Accepted (no design yet) |
| V2 | Where | Under the turn's reply, where the turn that last wrote the document shows; no frame while its body is read | Accepted (no design yet) |
| V3 | Put away | Past four live previews in a conversation, the older ones show their title and a Show preview button | Accepted (no design yet) |
| V4 | Clock | The view's clock is in UTC | Accepted (the kit has no local time offset yet) |
