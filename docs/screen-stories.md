# Screen stories

Every screen of Chat, in every state it can be in, opened at seven window sizes and checked without anyone looking. `crates/chat/tests/screen_stories.rs` plays them headless: no model, no network, no screen.

```sh
cargo test -p isonomic-chat --all-features --test screen_stories
SCREEN_ROWS=W3,W6 SCREEN=settings cargo test -p isonomic-chat --all-features --test screen_stories
```

`SCREEN_ROWS` names the sizes, `SCREEN` keeps the screens whose id holds those words. The run's table is `target/qa/screens.tsv`.

## What is listed

`qa/inventory/chat.yaml` has one line for each screen and state: its id, the page of `docs/design/v0.2/screens` it is drawn on, and `not_here` with a reason where this kind of test cannot reach it. The run fails when a line has no story, a story has no line, a design page has no line, or a component of the catalog has none. A new screen therefore needs a line there and a state in `screen_stories/states.rs`.

## The sizes

| Row | Window | Text | Theme | When |
| --- | --- | --- | --- | --- |
| W1 | 1440 × 900 | 16 | light | every pull request |
| W2 | 900 × 700 | 16 | dark | every pull request |
| W3 | 800 × 600 | 24 | light | every night |
| W4 | 1920 × 1200 | 16 | dark | every week |
| W5 | 3440 × 1440 | 16 | light | every week |
| W6 | 720 × 900 | 24 | dark | every week |
| W7 | 1440 × 900 | 13 | light | every week |

## What is checked

The story opens the screen, works an open menu or list with the arrow keys, goes round with Tab, then scrolls each column from top to bottom. At each stop:

- `named`: every control has a name.
- `identified`: every control has an id no other on the screen has, so a UI test can find it. Tabs and round choices may have their number.
- `has_a_role`: what shows the hand over it says what it is.
- `inside_the_window`: no control and no text runs past the side of the window.
- `no_cut_text`: no words are cut, unless they end in an ellipsis.
- `contrast`: words stand out from what is behind them by 4.5, or 3 from 24 pixels up. Controls that are off and the hint of an empty field are let off.
- `reachable`: Tab or the arrow keys reach every control on show, and Tab comes round again.

A screen too long to go through, such as a thousand chats, is looked at for a few stops only.

## What it cannot see

- Test windows always have two device pixels to one, so sizes on a plain display are not covered.
- Letters have about the width of the app's own font, not exactly. A line that only just fits may be judged wrong either way.
- Pictures, icons and shadows are not compared. `screenshots.rs` draws those for a person to look at.
- It is the Chat pane by itself. Chat inside the Desktop app is Desktop's to run.

## Known faults

`qa/inventory/chat-known.yaml` lists the faults on file, each with its issue. A fault it covers does not fail the run. When none of what an entry covers fails any more, the run says to take it off.

## After each merge, and every week

`mac.yml` runs every test on both kinds of Mac after each merge. `slow.yml` plays W3 and the stress suite in full (`docs/stress-report.md`), also on Macs after each merge. `weekly.yml` plays W4 to W7 and measures speed on macOS (`crates/conversation-ui/tests/perf.rs`). Both publish their tables in the run's summary, both can be started by hand, and neither is a required check.

The speed run holds each measure to the number kept in `qa/perf/macos.tsv`: a fifth slower fails. It says when one is over its budget but does not fail for it, because the budgets are the reference Mac's. The machines differ by about a third from run to run: opening the long thread took 381 ms, then 282 (budget 300), and the slowest frame scrolling it 18.3 ms, then 14.4 (budget 16.7). The slower run is the one kept, so that a slow machine alone does not fail the gate; it therefore sees a change of a half or more, and not every fifth. To keep new numbers, after a change that is meant to cost time, copy the run's `perf.tsv` there in the same pull request. The machines are shared, so it measures five times and takes the middle. The reference Mac's numbers, still to be taken, decide whether the budgets hold.
