// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An artifact beside its chat: made and changed by the model, opened from
//! its card, an older version brought back, and all of it there when Chat
//! starts again.

extern crate ui as gpui;

mod edits;
mod elsewhere;
mod faults;
mod page;

use conversation_host::{ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::ToolUse;
use conversation_model::schema::{CallId, Value};
use isonomic_chat::store::{MemoryStore, Store};
use isonomic_chat::{ChatShell, ConversationHost};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    App, AppContext as _, Bounds, ElementId, Entity, Focusable as _, SharedString, TestAppContext,
    Window, WindowBounds, WindowHandle, WindowOptions, base::Root, px, size,
};

const TEXT: &str = "# Launch\n\n- Book the hall\n- Pay the caterer\n";

struct Opened {
    host: ScriptedHost,
    window: WindowHandle<Root>,
    shell: Entity<ChatShell>,
}

impl Opened {
    fn new(cx: &mut TestAppContext, host: &ScriptedHost, store: &Rc<impl Store + 'static>) -> Self {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let backend = isonomic_chat::Backend {
            host: shared,
            store: store.clone(),
            install_model: None,
        };
        let bounds = Bounds {
            origin: Default::default(),
            size: size(px(1_440.), px(900.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let (window, shell) = cx.update(|cx| {
            let (window, shell) = ui::open_window(options, cx, |window, cx| {
                let shell = cx.new(|cx| ChatShell::new(Some(backend), window, cx));
                let focus = shell.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                shell
            })
            .expect("open the test window");
            (window.downcast::<Root>().expect("a root view"), shell)
        });
        cx.run_until_parked();
        Self {
            host: host.clone(),
            window,
            shell,
        }
    }

    fn act<R>(&self, cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let done = cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            act(window, cx)
        });
        for _ in 0..4 {
            cx.run_until_parked();
            self.host.finish();
        }
        cx.run_until_parked();
        done.expect("the window is open")
    }

    /// The person's message, answered by a reply that calls `tool`.
    fn turn(&self, cx: &mut TestAppContext, tool: &str, input: Value) -> ToolUse {
        let call = ScriptedTool::ask_tool(tool, input);
        self.host
            .script(ScriptedReply::text("Done.").with_tool(call));
        let thread = self.thread(cx);
        self.act(cx, |window, cx| match &thread {
            Some(thread) => thread.update(cx, |view, cx| view.send("Go on".into(), cx)),
            None => {
                let shell = self.shell.clone();
                shell.update(cx, |shell, cx| {
                    shell.set_draft("Plan the launch", window, cx)
                });
                window.render_frame(cx);
                window.press("enter", cx);
            }
        });
        self.last_call(cx)
    }

    fn thread(&self, cx: &mut TestAppContext) -> Option<Entity<conversation_ui::ConversationView>> {
        cx.update(|cx| {
            let shell = self.shell.read(cx);
            let id = shell.sessions().first()?.id.clone();
            shell.thread(&id).cloned()
        })
    }

    fn last_call(&self, cx: &mut TestAppContext) -> ToolUse {
        let thread = self.thread(cx).expect("a conversation");
        cx.update(|cx| {
            let view = thread.read(cx);
            let thread = view.thread();
            let turn = thread.turns().last().expect("a turn");
            turn.tools.last().expect("a call").clone()
        })
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        self.act(cx, |window, cx| window.click(id, cx));
    }

    fn shown(&self, cx: &mut TestAppContext, id: &str) -> Option<(u32, Option<SharedString>)> {
        cx.update(|cx| self.shell.read(cx).shelf()?.read(cx).shown(id))
    }

    fn sees(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        self.act(cx, |window, _| window.try_find(id).is_some())
    }
}

/// A part of the panel a call opened.
fn part(call: &CallId, name: &str) -> ElementId {
    let frame = conversation_ui::surface_id(call, conversation_ui::ToolSurface::Detail);
    let panel = ElementId::NamedChild(frame.into(), "body".into());
    ElementId::NamedChild(panel.into(), name.to_owned().into())
}

fn text(fields: &[(&str, &str)]) -> Value {
    Value::object(
        fields
            .iter()
            .map(|(name, value)| (*name, Value::from(*value))),
    )
}

fn made(call: &ToolUse) -> conversation_host::kept::Made {
    conversation_host::kept::Made::read(call).unwrap_or_else(|| panic!("{}", call.output))
}

/// chat.artifacts
#[ui::test]
fn an_artifact_is_made_changed_opened_and_brought_back(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let (host, store) = (ScriptedHost::new(), Rc::new(MemoryStore::default()));
    let chat = Opened::new(cx, &host, &store);
    let draft = [
        ("title", "Launch: plan"),
        ("kind", "document"),
        ("content", TEXT),
    ];
    let first = chat.turn(cx, "make_artifact", text(&draft));
    let id = made(&first).id;
    let card = conversation_ui::surface_id(&first.call, conversation_ui::ToolSurface::Result);
    assert!(chat.sees(cx, card), "its card");
    assert!(
        !chat.sees(cx, "second_pane_detail"),
        "nothing opens by itself"
    );

    // Opened beside the chat, it goes on with what the model writes.
    chat.click(cx, conversation_ui::detail_button_id(&first.call));
    assert!(chat.sees(cx, "second_pane_detail"));
    // The artifact's panel has its own name and close: the pane adds none.
    assert!(!chat.sees(cx, "second_pane_header"));
    assert_eq!(chat.shown(cx, &id), Some((1, Some(TEXT.into()))));
    let input = text(&[("id", &id), ("append", "- Invite")]);
    let second = chat.turn(cx, "change_artifact", input);
    assert_eq!(made(&second).version, 2);
    let changed: SharedString = format!("{TEXT}- Invite").into();
    assert_eq!(chat.shown(cx, &id), Some((2, Some(changed.clone()))));

    // A step back, and that version brought back as a new one.
    chat.click(cx, part(&first.call, "older"));
    assert_eq!(chat.shown(cx, &id), Some((1, Some(TEXT.into()))));
    chat.click(cx, part(&first.call, "restore"));
    assert_eq!(chat.shown(cx, &id), Some((3, Some(TEXT.into()))));
    let versions = futures::executor::block_on(store.artifacts().versions(&id));
    let note = versions.expect("read")[2].note.clone();
    assert_eq!(note.as_deref(), Some("Restored from version 1"));

    // Saved where the person says, under its own name.
    let path = std::env::temp_dir().join(format!("{id}.md"));
    chat.click(cx, part(&first.call, "download"));
    let to = path.clone();
    cx.simulate_new_path_selection(move |_| Some(to));
    chat.act(cx, |_, _| {});
    assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), Some(TEXT));
    std::fs::remove_file(&path).expect("remove it");

    chat.click(cx, part(&first.call, "close"));
    assert!(!chat.sees(cx, "second_pane_detail"));
    cx.update(|cx| assert!(!chat.shell.read(cx).second_pane_open()));

    // Chat starts again on the same store.
    let again = Opened::new(cx, &host, &store);
    let session = cx.update(|cx| again.shell.read(cx).sessions()[0].id.clone());
    again.act(cx, |window, cx| {
        let open = |shell: &mut ChatShell, cx: &mut ui::Context<ChatShell>| {
            shell.open_session(session, window, cx)
        };
        again.shell.update(cx, open);
    });
    again.click(cx, conversation_ui::detail_button_id(&second.call));
    assert_eq!(again.shown(cx, &id), Some((3, Some(TEXT.into()))));
}

/// chat.artifacts-table
#[ui::test]
fn a_table_is_sorted_by_a_click_on_a_column(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let (host, store) = (ScriptedHost::new(), Rc::new(MemoryStore::default()));
    let chat = Opened::new(cx, &host, &store);
    let draft = [
        ("title", "Costs"),
        ("kind", "table"),
        ("content", "Item,Cost\nHall,30\nBand,20\n"),
    ];
    let call = chat.turn(cx, "make_artifact", text(&draft));
    chat.click(cx, conversation_ui::detail_button_id(&call.call));
    let id = made(&call).id;
    let sorted =
        |cx: &mut TestAppContext| cx.update(|cx| chat.shell.read(cx).shelf()?.read(cx).sorted(&id));
    assert_eq!(sorted(cx), None);
    let head = |n: usize| {
        let table = ElementId::from(SharedString::from(format!("{id}-v1")));
        ElementId::NamedChild(table.into(), format!("head-{n}").into())
    };
    chat.click(cx, head(1));
    assert_eq!(sorted(cx), Some((1, true)));
    chat.click(cx, head(1));
    assert_eq!(sorted(cx), Some((1, false)));
    chat.click(cx, head(0));
    assert_eq!(sorted(cx), Some((0, true)));
}

/// A call left without an answer when Chat stopped is answered when it
/// starts again, with no chat open.
#[ui::test]
fn a_call_left_open_is_answered_at_the_next_start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let (host, store) = (ScriptedHost::new(), Rc::new(MemoryStore::default()));
    let draft = [("title", "Notes"), ("kind", "document"), ("content", TEXT)];
    let call = ScriptedTool::ask_tool("make_artifact", text(&draft));
    host.script(ScriptedReply::text("Done.").with_tool(call));
    let now = std::time::UNIX_EPOCH.elapsed().expect("now").as_millis();
    host.set_time(now as u64);
    futures::executor::block_on(async {
        let new = conversation_host::NewSession {
            preset: isonomic_chat::PRESET.into(),
            ..Default::default()
        };
        let session = host.create(new).await.expect("a session");
        let prompt = vec![conversation_model::schema::Block::text("Note it")];
        host.send(&session, prompt).await.expect("send");
    });
    for _ in 0..4 {
        host.finish();
    }
    let listed = futures::executor::block_on(host.list(Default::default()));
    let session = &listed.expect("listed")[0].id;
    let head = futures::executor::block_on(host.head(session)).expect("a head");
    assert!(head.turn_open, "the call waits");
    let chat = Opened::new(cx, &host, &store);
    chat.act(cx, |_, _| {});
    let head = futures::executor::block_on(host.head(session)).expect("a head");
    assert!(!head.turn_open, "the turn went on and ended");
    let store = store.artifacts();
    let made =
        futures::executor::block_on(store.written(&format!("{}/call_0001", session.as_str())));
    let (artifact, version) = made.expect("read").expect("the call made it");
    assert_eq!((artifact.title.as_str(), version), ("Notes", 1));
}
