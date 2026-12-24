// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hosted models beside local ones, against the SDK's headless host: a
//! provider the person connects in the window shows on home without a
//! restart, its model and a local one both answer, and it leaves with the
//! provider.

extern crate ui as gpui;

mod support;

use conversation_model::TurnState;
use isonomic_app::testing::{OpenApp, TestHost, wait_until};
use isonomic_chat::{Chat, ChatShell, Route};
use isonomic_proto::connections::ConnectionSecret;
use isonomic_proto::providers::{AddProvider, ProviderFormat};
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, Entity, TestAppContext};

const HOSTED: &str = "example/chat-remote";
const LOCAL: &str = "chat-small";

fn mount(cx: &mut TestAppContext, host: &TestHost) -> (OpenApp, Entity<ChatShell>) {
    cx.update(ui::init);
    let open = host.open::<Chat>(cx);
    let chat = open.root::<Chat>(cx);
    let shell = chat.read_with(cx, |chat, _| chat.shell().clone());
    wait_until(cx, &shell, |shell| {
        shell.is_loaded() && shell.catalog().is_some()
    });
    (open, shell)
}

/// Draw one frame, as the window does when it shows Chat.
fn draw(cx: &mut TestAppContext, open: &OpenApp) {
    cx.update_window(open.window.into(), |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
    cx.run_until_parked();
}

/// Home as drawn, until its model list is no longer fresh and is drawn again.
fn come_back(cx: &mut TestAppContext, open: &OpenApp) {
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    draw(cx, open);
}

/// Connect a provider as the window does, with the shell's own client.
fn connect(host: &TestHost) -> String {
    let window = host.engine().client_on(host.runtime());
    let provider = host
        .runtime()
        .block_on(window.models().add_provider(AddProvider {
            name: "Example Models".into(),
            key: Some("example".into()),
            format: ProviderFormat::Chat,
            url: "https://models.example.com/v1".into(),
            secret: ConnectionSecret::new("test-key"),
        }))
        .expect("connected");
    provider.id
}

fn lists(shell: &ChatShell, model: &str) -> bool {
    shell.catalog().is_some_and(|c| c.get(model).is_some())
}

/// The models the engine was asked for turns on, oldest first.
fn asked(host: &TestHost) -> Vec<String> {
    host.engine().agents().with(|memory| {
        let requests = memory.model.requests.lock().unwrap();
        requests.iter().map(|r| r.model.clone()).collect()
    })
}

/// Pick `model` on home, send `prompt` and return the finished reply.
fn ask(
    cx: &mut TestAppContext,
    open: &OpenApp,
    shell: &Entity<ChatShell>,
    model: &str,
    prompt: &str,
) -> String {
    cx.update_window(open.window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.new_chat(window, cx);
            shell.choose_model(model.into(), cx);
            shell.set_draft(prompt, window, cx);
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    let thread = shell.read_with(cx, |shell, _| {
        let Route::Session(id) = shell.route() else {
            panic!("the chat is open")
        };
        shell.thread(id).cloned().expect("a conversation")
    });
    wait_until(cx, &thread, |view| {
        let thread = view.thread();
        let last = thread.turns().last();
        last.is_some_and(|turn| turn.state == TurnState::Done)
    });
    cx.run_until_parked();
    thread.read_with(cx, |view, _| view.thread().turns()[0].reply())
}

#[ui::test]
fn a_connected_providers_model_answers_beside_a_local_one(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    let (open, shell) = mount(cx, &host);
    draw(cx, &open);
    shell.read_with(cx, |shell, _| assert!(!lists(shell, HOSTED)));

    // The person connects a provider in the window and comes back to home.
    connect(&host);
    come_back(cx, &open);
    wait_until(cx, &shell, |shell| lists(shell, HOSTED));
    shell.read_with(cx, |shell, _| {
        let catalog = shell.catalog().unwrap();
        assert!(catalog.get(HOSTED).unwrap().remote);
        assert!(!catalog.get(LOCAL).unwrap().remote);
        assert_eq!(
            catalog.choose(None).map(|m| m.id.as_str()),
            Some(LOCAL),
            "connecting a provider does not move new chats off this computer"
        );
    });

    for (model, answer) in [(HOSTED, "From the provider."), (LOCAL, "From here.")] {
        host.engine().agents().reply(answer);
        let before = asked(&host).len();
        assert_eq!(ask(cx, &open, &shell, model, "Hello"), answer);
        let asked = asked(&host).split_off(before);
        assert!(asked.iter().any(|m| m.contains(model)), "{asked:?}");
    }
}

#[ui::test]
fn with_no_local_model_a_connected_provider_is_enough(cx: &mut TestAppContext) {
    let host = TestHost::new();
    host.engine().models().uninstall(LOCAL);
    let (open, shell) = mount(cx, &host);
    draw(cx, &open);
    shell.read_with(cx, |shell, _| assert!(shell.missing_model().is_some()));
    connect(&host);
    come_back(cx, &open);
    wait_until(cx, &shell, |shell| shell.missing_model().is_none());
    // Sent with nothing picked, on the one model home shows.
    support::name_engine_models(&host);
    host.engine().agents().reply("From the provider.");
    cx.update_window(open.window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Hello", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    let shown = shell.read_with(cx, |shell, _| shell.model_for_new_chat());
    assert_eq!(shown.as_deref(), Some(HOSTED));
    let answered = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while asked(&host).is_empty() && std::time::Instant::now() < answered {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(asked(&host).iter().any(|m| m.contains(HOSTED)));
}

#[ui::test]
fn a_removed_providers_model_leaves_and_new_chats_go_local(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    let provider = connect(&host);
    let (open, shell) = mount(cx, &host);
    shell.update(cx, |shell, cx| shell.choose_model(HOSTED.into(), cx));
    shell.read_with(cx, |shell, _| assert_eq!(shell.model(), Some(HOSTED)));

    let window = host.engine().client_on(host.runtime());
    host.runtime()
        .block_on(window.models().remove_provider(&provider))
        .expect("removed");
    come_back(cx, &open);
    wait_until(cx, &shell, |shell| !lists(shell, HOSTED));
    host.engine().agents().reply("Still here.");
    // The pick no longer stands: the chat starts on a model that is listed.
    assert_eq!(ask(cx, &open, &shell, HOSTED, "Hello"), "Still here.");
    let asked = asked(&host);
    assert!(asked.iter().all(|m| !m.contains(HOSTED)), "{asked:?}");
}

#[ui::test]
fn drawing_home_again_at_once_does_not_ask_for_the_models_again(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    let (open, _shell) = mount(cx, &host);
    let listings = |host: &TestHost| {
        let calls = host.engine().calls();
        calls.iter().filter(|c| c.method == "models.list").count()
    };
    draw(cx, &open);
    let before = listings(&host);
    for _ in 0..5 {
        draw(cx, &open);
    }
    assert_eq!(listings(&host), before);
}

#[ui::test]
fn a_hosted_model_is_not_put_in_place_of_a_local_one_that_crashed(cx: &mut TestAppContext) {
    use conversation_host::ScriptedHost;
    use conversation_model::{Availability, ModelCatalog, ModelOption};
    use std::rc::Rc;
    cx.update(ui::init);
    let option = |id: &str, remote, availability| ModelOption {
        id: id.into(),
        name: id.into(),
        remote,
        availability,
    };
    let scripted = ScriptedHost::new();
    scripted.set_models(ModelCatalog::new(
        vec![
            option(HOSTED, true, Availability::Installed),
            option(LOCAL, false, Availability::Unavailable),
        ],
        None,
    ));
    let backend = isonomic_chat::Backend {
        host: Rc::new(scripted),
        store: Rc::new(isonomic_chat::store::MemoryStore::default()),
        install_model: None,
    };
    let window = cx.add_window(|window, cx| ChatShell::new(Some(backend), window, cx));
    let shell = window.root(cx).expect("a shell");
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        assert!(shell.missing_model().is_none(), "home keeps its picker");
        assert_eq!(shell.model_for_new_chat(), None);
        shell.choose_model(HOSTED.into(), cx);
        assert_eq!(shell.model_for_new_chat().as_deref(), Some(HOSTED));
    });
}
