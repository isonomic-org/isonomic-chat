// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A new install, from no model to the first answer, and what each model
//! means for what the person writes.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::{HostError, ScriptedHost, ScriptedReply};
use conversation_model::{Availability, ModelCatalog, ModelOption};
use isonomic_chat::{Backend, copy};
use run::Run;
use std::rc::Rc;
use std::time::Duration;
use ui::extra::model_picker::row_id;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{ElementId, TestAppContext};

fn models(host: &ScriptedHost, here: Availability, hosted: bool) {
    let option = |id: &str, name: &str, remote, availability| ModelOption {
        id: id.into(),
        name: name.into(),
        remote,
        availability,
    };
    let away = option("acme/big", "Big", true, Availability::Installed);
    let small = option("small", "Small", false, here);
    let mut options = vec![small, option("other", "Other", false, here)];
    options.extend(hosted.then_some(away));
    host.set_models(ModelCatalog::new(options, Some("small".into())));
}

/// What an element says to assistive technology.
fn says(run: &Run, cx: &mut TestAppContext, id: &str) -> Option<String> {
    run.act(cx, |window, _| {
        let mut all = window.elements().into_iter();
        let found = all.find(|e| e.path().last().is_some_and(|last| last.to_string() == id));
        found.and_then(|e| e.label().map(|label| label.to_string()))
    })
}

/// home.first-run
#[ui::test]
fn the_first_answer_comes_without_the_mouse(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::NotInstalled, false);
    let asked = {
        let host = host.clone();
        move |model: &str| {
            assert_eq!(model, "small");
            models(&host, Availability::Downloading, false);
            true
        }
    };
    let backend = Backend {
        host: Rc::new(host.clone()),
        store,
        install_model: Some(Rc::new(asked)),
    };
    let run = Run::start_on(cx, &host, backend);
    // The install button, which the kit's panel names after itself.
    let install = || (ElementId::from("install-model"), "primary");
    let there = |run: &Run, cx: &mut TestAppContext| {
        let composer = !run.shows(cx, |id| id == "composer").is_empty();
        let button = run.act(cx, |window, _| window.try_find(install()).is_some());
        (button, composer)
    };
    assert_eq!(there(&run, cx), (true, false));
    // CH-12: the greeting stays above the card.
    assert!(!run.shows(cx, |id| id == "greeting").is_empty());
    // Tab reaches the button, and Enter asks for the model.
    for _ in 0..30 {
        run.act(cx, |window, cx| window.press("tab", cx));
        let on = run.act(cx, |window, _| window.find(install()).focused());
        if on == Some(true) {
            break;
        }
    }
    run.act(cx, |window, cx| window.press("enter", cx));
    let poll = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    };
    poll(cx);
    // While it downloads the card says so, with nothing to press.
    assert_eq!(there(&run, cx), (false, false));

    // It is here: the person writes and sends, and has pressed no more.
    models(&host, Availability::Installed, false);
    host.script(ScriptedReply::text("Hello."));
    poll(cx);
    run.act(cx, |_, _| {});
    run.act(cx, |window, cx| {
        window.input("Hi", cx);
        window.press("enter", cx);
    });
    run.answered(cx);
    assert_eq!(run.reads(cx), [("Hi".to_owned(), "Hello.".to_owned())]);
}

/// home.model-picker, home.hosted-note, chat.hosted-note
#[ui::test]
fn a_hosted_model_says_where_the_message_goes(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::Installed, true);
    let run = Run::start(cx, &host, &store);
    assert_eq!(says(&run, cx, "hosted-note"), None);
    run.click(cx, (ElementId::from("model-picker"), "trigger"));
    let row = |run: &Run, cx: &mut TestAppContext, model: &str| {
        run.act(cx, |window, _| {
            let row = window.find(row_id("model-picker", model));
            let top = row.bounds().origin.y;
            (top, row.label().unwrap_or_default().to_string())
        })
    };
    let (small, other, big) = (
        row(&run, cx, "small"),
        row(&run, cx, "other"),
        row(&run, cx, "acme/big"),
    );
    assert!(small.0 < other.0 && other.0 < big.0, "the ones here first");
    assert!(small.1.contains("Recommended"), "{}", small.1);
    assert!(other.1.contains("Runs on this"), "{}", other.1);
    assert!(big.1.contains("Your message is sent to acme"), "{}", big.1);
    run.act(cx, |window, cx| {
        window.click(row_id("model-picker", "acme/big"), cx)
    });
    let goes = "Your message is sent to acme";
    assert!(says(&run, cx, "hosted-note").is_some_and(|note| note.contains(goes)));

    host.script(ScriptedReply::text("Hello."));
    run.ask(cx, "Hi");
    run.answered(cx);
    // The hosted note takes the place of where a model here runs.
    let hosted = format!("{} {}", copy::hosted_note(Some("acme")), copy::DISCLAIMER);
    assert_eq!(
        says(&run, cx, "disclaimer").as_deref(),
        Some(hosted.as_str())
    );
    // And when it is opened again.
    let chat = run.facts(cx).chat.expect("a chat is open");
    run.quit(cx);
    let run = Run::start(cx, &host, &store);
    run.act(cx, |window, cx| {
        run.shell
            .update(cx, |shell, cx| shell.open_session(chat, window, cx))
    });
    assert!(says(&run, cx, "disclaimer").is_some_and(|note| note.contains(goes)));
}

/// chat.hosted-retried
#[ui::test]
fn a_chat_that_began_on_another_model_than_picked_says_so(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::Installed, true);
    let run = Run::start(cx, &host, &store);
    run.act(cx, |_, cx| {
        run.shell
            .update(cx, |shell, cx| shell.pick_model("acme/big".into(), cx))
    });
    // The provider is gone by the time the chat is made.
    host.refuse_create(HostError::new("model_unavailable", "not here"));
    run.ask(cx, "Hi");
    models(&host, Availability::Installed, false);
    let id = run.facts(cx).chat.expect("a chat is open");
    host.script(ScriptedReply::text("Hello."));
    let view = run.act(cx, |_, cx| {
        let view = run.shell.read(cx).thread(&id).expect("open").clone();
        view.update(cx, |view, cx| {
            view.select_model("small".into(), cx);
            view.retry(cx);
        });
        view
    });
    run.answered(cx);
    let began = view.read_with(cx, |view, _| view.began_on().map(str::to_owned));
    assert_eq!(began.as_deref(), Some("small"));
    let model = run
        .shell
        .read_with(cx, |shell, _| shell.sessions()[0].model.clone());
    assert_eq!(model.as_deref(), Some("small"));
    let note = says(&run, cx, "disclaimer").expect("there");
    assert!(!note.contains("sent to"), "{note}");
    assert_eq!(note, format!("{} {}", copy::RUNS_HERE, copy::DISCLAIMER));
}

/// thread.jump-to-latest
#[ui::test]
fn a_key_goes_back_to_the_end_of_a_chat_scrolled_up(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    let run = Run::start(cx, &host, &store);
    for _ in 0..12 {
        host.script(ScriptedReply::text(
            "One line of a long reply.\n\n".repeat(8),
        ));
        run.ask(cx, "Go on");
        run.answered(cx);
    }
    let settle = |run: &Run, cx: &mut TestAppContext| {
        for _ in 0..4 {
            cx.executor().advance_clock(Duration::from_millis(200));
            run.act(cx, |_, _| {});
        }
    };
    let there = |run: &Run, cx: &mut TestAppContext| {
        settle(run, cx);
        run.shows(cx, |id| id.contains("jump-to-latest")).pop()
    };
    assert_eq!(there(&run, cx), None);
    let id = run.facts(cx).chat.expect("a chat is open");
    run.act(cx, |_, cx| {
        let view = run.shell.read(cx).thread(&id).expect("open").clone();
        view.update(cx, |view, cx| view.scroll_to_row(0, cx));
    });
    let button = there(&run, cx).expect("a way back");
    for _ in 0..60 {
        run.act(cx, |window, cx| window.press("tab", cx));
        let id = button.clone();
        if run.act(cx, |window, _| window.find(id).focused()) == Some(true) {
            break;
        }
    }
    run.act(cx, |window, cx| window.press("enter", cx));
    assert_eq!(there(&run, cx), None);
}

/// QA #254: with "Only this device" on, a refused hosted send turns the note
/// from where a message goes to why it can't go; one that goes through again
/// turns it back.
#[ui::test]
fn only_this_device_says_hosted_models_are_off(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::Installed, true);
    let run = Run::start(cx, &host, &store);
    // A new chat on `model`: what its note says.
    let pick = |run: &Run, cx: &mut TestAppContext, model: &str| {
        run.click(cx, "chat-new");
        run.click(cx, (ElementId::from("model-picker"), "trigger"));
        run.act(cx, |window, cx| {
            window.click(row_id("model-picker", model), cx)
        });
        says(run, cx, "hosted-note").unwrap_or_default()
    };
    pick(&run, cx, "acme/big");
    let off = "Remote models are turned off on this computer.";
    host.refuse_next_send(HostError::new("remote_disabled", off));
    run.ask(cx, "Hi");
    run.answered(cx);
    let note = says(&run, cx, "disclaimer").unwrap_or_default();
    assert!(note.starts_with(copy::HOSTED_OFF), "{note}");

    // A reply from a model here says nothing about hosted ones.
    pick(&run, cx, "small");
    host.script(ScriptedReply::text("Here."));
    run.ask(cx, "Here");
    run.answered(cx);
    assert_eq!(pick(&run, cx, "acme/big"), copy::HOSTED_OFF);

    host.script(ScriptedReply::text("Hello."));
    run.ask(cx, "Again");
    run.answered(cx);
    let note = pick(&run, cx, "acme/big");
    assert!(note.contains("Your message is sent to acme"), "{note}");
}

#[ui::test]
fn an_open_chat_drops_a_removed_provider_after_an_unchanged_refresh(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::Installed, true);
    let run = Run::start(cx, &host, &store);
    run.shell
        .update(cx, |shell, cx| shell.pick_model("acme/big".into(), cx));
    host.script(ScriptedReply::text("Hello."));
    run.ask(cx, "Hi");
    run.answered(cx);
    let refresh = |cx: &mut TestAppContext| {
        cx.executor().advance_clock(Duration::from_secs(6));
        cx.run_until_parked();
    };
    refresh(cx);
    assert!(says(&run, cx, "disclaimer").is_some_and(|note| note.contains("acme")));
    models(&host, Availability::Installed, false);
    refresh(cx);
    assert_eq!(
        says(&run, cx, "disclaimer").as_deref(),
        Some(copy::DISCLAIMER)
    );
    assert_eq!(
        run.shell
            .read_with(cx, |shell, _| shell.model_for_new_chat())
            .as_deref(),
        Some("small")
    );
}

#[ui::test]
fn a_removed_local_pick_does_not_send_the_next_chat_online(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::NotInstalled, true);
    let run = Run::start(cx, &host, &store);
    run.shell.update(cx, |shell, cx| {
        shell.pick_model("small".into(), cx);
        assert_eq!(shell.model_for_new_chat().as_deref(), Some("small"));
        shell.choose_model("acme/big".into(), cx);
        assert_eq!(shell.model_for_new_chat().as_deref(), Some("acme/big"));
    });
}

#[ui::test]
fn a_removed_model_yields_to_a_working_local_choice(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    models(&host, Availability::Installed, true);
    let run = Run::start(cx, &host, &store);
    let mut catalog = run
        .shell
        .read_with(cx, |shell, _| shell.catalog().unwrap().clone());
    catalog.set_availability("small", Availability::NotInstalled);
    host.set_models(catalog);
    run.shell.update(cx, |shell, cx| {
        shell.pick_model("small".into(), cx);
        shell.reload_models(cx);
    });
    cx.run_until_parked();
    assert_eq!(
        run.shell
            .read_with(cx, |shell, _| shell.model_for_new_chat())
            .as_deref(),
        Some("other")
    );
    host.set_models(ModelCatalog::default());
    run.shell.update(cx, |shell, cx| shell.reload_models(cx));
    cx.run_until_parked();
    assert_eq!(
        run.shell
            .read_with(cx, |shell, _| shell.model_for_new_chat()),
        Some("small".into())
    );
}
