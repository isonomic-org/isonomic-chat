# isonomic-chat

Isonomic Chat and the conversation kit. `docs/spec.md` is the product specification for Milestone 0 and `docs/PROGRESS.md` says where the work stands.

## Standing rules

- Changes here stay in isonomic-chat. A change another repository needs goes in that repository's `docs/requests.md` or an issue there.
- Start from main, the open pull requests and `docs/status.md`.
- This repository is public. Never commit secrets, keys, tokens or private notes: everything pushed is visible to anyone.
- This repository is licensed GPL-3.0-or-later: keep LICENSE at the root unmodified, keep `license = "GPL-3.0-or-later"` in every Cargo.toml, and start every new source file with `Copyright 2026 Anud Inc.` and `SPDX-License-Identifier: GPL-3.0-or-later`. Never remove an existing copyright or licence notice.
- In code, comments, commits, branches, issues and pull requests, never name a third-party product or company, or an older product name. No attribution lines in commit messages or pull request descriptions.
- Required checks: "rust / fmt, clippy, test (ubuntu-latest)" and "rust / file sizes and names". After a merge, `mac.yml` runs every test on Apple silicon and Intel Macs.
- Performance targets are measured on a 2020 13-inch Intel Mac.

## Rules

1. **Never build a presentational component that Isonomic UI has or has queued** (isonomic-ui #1). If one is missing, file an isonomic-ui issue labelled `request`, use a plain placeholder, and track it in `docs/name-map.md`.
2. **Kit by default.** Before writing a type, helper or binding, ask whether Agents, an in-app assistant or the Activity tab could use it. Yes: the kit, with no product terms, behind a slot or registry. Only Chat: `crates/chat`, behind a module boundary. Policy, storage or security: a request to the host. Record every call in `docs/promotions.md`.
3. **Chat never matches on event variants, folds events, renders a tool call or decides an approval.** The boundary check enforces it.
4. **Kit crates never depend on `crates/chat`** and their public types carry no product terms ("chat", "agent", "project", app names). The lint enforces it.
5. **Only `crates/ui` names Isonomic UI or GPUI.** A crate that uses GPUI's macros adds `extern crate ui as gpui;` at its root.
6. **Tokens only.** No raw colours, sizes or durations outside the theme and the layout metrics modules. Light and dark, fully keyboard accessible.
7. **Approvals are deny-safe.** No binding defaults to allow; an ambiguous answer is a denial.
8. **Design differences are recorded,** not resolved: Isonomic UI's tokens and icons win until decided otherwise; every visible difference from the design goes in `docs/design-diffs.md`.
9. **Small files.** Every source and doc file stays under 20 KB (`Cargo.lock` is exempt).
10. **Names.** Name no third party anywhere: not in code, docs, issues or pull requests.

## Workflow

- One task per branch and pull request.
- Before pushing: `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --all-features --locked`, `cargo xtask check`.
- Isonomic UI comes through the SDK; its pin is `UI_REF` here while that file exists (it is ahead of the SDK's until `docs/requests.md` O27 lands), else the SDK's `UI_REF`, and the sibling checkout (`../isonomic-ui`) sits at that commit. Moving `SDK_REF` or `UI_REF` can move it, so regenerate `Cargo.lock` in the same pull request.
- Requests to other repositories go in their `docs/requests.md` or as isonomic-ui issues labelled `request`; this repo's are in `docs/requests.md`.
