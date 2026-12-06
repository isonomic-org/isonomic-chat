# Stress report

What breaks under load in what Chat stands on: the session host (isonomic-harness), the client and the wire (isonomic-sdk) and the model service (isonomic-inference), driven through the conversation kit's host (`SdkHost`) and model (`Thread`). Measured on 2026-12-06 with the suite in `crates/conversation-sdk/tests/stress`.

## How it was run

- The suite runs against the SDK's in-memory engine, which links the real session host and speaks the real protocol to the real client. Its model is scripted and its clock is moved by hand. No model server runs here, so nothing below measures isonomic-inference itself (see the last section).
- Versions: isonomic-sdk `7206373` (`SDK_REF`), isonomic-harness `67c2c14`. Every finding's code was read again on each repository's `main` of 2026-12-06 and is unchanged there.
- Machine: Linux, aarch64, 16 cores, release build. Times are for comparison with each other, not targets.

```text
cargo test -p conversation-sdk --release --test stress -- --test-threads=1            # what holds (23 scenarios)
cargo test -p conversation-sdk --release --test stress -- --ignored <name> --nocapture  # one breakage
```

`STRESS_SCALE` multiplies every size. A breakage is an ignored test that asserts what should happen; it fails until the platform is fixed, and then loses its `#[ignore]`.

Severity: **high**, a person loses a chat or the app stops answering; **medium**, wrong or wasteful under load, with a way around; **low**, an edge.

## Summary

| Id | Severity | Owner | Breakage | Issue |
| --- | --- | --- | --- | --- |
| S1 | high | isonomic-sdk | A message over 1 MiB drops the connection for every app | [sdk #83](https://github.com/isonomic-org/isonomic-sdk/issues/83) |
| S2 | high | isonomic-sdk | An event or a reply over 1 MiB stops the connection for good | [sdk #78](https://github.com/isonomic-org/isonomic-sdk/issues/78) |
| S3 | medium | isonomic-sdk | A call never gives up on a silent engine | [sdk #79](https://github.com/isonomic-org/isonomic-sdk/issues/79) |
| S4 | medium | isonomic-sdk | Streams dropped together stay open on the engine | [sdk #80](https://github.com/isonomic-org/isonomic-sdk/issues/80) |
| S5 | medium | isonomic-sdk | A stream nobody reads grows without bound | [sdk #81](https://github.com/isonomic-org/isonomic-sdk/issues/81) |
| S6 | low | isonomic-sdk | The in-memory engine differs from an engine in three ways | [sdk #82](https://github.com/isonomic-org/isonomic-sdk/issues/82) |
| H1 | high | isonomic-harness | One stalled model request fails the session for good | [harness #74](https://github.com/isonomic-org/isonomic-harness/issues/74) |
| H2 | medium | isonomic-harness | A tool call its app never answers keeps the turn open for ever | [harness #75](https://github.com/isonomic-org/isonomic-harness/issues/75) |
| H3 | medium | isonomic-harness | A turn costs more the longer the thread | [harness #76](https://github.com/isonomic-org/isonomic-harness/issues/76) |
| H4 | medium | isonomic-harness | Every session stays in memory, at 139 KiB before its first message | [harness #77](https://github.com/isonomic-org/isonomic-harness/issues/77) |
| H5 | medium | isonomic-harness | A branch copies the whole thread it leaves | [harness #78](https://github.com/isonomic-org/isonomic-harness/issues/78) |
| H6 | medium | isonomic-harness | Starting takes time with the square of the number of sessions | [harness #79](https://github.com/isonomic-org/isonomic-harness/issues/79) |
| H7 | low | isonomic-harness | A title has no length limit; an empty message opens a turn | [harness #80](https://github.com/isonomic-org/isonomic-harness/issues/80) |
| H8 | low | isonomic-harness | A summary that fails fails the person's turn | [harness #81](https://github.com/isonomic-org/isonomic-harness/issues/81) |

## isonomic-sdk

### S1 · A message over 1 MiB drops the connection for every app (high)

- **Seen:** `sessions.send` with 1.1 MB of text answers `disconnected`. Every open stream of every app on the window's connection ends, and every call in flight fails. The message never reached the engine, and nothing says it was too large.
- **Repro:** `-- --ignored a_message_over_the_frame_limit_is_refused_alone`. By hand: open two sessions and follow both; send `"a".repeat(1_100_000)` to one; the other's stream ends.
- **Why:** `client/src/actor.rs`, `serve`: `write_message` fails with `FrameError::TooLarge` before a byte is written, and the actor treats any failure as a lost connection (`break false`).
- **Fix:** encode first. On `TooLarge` answer that one call with the existing `too_large` code and keep the connection. Say the limit in the guide so an app can check before sending.

### S2 · An event or a reply over 1 MiB stops the connection for good (high)

- **Seen:** when the engine has to send a frame over the limit, nothing arrives, and from then on no call on that connection is ever answered. Two ways in: a reply of 1.1 MB (the turn shows as running for ever, and each new stream of that session meets the same event), and three sessions renamed to 400 KB titles (`sessions.list` never answers; neither does anything after it).
- **Repro:** `-- --ignored a_reply_over_the_frame_limit_does_not_take_the_connection_with_it` and `-- --ignored long_titles_do_not_stop_the_list`.
- **Why:** `testkit/src/conn.rs`, `serve`: the writing task returns on the first message it cannot encode, while the reader keeps taking requests. Seen on the in-memory engine; the engine's own writer needs the same check, since the limit is the protocol's.
- **Fix:** never let one message end the writer. For a reply, answer the call with `too_large`. For a stream event, send the event with its oversize blocks replaced by a marker and a way to read them in parts (as artifacts and blobs are read), or end that one stream with an error the client turns into `Gap`. Page `sessions.list` by bytes as well as by count.

### S3 · A call never gives up on a silent engine (medium)

- **Seen:** a call waits as long as the engine says nothing: 20 s in the test, for ever in S2. The kit can only show a spinner.
- **Repro:** `-- --ignored a_call_gives_up_when_the_engine_stays_silent` (the test engine is told to answer agents calls an hour late).
- **Why:** `Client::send` awaits its reply with no deadline, and `Options` has none to set.
- **Fix:** a per-call deadline in `Options` (a default near 30 s, none for calls that open a stream), a `ClientError::TimedOut`, and the pending entry removed when it fires.

### S4 · Streams dropped together stay open on the engine (medium)

- **Seen:** 300 session streams dropped in one go; between 109 and 186 `sessions.unsubscribe` calls reach the engine, depending on the run. The rest keep running there, each still sending events, until the connection ends. Opened and dropped one at a time, all 5,000 close.
- **Repro:** `-- --ignored streams_dropped_together_are_all_closed_on_the_engine`.
- **Why:** `SessionStream::drop` calls `Client::send_now`, which uses `try_send` on the 64-place request queue and ignores a full queue.
- **Fix:** let the actor close what was dropped: when it routes an event to a receiver that is gone it already forgets the route, and can send the unsubscribe then; or keep dropped ids in a list the actor drains.

### S5 · A stream nobody reads grows without bound (medium)

- **Seen:** 600 replies of 50 KB written to a session: 70 MB resident with no stream open, 131 MB with one stream open and unread. The client holds every event, about twice its size, until the stream is read or dropped.
- **Repro:** `-- --ignored a_stream_nobody_reads_holds_a_bounded_amount --nocapture`.
- **Why:** subscriptions are `mpsc::unbounded_channel`s (`Client::open`).
- **Fix:** bound each one. When it fills, drop what is queued and deliver `Gap`, which the kit already answers by following again from its last `seq`; the session host does the same for its own subscribers.

### S6 · The in-memory engine differs from an engine in three ways (low)

- **Seen:** (1) a delay on one interface delays every interface: with agents calls 5 s late, `models.list` takes 5.0 s, so a test cannot tell a slow call from a blocked connection. (2) `go_offline` does not tell the session host the app left, so no test reaches `awaiting_client` through a dropped connection. (3) after `revoke_all` an open stream goes on delivering events to a token the engine no longer knows.
- **Repro:** (1) `-- --ignored a_slow_interface_does_not_hold_up_another`; (2) drop the connection with a client tool call open and read the session's status; (3) `revoke_all`, then write to a session whose stream is open.
- **Fix:** answer a delayed call from its own task; call `disconnect` and `reconnect` for each app on `go_offline` and `go_online`; end a token's streams when it is revoked, and say in the conformance notes what an engine does there.

## isonomic-harness

### H1 · One stalled model request fails the session for good (high)

- **Seen:** a model request that says nothing for `policy.hang_ms` (five minutes) ends its turn as failed, which is right, and marks the session failed, which is not: every later `send` and `continue` answers `session_failed`, and the chat can only be read. A stop before the limit recovers fully; so does a model error.
- **Repro:** `-- --ignored a_model_that_stalls_fails_its_turn_not_the_session`. By hand: `inject_hang`, send, advance the clock 300,001 ms and one watchdog tick, send again.
- **Why:** `harness-host/src/watch.rs`, `tick`: `Fail` and `failed = true` for a hang, the same as for a panic in the loop.
- **Fix:** treat a silent model as a model error: cancel the request, end the turn `failed` with a transient error so the kit offers to send again, and leave the session open. Keep the failed state for a loop that panicked or a store that refused.

### H2 · A tool call its app never answers keeps the turn open for ever (medium)

- **Seen:** an allowed client tool call whose app is connected and never sends `tools.result` is still running a day later. `client_timeout_ms` counts only while the app is disconnected, the watchdog counts a waiting session as making progress, and the turn's `wall_ms` is not applied while it waits.
- **Repro:** `-- --ignored a_call_its_app_never_answers_ends_by_itself`.
- **Fix:** start the client deadline when the call is delivered, whether or not the app is connected, and end the call as `timeout` so the model can go on.

### H3 · A turn costs more the longer the thread (medium)

- **Seen:** 500 turns at a time in one session take 0.77 s, 2.4 s, 4.2 s, 6.3 s, 7.9 s, 10.0 s: 1.5 ms a turn at the start, 20 ms a turn at 21,000 events, and still rising in a straight line. The model's request stays the same size, so the time is the host's.
- **Repro:** `-- --ignored a_turn_costs_the_same_late_in_a_long_thread --nocapture`.
- **Why:** each step walks the whole log: `harness_compact::plan(&self.events, …)` and `request_for(&self.events, …)` in `harness-loop/src/steps.rs`.
- **Fix:** keep the derived messages and their size estimate with the loop and extend them as events are appended; start both walks at the last `compacted` event.

### H4 · Every session stays in memory, at 139 KiB before its first message (medium)

- **Seen:** resident memory per session: 139 KiB when just created, 266 KiB after one two-word turn (7 KB of events), 345 KiB with 40 KB of text. Nothing is unloaded: archiving releases nothing, and `recover` loads every session at start. Ten thousand chats are 1.4 GB before any text. Purging does release: six rounds of 400 sessions created and purged end flat.
- **Repro:** `-- --ignored a_session_at_rest_costs_little_more_than_its_text --nocapture`.
- **Why:** each slot owns its loop configuration (the preset, every tool spec, a registry) and the whole log a second time (`Session::events`), next to the store's copy.
- **Fix:** share the preset and the tool specs between sessions (`Arc`); keep only the events since the last compaction in the loop; unload a session with no open turn and no subscriber after a while, and load on demand, which `load` already does.

### H5 · A branch copies the whole thread it leaves (medium)

- **Seen:** 200 branches from the end of a 1 MB thread add 305 MB: 1.5 MB each, for a branch whose own log is one event. Chat branches on every edit and every regenerate.
- **Repro:** `-- --ignored a_branch_does_not_copy_the_thread_it_leaves --nocapture`.
- **Why:** `fork_session` clones the parent's events (`events().to_vec()`) into the new loop.
- **Fix:** hold the shared prefix once (`Arc<[SessionEvent]>`) and let each branch point into it; H4's unloading covers branches nobody has open.

### H6 · Starting takes time with the square of the number of sessions (medium)

- **Seen:** `recover` over 1,000 empty sessions takes 0.22 s; over 2,000, 1.0 s; over 4,000, 3.5 s; over 8,000, 13 to 17 s.
- **Repro:** `-- --ignored starting_takes_time_in_step_with_the_number_of_sessions --nocapture`.
- **Why:** `recover` calls `load` per session, and `load` lists every registry row (`list_meta(None)`) to find one.
- **Fix:** pass the row `recover` already holds to `load`, and give the store a way to read one row. With H4, `recover` only needs to seal the sessions whose last turn is open.

### H7 · A title has no length limit; an empty message opens a turn (low)

- **Seen:** `sessions.rename` takes a 400 KB title and stores it in the registry row and in every list page (which leads to S2). `sessions.send` with no content opens a turn with an empty message and asks the model.
- **Repro:** `-- --ignored long_titles_do_not_stop_the_list`; for the second, send `vec![]` and read the thread.
- **Fix:** cut or refuse a title over a few hundred bytes, as the model name is checked in `create_session`; refuse input with no text, attachment or other content before a turn opens.

### H8 · A summary that fails fails the person's turn (low)

- **Seen:** when a thread outgrows the model's window the host asks the model for a summary before the reply. If that request fails with an error that is not transient, the turn ends `failed` with zero steps and the person's message gets no answer.
- **Repro:** `-- --ignored a_summary_that_fails_does_not_fail_the_persons_turn`.
- **Fix:** a summary is an optimisation: when it fails, compact without one (trim, as when summaries are off for the profile) and run the reply step.

## isonomic-inference

Not reached. Chat touches the model service only through the SDK's `models` interface (`models.list`, `models.info`) and through the session host's model client, and the in-memory engine fakes both. What a real model server does under these loads (many sessions asking at once, a cancel mid-stream reaching the server, a request that stalls, memory while several models load) needs the engine and a model on a machine, and is not in this report. H1 is where a stalled server would show today.

## Chat's own

- **The catalog asks once per model.** `SdkHost::models` calls `models.info` for each chat model in turn: 501 calls for 500 models. In memory that is 8 ms; on an engine it is 501 round trips before the picker opens. A state in `models.list` would remove them (a request for isonomic-sdk once S1 to S5 are in hand); until then the calls could run together.
- **A turn that can never arrive shows as running.** With S2 the view has no way to know. A deadline on "nothing heard since the turn opened" in the kit would at least offer a reload.

## What holds

| Area | Scenario | Result |
| --- | --- | --- |
| Long threads | 1,500 turns, 10,518 events, with titles and summaries on the way | written in 7.7 s; read again from the start in 53 ms; the same turns live, replayed and from the middle |
| Sessions | 300 sessions taking 5 turns each at once on one connection | 0.39 s; every thread whole and in order; lists page and archive |
| Sessions | 8 clients on 8 threads, 25 sessions and 5 turns each | 0.34 s; no thread mixed with another |
| Turns | 400 sends, stops and continues racing on one session | only `continue_refused` is refused; the log has no gap; no turn left open |
| Stops | 200 stops mid-stream, each followed by a turn; a stop while an approval waits with 50 messages queued | every turn ends stopped; queued messages run in order; the approval is denied as cancelled |
| Reconnects | 100 drops with a reply on its way; an approval asked before a drop | nothing lost or repeated; calls fail at once while away; the approval is answered after |
| Restarts | the host starts again over the same store with a turn open at an approval | the turn is ended, nothing waits, ids are not reused, the thread goes on |
| Payloads | messages to 900 KB, a 700 KB reply, a 700 KB tool result, 2,000 blocks, text with NUL, bidi marks and astral characters | carried unchanged; a message too long for the model fails alone |
| Tools | 60 calls asked one by one, half denied; 50 answers racing for one approval, 20 times; an approval nobody answers; a model that only calls tools | only allowed calls run; one answer wins and it is the first; timeout denies; the step limit stops the turn |
| Errors | 600 turns of a model that refuses, is busy, fails mid-reply or stops early; an engine that refuses; unknown ids; a revoked token | the turn fails and the thread goes on; codes and words arrive unchanged |
| Memory | 6 rounds of 400 sessions created and purged; 5,000 streams opened and dropped in turn | flat after the first round; every stream closed |
