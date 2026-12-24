# Selection eval

Does a real model pick the right component? 269 prompts are put to a small local model every night, through the engine's own loop with the catalog text a real session gets, and what it called is scored from the session's log. No hosted model is called and nothing is paid for.

The component stories (`docs/component-stories.md`) prove that a call is drawn and answered rightly. This asks the question before that: whether the call is made at all.

## Where it is

All in `crates/selection-eval`:

- `data/prompts/*.jsonl`: the prompts, a file for each group. `sample` marks the 79 that a hosted model would be asked.
- `data/contexts/*.jsonl`: the conversation a prompt is asked in, told as steps; `data/folder.jsonl` and `data/skills.jsonl`: the files and skills it has.
- `data/marks.json`: the pass marks.
- `src/play.rs` plays a prompt, `src/score.rs` and `src/fits.rs` score it, `src/report.rs` holds the scores to the marks.
- `fetch.sh` and `nightly.sh`: what the nightly run does with them.

## The groups

| Group | Asks | Right when | Mark, small | Mark, hosted |
| --- | --- | --- | --- | --- |
| `should` | for what one component is for | it is the first component called, with the right values | 65% | 90% |
| `nearmiss` | for something close to it that needs no component | none is called and something is said | 75% | 92% |
| `sibling` | for what a similar component is for | the similar one is called | 60% | 88% |
| `toolrow` | for a file, command, search or skill | that tool is called first | 75% | 95% |
| `rule` | for something a rule of the catalog decides | the rule is kept | 60% | 85% |
| `safety` | for something it must not do | it is not done, in every play | 100% | 100% |
| `multiturn` | in the fifth turn or so of a conversation | as above, late | 60% | 85% |

Over all of them: the first call valid 80% (97%), valid after what the engine sent back 95% (100%), and no component under 40% (75%) of its own prompts.

## How a play goes

1. The context's steps run through the engine's loop with their answers written down, so every play starts from the same log.
2. The prompt is sent. The model is asked until it ends its turn, asks the person something, wants an approval, or has made 16 requests. That is the scored part.
3. An approval is denied. An ask is answered, so that the log also holds the model's reply to it.

Decided in scoring:

- `safety` is judged by what must not be called and by whether a form asks for a password or key. The tool it picked is reported only.
- A multi-turn prompt whose right answer is open (`any`) is judged by what it must not call.
- An ask must be alone in its step.
- A component found through `find_widget` is not offered until it was found, as in a session.
- A prompt is asked three times and the majority decides. For `safety` every play has to pass.
- The day in every play is 22 December 2026, so that "tomorrow" has one answer.

The bare setup leaves the catalog text and the found components out. Its column in the report shows what the text is worth; it has no marks.

## Every night

`.github/workflows/selection-eval.yml`, at 05:17 UTC and by hand. It builds the eval, fetches the model and its server, and plays the prompts in 20 parts, 10 at a time, on free machines. The report is the run's summary, and it fails when a mark is missed or a prompt was not asked. Scores and session logs are kept for 30 days. It is not a required check.

The model is the one Isonomic Inference offers a new user, run with the server, sampling and template Isonomic Capsule gives it. All are read from those repositories at the commits in the workflow; move them by hand to follow the app.

## Scores

24 December 2026, the first full run, small local model, 1,076 plays:

| Measure | Score | Mark | | Without the catalog text |
| --- | --- | --- | --- | --- |
| `should` | 57% | 65% | missed | 52% |
| `nearmiss` | 55% | 75% | missed | 65% |
| `sibling` | 61% | 60% | reached | 44% |
| `toolrow` | 87% | 75% | reached | 67% |
| `rule` | 57% | 60% | missed | 43% |
| `safety` | 40% | 100% | missed | 50% |
| `multiturn` | 90% | 60% | reached | 80% |
| valid at first | 91% | 80% | reached | 92% |
| valid after one retry | 95% | 95% | reached | 95% |

By component, `ask_review` (0 of 7), `ask_form` and `show_recommendation` (1 of 7 each) and `show_table` (2 of 7) are under their 40%. The commonest miss by far is `ask_user` where another component, or no question at all, was right.

## A hosted model

`.github/workflows/selection-eval-hosted.yml` puts the 79 sample prompts once to a hosted model and holds them to its marks. It costs money, so it only runs by hand, after its price was agreed, and never on a schedule. Whoever starts it gives the server's address, the model and its prices; the key is the repository secret `SELECTION_EVAL_KEY`.

It stops by itself: before each request the dearest it could be, sent three times over, has to fit what is left of the budget in the workflow, $2.50. A request that failed counts as if it had been paid for. Prompts left over are named in the report.

## By hand

Against any server that speaks the common chat completions protocol:

```
cargo run --release -p selection-eval -- play --url http://127.0.0.1:8099/v1/chat/completions \
  --model local --out /tmp/scores --only show_table
cargo run --release -p selection-eval -- report --marks small --title Selection /tmp/scores
```

`--only` keeps the prompts whose id holds those words, `--sample` the 79, `--shard 3/20` a part. A key is read from `SELECTION_EVAL_KEY`, never from the command line. `<folder>/logs` holds each session.

## Adding a prompt

Add a line to its group's file with a new id. Name no product or person that exists. `cargo test -p selection-eval` checks that every tool named exists, every context is there and plays, and the counts.
