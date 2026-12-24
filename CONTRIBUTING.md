# Contributing to isonomic-chat

`docs/spec.md` is the product specification.

## Design rules

1. **Never build a presentational component that Isonomic UI has.** If one is missing, ask for it in isonomic-ui, use a plain placeholder, and track it in `docs/name-map.md`.
2. **Kit by default.** A type, helper or binding that another app could use goes in the kit, with no product terms, behind a slot or registry. What only Chat needs goes in `crates/chat`, behind a module boundary. Policy, storage and security belong to the host. `docs/promotions.md` records each call.
3. **Chat never matches on event variants, folds events, renders a tool call or decides an approval.** The boundary check enforces it.
4. **Kit crates never depend on `crates/chat`,** and their public types carry no product terms. The lint enforces it.
5. **Only `crates/ui` names Isonomic UI or GPUI.** A crate that uses GPUI's macros adds `extern crate ui as gpui;` at its root.
6. **Tokens only.** No raw colours, sizes or durations outside the theme and the layout metrics modules. Light and dark, fully keyboard accessible.
7. **Approvals are deny-safe.** No binding defaults to allow; an ambiguous answer is a denial.
8. **Small files.** Every source and doc file stays under 20 KB (`Cargo.lock` is exempt).

## Pull requests

- Branch from main and open a pull request with one topic. Required checks: "rust / fmt, clippy, test (ubuntu-latest)" and "rust / file sizes and names". macOS runs after merge.
- Before pushing: `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --all-features --locked`, `cargo xtask check`.
- Moving `SDK_REF` or `UI_REF` can move Isonomic UI, so regenerate `Cargo.lock` in the same pull request.
- Never commit secrets, keys or tokens. Report a security problem as `SECURITY.md` describes.

## Licence

- This repository is licensed GPL-3.0-or-later. Keep `LICENSE` unmodified, keep `license = "GPL-3.0-or-later"` in every `Cargo.toml`, and start every new source file with `Copyright 2026 Anud Inc.` and `SPDX-License-Identifier: GPL-3.0-or-later`. Keep existing copyright and licence notices.
