# Chat's features on a real engine

Every end-to-end scenario of `docs/feature-coverage.md`, run through the kit's host and the SDK's client against a real engine: its session host, its database, its model service with every chat model of the catalogue, and tool server connections. The run of 2026-12-07 is below; how to run it again is at the end.

## What ran

- **The engine**, built from isonomic-capsule `main` at `773817d` (0.9.0), with isonomic-inference at its pin `6f71866` and the SDK at the engine's pin `acacbbb`. Profile `high`, on a scratch Capsule.
- **Its bundled services**, for Linux arm64: the database (18.4), the cache (9.1.1), the vector database (1.20.1) and the model server (b12387). The engine declares none of them for this platform yet (isonomic-capsule #111), so they were fetched by hand at the pinned versions and laid out as its bundle expects.
- **The machine:** 16 processor cores, 61 GB of memory, no graphics processor. Times below are for that machine, often with a second engine working beside it, so they are not the Intel Mac's.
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

The five failing scenarios are marked with their issue (`Rig::run_known`). In memory they run as usual. On a real engine each still runs and must fail the way its issue says: it then prints `feature: known failure: isonomic-capsule#117: …` and passes, so a real-engine run is green while the fault stands. A failure of another kind fails as usual. Once the engine is fixed the scenario passes and the mark turns that into a failure ("this passes now: remove the known-failure mark"), so the mark is removed with the pin move and not forgotten.

| Scenario | Issue | Fails with |
| --- | --- | --- |
| `approvals::an_allowed_call_runs_and_the_reply_follows` | isonomic-capsule #117 | "the app's tool call did not run" |
| `asks::a_question_answered_with_a_choice_goes_on_with_that_answer` | isonomic-capsule #118 | "the model did not ask" |
| `asks::a_skipped_question_is_sent_as_no_answer` | isonomic-capsule #118 | "the model did not ask" |
| `asks::a_new_message_instead_of_an_answer_leaves_it_unanswered_and_is_sent` | isonomic-capsule #118 | "the model did not ask" |
| `asks::a_question_answered_twice_is_refused_the_second_time` | isonomic-capsule #118 | "the model did not ask" | The scenarios' own faults found on the way (a tool whose input a real model could not fill, waits that assumed the in-memory engine's timing) are fixed in the scenarios.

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

Each model installed through `models.download`, then asked "Say hello in one word." in a new chat on it. "Reply after" includes loading the model.

| Model | Installed in | Result | Reply after |
| --- | --- | --- | --- |
| `qwen3.5-0.8b-q4-k-m` | 5 s | answered | 5.3 s |
| `qwen3.5-2b-q4-k-m` | 13 s | answered | 5.4 s |
| `smollm3-3b-q4-k-m` | 20 s | answered | 6.1 s |
| `ministral-3-3b-instruct-2512-q4-k-m` | 23 s | answered | 7.0 s |
| `granite-4.2-3b-q4-k-m` | 24 s | answered | 6.2 s |
| `phi-4-mini-instruct-q4-k-m` | 27 s | answered | 6.2 s |
| `qwen3.5-4b-q4-k-m` | 33 s | answered | 11.3 s |
| `gemma-4-e2b-it-qat-q4-0` | 36 s | answered | 6.8 s |
| `olmo-3-7b-instruct-q4-k-m` | 49 s | failed (fails to load: inference #56) | 5.0 s |
| `deepseek-r1-0528-qwen3-8b-q4-k-m` | 54 s | answered | 10.4 s |
| `gemma-4-e4b-it-qat-q4-0` | 57 s | answered | 11.5 s |
| `ministral-3-8b-instruct-2512-q4-k-m` | 64 s | answered | 13.0 s |
| `granite-4.2-8b-q4-k-m` | 60 s | answered | 7.3 s |
| `qwen3.5-9b-q4-k-m` | 67 s | answered | 18.6 s |
| `gemma-4-12b-it-qat-q4-0` | 77 s | answered | 20.6 s |
| `ministral-3-14b-instruct-2512-q4-k-m` | 85 s | answered | 18.0 s |
| `phi-4-q4-k` | 88 s | answered | 13.8 s |
| `gpt-oss-20b-mxfp4` | 113 s | answered | 72.9 s |
| `mistral-small-3.2-24b-instruct-2506-q4-k-m` | 129 s | answered | 26.4 s |
| `magistral-small-2509-q4-k-m` | 135 s | cut at the limit (never sees the prompt: inference #58) | 144.5 s |
| `devstral-small-2-24b-instruct-2512-q4-k-m` | 126 s | answered | 19.1 s |
| `gemma-4-26b-a4b-it-qat-q4-0` | 126 s | answered | 11.1 s |
| `qwen3.6-27b-q4-k-m` | 144 s | answered | 20.5 s |
| `gemma-4-31b-it-qat-q4-0` | 151 s | answered | 13.7 s |
| `granite-4.2-30b-q4-k-m` | 155 s | answered | 20.6 s |
| `glm-4.7-flash-q4-k-m` | 155 s | answered | 17.4 s |
| `qwen3-coder-30b-a3b-instruct-q4-k-m` | 157 s | answered | 23.0 s |
| `qwen3.8-27b-q4-k-m` | — | failed (download refused, file changed: inference #57, capsule #121) | — |
| `olmo-3.1-32b-instruct-q4-k-m` | 178 s | failed (every request answered 400: inference #56) | 20.1 s |
| `qwen3.6-35b-a3b-ud-q4-k-xl` | 199 s | answered | 26.2 s |

## Found on the way, not failing a scenario

- **One reply asked dozens of times.** A tool whose input schema had no properties let a model write only `{}`, and it called the tool 45 times in one step. After the first denial the other 44 each asked again and waited the full approval time: about 7 hours 20 minutes for one turn. A limit is needed in the session host (isonomic-harness #85). The scenarios' tool now has a schema a model can fill.
- **The engine refuses a change sent as a read.** A model sent `write_file` through `connection_read`; the engine answered `connection.denied` ("can change something … use connection_act"). Deny-safe, as wanted.
- **A failed download keeps its part.** The 19.4 GB part of the changed file stays in the Capsule after each failed try, and the window cannot free it (isonomic-capsule #121).
- **Token counts.** Every model event reports `input_tokens: 0`; output counts are chunk counts. Known on the engine's side (its status of 2026-12-06).

## What could not run here

- **Remote models.** The engine has no remote model provider yet (isonomic-capsule #100), so every model run was local. When it lands, the same scenarios run on remote models with `ISONOMIC_FEATURE_MODELS` naming them; they need the provider's credentials in the engine.
- **Connections that need an account.** Servers that sign in through a browser or take a pasted key (mail, calendars, documents, code hosting, chat workspaces) need an account for each, which this run did not have. `connectors::*` runs on them unchanged once they are connected in the test engine.
- **The Intel Mac.** Timings and the performance gate are measured there.

## Running it again

Use a test engine, never a person's: the scenarios create, archive and purge sessions of their own app (`com.isonomic.features`), `servers` adds and removes connections, `install` downloads and removes models, and `store_engine` clears Chat's pins.

```text
ISONOMIC_ENGINE_SOCKET=/path/to/engine.sock \
ISONOMIC_ENGINE_RESTART='<command that restarts the engine and returns once it is up>' \
ISONOMIC_FEATURE_MODELS='<id>,<id>' \
ISONOMIC_FEATURE_SERVERS='Files=<program> <args>;Memory=<program> <args>' \
ISONOMIC_FEATURE_CONNECTORS='Files:<operation that changes something>,Memory' \
ISONOMIC_FEATURE_KILL_MODEL='<command that kills the engine's model server>' \
ISONOMIC_FEATURE_INSTALL=<smallest chat model id> \
cargo test -p conversation-sdk --all-features --test features -- --test-threads=1 --nocapture
ISONOMIC_ENGINE_SOCKET=/path/to/engine.sock cargo test -p isonomic-chat --test store_engine --all-features
```

Every model of the catalogue, one at a time (about 330 GB of downloads; only the largest needs to fit at once):

```text
ISONOMIC_ENGINE_SOCKET=/path/to/engine.sock ISONOMIC_FEATURE_INSTALL=all ISONOMIC_FEATURE_WAIT=1800 \
cargo test -p conversation-sdk --all-features --test features install::every_chat -- --nocapture
```

- `ISONOMIC_FEATURE_MODELS`: the per-model scenarios run on each id named, or on every installed chat model with `all`. Unset: the preset's model. With `all`, `models::every_chat_model_in_the_catalogue…` also checks that every catalogue chat model is installed.
- `ISONOMIC_FEATURE_INSTALL`: models to download (`all`, or ids). `ISONOMIC_FEATURE_INSTALL_KEEP=1` keeps what was installed; `ISONOMIC_FEATURE_DOWNLOAD_WAIT` (seconds, default 3600) bounds one download.
- `ISONOMIC_FEATURE_SERVERS`: local tool servers to add, as `name=program args`, separated by `;`. One already listed under its name is kept.
- `ISONOMIC_FEATURE_CONNECTORS`: unset, every connection the engine lists, each of which must be ready. Entries are ids or names; `name:operation` also acts through it and denies the call; `name:operation!` marks a server with no operation that only reads, acted on and not read.
- `ISONOMIC_FEATURE_LOAD`: how many chats ask at once in `load` (default 6). `ISONOMIC_FEATURE_WAIT`: seconds any one wait may take (default 300).
- A restart command that kills the engine outright (`kill -9`, then start it) runs the restart scenarios as crash recovery.
- On a real model, tool calls and questions are asked for in plain words. A model that does not call the tool fails the scenario with what it answered instead, and a wait that runs out prints where the thread stood.
