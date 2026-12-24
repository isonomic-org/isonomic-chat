# Chat's features on a real engine

Every end-to-end scenario of `docs/feature-coverage.md`, run through the kit's host and the SDK's client against a real engine: its session host, its database, its model service with every chat model of the catalogue, and tool server connections. The run of 2026-12-07 is below; how to run it again is at the end.

## 2026-12-24: the engine's window socket, and questions nobody answered

On isonomic-capsule `main` at `7cd5c98`, SDK `7f50671`, on Linux x86-64 with the catalogue's 2B model.

- **The socket:** the engine takes the window's token on `run/window.sock` alone, so `ISONOMIC_ENGINE_SOCKET` names that one. On `run/engine.sock` a call without an app's token is refused.
- **Passed:** the store, Chat's window across a restart, and the feature scenarios. `connectors::every_ready_connection_is_listed_and_read_without_asking` was not run: no tool server was connected.
- **Fixed in the scenarios:** a model may ask the person one more question, and four scenarios could wait for an answer nobody gave. They skip it now (`Rig::finish`). The chats asked at once each repeat a number of their own, and no reply or question may show another's. With six chats 4 runs of 5 passed, and the one with 24. In the fifth a chat answered with words in place of its number: the small model still does that at times, and it fails the scenario.
- **A fresh Capsule for the store:** each run leaves 500 artifacts, so after several runs the list goes past its time limit.

## 2026-12-23: a small run, and Chat's window across a restart

On isonomic-capsule `main` at `f173705` (0.9.0), on Linux x86-64 with no graphics processor, with the catalogue's two smallest chat models. It covers a part of the features, so the tables below stay those of 2026-12-07.

- **Local and hosted, both answered** (`providers::*`): a model on the computer, and one reached as a hosted model through a connected provider. The provider was a stand-in on the same machine, speaking the hosted protocol with a key: this proves the connection, the listing, the turn and the removal, not any provider's own service. A real provider has still to be run.
- **Chat's own window across a restart** (`chat/tests/restart_engine.rs`, new): a chat answered and pinned, Chat opened again while the engine was away, and the chat, its history, its pin, the settings and the models back with nobody asking. Passed after an orderly stop and after `SIGKILL`. `recovery::*` passed both ways too.
- **The marks removed for isonomic-capsule #117 and #118 hold:** `approvals::*`, `asks::*` and the ask tools (`ask_tools::*`, their first real run) pass, as do `sessions::*`, `models::*`, `load::*`, `context::*`, `socket::*`, `versions::*` and the store's.
- **Small models vary.** Five scenarios that need a tool call or a question failed at least once, mostly on the smallest model, which answered in text or asked twice, and passed when run again. A model may also ask the person something back; the plain-turn helper now skips that question instead of waiting for ever.
- **Not run:** `connectors::*` and `servers::*` with a tool server, `install`, the whole catalogue, and the model server killed mid-reply.

## What ran

- **The engine**, built from isonomic-capsule `main` at `773817d` (0.9.0), with isonomic-inference at its pin `6f71866` and the SDK at the engine's pin `acacbbb`. Profile `high`, on a scratch Capsule.
- **Its bundled services**, for Linux arm64: the database (18.4), the cache (9.1.1), the vector database (1.20.1) and the model server (b12387), at the versions the engine pins (isonomic-capsule #111).
- **The machine:** 16 processor cores, 61 GB of memory, no graphics processor. Times below are for that machine, not the reference Intel Mac.
- **Models:** all 30 chat models of the catalogue, installed one at a time through `models.download`, each asked one question and removed again; the three smallest were kept for the rest of the run.
- **Tool servers:** four local servers added through `connections.add`: a file server on a scratch folder (14 tools), a memory graph (9), a protocol test server (13) and a step-by-step reasoning server (1).
- **Restarts:** an orderly stop and start, and the engine killed outright (`SIGKILL`) and started again; the model server killed in the middle of a reply.

## Result

| | |
| --- | --- |
| Features run end to end on the real engine (e2e and e2e-real) | 66 |
| Passed | 61 |
| Failed, each an engine fault with its issue | 5 |
| Catalogue chat models that installed and answered | 26 of 30 |
| Scenarios skipped there by design: a scripted model, a clock moved by hand or the in-memory engine (5), or replaced by `install` (1) | 6 |

No failure is Chat's or the kit's. Both causes are still on the engine's `main` at `a583709`.

## Known failures

**2026-12-13:** both faults are fixed on the engine's `main` (isonomic-capsule #117 by #123, which serves an app's own tools to the app that owns the session; #118 by #124, which offers the chat preset's engine tools), so the five marks are removed and these scenarios run as usual. They ran and passed on 2026-12-23. `Rig::run_known` stays for the next fault. The ask tools' scenarios (`ask_tools::*`) are new; they ran that day too.

Until then, the five failing scenarios were marked with their issue (`Rig::run_known`). In memory they run as usual. On a real engine each still runs and must fail the way its issue says: it then prints `feature: known failure: isonomic-capsule#117: …` and passes, so a real-engine run is green while the fault stands. A failure of another kind fails as usual. Once the engine is fixed the scenario passes and the mark turns that into a failure ("this passes now: remove the known-failure mark"), so the mark is removed with the pin move and not forgotten.

| Scenario | Issue | Fails with |
| --- | --- | --- |
| `approvals::an_allowed_call_runs_and_the_reply_follows` | isonomic-capsule #117 | "the app's tool call did not run" |
| `asks::a_question_answered_with_a_choice_goes_on_with_that_answer` | isonomic-capsule #118 | "the model did not ask" |
| `asks::a_skipped_question_is_sent_as_no_answer` | isonomic-capsule #118 | "the model did not ask" |
| `asks::a_new_message_instead_of_an_answer_leaves_it_unanswered_and_is_sent` | isonomic-capsule #118 | "the model did not ask" |
| `asks::a_question_answered_twice_is_refused_the_second_time` | isonomic-capsule #118 | "the model did not ask" |

The scenarios' own faults found on the way (a tool whose input a real model could not fill, waits that assumed the in-memory engine's timing) are fixed in the scenarios.

## Scenario by scenario

| Scenario | Result | Issue |
| --- | --- | --- |
| `approvals::a_denied_call_is_not_run` | pass | |
| `approvals::a_stop_while_a_call_waits_denies_it` | pass | |
| `approvals::an_allow_for_the_chat_is_kept_as_far_as_the_request_offered` | pass (the engine offers no remember choice yet) | |
| `approvals::an_allowed_call_runs_and_the_reply_follows` | **fail**, marked known: the app's call ends `timeout`, `client.gone`, after 60 s | capsule #117 |
| `approvals::without_the_windows_token_the_answer_is_refused` | pass | |
| `approvals::an_approval_nobody_answers_is_denied_when_its_time_is_up` | skipped: ten minutes, moved by hand in memory | |
| `asks::*` (4 scenarios) | **fail**, marked known: `ask_user` is never offered; the model answers in text, or reaches for `connection_act` instead | capsule #118 |
| `connectors::every_ready_connection_is_listed_and_read_without_asking` | pass, on 3 servers; the reasoning server has no read-only operation and is acted on instead | |
| `connectors::acting_through_a_connection_asks_first_and_a_denial_does_nothing` | pass, on 3 servers | |
| `connectors::a_call_through_a_connection_names_it_and_its_operation` | skipped: in memory only | |
| `context::the_location_goes_only_with_the_opt_in_the_chat_started_with` | pass | |
| `install::installing_a_model_nobody_has_or_removing_one_not_installed_is_refused` | pass | |
| `install::a_cancelled_download_leaves_nothing_installed_and_the_next_one_finishes` | pass | |
| `install::every_chat_model_of_the_catalogue_installs_and_answers` | 26 of 30 (below) | inference #56, #57, #58; capsule #121 |
| `load::several_chats_asking_at_once_each_get_their_own_answer` | pass: 8 chats in 14.5 s with the model loading, 24 in 7.4 s | |
| `models::*` (4 scenarios) | pass | |
| `recovery::a_purged_session_ends_its_stream_and_cannot_continue` | pass | |
| `recovery::after_the_engine_restarts_chats_are_whole_and_go_on` | pass, after an orderly stop and after `SIGKILL` | |
| `recovery::an_app_that_starts_again_finds_its_chats_and_their_history` | pass | |
| `recovery::following_again_from_the_last_event_misses_and_repeats_nothing` | pass | |
| `recovery::a_model_server_that_dies_mid_reply_ends_the_turn_and_the_next_one_answers` | pass: the host tried again and wrote the reply whole | |
| `recovery::calls_fail_at_once_while_the_engine_is_away_and_work_after` | skipped: the restart scenarios drop the connection there | |
| `servers::*` (3 scenarios) | pass, the restart one after an orderly stop and after `SIGKILL` | |
| `sessions::*` (8 scenarios) | pass | capsule #119 (see below) |
| `socket::the_real_engine_path_creates_lists_turns_and_decides_over_a_socket` | pass | |
| `turns::*` (6 scenarios that a real model can drive) | pass | |
| `turns::reasoning_is_kept_apart_from_the_answer_and_timed`, `turns::refusals_and_model_errors_end_the_turn_and_the_thread_goes_on` | skipped: a scripted model | |
| `versions::*` (4 scenarios) | pass | |
| store `*` (4 scenarios: pins, settings, a refused store, a new connection) | pass | |

`sessions::the_first_turn_gives_the_session_a_title_from_the_host` passes because a title arrives, but no chat got a good one: the title step came back empty (18 of 21 chats, which then took the prompt's first words) or carried the title model's turn header and thinking (3 of 21). That is capsule #119.

## The catalogue

Each model installed through `models.download`, then asked "Say hello in one word." in a new chat on it. "Reply after" includes loading the model. Models are numbered in the order the run took them; sizes are parameter counts, all four-bit.

| Model | Size | Installed in | Result | Reply after |
| --- | --- | --- | --- | --- |
| Chat model 1 | 0.8 B | 5 s | answered | 5.3 s |
| Chat model 2 | 2 B | 13 s | answered | 5.4 s |
| Chat model 3 | 3 B | 20 s | answered | 6.1 s |
| Chat model 4 | 3 B | 23 s | answered | 7.0 s |
| Chat model 5 | 3 B | 24 s | answered | 6.2 s |
| Chat model 6 | 3.8 B | 27 s | answered | 6.2 s |
| Chat model 7 | 4 B | 33 s | answered | 11.3 s |
| Chat model 8 | 2 B active | 36 s | answered | 6.8 s |
| Chat model 9 | 7 B | 49 s | failed (fails to load: inference #56) | 5.0 s |
| Chat model 10 | 8 B | 54 s | answered | 10.4 s |
| Chat model 11 | 4 B active | 57 s | answered | 11.5 s |
| Chat model 12 | 8 B | 64 s | answered | 13.0 s |
| Chat model 13 | 8 B | 60 s | answered | 7.3 s |
| Chat model 14 | 9 B | 67 s | answered | 18.6 s |
| Chat model 15 | 12 B | 77 s | answered | 20.6 s |
| Chat model 16 | 14 B | 85 s | answered | 18.0 s |
| Chat model 17 | 14 B | 88 s | answered | 13.8 s |
| Chat model 18 | 20 B | 113 s | answered | 72.9 s |
| Chat model 19 | 24 B | 129 s | answered | 26.4 s |
| Chat model 20 | 24 B | 135 s | cut at the limit (never sees the prompt: inference #58) | 144.5 s |
| Chat model 21 | 24 B | 126 s | answered | 19.1 s |
| Chat model 22 | 26 B, 4 B active | 126 s | answered | 11.1 s |
| Chat model 23 | 27 B | 144 s | answered | 20.5 s |
| Chat model 24 | 31 B | 151 s | answered | 13.7 s |
| Chat model 25 | 30 B | 155 s | answered | 20.6 s |
| Chat model 26 | 30 B, 3 B active | 155 s | answered | 17.4 s |
| Chat model 27 | 30 B, 3 B active | 157 s | answered | 23.0 s |
| Chat model 28 | 27 B | — | failed (download refused, file changed: inference #57, capsule #121) | — |
| Chat model 29 | 32 B | 178 s | failed (every request answered 400: inference #56) | 20.1 s |
| Chat model 30 | 35 B, 3 B active | 199 s | answered | 26.2 s |

## Found on the way, not failing a scenario

- **One reply asked dozens of times.** A tool whose input schema had no properties let a model write only `{}`, and it called the tool 45 times in one step. After the first denial the other 44 each asked again and waited the full approval time: about 7 hours 20 minutes for one turn. A limit is needed in the session host (isonomic-harness #85). The scenarios' tool now has a schema a model can fill.
- **The engine refuses a change sent as a read.** A model sent `write_file` through `connection_read`; the engine answered `connection.denied` ("can change something … use connection_act"). Deny-safe, as wanted.
- **A failed download keeps its part.** The 19.4 GB part of the changed file stays in the Capsule after each failed try, and the window cannot free it (isonomic-capsule #121).
- **Token counts.** Every model event reports `input_tokens: 0`; output counts are chunk counts. Known on the engine's side (its status of 2026-12-06).

## What could not run here

- **Hosted models.** The engine had no provider for them on 2026-12-07 (isonomic-capsule #100). It has now, and `providers::*` connects one, asks a hosted and a local model, and removes it; it ran against a stand-in on 2026-12-23 and still needs a real provider's key.
- **Connections that need an account.** Servers that sign in through a browser or take a pasted key (mail, calendars, documents, code repositories, chat workspaces) need an account for each, which this run did not have. `connectors::*` runs on them unchanged once they are connected in the test engine.
- **The reference Intel Mac.** Timings and the performance gate are measured there.

## Running it again

Use a test engine, never a person's: the scenarios create, archive and purge sessions of their own app (`com.isonomic.features`), `servers` adds and removes connections, `install` downloads and removes models, and `store_engine` and `restart_engine` clear Chat's pins and settings.

```text
ISONOMIC_ENGINE_SOCKET=/path/to/window.sock \
ISONOMIC_ENGINE_RESTART='<command that restarts the engine and returns once it is up>' \
ISONOMIC_FEATURE_MODELS='<id>,<id>' \
ISONOMIC_FEATURE_SERVERS='Files=<program> <args>;Memory=<program> <args>' \
ISONOMIC_FEATURE_CONNECTORS='Files:<operation that changes something>,Memory' \
ISONOMIC_FEATURE_KILL_MODEL='<command that kills the engine's model server>' \
ISONOMIC_FEATURE_INSTALL=<smallest chat model id> \
cargo test -p conversation-sdk --all-features --test features -- --test-threads=1 --nocapture
ISONOMIC_ENGINE_SOCKET=/path/to/window.sock \
ISONOMIC_ENGINE_RESTART='<the same command>' \
cargo test -p isonomic-chat --test store_engine --test restart_engine --all-features
```

Every model of the catalogue, one at a time (about 330 GB of downloads; only the largest needs to fit at once):

```text
ISONOMIC_ENGINE_SOCKET=/path/to/window.sock ISONOMIC_FEATURE_INSTALL=all ISONOMIC_FEATURE_WAIT=1800 \
cargo test -p conversation-sdk --all-features --test features install::every_chat -- --nocapture
```

- `ISONOMIC_FEATURE_MODELS`: the per-model scenarios run on each id named, or on every installed chat model with `all`. Unset: the preset's model. With `all`, `models::every_chat_model_in_the_catalogue…` also checks that every catalogue chat model is installed.
- `ISONOMIC_FEATURE_PROVIDER`: a hosted provider to connect, as `chat <url>` or `messages <url>`, with its key in `ISONOMIC_FEATURE_PROVIDER_KEY` and, if not the first model it lists, the provider's own model id in `ISONOMIC_FEATURE_PROVIDER_MODEL`. One short turn is paid for by that key; the provider is removed at the end.
- `ISONOMIC_FEATURE_INSTALL`: models to download (`all`, or ids). `ISONOMIC_FEATURE_INSTALL_KEEP=1` keeps what was installed; `ISONOMIC_FEATURE_DOWNLOAD_WAIT` (seconds, default 3600) bounds one download.
- `ISONOMIC_FEATURE_SERVERS`: local tool servers to add, as `name=program args`, separated by `;`. One already listed under its name is kept.
- `ISONOMIC_FEATURE_CONNECTORS`: unset, every connection the engine lists, each of which must be ready. Entries are ids or names; `name:operation` also acts through it and denies the call; `name:operation!` marks a server with no operation that only reads, acted on and not read.
- `ISONOMIC_FEATURE_LOAD`: how many chats ask at once in `load` (default 6). `ISONOMIC_FEATURE_WAIT`: seconds any one wait may take (default 300).
- A restart command that kills the engine outright (`kill -9`, then start it) runs the restart scenarios as crash recovery.
- On a real model, tool calls and questions are asked for in plain words. A model that does not call the tool fails the scenario with what it answered instead, and a wait that runs out prints where the thread stood.
