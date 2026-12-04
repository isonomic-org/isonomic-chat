# Status

Newest first.

## 2026-12-04 · W1, W3, W5, W6 (in isonomic-chat as `agents/`)

- Lives in isonomic-chat as its own workspace, excluded from the root one, until the repository exists.
- **W1** `model-router`: retries with doubling backoff behind an injected `Pause`; `StreamRoute` falls back only until the first chunk reaches the caller and meters streamed usage. `providers-remote`: streaming clients for chat completions (compatible endpoints, the model catalogue, partner models), the token cloud's generate-content stream, and the signed cloud's converse stream (event-stream framing, API key or version 4 signing from a profile); per-request credentials through `CredentialSource`; `RemoteModels`/`RemoteProvider` implement the inference repo's `InferenceProvider` (at the engine's `INFERENCE_REF`), one provider per app and project, with the remote switch cutting streams mid-flight. Tests: a loopback fake server per wire format.
- **W3** `cell-mac`: `MacDriver` over a `Backend` seam, digest-checked image store with copy-on-write clones, sparse volumes, `MachinePlan`, snapshots only where the host supports them; the framework backend (`vz`, macOS only) compiles for aarch64-apple-darwin and has never booted a machine.
- **W5** `worker-acp`: the ACP v1 client on a cell wire, worker events through a sink, deny-safe permission answers, no host file or terminal access. Tests: a scripted worker over an in-memory duplex.
- **W6** `coordinator`: one actor per project, workers as child actors, reports on a project topic, dependency order and failure cascade, a worker limit, `Store` with resume after restart, the coordinator preset's tool definitions.
- Not yet: the in-cell gateway tunnel, worker image packaging, the guest init, a real image fetcher, the engine database store, W2, W4, W7, W8.

## 2026-12-04 · Scaffold

- Workspace on Rust 1.98: `cell` (contract and fake driver), `cell-mac` (host capabilities), `cell-microvm` (machine config), `worker-acp` (launch and protocol version), `coordinator` (tasks and dependency order), `model-router` (fallback, retries, usage), `providers-remote` (settings types).
- The ACP SDK (5.6.1) and the coordinator runtime (0.4.0) build here on 1.98.
- Tests: lifecycle and snapshot on the fake driver; fallback, retry and metering; tasks started in parallel; worker gets no keys; settings hold handles only.
- Waiting: the repository on GitHub (Omar), the Bedrock-billed builders for W1 to W8, spend approval for W4.
