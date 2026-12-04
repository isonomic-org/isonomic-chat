// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inference settings against the memory source: adding a compatible
//! endpoint and a platform's, testing a connection, keeping a stored key
//! through an edit, refusing a save with a required field empty, running
//! a test, a save and removals side by side, and clearing a test once the
//! form changes.

extern crate ui as gpui;

use conversation_host::inference::{
    API_KEY, ApiKey, BASE_URL, CheckOutcome, CredentialField, Endpoint, EndpointDraft,
    EndpointKind, Platform,
};
use conversation_host::{HostError, HostFuture, InferenceSource, MemoryInference};
use conversation_ui::{
    Check, InferenceCopy, InferenceEvent, InferenceSettings, MODELS_FIELD, NAME_FIELD,
};
use futures::channel::oneshot;
use std::cell::{Cell, RefCell};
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

#[path = "inference/races.rs"]
mod races;

#[path = "inference/late.rs"]
mod late;

#[path = "inference/review.rs"]
mod review;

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
    // The empty model list took the one the test gave, and the test, run
    // on what was saved, stays with the endpoint.
    assert_eq!(endpoint.models, ["m-small", "m-large"]);
    vcx.update(|_, cx| {
        assert!(matches!(
            view.read(cx).check(&endpoint.id),
            Some(Check::Done(_))
        ))
    });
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

/// A memory source whose saves, removals and tests answer only when
/// released, to start them side by side.
#[derive(Clone, Default)]
struct Held {
    memory: MemoryInference,
    gates: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
    refuse_saves: Rc<Cell<bool>>,
    /// While set, reads of the endpoints wait in `gates` too.
    hold_reads: Rc<Cell<bool>>,
}

impl Held {
    fn gate(&self) -> oneshot::Receiver<()> {
        let (send, receive) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        receive
    }

    fn held(&self) -> usize {
        self.gates.borrow().len()
    }

    /// Let the `n`th request still held answer, counted from zero.
    fn release_at(&self, n: usize) {
        let _ = self.gates.borrow_mut().remove(n).send(());
    }

    fn release(&self) {
        for gate in self.gates.borrow_mut().drain(..) {
            let _ = gate.send(());
        }
    }
}

fn after<T: 'static>(gate: oneshot::Receiver<()>, answer: HostFuture<T>) -> HostFuture<T> {
    Box::pin(async move {
        let _ = gate.await;
        answer.await
    })
}

impl InferenceSource for Held {
    fn platforms(&self) -> HostFuture<Vec<Platform>> {
        self.memory.platforms()
    }

    fn endpoints(&self) -> HostFuture<Vec<Endpoint>> {
        if self.hold_reads.get() {
            return after(self.gate(), self.memory.endpoints());
        }
        self.memory.endpoints()
    }

    fn save(&self, draft: EndpointDraft) -> HostFuture<Endpoint> {
        if self.refuse_saves.get() {
            let refused = Box::pin(async { Err(HostError::new("refused", "Disk full.")) });
            return after(self.gate(), refused);
        }
        after(self.gate(), self.memory.save(draft))
    }

    fn remove(&self, id: &str) -> HostFuture<()> {
        after(self.gate(), self.memory.remove(id))
    }

    fn test(&self, draft: EndpointDraft) -> HostFuture<CheckOutcome> {
        after(self.gate(), self.memory.test(draft))
    }
}

fn saved_endpoint(source: &MemoryInference, name: &str) -> String {
    source
        .save_now(EndpointDraft {
            name: name.into(),
            values: [(BASE_URL.to_string(), "http://box/v1".to_string())].into(),
            ..Default::default()
        })
        .expect("the draft is complete")
        .id
}

#[ui::test]
fn a_test_a_save_and_removals_started_together_all_finish(cx: &mut TestAppContext) {
    let source = Held::default();
    let first = saved_endpoint(&source.memory, "First");
    let second = saved_endpoint(&source.memory, "Second");
    cx.update(ui::init);
    let shared: Rc<dyn InferenceSource> = Rc::new(source.clone());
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
    // A form test and a removal, in flight together.
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Compatible, window, cx);
        view.fill(NAME_FIELD, "Third", window, cx);
        view.fill(BASE_URL, "http://third/v1", window, cx);
        view.fill(MODELS_FIELD, "m", window, cx);
        view.test_connection(window, cx);
        view.remove(&first, cx);
    });
    assert_eq!(source.held(), 2);
    vcx.update(|_, cx| assert_eq!(view.read(cx).form_check(), Some(&Check::Testing)));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(matches!(view.form_check(), Some(Check::Done(_))));
        assert_eq!(view.endpoints().len(), 1);
    });
    // A save, two removals and a saved endpoint's test, together.
    act(vcx, &view, |view, window, cx| {
        view.save(window, cx);
        view.test_saved(&second, cx);
        view.remove(&second, cx);
        view.remove("missing", cx);
    });
    assert_eq!(source.held(), 4);
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(!view.is_editing());
        let names: Vec<&str> = view.endpoints().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Third"]);
    });
    let events = events.borrow();
    assert!(events.contains(&InferenceEvent::Removed(first)));
    assert!(events.contains(&InferenceEvent::Removed(second)));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, InferenceEvent::Saved(e) if e.name == "Third"))
    );
}

#[ui::test]
fn a_field_changed_after_a_test_clears_its_result(cx: &mut TestAppContext) {
    let source = MemoryInference::new(Vec::new());
    let (view, vcx, _) = mount(cx, &source);
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Compatible, window, cx);
        view.fill(NAME_FIELD, "Box", window, cx);
        view.fill(BASE_URL, "http://box:8080/v1", window, cx);
        view.fill(MODELS_FIELD, "m", window, cx);
        view.test_connection(window, cx);
    });
    vcx.update(|_, cx| assert!(matches!(view.read(cx).form_check(), Some(Check::Done(_)))));
    act(vcx, &view, |view, window, cx| {
        view.fill(BASE_URL, "http://other:8080/v1", window, cx)
    });
    vcx.update(|_, cx| assert_eq!(view.read(cx).form_check(), None));
    // The save keeps no result: the saved settings were never tested.
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    vcx.update(|_, cx| {
        let view = view.read(cx);
        let id = &view.endpoints()[0].id;
        assert_eq!(view.check(id), None);
    });
}

#[ui::test]
fn a_field_changed_while_testing_drops_the_answer(cx: &mut TestAppContext) {
    let source = Held::default();
    cx.update(ui::init);
    let shared: Rc<dyn InferenceSource> = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| InferenceSettings::new(shared, InferenceCopy::default(), cx));
    vcx.run_until_parked();
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Compatible, window, cx);
        view.fill(NAME_FIELD, "Box", window, cx);
        view.fill(BASE_URL, "http://box:8080/v1", window, cx);
        view.test_connection(window, cx);
        view.fill(NAME_FIELD, "Renamed", window, cx);
    });
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(view.read(cx).form_check(), None));
}

#[test]
fn an_edit_to_another_kind_forgets_the_secrets_it_has_no_field_for() {
    let source = MemoryInference::new(vec![platform()]);
    let draft = EndpointDraft {
        name: "Prod".into(),
        kind: Some(EndpointKind::Platform("keys".into())),
        values: [("key_id".to_string(), "AK1".to_string())].into(),
        secrets: [("secret".to_string(), ApiKey::new("s3cret"))].into(),
        ..Default::default()
    };
    let id = source.save_now(draft).unwrap().id;
    assert!(source.has_secret(&id, "secret"));
    // The same endpoint, now compatible and with no key typed: the
    // platform's secret has no field there, so it is neither kept nor set.
    let edited = source
        .save_now(EndpointDraft {
            id: Some(id.clone()),
            name: "Prod".into(),
            kind: Some(EndpointKind::Compatible),
            values: [(BASE_URL.to_string(), "http://box/v1".to_string())].into(),
            ..Default::default()
        })
        .unwrap();
    assert!(edited.secrets_set.is_empty());
    assert!(!source.has_secret(&id, "secret"));
}

#[test]
fn model_counts_read_singular_for_one() {
    let copy = InferenceCopy::default();
    assert_eq!(copy.models_held(1), "1 model");
    assert_eq!(copy.models_held(0), "0 models");
    assert_eq!(copy.models_held(3), "3 models");
    assert_eq!(copy.connected(1), "Connected: 1 model");
    assert_eq!(copy.connected(2), "Connected: 2 models");
}
