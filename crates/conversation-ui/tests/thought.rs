// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reasoning row once a reply is written: it says how long the model
//! thought and opens to the reasoning. A reply without reasoning has none.
//! The app chooses whether the row starts open, closed or is left out.

extern crate ui as gpui;

use conversation_host::{ConversationHost, ScriptedHost, ScriptedReply};
use conversation_ui::{ConversationCopy, ConversationView, ReasoningDisplay};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

fn open(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<ConversationView>, ScriptedHost) {
    cx.update(ui::init);
    let host = ScriptedHost::new();
    let (window, view) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let (window, view) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(800.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    ConversationView::new(shared, "test", ConversationCopy::default(), window, cx)
                })
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), view)
    });
    (window, view, host)
}

fn row_shown(cx: &mut TestAppContext, window: WindowHandle<Root>) -> bool {
    row_open(cx, window).is_some()
}

/// Whether the row is open, if it is drawn.
fn row_open(cx: &mut TestAppContext, window: WindowHandle<Root>) -> Option<bool> {
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        // The row is a disclosure button; its head is the part a person
        // presses.
        // A row open from the start goes by its own name.
        ["thought-row", "thought-row-open"]
            .into_iter()
            .find_map(|name| {
                let row = ElementId::NamedInteger(name.into(), 0);
                window
                    .try_find(ElementId::NamedChild(row.into(), "head".into()))
                    .map(|head| head.expanded() == Some(true))
            })
    })
    .expect("the window is open")
}

#[ui::test]
fn a_reply_with_reasoning_says_how_long_it_thought(cx: &mut TestAppContext) {
    let (window, view, host) = open(cx);
    host.script(ScriptedReply::text("Four.").with_reasoning("Two and two make four."));
    cx.update(|cx| view.update(cx, |view, cx| view.send("Two and two?".into(), cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();

    let turn = cx.update(|cx| {
        view.read(cx)
            .thread()
            .turns()
            .last()
            .cloned()
            .expect("a turn")
    });
    assert_eq!(turn.thinking(), "Two and two make four.");
    assert!(
        turn.thought_ms.is_some_and(|ms| ms > 0),
        "{:?}",
        turn.thought_ms
    );
    assert!(row_shown(cx, window));
}

#[ui::test]
fn a_reply_without_reasoning_has_no_row(cx: &mut TestAppContext) {
    let (window, view, host) = open(cx);
    host.script(ScriptedReply::text("Four."));
    cx.update(|cx| view.update(cx, |view, cx| view.send("Two and two?".into(), cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();

    let turn = cx.update(|cx| {
        view.read(cx)
            .thread()
            .turns()
            .last()
            .cloned()
            .expect("a turn")
    });
    assert_eq!(turn.reply(), "Four.");
    assert_eq!(turn.thought_ms, None);
    assert!(!row_shown(cx, window));
}

/// Send a prompt whose reply reasons, with the view's reasoning shown as
/// `display`, and let the reply finish.
fn reply_with_reasoning(cx: &mut TestAppContext, display: ReasoningDisplay) -> WindowHandle<Root> {
    let (window, view, host) = open(cx);
    cx.update(|cx| view.update(cx, |view, cx| view.set_reasoning(display, cx)));
    host.script(ScriptedReply::text("Four.").with_reasoning("Two and two make four."));
    cx.update(|cx| view.update(cx, |view, cx| view.send("Two and two?".into(), cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();
    window
}

#[ui::test]
fn the_row_starts_closed_by_default(cx: &mut TestAppContext) {
    let window = reply_with_reasoning(cx, ReasoningDisplay::default());
    assert_eq!(row_open(cx, window), Some(false));
}

#[ui::test]
fn expanded_the_row_starts_open(cx: &mut TestAppContext) {
    let window = reply_with_reasoning(cx, ReasoningDisplay::Expanded);
    assert_eq!(row_open(cx, window), Some(true));
}

#[ui::test]
fn a_change_of_display_shows_on_a_reply_already_drawn(cx: &mut TestAppContext) {
    let (window, view, host) = open(cx);
    host.script(ScriptedReply::text("Four.").with_reasoning("Two and two make four."));
    cx.update(|cx| view.update(cx, |view, cx| view.send("Two and two?".into(), cx)));
    cx.run_until_parked();
    host.finish();
    assert_eq!(row_open(cx, window), Some(false));
    for (display, open) in [
        (ReasoningDisplay::Expanded, Some(true)),
        (ReasoningDisplay::Collapsed, Some(false)),
        (ReasoningDisplay::Hidden, None),
    ] {
        cx.update(|cx| view.update(cx, |view, cx| view.set_reasoning(display, cx)));
        assert_eq!(row_open(cx, window), open, "{display:?}");
    }
}

/// Whether the reasoning row of the turn at `index` is open, if drawn.
#[cfg(feature = "test-support")]
fn open_at(cx: &mut TestAppContext, window: WindowHandle<Root>, index: u64) -> Option<bool> {
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        ["thought-row", "thought-row-open"]
            .into_iter()
            .find_map(|name| {
                let row = ElementId::NamedInteger(name.into(), index);
                window
                    .try_find(ElementId::NamedChild(row.into(), "head".into()))
                    .map(|head| head.expanded() == Some(true))
            })
    })
    .expect("the window is open")
}

#[cfg(feature = "test-support")]
#[ui::test]
fn a_change_of_display_reaches_replies_off_screen(cx: &mut TestAppContext) {
    const REPLIES: u64 = 12;
    let (window, view, host) = open(cx);
    let reasoning = ["One step, then the next."; 12].join("\n\n");
    for _ in 0..REPLIES {
        host.script(ScriptedReply::text("Four.").with_reasoning(&reasoning));
        cx.update(|cx| view.update(cx, |view, cx| view.send("Two and two?".into(), cx)));
        cx.run_until_parked();
        host.finish();
        // Each is drawn, and so measured, with its reasoning closed.
        let _ = row_open(cx, window);
    }
    // The list follows its end: the first replies are off screen.
    assert_eq!(open_at(cx, window, 0), None);
    assert_eq!(open_at(cx, window, REPLIES - 1), Some(false));

    let expanded = ReasoningDisplay::Expanded;
    cx.update(|cx| view.update(cx, |view, cx| view.set_reasoning(expanded, cx)));
    assert_eq!(open_at(cx, window, REPLIES - 1), Some(true));
    // Every reply changed, the ones off screen too: each is open, at the
    // top of the list, when the person scrolls back to it.
    for index in [0, 5] {
        cx.update(|cx| view.update(cx, |view, cx| view.scroll_to_row(index as usize, cx)));
        assert_eq!(open_at(cx, window, index), Some(true), "reply {index}");
        assert_eq!(
            open_at(cx, window, index + 3),
            None,
            "reply {index} is open and tall"
        );
    }
}

#[ui::test]
fn hidden_a_written_reply_has_no_row(cx: &mut TestAppContext) {
    let window = reply_with_reasoning(cx, ReasoningDisplay::Hidden);
    assert_eq!(row_open(cx, window), None);
}

#[test]
fn reasoning_displays_round_trip_by_id() {
    for display in ReasoningDisplay::ALL {
        assert_eq!(ReasoningDisplay::from_id(display.id()), display);
    }
    assert_eq!(
        ReasoningDisplay::from_id("sideways"),
        ReasoningDisplay::Collapsed
    );
}

#[test]
fn the_time_reads_in_whole_seconds_then_minutes() {
    let copy = ConversationCopy::default();
    assert_eq!(copy.thought_for(None), "Thought");
    assert_eq!(copy.thought_for(Some(0)), "Thought for 1 second");
    assert_eq!(copy.thought_for(Some(1_000)), "Thought for 1 second");
    assert_eq!(copy.thought_for(Some(1_200)), "Thought for 2 seconds");
    assert_eq!(copy.thought_for(Some(59_000)), "Thought for 59 seconds");
    assert_eq!(copy.thought_for(Some(60_000)), "Thought for 1 minute");
    assert_eq!(copy.thought_for(Some(150_000)), "Thought for 3 minutes");
}
