# Progress

Newest first. Updated with each change, so the work can be picked up from this repository alone. Detail is in `status.md`.

## 2026-12-23 · Every screen at every size

| Task | Where | State |
| --- | --- | --- |
| Every screen and state listed, each with a story played at seven sizes | `docs/screen-stories.md`, `qa/inventory` | done; three sizes on every pull request, the small window with large text among them |
| Every test and the stress suite on Macs after each merge; four more sizes and speed on macOS every week | `mac.yml`, `slow.yml`, `weekly.yml` | done; the kept speed numbers come from the first run |
| Chat in the desktop app, on its real engine and a small model, every night on Macs | `qa/in-app`, `in-app.yml` | done: a quit, a forced end, a question, ten replies at once |
| A session of about five hours in the app, every week on Macs | `qa/in-app`, `long-session.yml` | written; its first numbers are to come |
| An issue beside every known gap of the component stories, held by a test | `docs/component-stories.md` | done |
| What the screens showed in the kit | isonomic-ui-kit #616 to #623 | filed |
| Chat's half of the first flows inside Desktop | Desktop's stories | next |

## 2026-12-23 · Hosted models beside local ones

| Task | Where | State |
| --- | --- | --- |
| Chat may use the hosted models of a provider the person connected | `crates/chat`, `SdkHost` | done |
| A hosted and a local model asked on a real engine | `docs/real-engine-run.md`, `providers::*` | done against a stand-in provider; a real one waits on its key |
| Chat's own window opened while a real engine restarts, by an orderly stop and by a kill | `chat/tests/restart_engine.rs` | done |
| A model picker that scrolls | isonomic-ui-kit #614 (O35) | filed |

## 2026-12-23 · Agentic components, tested

| Task | Where | State |
| --- | --- | --- |
| The components text and actions through `SdkHost`, the dock's pointer, the plain review card | the kit, `SdkHost` | done |
| Every component story run on each pull request | `docs/component-stories.md` | done: 1,350 stories, 18 known gaps |
| 269 prompts put to a small local model every night, held to pass marks | `docs/selection-eval.md` | done; not a required check |
| Recorded replays of real model sessions | `docs/component-stories.md` | done; 12 of 59 wait for a recording |
| `find_widget`, `ask_amount` in the chat preset | `docs/requests.md` O30 | waiting |
| Tokens on answers and actions, and a way to mint them | `docs/requests.md` O33 | waiting |

## 2026-12-14 · Typed and batch approvals, streamed calls, the widget tier and tokens

| Task | Where | State |
| --- | --- | --- |
| The typed confirm dialog, one card for a batch, `show_cards`, `show_recommendation`, `ask_review`, calls drawn while written, tokens on answers and actions | the kit | done; the harness schema at `beefcda`, `UI_REF` at `7c2f54f` |
| The SDK at harness `beefcda`, carrying the tokens on `tools.result` and `sessions.send` and `batch` in `components` | `docs/requests.md` O33 | to file; until then `SdkHost` sends no token and offers no action |
| The recommendation card read-only, a review card for any draft, the carousel's description and chosen card | isonomic-ui-kit #599, #600, #601 (O34) | filed |
| The component catalog on `sessions.create` | isonomic-sdk #162 | done |

## 2026-12-13 · Registries and zones

| Task | Where | State |
| --- | --- | --- |
| `Placement`, `Zones` and the resolver; instance states; `AskRegistry` with `ask_amount`; `GateRegistry`; tool surfaces with a detail; the second pane as the panel and a sheet when narrow | the kit, `crates/chat` `shell/zones.rs` | done |
| The components text built and put on a new session behind `takes_components` | the kit | done; off until the SDK's `sessions.create` takes it |
| `components` on `sessions.create`, the ask cap at 5 with `ask_amount` in the chat preset, per-turn limits, a moved-on answer to a question | `docs/requests.md` O30 | to file |
| Read-only answered cards, expired and withdrawn notes, placeholders at final size | `docs/requests.md` O31 | to file |
| The conversation tier of the Views catalog and a forwarding view host | `docs/requests.md` O32 | to file |

## 2026-12-13 · Where Chat stands, and what is left

The platform pins are at their latest (SDK `743bdb1`, Isonomic UI Kit `7c2f54f`, editor 1.0.0, harness `beefcda` as the SDK pins it, Views `v1.0.0-rc.6`). The ask tools (#71) and skill rows (#70) are in. Detail in `status.md`.

| Task | Where | State |
| --- | --- | --- |
| Pins at their latest; the ask tools' cards with Skip; skill rows; the known-failure marks of isonomic-capsule #117 and #118 removed | this change | done |
| Run every scenario on a real engine again, the ask tools' new ones too, and update the run's tables | `docs/real-engine-run.md` | next |
| Views past `v1.0.0-rc.6` (a request refused as one too many waiting is cancelled with the host): moves with its next release | Views | waiting |
| A view document from an engine: none writes one yet, so previews run against the scripted host; variants of a view wait on an ask the engine does not offer; views draw once their call ends; the clock is in UTC | the engine | waiting |
| A lost `turn.end` on the last turn leaves it running; a gap reported late may mark a prompt just sent as incomplete | the event log | known limit |
| A period's earliest and latest dates; answered and moved-on states on the ask cards | Isonomic UI Kit's period picker and cards (O31) | waiting |
| The 10 features with no test (drawn only) | `docs/feature-coverage.md` | open (UI polish) |
| The reference Mac's performance numbers | the reference Intel Mac | waiting |
| Remote models; connections that need an account | the engine; accounts | waiting |

## 2026-12-07 · Chat's features on a real engine

| Task | Where | State |
| --- | --- | --- |
| Every end-to-end scenario on a real engine, every catalogue chat model, four local tool servers, restarts and crashes: 61 of 66 features pass, 26 of 30 models answer | `docs/real-engine-run.md` | done |
| New scenarios: model installs, local tool servers, chats at once, a model server that dies | `crates/conversation-sdk/tests/features` | committed |
| 135 features listed (10 new) | `docs/feature-coverage.md` | committed |
| New engine faults filed | isonomic-capsule #117, #118, #119, #121; isonomic-harness #85; isonomic-inference #57 | open |
| The five failures marked known, each with its issue: they pass on a real engine while the fault stands and fail once it is fixed | `docs/real-engine-run.md`, Known failures | done |
| When #117 and #118 are fixed and the pin moves: run `approvals` and `asks` on a real engine again and remove their marks | `docs/real-engine-run.md` | waiting |
| Remote models; connections that need an account; the reference Intel Mac | `docs/real-engine-run.md`, What could not run here | waiting |

## 2026-12-07 · Builds of every merge

| Task | Where | State |
| --- | --- | --- |
| Builds of every merge for macOS (Apple silicon and Intel), Linux and Windows, not published | `.github/workflows/build.yml` | committed; the first run on main follows the merge |

## 2026-12-07 · Feature coverage, end to end

| Task | Where | State |
| --- | --- | --- |
| Every Chat feature listed with what covers it: 125 features, 64 end to end on the in-memory engine, 5 more written for a real engine only, 37 by view tests, 10 with no test, 9 not offered on a backend | `docs/feature-coverage.md` | committed |
| A feature suite through `SdkHost` and `Thread`: sessions, turns, versions, approvals, questions, models, the request context, recovery, connections. In every workspace run on the in-memory engine; on a real engine with `ISONOMIC_ENGINE_SOCKET` | `crates/conversation-sdk/tests/features` | committed |
| Chat's pins and settings through the SDK's `sql` interface, on a real database when given | `crates/chat/tests/store_engine.rs` | committed |
| A run on a real engine, every catalogue chat model and the connections | `docs/real-engine-run.md` | done (2026-12-07) |
| The stress suite: built and linted with the workspace, run with `ISONOMIC_STRESS=1`; memory scenarios wait for each turn and fail on an unreadable resident size; the preset is a parameter | `crates/conversation-sdk/tests/stress` | committed |
| The 10 features with no test (all drawn only: the running dot, untitled rows, copy buttons and the like) | `docs/feature-coverage.md` | open (UI work on hold) |

## 2026-12-06 · The stress suite and its report

| Task | Where | State |
| --- | --- | --- |
| A stress suite for what Chat stands on, through the kit's host: long threads, sessions and turns at once, stops, reconnects and restarts, large payloads, tools and approvals, errors and timeouts, memory. Opt-in (`ISONOMIC_STRESS=1`) | `test/stress-platform` (`crates/conversation-sdk/tests/stress`) | committed |
| The report: 14 breakages with severity, repro, owner and fix; what holds | `docs/stress-report.md` | committed |
| The breakages, filed | isonomic-sdk #78 to #83, isonomic-harness #74 to #81 | open |
| The model service under load (needs an engine and a model on a machine) | `docs/stress-report.md`, isonomic-inference | not reached |
| When a breakage is fixed and the pin moves: drop that test's `#[ignore]` | `crates/conversation-sdk/tests/stress` | waiting |

## 2026-12-06 · The two-pane shell

| Task | Where | State |
| --- | --- | --- |
| The shell as a bar, a rail and two panels: the sidebar (236) joined to the conversation, a second pane beside it, Settings on the rail, the chat's title and menu in the bar | `feat/two-pane-shell` (`shell/panes.rs`, `bar.rs`, `rail.rs`, `sidebar.rs`) | committed |
| Isonomic UI at main (`UI_REF` `99445bd`); `Cargo.lock` unchanged | `feat/two-pane-shell` | committed |
| The second pane's content, tabs as tiles, the composer's tray, the rail's foot | O28 (isonomic-ui), O29 (isonomic-sdk) | to file |

## 2026-12-06 · The version 1 batch

| Task | Where | State |
| --- | --- | --- |
| The six branches below and the audit, merged together with main; conflicts and findings fixed | `task/push-v1-batch` | committed; one pull request |
| Gap 18: the performance gate's measures (`conversation-ui/tests/perf.rs`); waiting updates folded in together | `task/push-v1-batch` | done here; the reference Mac's numbers to come |
| The reference Mac's numbers: run `PERF_GATE=1 cargo test -p conversation-ui --release --features test-support --test perf` on the 2020 13-inch reference Intel Mac and record the four `perf:` lines | the reference Intel Mac | waiting |
| Gaps 1–4 (O22, O24), 11–16 | other repositories first | waiting |
| Gap 9 (text attachments) | `feat/files` | done; PDFs and pictures wait for the engine |
| Gap 19: Settings compared with its new frame (design-diffs S1 to S8); Projects and the new worker form still have none | the design | part done; the rest waiting |
| Second round: Isonomic UI at main through `UI_REF` (`07898bc`), workers on `MultiAgentDashboard`, no Style setting, deletes of unnamed chats, pins after a refused delete all, every row measured on a display change | `task/push-v1-batch` | committed |
| To file: O23 (dashboard words and actions), O26 (Settings as designed) on isonomic-ui; O25 (response style), O27 (move `UI_REF`, then delete Chat's own) on isonomic-sdk | `docs/requests.md` | to file |
| Next here, needing nobody: the architecture notes' F2, F4, F9 | the architecture documentation, kept outside this repository (#83) | next |

## 2026-12-05 · The coordinator's thread

| Task | Where | State |
| --- | --- | --- |
| A project's coordinator thread (W8): `Workspace::thread`, the kit's button and event, Chat's route, the demo's coordinator | `feat/agents-chat-next` | committed, not pushed |
| `thread` per workspace on the SDK (O22) | agents, SDK | to file |
| Fallback order per picker entry and registered models (W2) | after the SDK carries routes (O22) | waiting |
| Gallery images of the workers view from recorded fixtures (W8) | kit gallery | next |

## 2026-12-05 · Architecture notes

| Task | Where | State |
| --- | --- | --- |
| Architecture notes: boundaries, data flow, risks, ranked performance and simplification work, follow-ups F1–F14 | kept outside this repository since #83 | committed |
| The 2026-12-04 branches below | #73, #74, #76, #77 | merged |

## 2026-12-05 · Delete all chats (gap 7, story 12)

| Task | Where | State |
| --- | --- | --- |
| Settings › Chats › Delete all, asking first; the host archives every chat (`archive_many`), the store clears every pin | `feat/delete-all-chats` | committed, not pushed |

## 2026-12-05 · Projects: words, actions, several repositories

| Task | Where | State |
| --- | --- | --- |
| Gap 5: status words per state, only the actions a source takes per tile, Answer for a worker that asks (design-diffs C1, C2, C8), on a placeholder board of Isonomic UI components until O23 | `feat/dashboard-states` | committed, not pushed |
| Gap 17: the new-worker form takes several repositories and the workers to start after (`WorkerBrief::repositories`, `after`) | `feat/dashboard-states` | committed, not pushed; the real source follows O22 |

## 2026-12-05 · Settings › General and the turn context (gaps 6 and 8)

| Task | Where | State |
| --- | --- | --- |
| Settings › General: default model, reasoning display, style, location opt-in, kept in Chat's store | `feat/general-settings` | committed, not pushed |
| The turn context: the location opt-in sent at `sessions.create`; style, date and language left as TODOs | `feat/general-settings` | committed, not pushed |
| Style in replies; changing a chat's opt-in after it starts (O25) | SDK, engine | to file |

## 2026-12-04 · Settings › Inference and Projects

| Task | Where | State |
| --- | --- | --- |
| Inference endpoints and the coordinator's view, in the kit; Chat's Settings and Projects | `feat/inference-settings-and-projects` | committed, not pushed |
| Follow-ups: unsent message returned, field labels, read-only transcripts, workers redraw | `feat/agents-followups` (on the branch above) | committed, not pushed |
| Fixes (blank keys, stale stored secrets, old source's transcript, returned words in read-only views); New worker from a project; live worker status | `feat/new-worker-flow` (on `feat/agents-followups`) | committed, not pushed |
| Fixes (read-only Try again, no edits while starting, coalesced reads); a worker's questions answered from its transcript | `feat/coordinator-chat` (on `feat/new-worker-flow`) | committed, not pushed |
| Real sources (O22, now with `coordinator.start` and `coordinator.changes`): the engine has the coordinator and gateway settings in-process only; the SDK calls come first | agents, SDK | to file |
| Dashboard words and actions (O23) | isonomic-ui | to file |

## 2026-11-28 · Display widgets and live approvals

| Task | Where | State |
| --- | --- | --- |
| Display widgets (#51) and approvals asking inside the click | #66 | merged |
| Ask widgets (#65) part 1, `ask_user` | #67 | merged |
| Tool bindings in the kit (#57) | #68 | merged |
| Scoped approvals, write rows (#58, part 1) | #69 | open |
| Ask widgets (#65) part 2 | after harness #57 and isonomic-ui #425, #426 | waiting |
| Display and ask widgets in-thread, Milestone 0 flows wired, the icon set | — | done |

## 2026-11-27 · The gallery, after the launch decisions

**Where the work is**

| Task | Where | State |
| --- | --- | --- |
| Launch decisions (#49) | issue | closed: every decision carried out |
| The kit's gallery, the fixture player, the boundary and product-term checks | `kit-gallery` pull request | open |
| Approvals live in the window | isonomic-sdk #64 (O20) | waiting on the SDK |
| Ask widgets (questions, choices) | spec, then the kit | next |
| Tool bindings in the kit (#57) | after harness #50 brings `kits-files-read` | next |
| Display widgets (#51) | after the harness display specs and fixture merge | queued |

**Building from source**

- Check out isonomic-sdk next to this repository at `SDK_REF`, and isonomic-ui at this repository's `UI_REF` (the SDK's, once this one is gone; O27). The harness comes by git over SSH; with HTTPS only, point `ssh://git@github.com/` at `https://github.com/` with git's `insteadOf` and set `CARGO_NET_GIT_FETCH_WITH_CLI=true`.
- Linux needs the xkbcommon development libraries to link, and a Vulkan driver (a software one works) for the gallery and Chat's screenshots.
- The gallery: `cargo test -p conversation-ui --features test-support --test gallery`. Chat's screens: `cargo test -p isonomic-chat --features test-support --test screenshots`.
