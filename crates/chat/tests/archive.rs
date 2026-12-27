// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Archiving a chat, bringing it back, and what the sidebar says of each
//! chat: one mark a row, fifty rows at a time.

extern crate ui as gpui;

use conversation_host::{
    HostError, NewSession, ScriptedHost, ScriptedReply, ScriptedTool, SessionQuery,
};
use futures::executor::block_on;
use isonomic_chat::store::{MemoryStore, Store as _};
use isonomic_chat::{Backend, ChatShell, ConversationHost, Mark, Route};
use std::cell::RefCell;
use std::rc::Rc;
use ui::base::{ReduceMotionPreference, Root, set_reduce_motion_preference};
use ui::component::WindowExt as _;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, ElementId, Entity, ScrollDelta, SharedString, TestAppContext,
    Window, WindowBounds, WindowHandle, WindowOptions, point, px, size,
};

struct Opened {
    host: ScriptedHost,
    window: WindowHandle<Root>,
    shell: Entity<ChatShell>,
}

impl Opened {
    fn on(cx: &mut TestAppContext, host: &ScriptedHost, store: &Rc<MemoryStore>) -> Self {
        let backend = Backend {
            host: Rc::new(host.clone()) as Rc<dyn ConversationHost>,
            store: store.clone(),
            install_model: None,
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1_280.), px(900.)),
            })),
            ..Default::default()
        };
        let (window, shell) = cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
            // A notice can be pressed at once.
            set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
            let (window, shell) = ui::open_window(options, cx, |window, cx| {
                cx.new(|cx| ChatShell::new(Some(backend), window, cx))
            })
            .expect("open the test window");
            (window.downcast::<Root>().expect("a root view"), shell)
        });
        let opened = Self {
            host: host.clone(),
            window,
            shell,
        };
        opened.settle(cx);
        opened
    }

    fn act<R>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut ChatShell, &mut Window, &mut Context<ChatShell>) -> R,
    ) -> R {
        let shell = self.shell.clone();
        let done = cx.update_window(self.window.into(), |_, window, cx| {
            shell.update(cx, |shell, cx| act(shell, window, cx))
        });
        self.settle(cx);
        done.expect("the window is open")
    }

    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..4 {
            cx.run_until_parked();
            self.host.finish();
            cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
                .expect("the window is open");
        }
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .expect("the window is open");
        self.settle(cx);
    }

    fn sees(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, _| {
            window.try_find(id).is_some()
        })
        .expect("the window is open")
    }

    /// The titles in the sidebar, then those under Archived.
    fn titles(&self, cx: &mut TestAppContext) -> (Vec<String>, Vec<String>) {
        self.shell.read_with(cx, |shell, _| {
            let titles = |chats: &[isonomic_chat::demo::SessionSummary]| {
                chats.iter().map(|chat| chat.title.to_string()).collect()
            };
            (titles(shell.sessions()), titles(shell.archived()))
        })
    }

    fn mark(&self, cx: &mut TestAppContext, id: &SharedString) -> Option<Mark> {
        self.shell.read_with(cx, |shell, cx| shell.mark(id, cx))
    }
}

fn chat(host: &ScriptedHost, title: &str) -> SharedString {
    let new = NewSession {
        preset: "chat".into(),
        title: Some(title.into()),
        ..NewSession::default()
    };
    block_on(host.create(new)).expect("a session").0.into()
}

/// The titles the host has archived.
fn put_away(host: &ScriptedHost) -> Vec<String> {
    let archived = SessionQuery {
        archived: true,
        ..SessionQuery::default()
    };
    let listed = block_on(host.list(archived)).expect("the list");
    listed.into_iter().filter_map(|entry| entry.title).collect()
}

fn row(id: &SharedString, item: &str) -> SharedString {
    format!("chat-row-menu-{id}{item}").into()
}

fn strings(titles: &[&str]) -> Vec<String> {
    titles.iter().map(ToString::to_string).collect()
}

#[ui::test]
fn a_chat_archived_from_its_row_comes_back_with_undo(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let (lisbon, _) = (chat(&host, "Lisbon"), chat(&host, "Porto"));
    let opened = Opened::on(cx, &host, &store);
    assert!(!opened.sees(cx, "chats-archived"), "nothing is archived");
    opened.act(cx, |shell, window, cx| {
        shell.open_session(lisbon.clone(), window, cx)
    });
    opened.click(cx, row(&lisbon, ""));
    opened.click(cx, row(&lisbon, "-archive"));
    let (listed, archived) = opened.titles(cx);
    assert_eq!(
        (listed, archived),
        (strings(&["Porto"]), strings(&["Lisbon"]))
    );
    assert_eq!(put_away(&host), ["Lisbon"]);
    let route = opened.shell.read_with(cx, |shell, _| shell.route().clone());
    assert_eq!(route, Route::Home, "the open one gives way to home");
    assert!(opened.sees(cx, "chats-archived"));

    opened.click(cx, "archive-undo");
    let (listed, archived) = opened.titles(cx);
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(archived, strings(&[]));
    assert_eq!(put_away(&host), strings(&[]));
    assert_eq!(block_on(store.archived()), Ok(vec![]));
}

#[ui::test]
fn an_archived_chat_is_found_after_a_restart_and_restored_as_it_was(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let (lisbon, porto) = (chat(&host, "Lisbon"), chat(&host, "Porto"));
    let faro = chat(&host, "Faro");
    let opened = Opened::on(cx, &host, &store);
    opened.act(cx, |shell, window, cx| {
        shell.set_pinned(&lisbon, true, cx);
        shell.archive_session(&lisbon, window, cx);
        shell.archive_session(&porto, window, cx);
        // Deleted chats are archived in the host too, and stay gone.
        shell.delete_session(&faro, window, cx);
    });
    assert_eq!(put_away(&host).len(), 3);

    let again = Opened::on(cx, &host, &store);
    let both = strings(&["Porto", "Lisbon"]);
    assert_eq!(again.titles(cx), (strings(&[]), both));
    again.click(cx, "chats-archived");
    assert!(again.sees(cx, SharedString::from(format!("archived-{porto}"))));
    again.act(cx, |shell, _, cx| shell.restore_session(&lisbon, cx));
    assert_eq!(
        again.titles(cx),
        (strings(&["Lisbon"]), strings(&["Porto"]))
    );
    let pinned = again
        .shell
        .read_with(cx, |shell, _| shell.sessions()[0].pinned);
    assert!(pinned, "it was pinned when it was archived");
}

#[ui::test]
fn archived_chats_that_cannot_be_read_can_be_asked_for_again(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::<MemoryStore>::default());
    store.refuse_reads("The disk is full.");
    let opened = Opened::on(cx, &host, &store);
    opened.click(cx, "chats-archived");
    store.accept_reads();
    let again = (ElementId::from("archived-failed"), "primary");
    opened.click(cx, again.clone());
    assert!(!opened.sees(cx, again));
}

#[ui::test]
fn one_the_host_will_not_archive_stays_in_the_sidebar(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let lisbon = chat(&host, "Lisbon");
    let opened = Opened::on(cx, &host, &store);
    host.refuse_next_write(HostError::new("sql_error", "The disk is full."));
    opened.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    assert_eq!(
        opened.titles(cx),
        (strings(&["Lisbon"]), strings(&[])),
        "it is in one list, and only one"
    );
    let said = opened
        .shell
        .read_with(cx, |shell, _| shell.save_error().cloned());
    assert_eq!(said.as_deref(), Some("The disk is full."));
    assert_eq!(block_on(store.archived()), Ok(vec![]));

    // The same for one it will not bring back.
    opened.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    host.refuse_next_write(HostError::new("sql_error", "The disk is full."));
    opened.act(cx, |shell, _, cx| shell.restore_session(&lisbon, cx));
    assert_eq!(opened.titles(cx), (strings(&[]), strings(&["Lisbon"])));
}

#[ui::test]
fn an_undo_pressed_at_once_comes_after_the_archiving(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let lisbon = chat(&host, "Lisbon");
    let opened = Opened::on(cx, &host, &store);
    opened.act(cx, |shell, window, cx| {
        for _ in 0..3 {
            shell.archive_session(&lisbon, window, cx);
            shell.restore_session(&lisbon, cx);
        }
    });
    assert_eq!(opened.titles(cx), (strings(&["Lisbon"]), strings(&[])));
    assert_eq!(put_away(&host), strings(&[]));
}

#[ui::test]
fn a_row_says_who_waits_for_the_person_and_what_is_new(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let (lisbon, porto) = (chat(&host, "Lisbon"), chat(&host, "Porto"));
    let opened = Opened::on(cx, &host, &store);
    let told = Rc::new(RefCell::new(Vec::new()));
    let tell = told.clone();
    opened.act(cx, |shell, _, cx| {
        shell.on_waiting(Rc::new(move |waiting| tell.borrow_mut().push(waiting)), cx)
    });
    let ask = ScriptedTool::question("Which month?", &[("may", "May")]);
    host.script(ScriptedReply::text("").with_tool(ask));
    let send = |shell: &mut ChatShell, id: &SharedString, cx: &mut Context<ChatShell>| {
        let view = shell.thread(id).expect("it is open").clone();
        view.update(cx, |view, cx| view.send("Plan it.".into(), cx));
    };
    opened.act(cx, |shell, window, cx| {
        shell.open_session(lisbon.clone(), window, cx);
        send(shell, &lisbon, cx);
        shell.open_session(porto.clone(), window, cx);
    });
    assert_eq!(opened.mark(cx, &lisbon), Some(Mark::NeedsYou));
    assert_eq!(opened.mark(cx, &porto), None);
    assert_eq!(*told.borrow(), [0, 1], "the window's rail shows one");

    // Chat closed and opened again: it still waits, and still shows it.
    let again = Opened::on(cx, &host, &store);
    assert_eq!(again.mark(cx, &lisbon), Some(Mark::NeedsYou));
    assert_eq!(again.shell.read_with(cx, |shell, _| shell.waiting()), 1);

    // Answered elsewhere, the reply comes while another chat is open.
    again.act(cx, |shell, _, cx| {
        let view = shell.thread(&lisbon).expect("it is followed").clone();
        view.update(cx, |view, cx| view.stop(cx));
    });
    assert_eq!(again.mark(cx, &lisbon), Some(Mark::Unread));
    assert_eq!(again.shell.read_with(cx, |shell, _| shell.waiting()), 0);
    again.act(cx, |shell, window, cx| {
        shell.open_session(lisbon.clone(), window, cx)
    });
    assert_eq!(again.mark(cx, &lisbon), None, "opened, it is seen");
}

#[ui::test]
fn a_long_list_shows_fifty_chats_at_a_time(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    for n in 0..1_000 {
        chat(&host, &format!("Chat {n}"));
    }
    let opened = Opened::on(cx, &host, &store);
    let ids: Vec<SharedString> = opened.shell.read_with(cx, |shell, _| {
        shell
            .sessions()
            .iter()
            .map(|chat| chat.id.clone())
            .collect()
    });
    assert_eq!(ids.len(), 1_000);
    let row = |at: usize| SharedString::from(format!("chat-row-menu-{}", ids[at]));
    let shown = |opened: &Opened, cx: &mut TestAppContext| {
        // One frame tall enough for every row there is.
        (0..ids.len())
            .filter(|at| opened.sees(cx, row(*at)))
            .count()
    };
    assert_eq!(shown(&opened, cx), 50);
    // One opened from the search is shown too.
    opened.act(cx, |shell, window, cx| {
        shell.open_session(ids[79].clone(), window, cx)
    });
    assert_eq!(shown(&opened, cx), 80);
    // The list learns how tall its end is once it comes near.
    for at in [0, 79] {
        cx.update_window(opened.window.into(), |_, window, cx| {
            let down = ScrollDelta::Pixels(point(px(0.), px(-10_000.)));
            window.scroll(row(at), down, cx);
        })
        .expect("the window is open");
        opened.settle(cx);
    }
    opened.click(cx, "chats-more");
    assert_eq!(shown(&opened, cx), 130);
}

fn unnoted(store: &MemoryStore) -> bool {
    block_on(store.archived()).is_ok_and(|noted| noted.is_empty())
}

#[ui::test]
fn a_deleted_chat_is_never_archived_again(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let ids = ["Lisbon", "Porto", "Faro"].map(|title| chat(&host, title));
    let opened = Opened::on(cx, &host, &store);
    // Notes left behind by restores the store refused.
    for id in &ids {
        opened.act(cx, |shell, window, cx| {
            shell.archive_session(id, window, cx)
        });
        store.refuse_writes("The disk is full.");
        opened.act(cx, |shell, _, cx| shell.restore_session(id, cx));
        store.accept_writes();
    }
    assert_eq!(opened.titles(cx).0.len(), 3);
    assert!(!unnoted(&store));
    opened.act(cx, |shell, window, cx| {
        shell.delete_session(&ids[0], window, cx);
        // An Undo still on screen.
        shell.restore_session(&ids[0], cx);
    });
    opened.act(cx, |shell, window, cx| {
        shell.delete_all_sessions(window, cx)
    });
    assert!(unnoted(&store));
    opened.act(cx, |shell, _, cx| shell.reload(cx));
    let none = (strings(&[]), strings(&[]));
    assert_eq!(opened.titles(cx), none);
    assert_eq!(Opened::on(cx, &host, &store).titles(cx), none);
    assert_eq!(put_away(&host).len(), 3);
}

#[ui::test]
fn an_archiving_with_no_answer_that_was_done_is_found_under_archived(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let lisbon = chat(&host, "Lisbon");
    let opened = Opened::on(cx, &host, &store);
    host.refuse_next_write(HostError::new("timed_out", "No answer."));
    opened.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    assert_eq!(opened.titles(cx), (strings(&["Lisbon"]), strings(&[])));
    let id = conversation_model::schema::SessionId::new(lisbon.to_string());
    block_on(host.archive(&id, true)).expect("done after all");
    let again = Opened::on(cx, &host, &store);
    assert_eq!(again.titles(cx), (strings(&[]), strings(&["Lisbon"])));
}

#[ui::test]
fn two_windows_agree_once_they_read_again(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let lisbon = chat(&host, "Lisbon");
    let one = Opened::on(cx, &host, &store);
    let two = Opened::on(cx, &host, &store);
    one.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    two.act(cx, |shell, _, cx| shell.open_archived(cx));
    let away = (strings(&[]), strings(&["Lisbon"]));
    assert_eq!(two.titles(cx), away);
    two.act(cx, |shell, _, cx| shell.restore_session(&lisbon, cx));
    let back = (strings(&["Lisbon"]), strings(&[]));
    assert_eq!(two.titles(cx), back);
    one.act(cx, |shell, _, cx| shell.open_archived(cx));
    assert_eq!(one.titles(cx), back);
}

#[ui::test]
fn a_restore_with_no_answer_that_was_done_shows_the_chat(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let (lisbon, porto) = (chat(&host, "Lisbon"), chat(&host, "Porto"));
    let opened = Opened::on(cx, &host, &store);
    opened.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    host.refuse_next_write(HostError::new("timed_out", "No answer."));
    let id = conversation_model::schema::SessionId::new(lisbon.to_string());
    opened.act(cx, |shell, window, cx| {
        shell.restore_session(&lisbon, cx);
        // Behind it, so the list is first read during a write.
        shell.archive_session(&porto, window, cx);
    });
    block_on(host.archive(&id, false)).expect("done after all");
    opened.act(cx, |shell, _, cx| shell.open_archived(cx));
    let lists = (strings(&["Lisbon"]), strings(&["Porto"]));
    assert_eq!(opened.titles(cx), lists);
}

#[ui::test]
fn a_waiting_chat_that_comes_back_still_waits(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::default());
    let lisbon = chat(&host, "Lisbon");
    let opened = Opened::on(cx, &host, &store);
    let ask = ScriptedTool::question("Which month?", &[("may", "May")]);
    host.script(ScriptedReply::text("").with_tool(ask));
    opened.act(cx, |shell, window, cx| {
        shell.open_session(lisbon.clone(), window, cx);
        let view = shell.thread(&lisbon).expect("it is open").clone();
        view.update(cx, |view, cx| view.send("Plan it.".into(), cx));
    });
    let waits = |opened: &Opened, cx: &mut TestAppContext| {
        let count = opened.shell.read_with(cx, |shell, _| shell.waiting());
        (opened.mark(cx, &lisbon), count)
    };
    let still = (Some(Mark::NeedsYou), 1);
    // Neither archived nor deleted: the host refuses both.
    let full = || HostError::new("sql_error", "The disk is full.");
    host.refuse_next_write(full());
    opened.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    assert_eq!(waits(&opened, cx), still);
    host.refuse_next_write(full());
    opened.act(cx, |shell, window, cx| {
        shell.delete_session(&lisbon, window, cx)
    });
    assert_eq!(waits(&opened, cx), still);
    // Archived, and restored by a Chat that never had it open.
    opened.act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    assert_eq!(waits(&opened, cx).1, 0);
    let again = Opened::on(cx, &host, &store);
    again.act(cx, |shell, _, cx| shell.restore_session(&lisbon, cx));
    assert_eq!(waits(&again, cx), still);
}

#[ui::test]
fn a_link_to_an_archived_chat_waits_until_the_archive_is_read(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::<MemoryStore>::default());
    let lisbon = chat(&host, "Lisbon");
    Opened::on(cx, &host, &store).act(cx, |shell, window, cx| {
        shell.archive_session(&lisbon, window, cx)
    });
    store.fail_reads(HostError::new("disconnected", "Not connected."));
    // One the list brings need not wait for the archive.
    let one = Opened::on(cx, &host, &store);
    let porto = chat(&host, "Porto");
    let listed = format!("isonomic://chat/s/{porto}");
    one.act(cx, |shell, window, cx| {
        shell.open_place(&listed, window, cx)
    });
    let open = one.shell.read_with(cx, |shell, _| shell.route().clone());
    assert_eq!(open, Route::Session(porto));
    let again = Opened::on(cx, &host, &store);
    let link = format!("isonomic://chat/s/{lisbon}");
    again.act(cx, |shell, window, cx| shell.open_place(&link, window, cx));
    let route = |cx: &mut TestAppContext| again.shell.read_with(cx, |s, _| s.route().clone());
    assert_eq!(route(cx), Route::Home);
    let said = again.act(cx, |_, window, cx| window.notifications(cx).len());
    assert_eq!(said, 0, "not said to be gone");
    store.accept_reads();
    for _ in 0..4 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(9));
        again.settle(cx);
    }
    assert_eq!(route(cx), Route::Archived);
}
