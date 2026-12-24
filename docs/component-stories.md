# Component stories

Every case of every entry in the component catalog (`conversation_model::CATALOG`), told as a short story and played on each pull request with no model. 1,409 stories, about 20 seconds. 59 of them are of sessions recorded from a real model.

```
cargo test -p conversation-ui --all-features --test stories
STORY=show_table.val cargo test -p conversation-ui --all-features --test stories -- --nocapture
```

`STORY` keeps the stories whose id holds those words. `--nocapture` also prints why each known gap fails.

## Where they are

All under `crates/conversation-ui/tests`:

- `stories/cases/*.jsonl`: the stories, one a line, a file or more for each entry.
- `stories/recordings/*.jsonl`: sessions recorded from a real model, for the stories in `cases/recorded-*.jsonl`.
- `stories/inputs.json`: one valid input of each component, which the stories change.
- `stories.rs`: reads and plays them, in eight parts side by side.
- `stories/steps.rs`, `stories/checks.rs`: what a step does, and what it checks.
- `stories/log.rs`: a session's log in short form. `stories/stage.rs`: the window a story plays in.
- `stories/rules.rs`: what holds for every component at once, with inputs made from the schemas (`stories/made.rs`).

## What a story is

```json
{"id":"au.show_table.unk.01","title":"…","do":[["reply","Here.",[["show","show_table","$show_table"]]],["send","Go"],["shows","widget:0"]]}
```

The id is `au.<entry>.<kind>.<number>`. The kinds: `val` valid input, `bad` malformed, `part` still arriving, `unk` unknown to one side, `ret` what the person does and what goes back, `deny` never read as a yes, `time` no answer in time, `fall` fallback and limits, `place` where it goes, `a11y` names and focus, `pers` restarts. `_global` holds the rules across entries.

Each story is exactly one of:

| Field | Means | Stories |
| --- | --- | --- |
| `do` | Its steps are played here | 1,253 |
| `see` | A test elsewhere proves it; that the test exists is checked | 70 |
| `not_here` | Why it cannot be tested without a model, an engine or a person | 86 |

A `gap` beside `do` names something known not to work. The story is played and has to fail; once it holds, the run says to take the mark off. Beside it `issue` says where it is on file, as `repository#number`; a gap without one fails the run.

## Recorded sessions

`rec.<entry>.<number>` opens a session that a small local model made in the prompt test (`docs/selection-eval.md`) and checks that each turn is drawn as its log has it, then once more after the conversation was reopened. `.01` is a first valid call, `.02` one that was refused and put right, `.03` what the model did next, and `rec.multiturn` whole conversations. Only the last turn is the model's own; those before it are the prompt's written context.

47 have a recording. For 12 no model did it yet, most often a refused call put right; they say so in `not_here`.

A recording is a log from the test's `logs` folder without its `system` events, its `stream` pieces and the tools of each step, numbered again. It is otherwise as the model wrote it, so one that names a real product or person is not used.

## Known gaps

| Stories | What is wrong | Issue |
| --- | --- | --- |
| `ask_user.val.06`, `ask_user.val.07` | A question's `multiple` and `free_text` are ignored: one choice only, and always a field for other words | isonomic-chat#131 |
| `ask_user.deny.02` | The log says only that a question was skipped, so one the person wrote past reads as skipped after it settles | isonomic-harness#172 |
| `show_*.fall.03`, `_global.multi.07` | A call over the limit with no words of its own shows a generic block, not nothing | isonomic-chat#132 |
| `show_chart.a11y.05` | The chart has no name or description for a screen reader | isonomic-ui-kit#628 |
| `approval_card.val.04`, `permission_prompt.val.04` | The card does not say that a call cannot be undone | isonomic-chat#133 |
| `permission_prompt.val.03` | Allow can be pressed before the end of a long preview was seen | isonomic-ui-kit#624 |
| `approval_card.deny.03`, `permission_prompt.deny.03` | The card keeps its buttons in a read-only view; they decide nothing | isonomic-ui-kit#625 |
| `ask_decisions.a11y.06` | A decision's buttons are named without what they decide | isonomic-ui-kit#626 |
| `markdown.bad.02` | HTML in a reply is left out rather than shown as text; nothing runs or is fetched | isonomic-ui-kit#627 |

`show_recommendation` also takes an `action`, the words for its button, which the card does not use: the button says Accept and the title. No story asks for it yet.

## Adding one

Add a line with a new id to the entry's file, or a new file once it nears 20 KB. A new catalog entry fails the run until it has a story. Words a plain Isonomic UI card paints are not visible to a test, only its text views, labels and names; check what the conversation holds instead (`prompted`, `summary`, `output`).
