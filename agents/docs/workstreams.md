# Workstreams

Each brief is one builder's task. Builders read `CLAUDE.md`, `docs/spec.md` and the owning repos' docs first, work on a branch, keep tests hermetic, and update `docs/status.md`.

## W1 · Remote providers and routing

Repo: here (`model-router`, `providers-remote`), then an engine request.
- Clients for OpenAI-compatible chat completions (streaming), Bedrock Converse (API key or profile), Vertex AI (Gemini and partner models), Azure AI Foundry. Each implements `model_router::Target` and maps to the inference repo's chat types.
- Classify errors into transient, unavailable and rejected; stream usage from the final chunk.
- An adapter that exposes a `Route` as the inference repo's `InferenceProvider`, so the engine gateway serves it beside local models.
- Engine request: the gateway serves remote models, resolves vault handles per request, persists the usage book, and honours the remote-off toggle mid-stream.
- Done when: fake servers for each wire format pass streaming, fallback and usage tests.

## W2 · Settings › Inference in Chat

Repo: isonomic-chat (Chat crate for the screen, kit for anything reusable), SDK request for the calls.
- Add, edit and remove providers (OpenAI-compatible base URL, Bedrock, Vertex AI, Azure AI Foundry), test a connection, register models, order fallbacks per picker entry.
- Keys are typed into a field that hands them straight to the vault through the SDK; the app never stores or shows them again.
- Isonomic UI components only; anything missing is an isonomic-ui request.
- Done when: screenshots in light and dark, and kit tests against the SDK testkit.

## W3 · Mac cells

Repo: here (`cell-mac`).
- Implement `CellDriver` on the system virtualization framework through objc2 bindings: Linux boot loader, virtio block for the image and volumes, virtio-fs for linked folders, a vsock or serial wire for the worker's stdio.
- Images: download, verify digest, copy-on-write clone per cell. Volumes: sparse files in the Capsule directory. First-boot installs from `CellSpec::install`.
- Snapshots on Apple silicon only.
- The app needs the virtualization entitlement (desktop bundle request).
- Tests: the fake driver for logic; real boots run on the Mac runners only.

## W4 · Remote microVM cells

Repo: here (`cell-microvm`) plus a small host agent binary.
- Host agent on a Linux KVM machine: creates microVMs under the jailer, attaches volumes, exposes one authenticated stream per cell to the engine.
- Snapshots only to hosts of the same instance family.
- Blocked on Omar's approval for cloud spend before anything is provisioned.

## W5 · Workers over ACP

Repo: here (`worker-acp`).
- ACP client on the cell wire: initialize, new session, prompt, stream updates into harness events, permission requests into harness approvals, file and terminal requests served inside the cell.
- Package the worker binary into the base image, built without its local inference, voice and code-mode features.
- A gateway tunnel in the cell (OpenAI-compatible endpoint) that forwards to the engine with the cell grant.
- Tests: a scripted ACP agent over an in-memory duplex.

## W6 · Coordinators

Repo: here (`coordinator`), harness and SDK requests.
- One actor per project with a mailbox; workers as child actors; delegation and fan-out on topics; dependency order from `ready`.
- Coordinator turns run as harness sessions with a coordinator preset (tools: spawn worker, message worker, read repository status, report to thread).
- Persist projects, tasks and memory in the engine database; resume after restart.
- Harness request: a cell `Executor` and the coordinator preset. SDK request: project and worker events for Chat.

## W7 · Connections

Reuse the engine's connections crate. Only when Isonomic serves tools of its own to workers, add an MCP server here with the MCP SDK.

## W8 · Kit views

Repo: isonomic-chat (kit).
- Projects with their repositories, the coordinator's thread, worker rows (status, cell, placement, time), a worker's own thread, all through the conversation kit and Isonomic UI.
- Done when: gallery images from recorded fixtures, light and dark.
