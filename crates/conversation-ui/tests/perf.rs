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
//!
//! `target/qa/perf.tsv` gets the same numbers beside the kept ones of
//! `PERF_KEPT`, a file of the same form. The budgets are the reference Mac's,
//! so on a machine with kept numbers those are the gate instead: with
//! `PERF_GATE=1` a measure a fifth slower than its kept number fails, and one
//! over its budget is only said. Kept numbers hold only for the kind of
//! machine they were measured on; `docs/screen-stories.md` says how the
//! weekly run keeps them. `PERF_RUNS` measures that often, each
//! time in a program of its own, and takes the middle, for a machine that
//! others share.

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
    use std::collections::BTreeMap;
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
    /// What is measured, on how much, and its budget.
    const MEASURES: [(&str, &str, Duration); 4] = [
        ("open the long thread", "10,000 events", OPEN),
        ("slowest frame scrolling it", "10,000 events", FRAME),
        (
            "first switch between conversations",
            "1,000 messages",
            SWITCH,
        ),
        ("slowest later switch", "1,000 messages", SWITCH),
    ];
    /// How many times its kept number a measure may take.
    const SLOWER: f64 = 1.2;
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
        // One run of several: measure, and say only the numbers.
        if std::env::var_os(ONE).is_some() {
            for took in measure() {
                println!("{ONE} {}", took.as_nanos());
            }
            return;
        }
        if cfg!(debug_assertions) {
            println!("perf: a debug build; its numbers say nothing. Use --release.");
        }
        let runs = std::env::var("PERF_RUNS").ok();
        let runs = runs.map_or(1, |n| n.parse().expect("PERF_RUNS is a number"));
        let mut took: [Vec<Duration>; 4] = Default::default();
        for _ in 0..runs {
            for (all, one) in took.iter_mut().zip(apart()) {
                all.push(one);
            }
        }
        let kept = kept();
        let mut over = Vec::new();
        let mut table = String::from("measure\tsize\tms\tratio\n");
        for ((name, size, budget), mut took) in MEASURES.into_iter().zip(took) {
            took.sort();
            let took = took[took.len() / 2];
            let ms = took.as_secs_f64() * 1e3;
            let state = if took <= budget { "within" } else { "OVER" };
            let budget_ms = budget.as_secs_f64() * 1e3;
            println!("perf: {name}: {ms:.1} ms ({state} {budget_ms:.1} ms)");
            // A measure with no kept number yet has no ratio, and its budget
            // is its gate.
            let ratio = kept.get(name).map(|kept| ms / kept);
            if ratio.is_none() && took > budget {
                over.push(format!("{name} is over its budget"));
            }
            if let Some(ratio) = ratio.filter(|ratio| *ratio > SLOWER) {
                over.push(format!("{name} takes {ratio:.2} times its kept number"));
            }
            let ratio = ratio.map_or("-".into(), |ratio| format!("{ratio:.2}"));
            table += &format!("{name}\t{size}\t{ms:.1}\t{ratio}\n");
        }
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/qa");
        std::fs::create_dir_all(folder).expect("target/qa");
        std::fs::write(format!("{folder}/perf.tsv"), table).expect("perf.tsv");

        if !over.is_empty() {
            eprintln!("perf: {}", over.join("; "));
            if std::env::var_os("PERF_GATE").is_some() {
                std::process::exit(1);
            }
        }
    }

    /// Set for a run of this program that only measures.
    const ONE: &str = "PERF_ONE";

    /// The measures, taken in a program of their own: opening and the first
    /// switch count what a program does once, such as reading fonts.
    fn apart() -> [Duration; 4] {
        let program = std::env::current_exe().expect("this program");
        let run = std::process::Command::new(program)
            .env(ONE, "1")
            .output()
            .expect("a run of its own");
        let said = String::from_utf8_lossy(&run.stdout);
        assert!(
            run.status.success(),
            "the run failed: {said}{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let lines = said.lines().filter_map(|line| line.strip_prefix(ONE));
        let took: Vec<Duration> = lines
            .map(|line| Duration::from_nanos(line.trim().parse().expect("a number")))
            .collect();
        took.try_into().expect("a number for each measure")
    }

    fn measure() -> [Duration; 4] {
        let mut cx = HeadlessAppContext::with_platform(
            ui::platform::current_platform(true).text_system(),
            Arc::new(AllAssets),
            ui::platform::current_headless_renderer,
        );
        cx.allow_parking();
        cx.update(ui::init);
        let (open, frame) = long_thread(&mut cx);
        let (first, later) = switches(&mut cx);
        [open, frame, first, later]
    }

    /// The numbers kept from an earlier run, by measure.
    fn kept() -> BTreeMap<String, f64> {
        let Some(path) = std::env::var_os("PERF_KEPT") else {
            return BTreeMap::new();
        };
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.to_string_lossy()));
        let rows = text.lines().skip(1).map(|row| {
            let mut cells = row.split('\t');
            let (name, ms) = (cells.next(), cells.nth(1));
            let ms = ms.and_then(|ms| ms.parse().ok());
            (name.unwrap_or_default().to_owned(), ms.expect(row))
        });
        rows.collect()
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
