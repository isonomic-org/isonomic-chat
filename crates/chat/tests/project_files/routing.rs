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
