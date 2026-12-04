// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review fixes: a key of spaces only is no key, and a save from a closed
//! form tells another form open on the same endpoint what is stored now.

use super::*;

#[ui::test]
fn a_key_of_spaces_only_stops_the_save_and_never_replaces_the_stored_one(cx: &mut TestAppContext) {
    let source = MemoryInference::new(vec![platform()]);
    let (view, vcx, events) = mount(cx, &source);
    act(vcx, &view, |view, window, cx| {
        view.add(EndpointKind::Platform("keys".into()), window, cx);
        view.fill(NAME_FIELD, "Prod", window, cx);
        view.fill("key_id", "AK1", window, cx);
        view.fill("secret", "   ", window, cx);
        view.save(window, cx);
    });
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.missing(), Some("secret"));
        assert!(view.draft(cx).unwrap().secrets.is_empty());
    });
    assert!(events.borrow().is_empty());
    act(vcx, &view, |view, window, cx| {
        view.fill("secret", "  s3cret \n", window, cx);
        let draft = view.draft(cx).unwrap();
        assert_eq!(draft.secrets["secret"], ApiKey::new("s3cret"));
        view.save(window, cx);
    });
    let id = vcx.update(|_, cx| view.read(cx).endpoints()[0].id.clone());
    // An edit whose key is spaces keeps the stored one.
    act(vcx, &view, |view, window, cx| {
        view.edit(&id, window, cx);
        view.fill("secret", " \t ", window, cx);
        view.save(window, cx);
    });
    vcx.update(|_, cx| {
        assert!(!view.read(cx).is_editing());
        assert_eq!(view.read(cx).endpoints()[0].secrets_set, ["secret"]);
    });
    assert!(source.has_secret(&id, "secret"));
}

#[ui::test]
fn a_save_from_a_closed_form_updates_what_another_form_keeps(cx: &mut TestAppContext) {
    let source = Held::default();
    let id = saved_endpoint(&source.memory, "Box");
    cx.update(ui::init);
    let shared: Rc<dyn InferenceSource> = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| InferenceSettings::new(shared, InferenceCopy::default(), cx));
    vcx.run_until_parked();
    // The first form sets a key, then closes while its save is held.
    act(vcx, &view, |view, window, cx| {
        view.edit(&id, window, cx);
        view.fill(API_KEY, "k1", window, cx);
        view.save(window, cx);
        view.cancel(cx);
    });
    // A second form on the same endpoint opened before the key landed.
    act(vcx, &view, |view, window, cx| view.edit(&id, window, cx));
    vcx.update(|_, cx| assert!(!view.read(cx).secret_kept(API_KEY)));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.is_editing(), "the other form stays open");
        assert!(view.secret_kept(API_KEY), "it knows the key is stored");
    });
    // Its save, key left empty, keeps that key.
    act(vcx, &view, |view, window, cx| {
        view.fill(NAME_FIELD, "Box two", window, cx);
        view.save(window, cx);
    });
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let endpoint = &view.read(cx).endpoints()[0];
        assert_eq!(endpoint.name, "Box two");
        assert_eq!(endpoint.secrets_set, [API_KEY]);
    });
    assert!(source.memory.has_secret(&id, API_KEY));
}
