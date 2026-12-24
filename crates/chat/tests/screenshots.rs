// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renders Chat's shell and home offscreen, light and dark, to
//! `target/screenshots/<theme>/<state>.png` (or under `$SCREENSHOT_DIR`).
//!
//! Needs GPUI's offscreen renderer: Metal on macOS, WGPU on Linux (a software
//! Vulkan adapter such as Mesa lavapipe works). Opt-in:
//!
//! ```sh
//! cargo test -p chat --features test-support --test screenshots
//! ```

fn main() {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    screenshots::run();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    println!("screenshots: skipped; no headless renderer on this platform");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "screen_stories/files.rs"]
mod files;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "screenshots/asks.rs"]
mod asks;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[allow(dead_code)]
#[path = "screenshots/scene.rs"]
mod scene;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "screenshots/scenes.rs"]
mod scenes;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod screenshots {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use std::rc::Rc;

    use crate::asks;
    use crate::files;
    use crate::scene::Scene;
    use crate::scenes::*;
    use conversation_host::ScriptedHost;
    use isonomic_chat::ChatShell;
    use isonomic_chat::copy::DayPart;
    use ui::assets::AllAssets;
    use ui::component::{ActiveTheme as _, Theme, ThemeMode};
    use ui::test::TestWindowExt as _;
    use ui::{
        AnyWindowHandle, AppContext as _, Bounds, Entity, HeadlessAppContext, WindowBounds,
        WindowOptions, px, size,
    };

    /// A wide window.
    const WIDE: f32 = 1400.;
    /// The widest state: both panes beside the sidebar.
    const FULL: f32 = 1440.;
    /// A narrow window: the composer wraps and the panels give way.
    const NARROW: f32 = 720.;
    const HEIGHT: f32 = 1024.;
    /// The Mac's window at its usual size (2200 x 1442 at 2x).
    const MAC: f32 = 1100.;

    struct State {
        name: &'static str,
        width: f32,
        live: bool,
        /// Runs on the host before the shell opens (the shell loads the
        /// models and the chat list when it opens).
        before: fn(&ScriptedHost),
        setup: fn(&mut Scene),
    }

    fn nothing(_: &ScriptedHost) {}

    const STATES: &[State] = &[
        State {
            name: "01-home",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |_| {},
        },
        State {
            name: "02-composing",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, window, cx| {
                    shell.set_draft(
                        "Explain how public-key cryptography works, in plain terms.",
                        window,
                        cx,
                    )
                })
            },
        },
        State {
            name: "04-titled",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, window, cx| shell.open_session("s2".into(), window, cx))
            },
        },
        State {
            name: "sidebar-hidden",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, window, cx| {
                    shell.open_session("s2".into(), window, cx);
                    shell.set_sidebar_open(false, cx);
                })
            },
        },
        State {
            name: "archived",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, window, cx| {
                    shell.archive_session(&"s2".into(), window, cx);
                    shell.open_archived(cx);
                })
            },
        },
        State {
            name: "waiting",
            width: WIDE,
            live: true,
            before: nothing,
            setup: files::waiting,
        },
        State {
            name: "project-files",
            width: WIDE,
            live: true,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, _, cx| {
                    shell.make_project("Acme launch", "Everything for February.", cx)
                });
                scene.settle();
                let mut id = String::new();
                scene.shell(|shell, _, _| id.clone_from(&shell.projects()[0].id));
                files::kept(scene, &id);
            },
        },
        State {
            name: "two-panes",
            width: FULL,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, window, cx| {
                    shell.open_session("s2".into(), window, cx);
                    shell.set_second_pane_open(true, cx);
                })
            },
        },
        State {
            name: "search",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| scene.shell(|shell, window, cx| shell.open_search(window, cx)),
        },
        State {
            name: "delete-confirm",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, window, cx| {
                    shell.open_session("s2".into(), window, cx);
                    shell.confirm_delete(&"s2".into(), window, cx);
                })
            },
        },
        State {
            name: "home-narrow",
            width: NARROW,
            live: false,
            before: nothing,
            setup: |_| {},
        },
        State {
            name: "thread",
            width: WIDE,
            live: true,
            before: nothing,
            setup: thread,
        },
        State {
            name: "thread-versions",
            width: WIDE,
            live: true,
            before: nothing,
            setup: versions,
        },
        State {
            name: "thread-editing",
            width: WIDE,
            live: true,
            before: nothing,
            setup: editing,
        },
        State {
            name: "thread-thinking",
            width: WIDE,
            live: true,
            before: nothing,
            setup: thinking,
        },
        State {
            name: "thread-markdown",
            width: WIDE,
            live: true,
            before: nothing,
            setup: markdown,
        },
        State {
            name: "thread-failed",
            width: WIDE,
            live: true,
            before: nothing,
            setup: failed,
        },
        State {
            name: "thread-answer-refused",
            width: WIDE,
            live: true,
            before: nothing,
            setup: asks::refused,
        },
        State {
            name: "thread-approval-refused",
            width: WIDE,
            live: true,
            before: nothing,
            setup: asks::approval_refused,
        },
        State {
            name: "thread-narrow",
            width: NARROW,
            live: true,
            before: nothing,
            setup: thread,
        },
        State {
            name: "thread-streaming",
            width: WIDE,
            live: true,
            before: nothing,
            setup: streaming,
        },
        State {
            name: "thread-tools",
            width: WIDE,
            live: true,
            before: nothing,
            setup: tools,
        },
        State {
            name: "thread-approval",
            width: WIDE,
            live: true,
            before: nothing,
            setup: approval,
        },
        State {
            name: "thread-errors",
            width: WIDE,
            live: true,
            before: nothing,
            setup: errors,
        },
        State {
            name: "home-live",
            width: WIDE,
            live: true,
            before: nothing,
            setup: |_| {},
        },
        State {
            name: "chats-failed",
            width: WIDE,
            live: true,
            before: |host| {
                host.refuse_list(conversation_host::HostError::new(
                    "disconnected",
                    "Not connected to the engine.",
                ))
            },
            setup: |_| {},
        },
        State {
            name: "home-mac",
            width: MAC,
            live: true,
            before: models,
            setup: |_| {},
        },
        State {
            name: "thread-mac",
            width: MAC,
            live: true,
            before: nothing,
            setup: thread,
        },
        State {
            name: "thread-earlier-reply",
            width: MAC,
            live: true,
            before: nothing,
            setup: earlier_reply,
        },
        State {
            name: "home-models",
            width: WIDE,
            live: true,
            before: models,
            setup: |_| {},
        },
        State {
            name: "home-model-picker",
            width: WIDE,
            live: true,
            before: models,
            setup: picker,
        },
        State {
            name: "settings-inference",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| {
                scene.shell(|shell, _, cx| {
                    shell.open_settings_page(isonomic_chat::SettingsPage::Inference, cx)
                })
            },
        },
        State {
            name: "settings-general",
            width: WIDE,
            live: true,
            before: models,
            setup: general_settings,
        },
        State {
            name: "settings-chats",
            width: WIDE,
            live: false,
            before: nothing,
            setup: settings_chats,
        },
        State {
            name: "delete-all-confirm",
            width: WIDE,
            live: false,
            before: nothing,
            setup: delete_all_confirm,
        },
        State {
            name: "settings-inference-test",
            width: WIDE,
            live: false,
            before: nothing,
            setup: inference_form,
        },
        State {
            name: "settings-inference-platform",
            width: WIDE,
            live: false,
            before: nothing,
            setup: inference_platform,
        },
        State {
            name: "projects",
            width: WIDE,
            live: false,
            before: nothing,
            setup: |scene| scene.shell(|shell, _, cx| shell.open_projects(cx)),
        },
        State {
            name: "projects-narrow",
            width: NARROW,
            live: false,
            before: nothing,
            setup: |scene| scene.shell(|shell, _, cx| shell.open_projects(cx)),
        },
        State {
            name: "projects-new-worker",
            width: WIDE,
            live: false,
            before: nothing,
            setup: new_worker,
        },
        State {
            name: "projects-transcript",
            width: WIDE,
            live: false,
            before: nothing,
            setup: transcript,
        },
        State {
            name: "projects-worker-question",
            width: WIDE,
            live: false,
            before: nothing,
            setup: worker_question,
        },
        State {
            name: "projects-thread",
            width: WIDE,
            live: false,
            before: nothing,
            setup: coordinator_thread,
        },
        State {
            name: "settings-not-offered",
            width: WIDE,
            live: true,
            before: nothing,
            setup: settings_not_offered,
        },
        State {
            name: "files-attached",
            width: FULL,
            live: true,
            before: nothing,
            setup: files::attached,
        },
        State {
            name: "files-sent",
            width: FULL,
            live: true,
            before: nothing,
            setup: |scene| {
                files::sent(scene);
                files::open(scene);
            },
        },
        State {
            name: "artifact",
            width: FULL,
            live: true,
            before: nothing,
            setup: artifact,
        },
        State {
            name: "artifact-editing",
            width: FULL,
            live: true,
            before: nothing,
            setup: artifact_editing,
        },
        State {
            name: "artifact-changed",
            width: FULL,
            live: true,
            before: nothing,
            setup: artifact_changed,
        },
        State {
            name: "artifacts",
            width: FULL,
            live: true,
            before: nothing,
            setup: artifacts,
        },
        State {
            name: "artifacts-open",
            width: FULL,
            live: true,
            before: nothing,
            setup: artifacts_open,
        },
        State {
            name: "artifacts-trash",
            width: FULL,
            live: true,
            before: nothing,
            setup: artifacts_trash,
        },
        State {
            name: "search-words",
            width: WIDE,
            live: true,
            before: nothing,
            setup: search::words,
        },
        State {
            name: "search-reading",
            width: WIDE,
            live: true,
            before: nothing,
            setup: search::reading,
        },
        State {
            name: "find",
            width: WIDE,
            live: true,
            before: nothing,
            setup: search::find,
        },
        State {
            name: "home-install-model",
            width: WIDE,
            live: true,
            before: install,
            setup: |_| {},
        },
    ];

    pub fn run() {
        let out = PathBuf::from(
            std::env::var("SCREENSHOT_DIR").unwrap_or_else(|_| "target/screenshots".into()),
        );
        let mut cx = HeadlessAppContext::with_platform(
            ui::platform::current_platform(true).text_system(),
            Arc::new(AllAssets),
            ui::platform::current_headless_renderer,
        );
        cx.allow_parking();
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });

        let mut written = 0;
        for (mode, dir) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let dir = out.join(dir);
            std::fs::create_dir_all(&dir).expect("create the screenshot directory");
            // `SCREENSHOT_ONLY=two-panes,search` draws only those states.
            let only = std::env::var("SCREENSHOT_ONLY").unwrap_or_default();
            let wanted =
                |state: &&State| only.is_empty() || only.split(',').any(|n| n == state.name);
            for state in STATES.iter().filter(wanted) {
                cx.update(|cx| Theme::change(mode, None, cx));
                let host = state.live.then(ScriptedHost::new);
                if let Some(host) = &host {
                    (state.before)(host);
                }
                let (handle, shell) = open(&mut cx, host.clone(), state.width);
                let mut scene = Scene {
                    cx: &mut cx,
                    handle,
                    shell: shell.clone(),
                    host,
                };
                scene.shell(|shell, _, cx| shell.set_day_part(DayPart::Morning, cx));
                (state.setup)(&mut scene);
                cx.update_window(handle, |_, window, cx| window.render_frame(cx))
                    .unwrap();
                cx.run_until_parked();
                cx.advance_clock(Duration::from_millis(500));
                cx.run_until_parked();
                cx.update_window(handle, |_, window, cx| window.render_frame(cx))
                    .unwrap();
                let is_dark = cx.update(|cx| cx.theme().is_dark());
                assert_eq!(
                    is_dark,
                    mode.is_dark(),
                    "{} drawn in the wrong theme",
                    state.name
                );

                let image = cx
                    .capture_screenshot(handle)
                    .expect("offscreen rendering must be available");
                let path = dir.join(format!("{}.png", state.name));
                image.save(&path).expect("write the screenshot");
                println!("wrote {}", path.display());
                written += 1;
                cx.update_window(handle, |_, window, _| window.remove_window())
                    .unwrap();
                cx.run_until_parked();
            }
        }
        println!("screenshots: {written} images in {}", out.display());
    }

    fn open(
        cx: &mut HeadlessAppContext,
        host: Option<ScriptedHost>,
        width: f32,
    ) -> (AnyWindowHandle, Entity<ChatShell>) {
        let backend = host.map(|host| isonomic_chat::Backend {
            host: Rc::new(host),
            store: Rc::new(isonomic_chat::store::MemoryStore::default()),
            install_model: None,
        });
        cx.update(|cx| {
            ui::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Default::default(),
                        size: size(px(width), px(HEIGHT)),
                    })),
                    focus: false,
                    show: false,
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| {
                        let keeps = backend.is_some();
                        let mut shell = ChatShell::new(backend, window, cx);
                        if keeps {
                            shell.set_files(Rc::new(conversation_host::MemoryFiles::new()), cx);
                        }
                        shell
                    })
                },
            )
        })
        .expect("open the headless window")
    }
}
