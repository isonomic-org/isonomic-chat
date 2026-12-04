// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The memory inference source's refusals name fields by their labels.

use conversation_host::inference::{
    self, CredentialField, EndpointDraft, EndpointKind, MissingField, Platform,
};
use conversation_host::{InferenceSource, MemoryInference};
use futures::executor::block_on;

fn platform() -> Platform {
    Platform {
        id: "hosted".into(),
        label: "Hosted".into(),
        fields: vec![
            CredentialField::text("region_id", "Region"),
            CredentialField::secret("access_token", "Access token"),
        ],
    }
}

#[test]
fn a_missing_name_is_refused_by_its_label() {
    let source = MemoryInference::new(vec![platform()]);
    let error = block_on(source.save(EndpointDraft::default())).unwrap_err();
    assert_eq!(error.code, "missing");
    assert_eq!(error.message, "Name is required.");
}

#[test]
fn a_missing_field_is_refused_by_its_label_not_its_id() {
    let source = MemoryInference::new(vec![platform()]);
    let mut draft = EndpointDraft {
        name: "Team".into(),
        ..EndpointDraft::default()
    };
    let error = block_on(source.save(draft.clone())).unwrap_err();
    assert_eq!(error.message, "Base URL is required.");
    assert!(!error.message.contains(inference::BASE_URL));
    draft.kind = Some(EndpointKind::Platform("hosted".into()));
    draft.values.insert("region_id".into(), "north".into());
    let error = block_on(source.save(draft)).unwrap_err();
    assert_eq!(error.message, "Access token is required.");
    assert!(!error.message.contains("access_token"));
}

#[test]
fn the_problem_keeps_the_id_for_the_form() {
    let fields = vec![CredentialField::text("region_id", "Region")];
    let draft = EndpointDraft {
        name: "Team".into(),
        ..EndpointDraft::default()
    };
    let problem = inference::draft_problem(&draft, &fields, &[]);
    assert_eq!(
        problem,
        Some(MissingField {
            field: "region_id".into(),
            label: "Region".into(),
        })
    );
    let blank = inference::draft_problem(&EndpointDraft::default(), &fields, &[]);
    assert_eq!(blank.map(|p| p.field), Some(inference::NAME.to_string()));
}
