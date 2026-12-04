// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Answers that come after the section moved on: a save asked twice runs
//! once, a save that lands after its endpoint was removed brings nothing
//! back, a removal of the endpoint being edited drops the form's test with
//! it, and a read that began before a save or a removal keeps both.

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

fn listen(
    vcx: &mut VisualTestContext,
    view: &Entity<InferenceSettings>,
) -> Rc<RefCell<Vec<InferenceEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    vcx.update(|_, cx| {
        cx.subscribe(view, move |_, event: &InferenceEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach()
    });
    events
}

fn open_compatible(
    view: &mut InferenceSettings,
    window: &mut ui::Window,
    cx: &mut ui::Context<InferenceSettings>,
) {
    view.add(EndpointKind::Compatible, window, cx);
    view.fill(NAME_FIELD, "Box", window, cx);
    view.fill(BASE_URL, "http://box/v1", window, cx);
}

#[ui::test]
fn a_save_asked_again_while_on_its_way_runs_once(cx: &mut TestAppContext) {
    let source = Held::default();
    let (view, vcx) = mount_held(cx, &source);
    act(vcx, &view, open_compatible);
    // The button and Enter both ask through save.
    act(vcx, &view, |view, window, cx| {
        view.save(window, cx);
        view.save(window, cx);
    });
    assert_eq!(source.held(), 1);
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.is_saving());
        assert_eq!(view.pending(), 1);
    });
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.endpoints().len(), 1);
        assert!(!view.is_editing());
    });
}

#[ui::test]
fn a_refused_save_can_be_asked_again(cx: &mut TestAppContext) {
    let source = Held::default();
    source.refuse_saves.set(true);
    let (view, vcx) = mount_held(cx, &source);
    act(vcx, &view, open_compatible);
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| assert!(!view.read(cx).is_saving()));
    source.refuse_saves.set(false);
    act(vcx, &view, |view, window, cx| view.save(window, cx));
    assert_eq!(source.held(), 1);
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(view.read(cx).endpoints().len(), 1));
}

#[ui::test]
fn a_save_that_lands_after_its_endpoint_was_removed_brings_nothing_back(cx: &mut TestAppContext) {
    let source = Held::default();
    let id = saved_endpoint(&source.memory, "Box");
    let (view, vcx) = mount_held(cx, &source);
    let events = listen(vcx, &view);
    act(vcx, &view, |view, window, cx| {
        view.edit(&id, window, cx);
        view.fill(BASE_URL, "http://moved/v1", window, cx);
        view.save(window, cx);
        view.remove(&id, cx);
    });
    // The removal lands first; then the save.
    source.release_at(1);
    vcx.run_until_parked();
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.endpoints().is_empty());
        assert!(!view.is_editing());
        assert_eq!(view.check(&id), None);
        assert_eq!(view.pending(), 0);
    });
    assert_eq!(*events.borrow(), [InferenceEvent::Removed(id)]);
}

#[ui::test]
fn removing_the_endpoint_being_edited_closes_the_form_and_drops_its_test(cx: &mut TestAppContext) {
    let source = Held::default();
    let id = saved_endpoint(&source.memory, "Box");
    let (view, vcx) = mount_held(cx, &source);
    act(vcx, &view, |view, window, cx| {
        view.edit(&id, window, cx);
        view.test_connection(window, cx);
        view.remove(&id, cx);
    });
    assert_eq!(source.held(), 2);
    source.release_at(1);
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(!view.is_editing());
        assert_eq!(view.form_check(), None);
    });
    // The form's test was dropped, not left running.
    assert!(source.gates.borrow()[0].is_canceled());
}

#[ui::test]
fn a_read_that_began_before_a_save_and_a_removal_keeps_both(cx: &mut TestAppContext) {
    let source = Held::default();
    let gone = saved_endpoint(&source.memory, "Old");
    let (view, vcx) = mount_held(cx, &source);
    source.hold_reads.set(true);
    act(vcx, &view, |view, window, cx| {
        view.reload(cx);
        view.remove(&gone, cx);
        open_compatible(view, window, cx);
        view.save(window, cx);
    });
    assert_eq!(source.held(), 3);
    // The removal and the save land; then the read, as it stood before.
    source.release_at(1);
    source.release_at(1);
    vcx.run_until_parked();
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let names: Vec<String> = view
            .read(cx)
            .endpoints()
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert_eq!(names, ["Box"]);
    });
}
