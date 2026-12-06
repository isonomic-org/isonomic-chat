# Feature gaps for version 1

Audit of 5 Dec 2026, made without changing any code. It compares main (`88b68fb`) with `CLAUDE.md`, `docs/spec.md`, `docs/PROGRESS.md`, `docs/status.md` and its archives, `docs/requests.md`, `docs/components-v1.md` and `docs/design-diffs.md`.

**Not read:** isonomic-agents `docs/workstreams.md` (W2, W8). That checkout is not next to this one, and this session has no GitHub access. The engine's side below comes from what this repository already records about it (O22, O24, `status.md` 4 Dec, isonomic-agents `feat/workstreams-2` `4fdc86e`). Check the list against W2 and W8 before planning work from it.

Size: S is up to a day, M is a few days, L is a week or more. "Independent" means it can start and merge without another item on this list. "Other repo" names the repository that must change first.

| # | Feature | Size | Files / crates | Independent | Other repo |
| --- | --- | --- | --- | --- | --- |
| 1 | Real worker source on a backend: workspaces, workers, control, start, changes, transcripts (O22). Today Projects says "not offered" on a backend. | L | `conversation-sdk` (a `WorkerSource` over the SDK), `conversation-host`, `chat/src/app.rs` | n (needs the SDK's `coordinator.*` calls) | sdk, agents |
| 2 | Real inference source on a backend: platforms, endpoints list, save, remove, test (O22). Today Settings › Inference says "not offered" on a backend. | M | `conversation-sdk`, `chat/src/app.rs` | n (needs `inference.*` calls) | sdk, agents |
| 3 | Endpoint keys in the host's secret store, and copy that says where they are kept (O24). | S | `chat/src/copy.rs`, `conversation-ui/src/inference` | n (after 2) | sdk, agents |
| 4 | Approvals inside a worker's transcript, with buttons. Today they are drawn without buttons (read-only). | M | `conversation-ui/src/view`, `chat/src/shell/screens.rs` | n (after 1) | sdk (approvals on another session) |
| 5 | Dashboard words per state, an action list per tile, and an Answer action (O23; design-diffs C1, C2, C8). | S | `conversation-ui/src/workers`, `chat/src/copy.rs` | y | ui |
| 6 | Chat's general settings from the spec: default model, reasoning display, styles, opt-in location. Only Inference exists under Settings. | M | `chat/src/shell/screens.rs`, `chat/src/store.rs`, `chat/src/copy.rs` | y | none (Isonomic UI's form components exist) |
| 7 | Delete all chats (story 12). Main has no delete-all path. | S | `chat/src/shell`, `conversation-host` (deleting several sessions), `chat/src/store.rs` | y | none |
| 8 | Request context (story 7): date, language and opt-in location sent with each turn. `conversation-sdk/src/lib.rs` always sends `location_opt_in: false`; no language is sent. | S | `conversation-sdk/src/lib.rs`, `chat/src/store.rs` | n (opt-in comes from 6) | sdk, if it has no field for language or location |
| 9 | Text attachments (story 5). `chat/src/composer.rs` says version 1 has none and the attach button is hidden (O11). This conflicts with the brief's stories, so Omar must decide whether it stays out. | M | `composer-model` (still to create, per the spec), `chat/src/composer.rs`, `conversation-sdk` (blobs) | y | sdk (`blobs`), only if it stays in |
| 10 | The AssistantPanel, run with a fake client tool and no kit change (a gate item). Main has no panel. | M | `conversation-ui` (new module), `conversation-ui/tests` | y | none |
| 11 | Ask widgets, part 2 (after `ask_user`). | M | `conversation-ui/src/widgets`, `conversation-model` | n | harness #57, ui #425 and #426 |
| 12 | Scoped approvals, part 2: command output rows, the diff inside a write row, and the entry point that links a folder. | M | `conversation-ui/src/tools.rs`, `conversation-ui/src/permission.rs` | n | harness (shell kit), ui #474, desktop (folder picker, `permissions.request`) |
| 13 | Carbon icons everywhere (O21). Chat then moves its own icon choices to the Carbon names. | S | `chat/src/icons.rs` | n | ui #436 |
| 14 | The "Needs UI" rows from the design audit (O13). | M | `chat/src/shell`, `conversation-ui` | n | ui |
| 15 | Live approvals in the window. The kit already asks for a user-action token inside the click (O20 is done); the window must install its token source. | S (here: a check only) | `conversation-sdk` tests | n | desktop |
| 16 | Desktop icons and linking (O4, open). | S | `chat` manifest and icons | n | desktop |
| 17 | The new worker form asks for one repository and no dependencies; the engine's brief takes several of each (`after`). | S | `conversation-ui/src/workers`, `conversation-host` (`WorkerBrief`) | n (after 1) | none |
| 18 | The performance gate on the Intel Mac: a 10,000-event thread opens in under 300 ms and scrolls at 60 fps, and switching between two 1,000-message chats takes under 150 ms. The Linux replay numbers are not the gate. | S | `conversation-ui` replay tests, plus one command for the orchestrator | y | none (Omar's Mac) |
| 19 | Figma frames for Settings, Projects and the new worker form (design-diffs C4, C7); then compare the screenshots with them. | S | `docs/design-diffs.md` | y | design file (not a repository) |

## State on 6 Dec 2026

Built since the audit, on `task/push-v1-batch`: 5 as far as Isonomic UI's dashboard goes (its own words and buttons until O23) and 17 (the real source follows O22), 6, 7, 10, and 18 as far as it goes here (the measures exist and pass on Linux; the Intel Mac's numbers are still to be read, see `PROGRESS.md`). 8 is built as far as the SDK carries it: the location opt-in goes with a new session; the date and language wait on O25, and there is no Style setting until the SDK carries one. Still open: 1–4, 9 (Omar's decision), 11–16 and 19 (Settings is compared with its new frame; Projects has none).

## Left out of version 1 by decision

These are not counted as gaps: the full Markdown streamed answer (isonomic-ui #376) and code blocks from fences (isonomic-ui #375, O9), both after version 1; the usage meter and the context usage grid (`components-v1.md`); device, the running pill, the side panel, Share and incognito (design-diffs C5); model taglines and ratings (M8); switching the model inside a chat.

## Suggested order

Independent and local first: 7, 6, then 8, 10 and 18. In parallel, file O22, O23 and O24 with their repositories; 1 to 4 and 17 follow O22. Omar decides on 9 before anyone builds it.
