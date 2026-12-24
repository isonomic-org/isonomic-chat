# Feature coverage

Every Chat feature, down to the smallest, and what covers it. The list comes from the code (`crates/chat`, the kit crates), `docs/spec.md` and its stories. Each scenario names the ids it covers in its doc comment.

## How to read it

- **e2e**: a scenario drives it through the kit's host (`SdkHost`) and model (`Thread`), the SDK's client and protocol, to an engine's session host and models: in every workspace test run on the in-memory engine, and on a real engine when one is given.
- **e2e-mem**: the same, but its scenario needs what only the in-memory engine gives: a scripted model (a refusal, an output cut, reasoning), or a clock moved by hand. On a real engine it says it was skipped.
- **e2e-real**: written to run on a real engine only (its catalogue, its connections, its restart, its database); on the in-memory engine it says it was skipped.
- **view**: no engine call of its own, or one behind a source no backend offers yet; covered by the view and shell tests named.
- **none**: no test yet.
- **n/a**: not offered on a backend yet (no engine call carries it); tested on its example source only.

Places: a bare `module::scenario` is in `crates/conversation-sdk/tests/features`; `store` is `crates/chat/tests/store_engine.rs`, `stress` is `crates/conversation-sdk/tests/stress`, `sdk` is `crates/conversation-sdk/tests`, `chat` is `crates/chat/tests`, `ui` is `crates/conversation-ui/tests`, `model` is `crates/conversation-model` and `host` is `crates/conversation-host`.

## Summary

| | Features |
| --- | --- |
| Listed | 180 |
| End to end, run here on the in-memory engine (e2e, e2e-mem) | 86 |
| End to end, written for a real engine only (e2e-real) | 15 |
| View and shell tests only (view) | 59 |
| No test (none) | 10 |
| Not offered on a backend (n/a) | 10 |

End to end through the SDK: 101 of the 170 features offered on a backend have a scenario; 86 of them run in every workspace test run, on the in-memory engine. With the view tests, 160 of 180 features are covered by a test.

On a real engine (2026-12-07, `docs/real-engine-run.md`): the 66 e2e and e2e-real features ran, and **61 passed**. The 5 that failed were engine faults: `approvals.allow` (isonomic-capsule #117) and the four `asks.*` (isonomic-capsule #118). Both are fixed on the engine's `main`, and their known-failure marks are gone (2026-12-13): the next real-engine run checks them as usual. The e2e-mem features need a scripted model and ran in memory only.

## The features

The tables, one row per feature, are in two parts:

- `docs/feature-coverage/conversation.md`: sessions and the sidebar, Home and the composer, the thread, artifacts.
- `docs/feature-coverage/app.md`: models, Settings, Projects, the shell and keys, persistence and restarts, tool server connections.

## Running on a real engine

How to run the scenarios on a real engine, and what the last run found: `docs/real-engine-run.md`.

## Known breakages

Under load: `docs/stress-report.md`. On a real engine: `docs/real-engine-run.md`. Each has its issue.
