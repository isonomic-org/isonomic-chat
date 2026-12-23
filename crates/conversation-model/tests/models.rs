// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The model catalog's order and choice.

use conversation_model::{Availability, ModelCatalog, ModelOption};

fn option(id: &str, availability: Availability) -> ModelOption {
    ModelOption {
        id: id.into(),
        name: id.to_uppercase(),
        remote: false,
        availability,
    }
}

#[test]
fn the_recommended_model_comes_first_then_what_can_answer() {
    let catalog = ModelCatalog::new(
        vec![
            option("small", Availability::Installed),
            option("large", Availability::NotInstalled),
            option("medium", Availability::Downloading),
            option("broken", Availability::Unavailable),
            option("tiny", Availability::Installed),
        ],
        Some("large".into()),
    );
    let ids: Vec<&str> = catalog.options().iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["large", "small", "tiny", "medium", "broken"]);
    assert_eq!(catalog.recommended().unwrap().id, "large");
}

#[test]
fn a_choice_names_a_listed_model_that_can_answer_or_nothing() {
    let catalog = ModelCatalog::new(
        vec![
            option("small", Availability::Installed),
            option("large", Availability::NotInstalled),
        ],
        Some("large".into()),
    );
    // The recommended model is not installed, so the installed one answers.
    assert_eq!(catalog.choose(None).unwrap().id, "small");
    // A wanted model that is listed and installed wins.
    assert_eq!(catalog.choose(Some("small")).unwrap().id, "small");
    // A model the host did not list is never assumed.
    assert_eq!(catalog.choose(Some("ghost")).unwrap().id, "small");
    let empty = ModelCatalog::new(vec![option("large", Availability::NotInstalled)], None);
    assert!(empty.choose(Some("large")).is_none());
    assert!(ModelCatalog::default().choose(None).is_none());
}

#[test]
fn a_hosted_model_comes_after_the_local_ones_that_can_answer() {
    let hosted = |id: &str| ModelOption {
        remote: true,
        ..option(id, Availability::Installed)
    };
    let catalog = ModelCatalog::new(
        vec![hosted("a/fast"), option("small", Availability::Installed)],
        None,
    );
    // Never the default while a local model can answer; still the person's
    // to pick, and the default when nothing local can.
    assert_eq!(catalog.choose(None).unwrap().id, "small");
    assert_eq!(catalog.choose(Some("a/fast")).unwrap().id, "a/fast");
    let catalog = ModelCatalog::new(
        vec![
            hosted("a/fast"),
            option("small", Availability::NotInstalled),
        ],
        Some("small".into()),
    );
    assert_eq!(catalog.choose(None).unwrap().id, "a/fast");
}

#[test]
fn a_hosted_model_never_stands_in_for_a_local_one_that_is_ailing() {
    let hosted = ModelOption {
        remote: true,
        ..option("a/fast", Availability::Installed)
    };
    for state in [Availability::Unavailable, Availability::Unknown] {
        let catalog = ModelCatalog::new(vec![hosted.clone(), option("small", state)], None);
        assert!(catalog.choose(None).is_none(), "{state:?}");
        assert!(catalog.choose(Some("small")).is_none(), "{state:?}");
        assert!(catalog.can_answer());
        // Picked, it answers.
        assert_eq!(catalog.choose(Some("a/fast")).unwrap().id, "a/fast");
    }
}

#[test]
fn a_local_model_that_finishes_installing_is_chosen_over_a_hosted_one() {
    let hosted = ModelOption {
        remote: true,
        ..option("a/fast", Availability::Installed)
    };
    let mut catalog = ModelCatalog::new(
        vec![hosted, option("small", Availability::Downloading)],
        None,
    );
    assert_eq!(catalog.choose(None).unwrap().id, "a/fast");
    catalog.set_availability("small", Availability::Installed);
    assert_eq!(catalog.choose(None).unwrap().id, "small");
}

#[test]
fn a_hosted_models_id_names_its_provider() {
    let mut model = option("work/vendor/large", Availability::Installed);
    assert_eq!(model.provider(), None);
    model.remote = true;
    assert_eq!(model.provider(), Some("work"));
}

#[test]
fn a_recommendation_the_host_did_not_list_is_dropped() {
    let catalog = ModelCatalog::new(
        vec![option("small", Availability::Installed)],
        Some("x".into()),
    );
    assert!(catalog.recommended().is_none());
}
