// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inference settings against the memory source: adding a compatible
//! endpoint and a platform's, testing a connection, keeping a stored key
//! through an edit, and refusing a save with a required field empty.

extern crate ui as gpui;

use conversation_host::MemoryInference;
use conversation_host::inference::{
    API_KEY, BASE_URL, CheckOutcome, CredentialField, EndpointKind, Platform,
};
use conversation_ui::{
    Check, InferenceCopy, InferenceEvent, InferenceSettings, MODELS_FIELD, NAME_FIELD,
};
use std::cell::RefCell;
use std::rc::Rc;
use ui::{Entity, TestAppContext, VisualTestContext};

fn platform() -> Platform {
    Platform {
        id: "keys".into(),
        label: "Key platform".into(),
        fields: vec![
            CredentialField::text("key_id", "Key ID"),
            CredentialField::secret("secret", "Secret"),
        ],
    }
}

fn mount<'a>(
    cx: &'a mut TestAppContext,
    source: &MemoryInference,
) -> (
    Entity<InferenceSettings>,
    &'a mut VisualTestContext,
    Rc<RefCell<Vec<InferenceEvent>>>,
) {
    cx.update(ui::init);
    let shared = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| InferenceSettings::new(shared, InferenceCopy::default(), cx));
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    vcx.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &InferenceEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach()
    });
    vcx.run_until_parked();
    (view, vcx, events)
}

fn act(
    vcx: &mut VisualTestContext,
    view: &Entity<InferenceSettings>,
    f: impl FnOnce(&mut InferenceSettings, &mut ui::Window, &mut ui::Context<InferenceSettings>),
) {
    vcx.update(|window, cx| view.update(cx, |view, cx| f(view, window, cx)));
    vcx.run_until_parked();
}

#[ui::test]
fn a_compatible_endpoint_is_tested_and_saved_with_its_key_stored(cx: &mut TestAppContext) {
    let source = MemoryInference::new(vec![platform()]);
    source.answer_tests(CheckOutcome::Reachable {
        models: vec!["m-small".into(), "m-large".into()],
    });
    let (view, vcx, events) = mount(cx, &source);
    vcx.update(|_, cx| assert_eq!(view.read(cx).platforms(), [platform()]));
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Compatible, window, cx);
        view.fill(NAME_FIELD, "Team server", window, cx);
        view.fill(BASE_URL, "https://example.net/v1", window, cx);
        view.fill(API_KEY, "sk-test", window, cx);
        view.test_connection(window, cx);
    });
    vcx.update(|_, cx| {
        let models = vec!["m-small".to_string(), "m-large".to_string()];
        assert_eq!(
            view.read(cx).form_check(),
            Some(&Check::Done(CheckOutcome::Reachable { models }))
        );
    });
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    let endpoint = vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(!view.is_editing());
        assert_eq!(view.endpoints().len(), 1);
        view.endpoints()[0].clone()
    });
    // The empty model list took the one the test gave.
    assert_eq!(endpoint.models, ["m-small", "m-large"]);
    assert_eq!(endpoint.values[BASE_URL], "https://example.net/v1");
    assert_eq!(endpoint.secrets_set, [API_KEY]);
    assert!(source.has_secret(&endpoint.id, API_KEY));
    // The key never comes back, not even in a debug print.
    assert!(!format!("{endpoint:?}").contains("sk-test"));
    assert_eq!(
        events.borrow().as_slice(),
        [InferenceEvent::Saved(endpoint)]
    );
}

#[ui::test]
fn an_edit_with_the_key_left_empty_keeps_the_stored_one(cx: &mut TestAppContext) {
    let source = MemoryInference::new(vec![platform()]);
    let (view, vcx, _) = mount(cx, &source);
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Platform("keys".into()), window, cx);
        view.fill(NAME_FIELD, "Prod", window, cx);
        view.fill("key_id", "AK1", window, cx);
        view.fill("secret", "s3cret", window, cx);
        view.save(window, cx);
    });
    let id = vcx.update(|_, cx| view.read(cx).endpoints()[0].id.clone());
    act(vcx, &view, |view, window, cx| {
        view.edit(&id, window, cx);
        view.fill(NAME_FIELD, "Production", window, cx);
        view.fill(MODELS_FIELD, "a, b", window, cx);
        view.save(window, cx);
    });
    vcx.update(|_, cx| {
        let endpoint = &view.read(cx).endpoints()[0];
        assert_eq!(endpoint.name, "Production");
        assert_eq!(endpoint.models, ["a", "b"]);
        assert_eq!(endpoint.secrets_set, ["secret"]);
    });
    assert!(source.has_secret(&id, "secret"));
}

#[ui::test]
fn a_required_field_left_empty_stops_the_save(cx: &mut TestAppContext) {
    let source = MemoryInference::new(vec![platform()]);
    let (view, vcx, events) = mount(cx, &source);
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Platform("keys".into()), window, cx);
        view.fill(NAME_FIELD, "Prod", window, cx);
        view.fill("key_id", "AK1", window, cx);
        view.save(window, cx);
    });
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.is_editing());
        assert_eq!(view.missing(), Some("secret"));
        assert!(view.endpoints().is_empty());
    });
    assert!(events.borrow().is_empty());
}

#[ui::test]
fn a_failed_test_says_why_and_a_removal_forgets_the_key(cx: &mut TestAppContext) {
    let source = MemoryInference::new(Vec::new());
    let (view, vcx, events) = mount(cx, &source);
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Compatible, window, cx);
        view.fill(NAME_FIELD, "Box", window, cx);
        view.fill(BASE_URL, "http://box:8080/v1", window, cx);
        view.fill(API_KEY, "k", window, cx);
        view.save(window, cx);
    });
    let id = vcx.update(|_, cx| view.read(cx).endpoints()[0].id.clone());
    source.answer_tests(CheckOutcome::Failed("Connection refused.".into()));
    act(vcx, &view, |view, _, cx| view.test_saved(&id, cx));
    vcx.update(|_, cx| {
        assert_eq!(
            view.read(cx).check(&id),
            Some(&Check::Done(CheckOutcome::Failed(
                "Connection refused.".into()
            )))
        );
    });
    act(vcx, &view, |view, _, cx| view.remove(&id, cx));
    vcx.update(|_, cx| assert!(view.read(cx).endpoints().is_empty()));
    assert!(!source.has_secret(&id, API_KEY));
    assert!(matches!(events.borrow().last(), Some(InferenceEvent::Removed(gone)) if *gone == id));
}
