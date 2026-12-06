// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The assistant panel drawn offscreen, light and dark, with the fake
//! client tool: an empty panel, a call answered, and a call that waits for
//! the person's approval. Written to `target/gallery/<theme>/assistant-*.png`
//! (or under `$GALLERY_DIR`). Needs the same renderer as the gallery:
//!
//! ```sh
//! cargo test -p conversation-ui --features test-support --test assistant_shots
//! ```

#[path = "assistant/host.rs"]
#[allow(dead_code)]
mod host;
#[path = "assistant/tool.rs"]
mod tool;

fn main() {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    shots::run();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    println!("assistant shots: skipped; no headless renderer on this platform");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod shots {
    use super::host::{FakeHost, Script};
    use super::tool::AddNote;
    use conversation_host::ConversationHost;
    use conversation_model::schema::{Effect, Value};
    use conversation_ui::{AssistantCopy, AssistantPanel, ClientChannel, ClientTool};
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;
    use ui::assets::AllAssets;
    use ui::component::{Theme, ThemeMode};
    use ui::test::TestWindowExt as _;
    use ui::{
        AnyWindowHandle, AppContext as _, Bounds, Entity, HeadlessAppContext, WindowBounds,
        WindowOptions, px, size,
    };

    const WIDTH: f32 = 420.;
    const HEIGHT: f32 = 760.;

    fn json(text: &str) -> Value {
        serde_json::from_str(text).expect("json")
    }

    fn note(text: &str) -> Script {
        Script {
            call: Some(("add_note".into(), json(&format!(r#"{{"text":"{text}"}}"#)))),
            answer: "Done. {result} It is at the end of the document.".into(),
            ..Script::default()
        }
    }

    pub fn run() {
        let out = PathBuf::from(std::env::var("GALLERY_DIR").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/gallery").into()
        }));
        let mut cx = HeadlessAppContext::with_platform(
            ui::platform::current_platform(true).text_system(),
            Arc::new(AllAssets),
            ui::platform::current_headless_renderer,
        );
        cx.allow_parking();
        cx.update(ui::init);
        let mut written = 0;
        for (mode, theme) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let dir = out.join(theme);
            std::fs::create_dir_all(&dir).expect("create the gallery directory");
            cx.update(|cx| Theme::change(mode, None, cx));

            let (handle, _, _) = open(&mut cx, Vec::new());
            shoot(&mut cx, handle, &dir, "assistant-empty");

            let (handle, panel, host) = open(&mut cx, Vec::new());
            host.script(note("Call the plumber on Monday"));
            send(&mut cx, &panel, "Add a note to call the plumber on Monday");
            shoot(&mut cx, handle, &dir, "assistant-answered");

            let (handle, panel, host) = open(&mut cx, vec![Effect::ModifiesData]);
            host.script(Script {
                effects: vec![Effect::ModifiesData],
                approval: Some("Add a note to the open document".into()),
                ..note("Renew the passport")
            });
            send(&mut cx, &panel, "Remind me to renew my passport");
            shoot(&mut cx, handle, &dir, "assistant-approval");
            written += 3;
        }
        println!("assistant shots: {written} images in {}", out.display());
    }

    fn open(
        cx: &mut HeadlessAppContext,
        effects: Vec<Effect>,
    ) -> (AnyWindowHandle, Entity<AssistantPanel>, FakeHost) {
        let host = FakeHost::default();
        let tool: Rc<dyn ClientTool> = Rc::new(AddNote {
            notes: Rc::default(),
            effects,
        });
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let channel: Rc<dyn ClientChannel> = Rc::new(host.clone());
        let (handle, panel) = cx
            .update(|cx| {
                ui::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds {
                            origin: Default::default(),
                            size: size(px(WIDTH), px(HEIGHT)),
                        })),
                        focus: false,
                        show: false,
                        ..Default::default()
                    },
                    cx,
                    move |window, cx| {
                        cx.new(|cx| {
                            let copy = AssistantCopy::default();
                            AssistantPanel::new(
                                shared,
                                channel,
                                vec![tool],
                                "notes",
                                copy,
                                window,
                                cx,
                            )
                        })
                    },
                )
            })
            .expect("open the headless window");
        cx.run_until_parked();
        (handle, panel, host)
    }

    fn send(cx: &mut HeadlessAppContext, panel: &Entity<AssistantPanel>, prompt: &str) {
        let view = cx.update(|cx| panel.read(cx).view().clone());
        cx.update(|cx| view.update(cx, |view, cx| view.send(prompt.into(), cx)));
        cx.run_until_parked();
    }

    fn frame(cx: &mut HeadlessAppContext, handle: AnyWindowHandle) {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }

    fn shoot(cx: &mut HeadlessAppContext, handle: AnyWindowHandle, dir: &Path, name: &str) {
        frame(cx, handle);
        cx.run_until_parked();
        cx.advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        frame(cx, handle);
        let image = cx
            .capture_screenshot(handle)
            .expect("offscreen rendering must be available");
        let path = dir.join(format!("{name}.png"));
        image.save(&path).expect("write the image");
        println!("wrote {}", path.display());
        cx.update_window(handle, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
    }
}
