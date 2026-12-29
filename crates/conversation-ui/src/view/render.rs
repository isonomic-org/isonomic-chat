// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing a conversation: the column of turns, the status bar, the
//! composer.

use super::{ConversationView, answers_with, find::mark};
use crate::metrics;
use crate::status::{OnClick, Status, StatusButton};
use crate::turn::{ReplyControls, ending, render_turn};
use conversation_model::InputState;
use conversation_model::TurnState;
use std::rc::Rc;
use ui::WeakEntity;
use ui::component::message_scroller::MessageScroller;
use ui::component::{ActiveTheme as _, v_flex};
use ui::extra::run_status_bar::RunStatus;
use ui::prelude::*;
use ui::{App, ElementId, SharedString, StyleRefinement, TestSupportExt as _, Window, div};

impl ConversationView {
    /// What the status bar says and which buttons it shows, left to right:
    /// a failed load; closed, reconnecting or an app away; a reply being
    /// written; else how the last turn ended, unless that was dismissed.
    pub(super) fn status_layout(&self) -> Option<(RunStatus, SharedString, Vec<StatusButton>)> {
        let copy = &self.copy;
        let (status, message, buttons) = self.status_shown(copy)?;
        let buttons = buttons.into_iter().filter(|b| self.offers(*b)).collect();
        Some((status, message, buttons))
    }

    /// The status bar before read-only takes its buttons away; a notice
    /// shows over everything but a failed load, until it is dismissed.
    fn status_shown(
        &self,
        copy: &crate::ConversationCopy,
    ) -> Option<(RunStatus, SharedString, Vec<StatusButton>)> {
        if self.load_failed.is_some() {
            let buttons = vec![StatusButton::Reload];
            return Some((RunStatus::Failed, copy.load_failed.clone(), buttons));
        }
        if let Some(notice) = &self.notice {
            // A gate that waits keeps its pointer under a notice.
            let mut buttons = vec![StatusButton::Dismiss];
            buttons.extend(self.pointed_gate().map(|_| StatusButton::Show));
            return Some((RunStatus::Stopped, notice.clone(), buttons));
        }
        let thread = self.thread.borrow();
        if thread.input_state() == InputState::Closed {
            let message = match thread.turns().last().map(|turn| &turn.state) {
                Some(TurnState::Failed(reason)) => crate::turn::failure(reason, &copy.closed),
                _ => copy.closed.clone(),
            };
            let buttons = self
                .new_chat
                .iter()
                .map(|_| StatusButton::NewChat)
                .collect();
            return Some((RunStatus::Closed, message, buttons));
        } else if self.reconnecting {
            return Some((
                RunStatus::Reconnecting,
                copy.reconnecting.clone(),
                Vec::new(),
            ));
        } else if thread.awaiting_client() {
            return Some((
                RunStatus::Reconnecting,
                copy.awaiting_client.clone(),
                Vec::new(),
            ));
        }
        let index = thread.turns().len().checked_sub(1)?;
        let turn = &thread.turns()[index];
        if self.dismissed == Some((index, turn.revision)) {
            return None;
        }
        if turn.retrying.is_some() {
            return Some((RunStatus::Reconnecting, copy.retrying.clone(), Vec::new()));
        }
        if turn.state.is_open() {
            // Merely working shows no bar: the composer's own Stop ends the
            // turn, and the reply shows its progress (CHAT-06). Waiting for
            // the person still runs, and the composer sends then, so the bar
            // holds Stop.
            let words = if turn.pending_approval().is_some() {
                copy.waiting_approval.clone()
            } else if turn.open_ask().is_some() {
                copy.waiting_answer.clone()
            } else {
                return None;
            };
            // A gate drawn outside the dock gets a way to it.
            let mut buttons = vec![StatusButton::Stop];
            if self.pointed_gate().is_some() {
                buttons.insert(0, StatusButton::Show);
            }
            return Some((RunStatus::Running, words, buttons));
        }
        let message = ending(turn, copy)?;
        let can_continue = thread.input_state().can_continue()
            && turn.refusal.as_deref() != Some(super::sending::NO_CONTINUE);
        let can_retry = turn.state.can_retry()
            && turn.has_prompt()
            && turn.error_code.as_deref() != Some(conversation_model::TOO_LARGE);
        let state = turn.state.clone();
        drop(thread);
        let mut buttons = vec![StatusButton::Dismiss];
        let status = match &state {
            // Done with nothing to show is offered again as well.
            TurnState::Stopped | TurnState::Done => {
                if self.can_regenerate(index) {
                    buttons.push(StatusButton::Retry);
                }
                RunStatus::Stopped
            }
            TurnState::Truncated | TurnState::Limited => RunStatus::CutShort,
            _ => {
                if self.new_chat.is_some()
                    && (message == copy.model_unknown
                        || message == copy.model_unavailable
                        || &*message == crate::turn::MISSING_MODEL
                        || &*message == crate::turn::PROVIDER_DOWN)
                {
                    buttons.push(StatusButton::NewChat);
                } else if can_retry {
                    buttons.push(StatusButton::TryAgain);
                }
                RunStatus::Failed
            }
        };
        if can_continue {
            buttons.push(StatusButton::Continue);
        }
        Some((status, message, buttons))
    }

    /// What the status bar says now, if it shows.
    pub fn status_message(&self) -> Option<SharedString> {
        self.status_layout().map(|(_, message, _)| message)
    }

    /// The element id of one of the status bar's buttons, if it shows now.
    pub fn status_button(&self, which: StatusButton) -> Option<ElementId> {
        let (_, _, buttons) = self.status_layout()?;
        let position = buttons.iter().position(|b| *b == which)?;
        Some(crate::status::button_id(position))
    }

    /// Hide the status bar until the last turn changes.
    pub fn dismiss_status(&mut self, cx: &mut Context<Self>) {
        if self.notice.take().is_some() {
            cx.notify();
            return;
        }
        let thread = self.thread.borrow();
        if let Some(turn) = thread.turns().last() {
            self.dismissed = Some((thread.turns().len() - 1, turn.revision));
        }
        drop(thread);
        cx.notify();
    }

    /// The status bar, with a handler for each button.
    fn status(&self, cx: &mut Context<Self>) -> Option<Status> {
        let (status, message, layout) = self.status_layout()?;
        let view = cx.weak_entity();
        let stopped = status == RunStatus::Stopped;
        let index = self.thread.borrow().turns().len().saturating_sub(1);
        let buttons = layout
            .into_iter()
            .map(|which| {
                let view = view.clone();
                let label = match which {
                    StatusButton::NewChat => "New chat".into(),
                    StatusButton::Dismiss => self.copy.dismiss.clone(),
                    StatusButton::Retry => self.copy.retry.clone(),
                    StatusButton::TryAgain | StatusButton::Reload => self.copy.try_again.clone(),
                    StatusButton::Continue if stopped => self.copy.resume.clone(),
                    StatusButton::Continue => self.copy.continue_label.clone(),
                    StatusButton::Stop => self.copy.stop.clone(),
                    StatusButton::Show => self.copy.show_approval.clone(),
                };
                let click = Box::new(move |window: &mut Window, cx: &mut App| {
                    let _ = view.update(cx, |view, cx| match which {
                        StatusButton::NewChat => {
                            if let Some(open) = &view.new_chat {
                                open(window, cx);
                            }
                        }
                        StatusButton::Dismiss => view.dismiss_status(cx),
                        StatusButton::Retry => view.regenerate(index, cx),
                        StatusButton::TryAgain => view.retry(cx),
                        StatusButton::Continue => view.resume(cx),
                        StatusButton::Stop => view.stop(cx),
                        StatusButton::Show => view.show_gate(window, cx),
                        StatusButton::Reload => view.retry_load(cx),
                    });
                }) as OnClick;
                (label, which, click)
            })
            .collect();
        Some(Status {
            status,
            message,
            buttons,
        })
    }
}

impl Render for ConversationView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.restore_returned(window, cx);
        let status = self.status(cx);
        let ask = self.ask_card(window, cx);
        self.sync_typed(window, cx);
        self.sync_spot(cx);
        let spot = self.spot();
        let marked = self.marked_turn();
        let find = self.find_bar(cx);
        let replies = Rc::new(self.replies.sync(&self.thread.borrow(), cx));
        let thread = self.thread.clone();
        let copy = self.copy.clone();
        let view = cx.weak_entity();
        let list = MessageScroller::new(
            "conversation-turns",
            self.scroller.clone(),
            move |index, window, cx| {
                let thread = thread.borrow();
                let Some(turn) = thread.turns().get(index) else {
                    return div().into_any_element();
                };
                let count = thread.turns().len();
                let last = index + 1 == count;
                let mut controls = controls(&view, index, cx);
                // The prompt's actions show while one of them has focus, so a
                // keyboard reaches them as a pointer does.
                let focus = window.use_keyed_state(
                    ElementId::NamedInteger("prompt-actions".into(), index as u64),
                    cx,
                    |_, cx| cx.focus_handle().tab_stop(false),
                );
                controls.prompt_focus = Some(focus.read(cx).clone());
                // The kit's list gives each row its own focus, so a click
                // beside a turn would rest there: the row gives it on to the
                // composer, as a click elsewhere away from text does (CH01.5).
                let row = window.use_keyed_state(
                    ElementId::NamedInteger("turn-row".into(), index as u64),
                    cx,
                    |_, cx| cx.focus_handle().tab_stop(false),
                );
                let row = row.read(cx).clone();
                let away = {
                    let row = row.clone();
                    let view = view.clone();
                    move |_: &ui::MouseUpEvent, window: &mut Window, cx: &mut App| {
                        if row.is_focused(window) {
                            let _ = view.update(cx, |view, cx| view.leave_to_composer(window, cx));
                        }
                    }
                };
                // The column: centred, at most 720 wide, 32 above the first
                // turn and below the last, 24 between turns.
                div()
                    .track_focus(&row)
                    .on_mouse_up(ui::MouseButton::Left, away)
                    .w_full()
                    .flex()
                    .justify_center()
                    .px(metrics::column_inset())
                    .when(index == 0, |this| this.pt_8())
                    .map(|this| if last { this.pb_8() } else { this.pb_6() })
                    .map(|this| match spot.as_ref().filter(|_| last) {
                        Some(spot) => spot.mark_row(this),
                        None => this,
                    })
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .max_w(metrics::column_width())
                            .children((marked == Some(index)).then(|| mark(cx.theme().ring, cx)))
                            .child(render_turn(
                                index,
                                turn,
                                last,
                                &copy,
                                controls,
                                replies.get(index).cloned().flatten(),
                                cx,
                            )),
                    )
                    .into_any_element()
            },
        )
        // The kit sets every gap and inset itself (design 0.2 thread.md):
        // none from the scroller.
        .with_list_style(StyleRefinement::default().pt_0().pb_0())
        .with_row_style(StyleRefinement::default().px_0().pb_0())
        .with_bottom_fade(cx.theme().background);

        let asked = |from_composer: bool| {
            let view = cx.weak_entity();
            move |cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.hold_ask(from_composer, cx));
            }
        };
        v_flex()
            .id("conversation")
            .track_focus(&self.focus)
            // The composer takes a drop on itself; one anywhere else on the
            // conversation goes to it too.
            .on_drop(
                cx.listener(|this, paths: &ui::ExternalPaths, _, cx| this.drop_files(paths, cx)),
            )
            // Escape stops the reply wherever in the conversation the
            // keyboard is, not only in the composer (CH03.3). An open
            // question takes its own Escape.
            .on_key_down(cx.listener(|this, event: &ui::KeyDownEvent, _, cx| {
                let busy = this.input_state().is_busy() && this.ask_card.is_none();
                if event.keystroke.key == "escape" && busy {
                    cx.stop_propagation();
                    this.stop(cx);
                }
            }))
            // A click away from any control or text leaves the keyboard
            // with the composer, so the next letters still go there
            // (CH01.5). Text clicked keeps it, to copy from.
            .on_mouse_up(
                ui::MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    // The kit's list takes a click on it, for Page Up and
                    // Page Down.
                    let list = this.scroller.read(cx).focus_handle().clone();
                    if this.focus.is_focused(window) || list.is_focused(window) {
                        this.leave_to_composer(window, cx);
                    }
                }),
            )
            .size_full()
            .min_h_0()
            .children(find)
            .child(div().flex_1().min_h_0().w_full().child(list))
            .child(
                v_flex()
                    .id("conversation-dock")
                    .w_full()
                    .min_h_0()
                    .items_center()
                    .gap_2()
                    .px(metrics::column_inset())
                    .children(status.map(crate::status::render))
                    // An open question sits above the composer. One too tall
                    // for the window scrolls; the composer keeps its place.
                    // The scroller reaches past the card on every side, for
                    // the card's edge and shadow.
                    .children(ask.map(|card| {
                        answers_with(v_flex(), asked(false))
                            .id("ask-card")
                            .w_full()
                            .max_w(metrics::column_width())
                            .min_h_0()
                            .child(
                                div()
                                    .id("ask-scroll")
                                    .overflow_y_scroll()
                                    // Room for the card's shadow, inside the
                                    // column's inset.
                                    .mx(-metrics::column_inset())
                                    .px(metrics::column_inset())
                                    .mt_neg_2()
                                    .pt_2()
                                    .mb_neg_6()
                                    .pb_6()
                                    .child(card),
                            )
                            .test_support()
                    }))
                    // Read-only, there is nothing to write in.
                    .when(!self.read_only, |dock| {
                        dock.child(
                            answers_with(div(), asked(true))
                                .id("composer")
                                .flex_none()
                                .w_full()
                                .max_w(metrics::column_width())
                                .child(self.composer.clone())
                                .test_support(),
                        )
                    })
                    .when(self.read_only, |dock| dock.pb_4()),
            )
    }
}

/// Try again and the version pager for the reply of the turn at `index`.
fn controls(view: &WeakEntity<ConversationView>, index: usize, cx: &App) -> ReplyControls {
    let Some(entity) = view.upgrade() else {
        return ReplyControls::default();
    };
    let this = entity.read(cx);
    let on_regenerate = this.can_regenerate(index).then(|| {
        let view = view.clone();
        Rc::new(move |_: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |view, cx| view.regenerate(index, cx));
        }) as crate::turn::Handler
    });
    let versions = this.versions(index).map(|(count, current)| {
        let view = view.clone();
        let pick = Rc::new(move |version: usize, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |view, cx| view.show_version(index, version, cx));
        }) as crate::turn::VersionHandler;
        (count, current, pick)
    });
    let on_edit = (this.can_regenerate(index) && this.editing().is_none()).then(|| {
        let view = view.clone();
        Rc::new(move |window: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |view, cx| view.begin_edit(index, window, cx));
        }) as crate::turn::Handler
    });
    let editing = this
        .editing
        .as_ref()
        .filter(|editing| editing.index == index)
        .map(|editing| {
            let (save, cancel) = (view.clone(), view.clone());
            crate::turn::EditBox {
                field: editing.field.clone(),
                on_save: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let _ = save.update(cx, |view, cx| view.save_edit(window, cx));
                }),
                on_cancel: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let _ = cancel.update(cx, |view, cx| view.cancel_edit(window, cx));
                }),
            }
        });
    let decide = view.clone();
    let on_decide = Rc::new(
        move |approval, decision, remember, _: &mut Window, cx: &mut App| {
            let _ = decide.update(cx, |view, cx| {
                view.decide_remembering(approval, decision, remember, cx)
            });
        },
    ) as crate::tools::DecideHandler;
    ReplyControls {
        on_regenerate,
        versions,
        on_edit,
        editing,
        prompt_focus: None,
        // Read-only, an approval card shows without its buttons.
        on_decide: (!this.is_read_only()).then_some(on_decide),
        deciding: this.deciding().to_vec(),
        refused: this.decisions_refused().to_vec(),
        typed: Some(this.typed_dialogs()),
        tool_rows: Some(this.tool_rows()),
        gates: this.gates(),
        spot: this.spot(),
        on_detail: this.on_detail(view),
        on_file: this.on_file(view),
        opened: this.opened_detail().cloned(),
        widgets: Some(this.shelf(view)),
        previews: this.preview_rows(index, view, cx),
        reasoning: this.reasoning(),
    }
}
