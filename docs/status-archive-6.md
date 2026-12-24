# Status archive, part 6

Older entries of `status-history.md`, newest first. Earlier ones are in `status-archive-5.md`.

## 2026-12-07 · Chat's features on a real engine

- **What:** every end-to-end scenario ran against a real engine (isonomic-capsule `main` at `773817d`) with its database, cache, vector database and model server, all 30 catalogue chat models, four local tool servers, an orderly restart, a `SIGKILL` and a model server killed mid-reply. The run, scenario by scenario, is `docs/real-engine-run.md`.
- **Result:** 61 of the 66 features run there pass; 26 of 30 catalogue chat models install and answer. The five failures are engine faults: client tools are not served (isonomic-capsule #117) and `ask_user` is never offered (#118). Both are still on the engine's `main` at `a583709`; the five scenarios are marked as known failures with their issue, so a real-engine run passes while they stand and fails once they are fixed, to have the mark removed.
- **Filed:** isonomic-capsule #117, #118, #119 (titles), #121 (a failed download keeps its part); isonomic-harness #85 (any number of calls in one step); isonomic-inference #57 (a catalogue file that changed). Added to inference #56 and #58, which another report had opened for the same models. The 14 stress breakages were already filed (sdk #78 to #83, harness #74 to #81) and are still open.
- **New scenarios:** `install` (downloads, a cancel, refusals, the whole catalogue in turn), `servers` (a local server added, one that cannot start, connections after a restart), `load` (chats asking at once, a stop in one), and a model server that dies mid-reply. All are opt-in on top of `ISONOMIC_ENGINE_SOCKET`; in a workspace run they say they were skipped.
- **Fixed in the scenarios:** the client tool's schema had no properties, so a real model could write only `{}`; a stop could land before a real model's first word; the list may trail the title event; a read asked for the operation meant for acting; a wait that runs out now prints where the thread stood. The whole-catalogue check in `models` runs only with `ISONOMIC_FEATURE_MODELS=all`.
- **Coverage:** `docs/feature-coverage.md` lists 135 features (10 new: downloads, local servers, crash and model-server recovery, chats at once, attachments as not offered); its real-engine section moved to `docs/real-engine-run.md` to keep the file under the size limit.
- **Not run:** remote models (the engine has none yet, isonomic-capsule #100), connections that need an account, and timings on the reference Intel Mac.

## 2026-12-07 · Builds of every merge

- **The workflow:** `.github/workflows/build.yml` runs on every push to main and on a manual run of main. It builds `examples/dev` in release mode for macOS (Intel), Linux and Windows with the pinned toolchain and the same sibling checkouts as the checks, and packages each one. Each package holds the program, named `isonomic-chat`, and the licence.
- **Private, decided:** the program includes isonomic-harness, the SDK and Isonomic UI, whose sources are private, and this repository is public, where anyone signed in can download a run's artifacts. So nothing is kept as an artifact of the run or published as a release, and there is no other way to get a build: a leg that cannot upload fails. Signed releases come later.
- **The macOS leg:** runs on every merge, for Intel only (it builds for `x86_64-apple-darwin`). A newer push cancels the push build before it; a manual run has its own group, so it neither cancels a push build nor is cancelled by one. If it runs too often, move it to a schedule or a manual run.
- **The pins:** Isonomic UI's commit is read as the checks read it, `UI_REF` here while the file exists, else the SDK checkout's; a missing or empty pin (either sibling's, or the toolchain's) fails the build instead of building a default branch.
- **Windows:** a release build of `examples/dev` is a window program (`windows_subsystem`), so it opens no console. Isonomic UI leaves the application manifest to the host program and `examples/dev` embeds none, so it may start without per-monitor scaling until it does.
- **Not checked here:** only the Linux build and the packaging were run before merge. The workflow runs only on main, so the macOS and Windows legs and the first upload run on the merge; a failure there fails this workflow alone, not the required checks. The builds are unsigned, so macOS and Windows warn on first open.

## 2026-12-07 · Feature coverage, end to end

- **What:** `docs/feature-coverage.md` lists every Chat feature (125) with its status and what covers it. `crates/conversation-sdk/tests/features` drives each one the platform carries through `SdkHost` and `Thread`, over the SDK's client and protocol, to an engine's session host and models; `crates/chat/tests/store_engine.rs` does the same for Chat's pins and settings in its own schema.
- **Where it runs:** on the in-memory engine with a scripted model, in every `cargo test --workspace` (45 scenarios, under a second, and 4 for the store). With `ISONOMIC_ENGINE_SOCKET` the same scenarios run on a real engine: on every chat model it lists (`ISONOMIC_FEATURE_MODELS=all`), its connections (`ISONOMIC_FEATURE_CONNECTORS`) and its restart (`ISONOMIC_ENGINE_RESTART`), asking for tool calls and questions in plain words. Real-engine scenarios run one at a time. The real-engine path is checked in every run over a Unix socket in front of the test engine.
- **Coverage:** 64 of 125 end to end here, 5 more written for a real engine only (the whole catalogue, connections read and acted through, an engine restart, the store on a real database), 37 by view tests only, 10 with no test, 9 not offered on a backend (Projects, Settings › Inference).
- **Found:** nothing new on the in-memory engine. A client tool's approval offers no remembering, so "for this chat" is held to once there; the scenario follows what each request offers.
- **Not run:** no engine, model server or tool server runs here, so nothing ran on a real engine yet.
- **Stress suite, fixes:** the target is built and linted with the workspace again and its scenarios run with `ISONOMIC_STRESS=1` (each says it was skipped otherwise); the memory scenarios wait for every turn before they purge or read the resident size, which now fails loudly when it cannot be read; `STRESS_PRESET` names the preset; the report keeps S1, S2 and H1 to what is seen and wanted, with the detail in their issues.
- **Deviation:** `isonomic-chat` gained `tokio` as a dev-dependency for the real-engine store scenario (one `Cargo.lock` edge).

Older entries are in `status-history.md`.

## 2026-12-06 · The stress suite

- **What:** `crates/conversation-sdk/tests/stress`, a test target built with the workspace whose scenarios run on request: `ISONOMIC_STRESS=1 cargo test -p conversation-sdk --release --test stress -- --test-threads=1`. `STRESS_SCALE` multiplies every size. It drives the session host, the client and the engine's interfaces through `SdkHost` and `Thread` against the SDK's in-memory engine. No UI changed.
- **Holds (23 scenarios, 14 s):** 10,518 events in one thread; 300 sessions at once; 8 clients on 8 threads; racing sends, stops and continues; 200 stops mid-stream; 100 reconnects; a restart with a turn open; payloads to 900 KB; 60 approvals, and 50 answers racing for one; a model that keeps failing; memory flat over create and purge.
- **Breaks (14, each an ignored test that asserts what should happen):** `docs/stress-report.md`, S1 to S6 (isonomic-sdk #78 to #83) and H1 to H8 (isonomic-harness #74 to #81). The high ones: a message or a reply over 1 MiB takes the connection with it (S1, S2); one stalled model request fails the session for good (H1).
- **Not reached:** isonomic-inference. Nothing here runs a model server; the report says what that would take.
- **Chat's own, not changed here:** the catalog asks `models.info` once per model; a turn whose events can never arrive shows as running. Both are in the report.
- **Deviation:** the restart scenarios build the session host themselves over a store that outlives it (`restarts.rs`), since the in-memory engine cannot restart its host; `conversation-sdk` gained `isonomic-testkit` as a dev-dependency for the engine's fault switches (`Cargo.lock` gained that one edge).
- Tests: the suite itself; nothing else changed.

