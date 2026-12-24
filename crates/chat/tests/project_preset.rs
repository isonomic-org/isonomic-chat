// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a project's presets tell the model.

use isonomic_chat::store::projects::Project;
use isonomic_chat::{copy, preset};

#[test]
fn what_a_project_tells_is_its_name_line_and_instructions() {
    let base = "id = \"chat\"\n[[prompt]]\nid = \"base\"\ntext = \"You are Isonomic.\"\n";
    let project = |id: &str, instructions: &str| Project {
        id: format!("{id:0>32}"),
        name: "Acme \"launch\"".into(),
        about: "Everything for February.".into(),
        instructions: instructions.into(),
        ..Project::default()
    };
    let away = Project {
        archived: true,
        ..project("3", "")
    };
    let long = "字".repeat(1_300);
    let all = [project("1", "Answer in French."), project("2", &long), away];
    let made = preset::derive(base, "Be brief.", &all).expect("derived");
    let asked: Vec<_> = made
        .iter()
        .map(|d| (d.asked_as.clone(), d.hosted))
        .collect();
    let [one, two] = [0, 1].map(|n| Some(preset::of_project(&all[n].id)));
    let pair = |of: &Option<String>| [(of.clone(), false), (of.clone(), true)];
    assert_eq!(asked, [pair(&None), pair(&one), pair(&two)].concat());
    assert_eq!(made[2].id, one.clone().expect("an id"));
    assert_eq!(made[3].id, format!("{}-h", one.expect("an id")));

    let section = |draft: usize| {
        let text: toml_edit::DocumentMut = made[draft].text.parse().expect("toml");
        let sections = text["prompt"].as_array_of_tables().expect("sections");
        let ids: Vec<_> = sections
            .iter()
            .map(|s| s["id"].as_str().unwrap_or(""))
            .collect();
        let last = sections.iter().last().expect("one");
        (
            ids.join(" "),
            last["text"].as_str().unwrap_or("").to_owned(),
        )
    };
    assert_eq!(section(0).0, "base artifacts person");
    let (ids, told) = section(2);
    assert_eq!(ids, "base artifacts person project");
    assert!(told.contains("Acme \"launch\"") && told.contains("Everything for February."));
    assert!(told.ends_with("Answer in French."));
    // A local model reads what fits, a hosted one all of it.
    let (local, hosted) = (section(4).1, section(5).1);
    assert!(preset::tokens(&local) <= preset::LOCAL_PROJECT);
    assert!(hosted.starts_with(&local) && hosted.ends_with(&long));
    assert!(preset::local_reads_all(&all[0]) && !preset::local_reads_all(&all[1]));
    assert_eq!(
        copy::projects::moved("One"),
        "Moved to One. New instructions apply to new chats here."
    );
}
