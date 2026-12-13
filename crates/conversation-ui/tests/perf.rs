// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The performance gate, measured: the 10,000-event thread opens in under
//! 300 ms and scrolls at 60 frames a second, and switching between two
//! 1,000-message conversations takes under 150 ms. The numbers that count
//! are the reference Mac's; anywhere else they are a guide.
//!
//! Drawn offscreen like the gallery, so it is opt-in, and only a release
//! build says anything:
//!
//! ```sh
//! PERF_GATE=1 cargo test -p conversation-ui --release --features test-support --test perf
//! ```
//!
//! It prints one line per measure. With `PERF_GATE=1` a measure over its
//! budget fails the run; without it the run only reports.

extern crate ui as gpui;

fn main() {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    perf::run();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    println!("perf: skipped; no headless renderer on this platform");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod perf {
    use conversation_host::{
        ConversationHost, FixtureHost, NewSession, ScriptedHost, ScriptedReply,
    };
    use conversation_model::schema::{Block, SessionId};
    use conversation_ui::{ConversationCopy, ConversationView};
    use harness_testkit::fixtures;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use ui::assets::AllAssets;
    use ui::prelude::*;
    use ui::test::TestWindowExt as _;
    use ui::{
        AnyWindowHandle, Bounds, Entity, HeadlessAppContext, InputEvent as _, MouseMoveEvent,
        ScrollDelta, ScrollEvent, Window, WindowBounds, WindowOptions, div, point, px, size,
    };

    const WIDTH: f32 = 960.;
    const HEIGHT: f32 = 900.;
    /// The gate's budgets.
    const OPEN: Duration = Duration::from_millis(300);
    const SWITCH: Duration = Duration::from_millis(150);
    /// One frame at 60 a second.
    const FRAME: Duration = Duration::from_micros(16_667);
    /// Wheel steps up the long thread, and how far each goes.
    const SCROLLS: usize = 120;
    const SCROLL_BY: f32 = 240.;
    /// Messages in each conversation switched between: half asked, half
    /// answered.
    const MESSAGES: usize = 1_000;
    /// Switches timed, after the first to each side.
    const SWITCHES: usize = 20;

    /// Two conversations, one shown at a time: what an app that keeps its
    /// open conversations does when the person picks another.
    struct Pair {
        views: [Entity<ConversationView>; 2],
        shown: usize,
    }

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.views[self.shown].clone())
        }
    }

    pub fn run() {
        let mut cx = HeadlessAppContext::with_platform(
            ui::platform::current_platform(true).text_system(),
            Arc::new(AllAssets),
            ui::platform::current_headless_renderer,
        );
        cx.allow_parking();
        cx.update(ui::init);
        if cfg!(debug_assertions) {
            println!("perf: a debug build; its numbers say nothing. Use --release.");
        }

        let mut over = Vec::new();
        let mut report = |name: &str, took: Duration, budget: Duration| {
            let state = if took <= budget { "within" } else { "OVER" };
            println!(
                "perf: {name}: {:.1} ms ({state} {:.1} ms)",
                took.as_secs_f64() * 1e3,
                budget.as_secs_f64() * 1e3
            );
            if took > budget {
                over.push(name.to_owned());
            }
        };

        let (open, frame) = long_thread(&mut cx);
        report("open the 10,000-event thread", open, OPEN);
        report("slowest frame scrolling it", frame, FRAME);
        let (first, later) = switches(&mut cx);
        report(
            "first switch between 1,000-message conversations",
            first,
            SWITCH,
        );
        report("slowest later switch", later, SWITCH);

        if std::env::var_os("PERF_GATE").is_some() && !over.is_empty() {
            eprintln!("perf: over budget: {}", over.join("; "));
            std::process::exit(1);
        }
    }

    fn options() -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(WIDTH), px(HEIGHT)),
            })),
            focus: false,
            show: false,
            ..Default::default()
        }
    }

    fn frame(cx: &mut HeadlessAppContext, handle: AnyWindowHandle) {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("the window is open");
    }

    /// How long the long thread takes from asking for it to its first
    /// frame, and its slowest frame while scrolling up through it.
    fn long_thread(cx: &mut HeadlessAppContext) -> (Duration, Duration) {
        let fixture = fixtures::all()
            .into_iter()
            .max_by_key(|fixture| fixture.events.len())
            .expect("the recorded fixtures");
        assert!(
            fixture.events.len() >= 10_000,
            "the long thread is recorded"
        );
        let host = FixtureHost::new(&fixture.events);
        let session = host.sessions().remove(0);
        let shared: Rc<dyn ConversationHost> = Rc::new(host);

        let start = Instant::now();
        let (handle, _) = cx
            .update(|cx| {
                ui::open_window(options(), cx, move |window, cx| {
                    cx.new(|cx| {
                        ConversationView::open(
                            shared,
                            session,
                            ConversationCopy::default(),
                            window,
                            cx,
                        )
                    })
                })
            })
            .expect("open the headless window");
        cx.run_until_parked();
        frame(cx, handle);
        let open = start.elapsed();

        // Let it settle at the newest message, then wheel up.
        cx.advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        frame(cx, handle);
        // The pointer rests on the thread; each wheel step draws a frame.
        let position = point(px(WIDTH / 2.), px(HEIGHT / 3.));
        cx.update_window(handle, |_, window, cx| {
            let moved = MouseMoveEvent {
                position,
                ..Default::default()
            };
            window.dispatch_event(moved.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        let mut slowest = Duration::ZERO;
        for _ in 0..SCROLLS {
            let start = Instant::now();
            cx.update_window(handle, |_, window, cx| {
                let wheel = ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(SCROLL_BY))),
                    ..Default::default()
                };
                window.dispatch_event(wheel.to_platform_input(), cx);
                window.render_frame(cx);
            })
            .expect("the window is open");
            slowest = slowest.max(start.elapsed());
            cx.run_until_parked();
        }
        cx.update_window(handle, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();
        (open, slowest)
    }

    /// A conversation of [`MESSAGES`] messages on `host`.
    fn long_conversation(cx: &mut HeadlessAppContext, host: &ScriptedHost) -> SessionId {
        let wait = |cx: &mut HeadlessAppContext| cx.run_until_parked();
        let created = host.create(NewSession {
            preset: "perf".into(),
            title: None,
            model: None,
            components: None,
        });
        let session = futures::executor::block_on(created).expect("a session");
        for turn in 0..MESSAGES / 2 {
            host.script(ScriptedReply::text(format!(
                "Answer {turn}: the plan has three parts. First the outline, \
                 then the draft, then a careful read of every line of it."
            )));
            let text = format!("Question {turn}: what comes next, and why?");
            let sent = host.send(&session, vec![Block::Text { text }]);
            futures::executor::block_on(sent).expect("sent");
            host.finish();
            wait(cx);
        }
        session
    }

    /// How long the first switch to a conversation not yet drawn takes,
    /// and the slowest of the switches after both were.
    fn switches(cx: &mut HeadlessAppContext) -> (Duration, Duration) {
        let host = ScriptedHost::new();
        let sessions = [long_conversation(cx, &host), long_conversation(cx, &host)];
        let shared: Rc<dyn ConversationHost> = Rc::new(host);
        let (handle, pair) = cx
            .update(|cx| {
                ui::open_window(options(), cx, move |window, cx| {
                    let views = sessions.map(|session| {
                        let host = shared.clone();
                        cx.new(|cx| {
                            ConversationView::open(
                                host,
                                session,
                                ConversationCopy::default(),
                                window,
                                cx,
                            )
                        })
                    });
                    cx.new(|_| Pair { views, shown: 0 })
                })
            })
            .expect("open the headless window");
        cx.run_until_parked();
        frame(cx, handle);

        let switch = |cx: &mut HeadlessAppContext| {
            let start = Instant::now();
            cx.update(|cx| {
                pair.update(cx, |pair, cx| {
                    pair.shown = 1 - pair.shown;
                    cx.notify();
                })
            });
            cx.run_until_parked();
            frame(cx, handle);
            start.elapsed()
        };
        let first = switch(cx);
        switch(cx);
        let later = (0..SWITCHES).map(|_| switch(cx)).max().unwrap_or_default();
        cx.update_window(handle, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();
        (first, later)
    }
}
