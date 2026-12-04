# isonomic-agents

The engine side of Isonomic's agents: project coordinators that spawn workers, cells (one virtual machine per worker) on this Mac or on remote hosts, the protocol bridge to the workers, and the routing half of the model gateway for remote providers.

The engine (`isonomic-capsule`) links these crates; apps reach them only through the SDK. Chat shows them through the conversation kit.

| Crate | What |
| --- | --- |
| `cell` | The cell contract: spec, images, volumes, shared folders, snapshots, the `CellDriver` trait and a fake driver |
| `cell-mac` | Cells on this Mac through the system virtualization framework |
| `cell-microvm` | Cells as microVMs on remote Linux KVM hosts |
| `worker-acp` | A worker in a cell, driven over the Agent Client Protocol |
| `coordinator` | Long-lived project coordinators: tasks, dependencies, parallel runs, persistence |
| `model-router` | Ordered fallback, retries and usage metering across providers |
| `providers-remote` | Settings › Inference: OpenAI-compatible endpoints, Bedrock, Vertex AI, Azure AI Foundry |

## Develop

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests are hermetic: fake drivers, scripted providers, no network, no machine.

Plan and briefs: `docs/spec.md`, `docs/workstreams.md`. Where the work stands: `docs/status.md`.
