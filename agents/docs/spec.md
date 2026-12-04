# Spec: agents on Isonomic

Goal: projects in Isonomic Chat work like a team. A persistent coordinator per project manages several repositories, plans, and spawns autonomous workers in isolated machines on this Mac or on remote hosts; their work shows in the project's threads.

## Layers

| Layer | Where | Notes |
| --- | --- | --- |
| Interface | isonomic-chat (Chat + conversation kit), Isonomic UI components | Projects, threads, coordinator and worker views, Settings › Inference |
| Contract | isonomic-sdk | `agents`, `models`, `connections`, `permissions` interfaces; new calls go there as requests (needs-master) |
| Coordinators | `coordinator` (this repo) | Actor runtime for lifetimes, mailboxes, topics, runtime spawning. Turns run on the harness |
| Loop | isonomic-harness | Turns, tools, policy, approvals, compaction, event log. A cell `Executor` places worker tool calls |
| Workers | `worker-acp` (this repo) | A coding agent binary in each cell, spoken to over ACP v1 on the cell's wire |
| Cells | `cell`, `cell-mac`, `cell-microvm` | Images pinned by digest, on-demand installs, persistent volumes, shared folders, snapshots where the host allows |
| Gateway | engine `gateway` + `model-router` + `providers-remote` | Local models (existing) and remote providers; ordered fallback, retries, usage per app and project; the menu bar toggle cuts remote streams |
| Connections | engine `connections` (existing) | MCP servers with credentials in the vault |

## Decisions (2026-12-04)

1. **Gateway:** the planned upstream gateway was archived in June 2026. This repo rebuilds its design (ordered routing, retries, per-request credentials, usage on every response) behind the inference repo's provider trait, so it stays swappable. Confirmed by Omar.
2. **Worker:** the worker agent stays a separate binary inside the cell. Its protocol crate pins an older schema than the current SDK, so the two sides share the wire, never Rust types.
3. **Coordinator runtime:** used only for actors, topics and spawning. Its executors, memory and tool client are not used; persistence is the engine database.
4. **MCP:** the engine's existing connections crate stays. The MCP SDK is used only where Isonomic itself serves tools (for example, project tools offered to workers).
5. **Mac cells** cold-boot on Intel Macs; snapshots and x86 translation are Apple-silicon only and reported through `Capabilities`.
6. **Remote cells** need KVM hosts: metal, or nested virtualization on recent cloud instances (about $0.085/hour for the smallest). Nothing is provisioned without Omar's approval.

## Security

- No secrets inside a cell. Model calls go to the engine gateway with a per-cell grant; tool access is the harness's.
- A worker's permission requests become harness approvals; they are deny-safe like every other approval.
- A cell sees only the folders the person linked, read-only unless they allowed writes.
