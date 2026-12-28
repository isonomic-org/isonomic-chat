// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Playing one screen at one window size.

use std::rc::Rc;
use std::time::{Duration, Instant};

use conversation_host::{ConversationHost, FixtureHost, ScriptedHost};
use isonomic_chat::copy::DayPart;
use isonomic_chat::{Backend, ChatShell};
use ui::component::{Theme, ThemeMode};
use ui::test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _};
use ui::{
    AppContext as _, Bounds, Focusable as _, HeadlessAppContext, InputEvent as _, MouseMoveEvent,
    Pixels, Point, ScrollDelta, ScrollEvent, WindowBounds, WindowOptions, point, px, size,
};

use crate::looks::{self, Wrong};
use crate::paint::{self, Frame, Run};
use crate::scene::Scene;
use crate::states::{State, World};

/// A window size, with the text size and the theme it is played in.
pub struct Row {
    pub id: &'static str,
    size: (f32, f32),
    text: Option<f32>,
    theme: ThemeMode,
}

const fn row(id: &'static str, size: (f32, f32), text: Option<f32>, theme: ThemeMode) -> Row {
    Row {
        id,
        size,
        text,
        theme,
    }
}

/// The sizes, as `docs/screen-stories.md` lists them.
pub const ROWS: &[Row] = &[
    row("W1", (1440., 900.), None, ThemeMode::Light),
    row("W2", (900., 700.), None, ThemeMode::Dark),
    row("W3", (800., 600.), Some(24.), ThemeMode::Light),
    row("W4", (1920., 1200.), None, ThemeMode::Dark),
    row("W5", (3440., 1440.), None, ThemeMode::Light),
    row("W6", (720., 900.), Some(24.), ThemeMode::Dark),
    row("W7", (1440., 900.), Some(13.), ThemeMode::Light),
];

/// Stops looked at on the way down a screen, and how often Tab is pressed.
const STOPS: usize = 40;
const TABS: usize = 250;
/// The same for a screen too long to go all the way through.
const LONG_STOPS: usize = 3;
const LONG_TABS: usize = 12;

pub struct Played {
    pub id: String,
    pub row: &'static str,
    pub wrong: Wrong,
    pub took: Duration,
}

struct Stage<'a> {
    scene: Scene<'a>,
    frame: Frame,
    within: Option<&'static str>,
    wrong: Wrong,
}

pub fn play(state: &State, row: &'static Row) -> Played {
    let start = Instant::now();
    let (mut cx, frame) = paint::context();
    cx.allow_parking();
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
        Theme::change(row.theme, None, cx);
        if let Some(text) = row.text {
            Theme::global_mut(cx).font_size = px(text);
        }
    });
    let (host, backend) = backend(&state.world);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(row.size.0), px(row.size.1)),
        })),
        ..Default::default()
    };
    let (handle, shell) = cx
        .update(|cx| {
            ui::open_window(options, cx, |window, cx| {
                let keeps = backend.is_some();
                let shell = cx.new(|cx| ChatShell::new(backend, window, cx));
                if keeps {
                    let files = Rc::new(conversation_host::MemoryFiles::new());
                    shell.update(cx, |shell, cx| shell.set_files(files, cx));
                }
                // As the window does when it shows Chat.
                let focus = shell.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                shell
            })
        })
        .expect("open the headless window");
    cx.run_until_parked();
    let mut stage = Stage {
        scene: Scene {
            cx: &mut cx,
            handle,
            shell,
            host,
        },
        frame,
        within: state.within,
        wrong: Wrong::new(),
    };
    stage
        .scene
        .shell(|shell, _, cx| shell.set_day_part(DayPart::Morning, cx));
    stage.scene.frame();
    (state.setup)(&mut stage.scene);
    stage.settle();
    if let Some(sheet) = state.sheet {
        let open = stage
            .scene
            .cx
            .update_window(handle, |_, window, _| window.try_find(sheet).is_some());
        if open.expect("the window is open") {
            stage.within = Some(sheet);
        }
    }
    let (stops, tabs) = match state.long {
        true => (LONG_STOPS, LONG_TABS),
        false => (STOPS, TABS),
    };
    let listed = stage.arrow_through();
    stage.tab_through(tabs, state.long, listed);
    stage.scroll_through(stops);
    let wrong = stage.wrong;
    cx.update_window(handle, |_, window, _| window.remove_window())
        .expect("the window is open");
    cx.run_until_parked();
    Played {
        id: state.id.clone(),
        row: row.id,
        wrong,
        took: start.elapsed(),
    }
}

fn backend(world: &World) -> (Option<ScriptedHost>, Option<Backend>) {
    let on = |host: Rc<dyn ConversationHost>| Backend {
        host,
        store: Rc::new(isonomic_chat::store::MemoryStore::default()),
        install_model: None,
    };
    match world {
        World::Demo => (None, None),
        World::Live(before) => {
            let host = ScriptedHost::new();
            before(&host);
            (Some(host.clone()), Some(on(Rc::new(host))))
        }
        World::Log(events) => (None, Some(on(Rc::new(FixtureHost::new(&events()))))),
    }
}

impl Stage<'_> {
    /// Let what moves come to rest.
    fn settle(&mut self) {
        let cx: &mut HeadlessAppContext = self.scene.cx;
        cx.run_until_parked();
        cx.update_window(self.scene.handle, |_, window, cx| window.render_frame(cx))
            .expect("the window is open");
        cx.advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
    }

    /// Draw a frame, check it, and say what it painted.
    fn look(&mut self) -> Vec<Run> {
        let (within, frame, wrong) = (self.within, &self.frame, &mut self.wrong);
        self.scene
            .cx
            .update_window(self.scene.handle, |_, window, cx| {
                window.render_frame(cx);
                window.render_to_image().expect("the frame is read");
                let painted = frame.lock().unwrap().clone();
                looks::frame(window, &painted, within, wrong);
                painted
            })
            .expect("the window is open")
    }

    /// Where the wheel is turned: over the middle of each part of the
    /// screen that may scroll by itself.
    fn columns(&mut self) -> Vec<Point<Pixels>> {
        let within = self.within;
        self.scene
            .cx
            .update_window(self.scene.handle, |_, window, _| {
                let view = window.viewport_size();
                let middle = point(view.width / 2., view.height / 2.);
                if within.is_some() {
                    return vec![middle];
                }
                let mut columns: Vec<_> = [
                    "chat_sidebar",
                    "conversation_pane",
                    "second_pane",
                    "ask-card",
                ]
                .iter()
                .filter_map(|id| window.try_find(*id))
                .filter(ElementSnapshot::visible)
                .map(|part| part.bounds().center())
                .collect();
                if columns.is_empty() {
                    columns.push(middle);
                }
                columns
            })
            .expect("the window is open")
    }

    fn wheel(&mut self, position: Point<Pixels>, by: f32) {
        self.scene
            .cx
            .update_window(self.scene.handle, |_, window, cx| {
                let moved = MouseMoveEvent {
                    position,
                    ..Default::default()
                };
                window.dispatch_event(moved.to_platform_input(), cx);
                window.render_frame(cx);
                let wheel = ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(by))),
                    ..Default::default()
                };
                window.dispatch_event(wheel.to_platform_input(), cx);
                window.render_frame(cx);
            })
            .expect("the window is open");
        self.scene.cx.run_until_parked();
    }

    /// Look at the screen as it opens, then from the top of each column to
    /// its end.
    fn scroll_through(&mut self, stops: usize) {
        // A tooltip that Tab left behind is still moving.
        self.settle();
        self.look();
        for column in self.columns() {
            self.wheel(column, 1_000_000.);
            let mut last = self.look();
            for _ in 0..stops {
                self.wheel(column, -300.);
                let now = self.look();
                if now == last {
                    break;
                }
                last = now;
            }
        }
    }

    /// Press the arrow keys through what an open menu or list offers. Says which
    /// entries the highlight came to: an entry has it when it says it is
    /// selected, or when what is behind its words changes.
    fn arrow_through(&mut self) -> Vec<ElementSnapshot> {
        let entries = self.entries();
        let mut reached: Vec<ElementSnapshot> = Vec::new();
        if entries.is_empty() {
            return reached;
        }
        // A list may open with the highlight in its middle and stop at its
        // ends: go down, then all the way up.
        let mut last = self.look();
        let down = std::iter::repeat_n("down", entries.len() + 1);
        for key in down.chain(std::iter::repeat_n("up", entries.len() + 1)) {
            self.scene
                .cx
                .update_window(self.scene.handle, |_, window, cx| window.press(key, cx))
                .expect("the window is open");
            // The highlight fades in.
            self.settle();
            let now = self.look();
            for entry in self.entries() {
                let has_it = entry.selected() == Some(true)
                    || looks::ground(&entry, &now) != looks::ground(&entry, &last);
                if has_it && !reached.iter().any(|seen| seen.path() == entry.path()) {
                    reached.push(entry);
                }
            }
            last = now;
        }
        reached
    }

    fn entries(&mut self) -> Vec<ElementSnapshot> {
        let within = self.within;
        self.scene
            .cx
            .update_window(self.scene.handle, |_, window, _| {
                let all = window.elements().into_iter();
                all.filter(|e| looks::is_entry(e) && looks::inside(e.path(), within))
                    .filter(|e| e.visible() && e.disabled() != Some(true))
                    .collect()
            })
            .expect("the window is open")
    }

    /// Press Tab until the keyboard comes round again: every control on
    /// show was reached, and it was never stuck.
    fn tab_through(&mut self, tabs: usize, long: bool, mut reached: Vec<ElementSnapshot>) {
        let mut seen = Vec::new();
        let mut unnamed = 0;
        let mut round = false;
        for _ in 0..tabs {
            self.scene
                .cx
                .update_window(self.scene.handle, |_, window, cx| window.press("tab", cx))
                .expect("the window is open");
            // A list may scroll to the next stop and hand focus on a frame later.
            self.scene.cx.run_until_parked();
            let (focus, element) = self
                .scene
                .cx
                .update_window(self.scene.handle, |_, window, cx| {
                    window.render_frame(cx);
                    (window.focused(cx), looks::focused(window))
                })
                .expect("the window is open");
            let Some(focus) = focus else { continue };
            if seen.last() == Some(&focus) && seen.len() > 1 {
                self.wrong
                    .insert(("reachable", format!("Tab stays on stop {}", seen.len())));
                return;
            }
            if seen.contains(&focus) {
                round = true;
                break;
            }
            seen.push(focus);
            match element {
                Some(element) if looks::is_control(&element) => reached.push(element),
                _ => unnamed += 1,
            }
        }
        if long {
            return;
        }
        if !round {
            self.wrong
                .insert(("reachable", "Tab never comes round again".into()));
            return;
        }
        let (within, wrong) = (self.within, &mut self.wrong);
        self.scene
            .cx
            .update_window(self.scene.handle, |_, window, cx| {
                window.render_frame(cx);
                looks::missed(window, &reached, unnamed, within, wrong);
            })
            .expect("the window is open");
    }
}
