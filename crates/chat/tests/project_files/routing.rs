// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[ui::test]
fn a_vanished_local_model_never_routes_project_text_online(cx: &mut TestAppContext) {
    check_project_route(cx, false);
}

#[ui::test]
fn a_failed_reload_never_routes_project_text_to_the_preset(cx: &mut TestAppContext) {
    check_project_route(cx, true);
}

fn check_project_route(cx: &mut TestAppContext, fail: bool) {
    let host = ScriptedHost::new();
    models(&host);
    let h = Opened::new(cx, &host);
    let project = h.project(cx);
    let marker = "Synthetic project contents";
    let name = if fail { "failed" } else { "vanished" };
    h.add(cx, &project, folder(name, &[("sample.txt", marker)]));
    h.act(cx, |shell, _, cx| shell.choose_model("near".into(), cx));
    let far = ModelOption {
        id: "far".into(),
        name: "Hosted".into(),
        remote: true,
        availability: Availability::Installed,
    };
    host.set_models(ModelCatalog::new(vec![far], Some("far".into())));
    if fail {
        host.refuse_next_models(HostError::new("denied", "Catalog unavailable"));
    }
    h.act(cx, |shell, _, cx| shell.reload_models(cx));
    h.act(cx, |shell, _, _| assert_eq!(shell.models_failed(), fail));

    // Refuse the first creation so retry runs after the conversation's
    // own catalog has arrived. Neither request may omit the model.
    host.refuse_create(HostError::new("model_unavailable", "Removed"));
    h.begin(cx, &project);
    h.act(cx, |shell, _, cx| {
        let Route::Session(id) = shell.route() else {
            panic!("expected the failed chat");
        };
        shell.thread(id).unwrap().update(cx, |view, cx| {
            assert!(view.catalog().get("far").is_some());
            view.retry(cx);
        });
    });
    let requests = host.created();
    assert_eq!(requests.len(), 2);
    for request in requests {
        assert_eq!(request.model.as_deref(), Some("near"));
    }
    let turn = h.turns(cx).remove(0);
    let text = turn.files[0].text.as_deref().unwrap();
    assert!(text.contains("sample.txt") && !text.contains(marker));

    h.act(cx, |shell, _, cx| shell.reload_models(cx));
    h.act(cx, |shell, _, cx| shell.choose_model("far".into(), cx));
    let hosted = h.begin(cx, &project);
    assert_eq!(host.created().len(), 3);
    assert_eq!(host.created()[2].model.as_deref(), Some("far"));
    assert!(hosted.files[0].text.as_deref().unwrap().contains(marker));
}

fn hosted_only(host: &ScriptedHost, id: &str) {
    let option = ModelOption {
        id: id.into(),
        name: "Hosted".into(),
        remote: true,
        availability: Availability::Installed,
    };
    host.set_models(ModelCatalog::new(vec![option], Some(id.into())));
}

const BODY: &str = "Synthetic file body 731";

fn sample(h: &Opened, cx: &mut TestAppContext, folder_name: &str) -> String {
    let project = h.project(cx);
    h.add(cx, &project, folder(folder_name, &[("sample.txt", BODY)]));
    project
}

fn ask(h: &Opened, cx: &mut TestAppContext) {
    let call = ScriptedTool::ask_tool("read_project_file", input(&[("name", "sample.txt")]));
    h.host.script(ScriptedReply::text("Done.").with_tool(call));
    cx.simulate_input(h.window.into(), "Read the sample");
    cx.simulate_keystrokes(h.window.into(), "enter");
    h.settle(cx);
}

fn denied(turn: &Turn) {
    assert!(
        turn.files
            .iter()
            .all(|file| !file.text.as_deref().unwrap_or_default().contains(BODY))
    );
    assert_eq!(turn.tools.len(), 1);
    assert!(
        turn.tools[0].output.contains("Choose a model"),
        "{:?}",
        turn.tools
    );
}

#[ui::test]
fn a_recommendation_never_grants_a_hosted_reader_access(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    hosted_only(&host, "far");
    let h = Opened::new(cx, &host);
    let project = sample(&h, cx, "recommended");
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    ask(&h, cx);
    assert_eq!(host.created()[0].model.as_deref(), Some("far"));
    let first = &h.turns(cx)[0];
    denied(first);
    assert_eq!(first.files[0].name, "Files in Acme");
    let list = first.files[0].text.as_deref().unwrap();
    assert!(list.contains("sample.txt (1 KB of text)"));
    assert!(!list.contains("read_project_file"));

    // A later choice applies only to the next chat.
    h.act(cx, |shell, _, cx| shell.choose_model("far".into(), cx));
    ask(&h, cx);
    denied(&h.turns(cx)[1]);
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    ask(&h, cx);
    let turn = &h.turns(cx)[0];
    assert!(turn.files[0].text.as_deref().unwrap().contains(BODY));
    assert!(turn.tools[0].output.contains(BODY));
}

#[ui::test]
fn clicking_the_only_hosted_recommendation_grants_both_file_paths(cx: &mut TestAppContext) {
    use ui::extra::model_picker::row_id;

    let host = ScriptedHost::new();
    hosted_only(&host, "far");
    let h = Opened::new(cx, &host);
    let project = sample(&h, cx, "clicked");
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    for id in [
        (ui::ElementId::from("model-picker"), "trigger").into(),
        row_id("model-picker", "far"),
    ] {
        cx.update_window(h.window.into(), |_, window, cx| window.click(id, cx))
            .unwrap();
        h.settle(cx);
    }
    cx.update_window(h.window.into(), |_, window, cx| {
        window.within("composer").click("input-state", cx)
    })
    .unwrap();
    ask(&h, cx);
    let turn = &h.turns(cx)[0];
    assert!(turn.files[0].text.as_deref().unwrap().contains(BODY));
    assert!(turn.tools[0].output.contains(BODY));
}

#[ui::test]
fn a_retry_after_moving_does_not_use_a_later_hosted_pick(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    hosted_only(&host, "far");
    let h = Opened::new(cx, &host);
    let project = sample(&h, cx, "retry-choice");
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    host.refuse_create(HostError::new("busy", "Try again"));
    ask(&h, cx);
    h.act(cx, |shell, _, cx| shell.choose_model("far".into(), cx));
    move_to(&h, cx, None);
    move_to(&h, cx, Some(&project));
    denied(&retry(&h, cx));
    assert_eq!(host.created().len(), 2);
}

#[ui::test]
fn a_local_route_cannot_turn_into_a_hosted_grant(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    models(&host);
    let h = Opened::new(cx, &host);
    let project = sample(&h, cx, "changed");
    h.act(cx, |shell, _, cx| {
        shell.choose_model("near".into(), cx);
        shell.open_project(&project, cx);
    });
    ask(&h, cx);
    assert!(h.turns(cx)[0].tools[0].output.contains(BODY));
    hosted_only(&host, "near");
    ask(&h, cx);
    denied(&h.turns(cx)[1]);
    h.act(cx, |shell, _, cx| shell.reload_models(cx));
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    ask(&h, cx);
    denied(&h.turns(cx)[0]);
}

#[ui::test]
fn a_previous_session_does_not_inherit_a_new_windows_pick(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    hosted_only(&host, "far");
    let h = Opened::new(cx, &host);
    let project = sample(&h, cx, "restored");
    h.begin(cx, &project);
    let id = h.act(cx, |shell, _, _| shell.sessions()[0].id.clone());
    let other = Opened::on(cx, &host, &h.store, h.blobs.clone());
    other.act(cx, |shell, window, cx| {
        shell.choose_model("far".into(), cx);
        shell.open_session(id, window, cx);
    });
    ask(&other, cx);
    denied(&other.turns(cx)[1]);
}

#[ui::test]
fn retry_rechecks_the_hosted_route_before_attaching_text(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    hosted_only(&host, "far");
    let h = Opened::new(cx, &host);
    let project = sample(&h, cx, "removed-host");
    h.act(cx, |shell, _, cx| {
        shell.choose_model("far".into(), cx);
        shell.open_project(&project, cx);
    });
    host.refuse_next_send(HostError::new("busy", "Try again"));
    ask(&h, cx);
    hosted_only(&host, "other");
    denied(&retry(&h, cx));
}
