# Promotions, archive

The older entries of `promotions.md`, newest first, moved here to keep that file small. Nothing here is changed.

## 2026-12-10 · View previews in the thread

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `ArtifactRef`, `VIEW_MEDIA_TYPE`, `Turn::artifacts` | `crates/conversation-model` `artifacts.rs` | Kit | Any app whose sessions write documents shows them; nothing in it names a product |
| `ConversationHost::artifact` (a default that refuses) | `crates/conversation-host` | Kit | Mirrors `artifacts.get`; hosts that keep no artifacts need not change |
| `PreviewFrame`, `PreviewHost` | `crates/conversation-ui` `preview.rs` | Kit | The frame and its refuse-all host are the same wherever a view is drawn |
| Drawing the previews in the thread, the live cap (`view/previews.rs`) | `crates/conversation-ui` | Kit | Part of the conversation view |
| `ScriptedArtifact`, `ScriptedTool::writes`, `ScriptedHost::artifact_reads` | `crates/conversation-host` `scripted/artifacts.rs` | Kit | Demo and test hosts only |
| `ui::views` | `crates/ui` | The one re-export | Views draws with Isonomic UI, so only `crates/ui` names it |

## 2026-11-27 · The gallery

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `FixtureHost`, the recorded-log player | `crates/conversation-host` | Kit | Every binding is shown and tested against the same fixtures, whatever app mounts it |
| The gallery and the fixture tests | `crates/conversation-ui/tests` | Kit | It shows the kit's bindings; it moves with the kit at Milestone 4 |
| The boundary and product-term checks | `xtask` | Repository | They guard the kit's move; the kit's own copy goes with it |

## 2026-11-27 · Tool calls and approvals

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| Folding tool calls, results and approvals into a turn; `Target` read from a call's input | `crates/conversation-model` | Kit | Every surface that runs a session shows the same calls |
| `ConversationHost::decide`, the user-action source on `SdkHost` | `crates/conversation-host`, `crates/conversation-sdk` | Kit | Mirrors `approvals.decide`; minting the token stays the window's |
| The tool row, the approval card, the waiting status | `crates/conversation-ui` `tools.rs` | Kit | Isonomic UI's components, bound once for every surface |

## 2026-11-16 · Models watch and the status bar's buttons

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `ConversationHost::availability` | `crates/conversation-host`, `crates/conversation-sdk` | Kit | Any app that waits on a model asks the same; mirrors `models.info` |
| Watching an asked model until it is ready | `crates/chat` `shell/sessions.rs` | Chat | Only Chat asks the window for installs |
| The status bar's buttons, Dismiss, and a failed load with Try again | `crates/conversation-ui` | Kit | Every conversation surface |
| Paging the session list | `crates/conversation-sdk` | Kit | The adapter's job: the kit asks for every session |

## 2026-11-16 · Editing a prompt

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| The edit field on a sent prompt, and `ConversationView::edit` | `crates/conversation-ui` `view/edit.rs`, `turn.rs` | Kit | Any conversation surface edits a prompt the same way; the words come from `ConversationCopy` |

## 2026-11-16 · Try again and versions

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| `ConversationHost::fork`, `ForkAt`, `SessionEntry::forked_from` and `created_at` | `crates/conversation-host`, `crates/conversation-sdk` | Kit | Mirrors `sessions.fork`; any app with sessions can branch them |
| Carried turns (`Thread::with_turns`, `turns_through`, `Turn::start_seq`) and the version planner (`plan`, `Branch`, `Slot`, `Path`) | `crates/conversation-model` | Kit | Pure folding over sessions, no product terms |
| Try again and the pager | `crates/conversation-ui` `view/versions.rs` | Kit | Every conversation surface regenerates the same way |
| Leaving forks out of the chat list | `crates/chat` `shell/sessions.rs` | Chat | Which sessions are "chats" is Chat's list |

## 2026-11-16 · Thread to design 0.2

| Piece | Where | Verdict | Why |
| --- | --- | --- | --- |
| The status bar above the composer (reconnecting, closed, how the last reply ended, continue and try again) | `crates/conversation-ui` `status` | Kit | Any conversation surface shows the same states with the same actions |
| Copy under a prompt and a reply, copy in code fences | `crates/conversation-ui` `turn` | Kit | Generic; the label comes from `ConversationCopy::copy` |
| The centred 720 column and its dock | `crates/conversation-ui` `view`, `metrics::column_width` | Kit | Every conversation surface reads the same way; the app keeps only the disclaimer under it |

