// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding words in the conversation: a bar over the turns that counts the
//! turns that have them and goes from one to the next, and going straight
//! to a turn that was found elsewhere.

use super::ConversationView;
use crate::metrics;
use conversation_host::found::{folded, said, within, words};
use conversation_model::schema::TurnId;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::{Input, InputEvent, InputState};
use ui::component::toolbar::Toolbar;
use ui::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, Hsla, KeyDownEvent, SharedString, Subscription, Task};
use ui::{TestSupportExt as _, Window, div};

/// The words of finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindCopy {
    /// The empty field.
    pub placeholder: SharedString,
    /// Which turn of those that have the words shows: `{at}` of `{all}`.
    pub count: SharedString,
    /// When no turn has them.
    pub none: SharedString,
    /// Goes to the turn before.
    pub previous: SharedString,
    /// Goes to the next.
    pub next: SharedString,
    /// Closes the bar.
    pub close: SharedString,
}

impl Default for FindCopy {
    fn default() -> Self {
        Self {
            placeholder: "Find in this conversation".into(),
            count: "{at} of {all}".into(),
            none: "No results".into(),
            previous: "Previous result".into(),
            next: "Next result".into(),
            close: "Close".into(),
        }
    }
}

/// A turn as it was last looked through.
struct Looked {
    revision: u64,
    text: String,
    has: bool,
}

/// The open bar.
struct Bar {
    field: Entity<InputState>,
    words: Vec<String>,
    looked: Vec<Looked>,
    /// The turns that have the words.
    hits: Vec<usize>,
    /// The one that shows.
    at: Option<usize>,
    _typed: Subscription,
}

/// What is looked for, and the turn that was gone to.
#[derive(Default)]
pub(super) struct Finding {
    bar: Option<Bar>,
    /// A turn to go to once it is here.
    wanted: Option<TurnId>,
    /// The turn gone to, marked for a moment.
    marked: Option<TurnId>,
    _unmark: Option<Task<()>>,
}

impl ConversationView {
    /// Bring a turn into sight and mark it for a moment: now, or once it
    /// has been read.
    pub fn go_to_turn(&mut self, turn: &str, cx: &mut Context<Self>) {
        self.finding.wanted = Some(TurnId(turn.to_owned()));
        self.go_to_wanted(cx);
    }

    fn go_to_wanted(&mut self, cx: &mut Context<Self>) {
        let Some(wanted) = &self.finding.wanted else {
            return;
        };
        let at = (self.thread.borrow().turns().iter()).position(|turn| turn.spans(wanted));
        let Some(at) = at else {
            return;
        };
        self.finding.marked = self.finding.wanted.take();
        self.finding._unmark = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(metrics::mark_time()).await;
            let _ = this.update(cx, |this, cx| {
                this.finding.marked = None;
                cx.notify();
            });
        }));
        self.scroll_to_turn(at, cx);
    }

    fn scroll_to_turn(&self, at: usize, cx: &mut Context<Self>) {
        self.scroller
            .update(cx, |scroller, cx| scroller.scroll_to_item(at, cx));
        cx.notify();
    }

    /// The person moved on: go nowhere any more.
    pub(super) fn stay(&mut self) {
        self.finding.wanted = None;
        self.finding.marked = None;
    }

    /// The turn marked now: the one gone to, or the one found.
    pub fn marked_turn(&self) -> Option<usize> {
        let gone_to = self.finding.marked.as_ref().and_then(|marked| {
            let thread = self.thread.borrow();
            thread.turns().iter().position(|turn| turn.spans(marked))
        });
        gone_to.or_else(|| self.finding.bar.as_ref()?.at)
    }

    /// The turn at the top of what shows, for a test.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn first_turn_shown(&self, cx: &App) -> usize {
        self.scroller.read(cx).logical_scroll_top().item_ix
    }

    /// Open the bar, or go back to its field.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finding.bar.is_none() {
            let placeholder = self.copy.find.placeholder.clone();
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            let typed = cx.subscribe_in(&field, window, |this, _, event, _, cx| match event {
                InputEvent::Change => this.find_typed(cx),
                InputEvent::PressEnter { shift, .. } => this.find_step(!shift, cx),
                _ => {}
            });
            self.finding.bar = Some(Bar {
                field,
                words: Vec::new(),
                looked: Vec::new(),
                hits: Vec::new(),
                at: None,
                _typed: typed,
            });
        }
        if let Some(bar) = &self.finding.bar {
            bar.field.update(cx, |field, cx| field.focus(window, cx));
        }
        cx.notify();
    }

    /// Close the bar; the composer takes the keyboard back.
    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finding.bar.take().is_some() {
            self.focus_composer(window, cx);
            cx.notify();
        }
    }

    /// Whether the bar is open.
    pub fn is_finding(&self) -> bool {
        self.finding.bar.is_some()
    }

    /// What the bar says about the words typed, if any were.
    pub fn find_status(&self) -> Option<SharedString> {
        let bar = self.finding.bar.as_ref()?;
        if bar.words.is_empty() {
            return None;
        }
        let at = bar
            .at
            .and_then(|at| bar.hits.iter().position(|hit| *hit == at));
        let copy = &self.copy.find;
        Some(match at {
            Some(at) => copy
                .count
                .replace("{at}", &(at + 1).to_string())
                .replace("{all}", &bar.hits.len().to_string())
                .into(),
            None => copy.none.clone(),
        })
    }

    fn find_typed(&mut self, cx: &mut Context<Self>) {
        self.stay();
        let Some(bar) = &mut self.finding.bar else {
            return;
        };
        bar.words = words(&bar.field.read(cx).value());
        // From the turn that shows, or the one at the top.
        let top = self.scroller.read(cx).logical_scroll_top().item_ix;
        let from = bar.at.unwrap_or(top);
        for looked in &mut bar.looked {
            looked.has = within(&looked.text, &bar.words);
        }
        self.look_through();
        let Some(bar) = &mut self.finding.bar else {
            return;
        };
        let after = bar.hits.iter().find(|hit| **hit >= from);
        bar.at = after.or(bar.hits.last()).copied();
        match bar.at {
            Some(at) => self.scroll_to_turn(at, cx),
            None => cx.notify(),
        }
    }

    /// Look through the turns that are new or changed.
    fn look_through(&mut self) {
        let Some(bar) = &mut self.finding.bar else {
            return;
        };
        if bar.words.is_empty() {
            bar.hits.clear();
            bar.at = None;
            return;
        }
        let thread = self.thread.borrow();
        let turns = thread.turns();
        bar.looked.truncate(turns.len());
        for (at, turn) in turns.iter().enumerate() {
            let known = bar.looked.get(at);
            if known.is_some_and(|looked| looked.revision == turn.revision) {
                continue;
            }
            let text = folded(&said(turn));
            let looked = Looked {
                revision: turn.revision,
                has: within(&text, &bar.words),
                text,
            };
            match bar.looked.get_mut(at) {
                Some(known) => *known = looked,
                None => bar.looked.push(looked),
            }
        }
        let has = bar.looked.iter().enumerate().filter(|(_, turn)| turn.has);
        bar.hits = has.map(|(at, _)| at).collect();
        // The one that shows may have changed: the nearest does then.
        let before = bar.at.take();
        bar.at = before.and_then(|before| {
            let after = bar.hits.iter().find(|hit| **hit >= before);
            after.or(bar.hits.last()).copied()
        });
    }

    /// The turns changed: the found ones may have too, and one waited for
    /// may be here.
    pub(super) fn turns_changed(&mut self, cx: &mut Context<Self>) {
        self.look_through();
        self.go_to_wanted(cx);
    }

    /// The turns are read anew: none is known any more.
    pub(super) fn turns_gone(&mut self) {
        if let Some(bar) = &mut self.finding.bar {
            bar.looked.clear();
        }
    }

    /// Go to the next turn that has the words, or the one before; round
    /// again from the other end.
    pub fn find_step(&mut self, on: bool, cx: &mut Context<Self>) {
        self.stay();
        let Some(bar) = &mut self.finding.bar else {
            return;
        };
        if bar.hits.is_empty() {
            return;
        }
        let at = bar
            .at
            .and_then(|at| bar.hits.iter().position(|hit| *hit == at));
        let all = bar.hits.len();
        let next = match (at, on) {
            (Some(at), true) => (at + 1) % all,
            (Some(at), false) => (at + all - 1) % all,
            (None, _) => 0,
        };
        let hit = bar.hits[next];
        bar.at = Some(hit);
        self.scroll_to_turn(hit, cx);
    }

    pub(super) fn find_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bar = self.finding.bar.as_ref()?;
        let copy = &self.copy.find;
        let none = bar.hits.len() < 2;
        let button = |id: &'static str, icon: IconName, name: &SharedString| {
            Button::new(id)
                .ghost()
                .icon(icon)
                .tooltip(name.clone())
                .accessibility_label(name.clone())
        };
        let status = self.find_status().map(|status| {
            div()
                .id("find-status")
                .flex_none()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .role(ui::Role::Status)
                .aria_label(status.clone())
                .child(status)
                .test_support()
        });
        let field = Input::new(&bar.field)
            .id("find-field")
            .small()
            .aria_label(copy.placeholder.clone());
        // Keep the text field outside the toolbar's arrow-key navigation.
        let controls = Toolbar::new("find-controls")
            .small()
            .p_0()
            .child(
                button("find-previous", IconName::ChevronUp, &copy.previous)
                    .disabled(none)
                    .on_click(cx.listener(|this, _, _, cx| this.find_step(false, cx))),
            )
            .child(
                button("find-next", IconName::ChevronDown, &copy.next)
                    .disabled(none)
                    .on_click(cx.listener(|this, _, _, cx| this.find_step(true, cx))),
            )
            .child(
                button("find-close", IconName::Close, &copy.close)
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            );
        let row = h_flex()
            .id("find-bar")
            .w_full()
            .max_w(metrics::column_width())
            .gap_1()
            .child(div().flex_1().min_w_0().child(field))
            .children(status)
            .child(controls)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close_find(window, cx);
                }
            }))
            .test_support();
        let theme = cx.theme();
        let bar = div()
            .flex_none()
            .w_full()
            .flex()
            .justify_center()
            .px(metrics::column_inset())
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(row);
        Some(bar.into_any_element())
    }
}

/// The line around the marked turn, a little outside its column.
pub(super) fn mark(color: Hsla, cx: &App) -> AnyElement {
    div()
        .absolute()
        .top_neg_2()
        .bottom_neg_2()
        .left_neg_3()
        .right_neg_3()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(color)
        .into_any_element()
}
