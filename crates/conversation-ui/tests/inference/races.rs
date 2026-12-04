// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Answers that come late or side by side: a model list filled in from a
//! test, a save that lands after its form closed, saves and removals that
//! never drop one another, a removal's failure kept apart from the read's,
//! and finished requests leaving.

use super::*;

fn mount_held<'a>(
    cx: &'a mut TestAppContext,
    source: &Held,
) -> (Entity<InferenceSettings>, &'a mut VisualTestContext) {
    cx.update(ui::init);
    let shared: Rc<dyn InferenceSource> = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| InferenceSettings::new(shared, InferenceCopy::default(), cx));
    vcx.run_until_parked();
    (view, vcx)
}

fn start_compatible(
    name: &str,
) -> impl FnOnce(&mut InferenceSettings, &mut ui::Window, &mut ui::Context<InferenceSettings>) {
    let name = name.to_string();
    move |view, window, cx| {
        view.add(EndpointKind::Compatible, window, cx);
        view.fill(NAME_FIELD, &name, window, cx);
        view.fill(BASE_URL, "http://box/v1", window, cx);
    }
}

fn names(vcx: &mut VisualTestContext, view: &Entity<InferenceSettings>) -> Vec<String> {
    vcx.update(|_, cx| {
        view.read(cx)
            .endpoints()
            .iter()
            .map(|e| e.name.clone())
            .collect()
    })
}

#[ui::test]
fn an_empty_model_list_takes_the_tested_one_and_the_save_keeps_both(cx: &mut TestAppContext) {
    let source = MemoryInference::new(Vec::new());
    let listed = vec!["m-small".to_string(), "m-large".to_string()];
    source.answer_tests(CheckOutcome::Reachable {
        models: listed.clone(),
    });
    let (view, vcx, _) = mount(cx, &source);
    act(vcx, &view, start_compatible("Box"));
    act(vcx, &view, |view, window, cx| {
        view.test_connection(window, cx)
    });
    vcx.update(|_, cx| {
        let view = view.read(cx);
        // The field now holds the list, and filling it kept the test.
        assert_eq!(view.draft(cx).map(|d| d.models), Some(listed.clone()));
        assert_eq!(
            view.form_check(),
            Some(&Check::Done(CheckOutcome::Reachable {
                models: listed.clone()
            }))
        );
    });
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    vcx.update(|_, cx| {
        let view = view.read(cx);
        let endpoint = &view.endpoints()[0];
        assert_eq!(endpoint.models, listed);
        assert!(matches!(
            view.check(&endpoint.id),
            Some(Check::Done(CheckOutcome::Reachable { .. }))
        ));
    });
}

#[ui::test]
fn a_model_list_typed_in_is_never_replaced_by_the_tested_one(cx: &mut TestAppContext) {
    let source = MemoryInference::new(Vec::new());
    source.answer_tests(CheckOutcome::Reachable {
        models: vec!["other".into()],
    });
    let (view, vcx, _) = mount(cx, &source);
    act(vcx, &view, start_compatible("Box"));
    act(vcx, &view, |view, window, cx| {
        view.fill(MODELS_FIELD, "mine", window, cx);
        view.test_connection(window, cx);
    });
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(
            view.draft(cx).map(|d| d.models),
            Some(vec!["mine".to_string()])
        );
        assert!(matches!(view.form_check(), Some(Check::Done(_))));
    });
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    vcx.update(|_, cx| assert_eq!(view.read(cx).endpoints()[0].models, ["mine"]));
}

#[ui::test]
fn a_late_save_closes_only_its_own_form_and_no_save_drops_another(cx: &mut TestAppContext) {
    let source = Held::default();
    let (view, vcx) = mount_held(cx, &source);
    act(vcx, &view, start_compatible("First"));
    act(vcx, &view, |view, window, cx| {
        view.save(window, cx);
        // Closed while saving, and another opened and saved.
        view.cancel(cx);
    });
    act(vcx, &view, start_compatible("Second"));
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    vcx.update(|_, cx| assert_eq!(view.read(cx).pending(), 2));
    // The first save lands: the second form stays open.
    source.release_at(0);
    vcx.run_until_parked();
    assert_eq!(names(vcx, &view), ["First"]);
    vcx.update(|_, cx| assert!(view.read(cx).is_editing()));
    // The second lands too and closes its own form.
    source.release();
    vcx.run_until_parked();
    assert_eq!(names(vcx, &view), ["First", "Second"]);
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(!view.is_editing());
        assert_eq!(view.pending(), 0);
    });
}

#[ui::test]
fn a_late_refused_save_leaves_another_form_alone_and_is_a_notice(cx: &mut TestAppContext) {
    let source = Held::default();
    let (view, vcx) = mount_held(cx, &source);
    source.refuse_saves.set(true);
    act(vcx, &view, start_compatible("First"));
    act(vcx, &view, |view, window, cx| {
        view.save(window, cx);
        view.cancel(cx);
    });
    act(vcx, &view, start_compatible("Second"));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.is_editing());
        assert_eq!(view.form_error(), None);
        // The failure is still told, as the section's notice.
        assert_eq!(
            view.notice().map(|n| n.to_string()),
            Some("Disk full.".into())
        );
    });
    // Its own refused save says so on it.
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        assert_eq!(
            view.read(cx).form_error().map(|e| e.to_string()),
            Some("Disk full.".into())
        )
    });
}

#[ui::test]
fn a_failed_removal_is_a_notice_until_the_next_success(cx: &mut TestAppContext) {
    let source = MemoryInference::new(Vec::new());
    let id = saved_endpoint(&source, "Box");
    let (view, vcx, _) = mount(cx, &source);
    act(vcx, &view, |view, _, cx| view.remove("missing", cx));
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(
            view.notice().map(|n| n.to_string()),
            Some("No such endpoint.".into())
        );
        // The read did not fail: the list is still shown as read.
        assert_eq!(view.error(), None);
        assert_eq!(view.endpoints().len(), 1);
        assert_eq!(view.pending(), 0);
    });
    act(vcx, &view, |view, _, cx| view.remove(&id, cx));
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.notice(), None);
        assert!(view.endpoints().is_empty());
    });
}

#[ui::test]
fn a_removal_asked_twice_runs_once_and_finished_requests_leave(cx: &mut TestAppContext) {
    let source = Held::default();
    let id = saved_endpoint(&source.memory, "Box");
    let (view, vcx) = mount_held(cx, &source);
    act(vcx, &view, |view, _, cx| {
        view.test_saved(&id, cx);
        view.remove(&id, cx);
        view.remove(&id, cx);
    });
    assert_eq!(source.held(), 2);
    vcx.update(|_, cx| assert_eq!(view.read(cx).pending(), 2));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.endpoints().is_empty());
        assert_eq!(view.notice(), None);
        assert_eq!(view.check(&id), None);
        assert_eq!(view.pending(), 0);
    });
}

#[ui::test]
fn a_test_of_settings_a_save_replaced_is_dropped(cx: &mut TestAppContext) {
    let source = Held::default();
    let id = saved_endpoint(&source.memory, "Box");
    let (view, vcx) = mount_held(cx, &source);
    act(vcx, &view, |view, _, cx| view.test_saved(&id, cx));
    act(vcx, &view, |view, window, cx| {
        view.edit(&id, window, cx);
        view.fill(BASE_URL, "http://moved/v1", window, cx);
        view.save(window, cx);
    });
    // The save lands first, untested; the old test's answer must not
    // stand for the new settings.
    source.release_at(1);
    vcx.run_until_parked();
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.endpoints()[0].values[BASE_URL], "http://moved/v1");
        assert_eq!(view.check(&id), None);
        assert_eq!(view.pending(), 0);
    });
}
