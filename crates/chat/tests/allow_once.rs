// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Only the SDK's in-memory test engine. No local folder or running service.
extern crate ui as gpui;
#[path = "../../conversation-sdk/tests/mint/mod.rs"]
mod mint;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use conversation_host::{ActionTarget, ConversationHost, UserActions};
use conversation_model::Turn;
use conversation_model::schema::{Remember, ToolOutcome};
use conversation_sdk::SdkHost;
use conversation_ui::{ConversationCopy, ConversationView};
use isonomic_app::testing::TestHost;
use isonomic_chat::{APP_ID, Chat};
use isonomic_proto::files::{ChangeKind, ListChanges};
use isonomic_proto::permissions::{FolderAccess, GrantPermission, Grantable, LinkFolder};
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{AppContext as _, Bounds, TestAppContext, WindowBounds, WindowOptions, px, size};

fn wait(
    cx: &mut TestAppContext,
    mut observe: impl FnMut(&mut TestAppContext) -> Option<Turn>,
) -> Turn {
    let now = Instant::now();
    loop {
        cx.run_until_parked();
        if let Some(t) = observe(cx) {
            return t;
        }
        assert!(
            now.elapsed() < Duration::from_secs(18),
            "waiting for conversation state"
        );
        std::thread::sleep(Duration::from_millis(5));
        cx.executor().advance_clock(Duration::from_millis(20));
    }
}

fn exercise(cx: &mut TestAppContext, double: bool) {
    cx.executor().allow_parking();
    cx.update(ui::init);
    let host = TestHost::new();
    let fake = host.engine();
    let (app, _) = host.context::<Chat>();
    let path = fake
        .permissions()
        .scratch_root()
        .join("scratch")
        .to_string_lossy()
        .into_owned();
    let link = GrantPermission {
        app: APP_ID.into(),
        grant: Grantable::Folder(LinkFolder {
            path,
            access: FolderAccess::ReadWrite,
        }),
        session: None,
        expires_at: None,
    };
    let held = host
        .runtime()
        .block_on(async { fake.client().permissions().grant(link).await.unwrap() });
    let folder = &held.folders[0].id;
    assert!(fake.files().snapshot(folder).is_empty());
    let calls = Rc::new(RefCell::new(Vec::new()));
    let record = calls.clone();
    let fixture = mint::mint(fake.agents(), APP_ID);
    let actions: UserActions = Rc::new(move |session, target| {
        let ActionTarget::Approval(approval) = target else {
            panic!("unexpected input")
        };
        record
            .borrow_mut()
            .push((session.clone(), approval.clone()));
        fixture(session, target)
    });
    let sdk: Rc<dyn ConversationHost> =
        Rc::new(SdkHost::new(app.client().agents()).with_user_actions(actions));
    let (window, view) = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1000.), px(1400.)),
            })),
            ..Default::default()
        };
        ui::open_window(options, cx, move |w, cx| {
            cx.new(|cx| ConversationView::new(sdk, "chat", ConversationCopy::default(), w, cx))
        })
        .expect("open")
    });
    let mut requests = Vec::new();
    for (i, text) in ["first", "second"].into_iter().enumerate() {
        fake.agents().advance(1);
        if i == 1 {
            fake.agents().read_first("scratch/note.txt")
        }
        let input = format!(r#"{{"path":"scratch/note.txt","text":"{text}"}}"#);
        fake.agents().with(|memory| {
            memory.model.calls(&[("write_file", input.as_str())]);
            memory.model.text("Done.");
        });
        cx.update(|cx| view.update(cx, |view, cx| view.send(format!("Save {text}."), cx)));
        let pending = wait(cx, |cx| {
            cx.update(|cx| {
                let thread = view.read(cx).thread();
                let t = thread.turns().get(i)?;
                if !t.state.is_open() {
                    panic!("closed before ask: {:?} {:?}", t.state, t.tools)
                }
                t.pending_approval().map(|_| t.clone())
            })
        });
        let session = cx.update(|cx| view.read(cx).session().expect("SDK session"));
        let approval = pending.pending_approval().unwrap().clone();
        let scope = approval.scope.as_ref().expect("scoped");
        assert_eq!(scope.id, *folder);
        assert_eq!(scope.label, "scratch");
        assert_eq!(approval.remember, Some(Remember::Session));
        let tool = pending
            .tools
            .iter()
            .find(|t| t.tool == "write_file")
            .unwrap();
        assert_eq!(approval.call.as_ref(), Some(&tool.call));
        assert!(tool.outcome.is_none());
        assert_eq!(calls.borrow().len(), i);
        assert_eq!(
            fake.files().read(folder, "note.txt"),
            (i == 1).then(|| "first".into())
        );
        requests.push((session.clone(), approval.id.clone(), tool.call.clone()));
        let label = if i == 0 { "Allow this once" } else { "Deny" };
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            let elements = w.elements();
            let target = elements
                .iter()
                .find(|e| e.label().is_some_and(|s| s.starts_with(label)))
                .and_then(|e| e.path().last().cloned())
                .expect("permission button");
            if i == 0 && double {
                w.double_click(target, cx)
            } else {
                w.click(target, cx)
            }
        })
        .unwrap();
        let done = wait(cx, |cx| {
            cx.update(|cx| {
                let thread = view.read(cx).thread();
                let t = thread.turns().get(i)?;
                (!t.state.is_open()).then(|| t.clone())
            })
        });
        assert_eq!(calls.borrow().len(), i + 1);
        assert_eq!(calls.borrow()[i], (session.clone(), approval.id.clone()));
        let matched = done.approval_for(&tool.call).unwrap();
        assert_eq!(matched.id, approval.id);
        assert_eq!(matched.allowed(), i == 0);
        assert!(matches!(matched.remembered, None | Some(Remember::Once)));
        let outcomes: Vec<_> = done
            .tools
            .iter()
            .filter(|t| t.tool == "write_file")
            .map(|t| t.outcome.clone())
            .collect();
        assert_eq!(
            outcomes,
            [Some(if i == 0 {
                ToolOutcome::Ok
            } else {
                ToolOutcome::Denied
            })]
        );
        assert_eq!(
            fake.files().snapshot(folder),
            [("note.txt".to_owned(), Some("first".to_owned()))]
        );
        let list = ListChanges {
            app: Some(APP_ID.into()),
            ..Default::default()
        };
        let changes = host
            .runtime()
            .block_on(async { fake.client().files().changes(list).await.unwrap() });
        assert_eq!(changes.next, None);
        assert_eq!(changes.items.len(), 1);
        let change = &changes.items[0];
        assert_eq!(change.kind, ChangeKind::Write);
        assert_eq!(change.folder, *folder);
        assert_eq!(change.path, "scratch/note.txt");
        assert_eq!(change.call.as_str(), requests[0].2.as_str());
        assert_eq!(change.session.as_str(), requests[0].0.as_str());
        println!(
            "double={double} session={} call={} approval={} remembered={:?} outcomes={outcomes:?} memory writes=1",
            session.as_str(),
            tool.call.as_str(),
            approval.id.as_str(),
            matched.remembered
        );
    }
    assert_eq!(requests[0].0, requests[1].0);
    assert_ne!(requests[0].1, requests[1].1);
    assert_ne!(requests[0].2, requests[1].2);
    cx.update_window(window, |_, w, _| w.remove_window())
        .unwrap();
}

#[ui::test]
fn linked_write_on_single_click(cx: &mut TestAppContext) {
    exercise(cx, false)
}

#[ui::test]
fn linked_write_on_double_click(cx: &mut TestAppContext) {
    exercise(cx, true)
}
