# isonomic-agents

Engine-side agent infrastructure for Isonomic. `docs/spec.md` is the plan; `docs/workstreams.md` holds the briefs; `docs/status.md` says where each stands.

## Rules

1. **Reuse first.** Turns, tools, policy, approvals, compaction and the session event log belong to isonomic-harness. Storage, the vault, the broker and connections belong to the engine. Never rebuild them here; file a request in the owning repo's `docs/requests.md` or as an issue.
2. **No secrets in a cell.** A cell gets a per-cell grant and the engine's gateway address. Provider keys stay in the vault; settings hold handles.
3. **One wire.** A cell talks to the engine over one stream: the worker's protocol frames. No other network unless the person allowed a host.
4. **Hermetic tests.** Fake drivers, scripted providers, injected clocks. Platform tests (the Mac driver, the microVM driver) are opt-in and run on dedicated runners.
5. **Swappable.** Upstream libraries sit behind this repo's traits (`CellDriver`, `Target`, the coordinator's runtime) so any one can be replaced.
6. **Licence.** AGPL-3.0-or-later. Every new source file starts with `Copyright 2026 Anud Inc.` and `SPDX-License-Identifier: AGPL-3.0-or-later`. Third-party notices go in `THIRD-PARTY-NOTICES.md`.
7. **Names.** Name no third-party product in code comments, docs, commits, issues or pull requests beyond what a dependency or a wire value requires.
8. **Small files.** Every source and doc file stays under 20 KB.
9. **Authorship.** Commit as Omar Qadmiri <omar@isonomic.com>. No tool or assistant attribution lines anywhere.
10. **Spend.** Nothing here starts cloud infrastructure without Omar's approval.

## Workflow

- Toolchain 1.98 (`rust-toolchain.toml`). Before pushing: fmt, clippy with `-D warnings`, tests.
- One workstream task per branch and pull request; update `docs/status.md` newest first.
