// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files on the composer, in a sent message, and open beside it.

use crate::scene::Scene;
use conversation_host::ScriptedReply;
use isonomic_chat::Route;
use std::path::PathBuf;

fn add(scene: &mut Scene, files: &[(&str, String)]) {
    add_to(scene, None, files);
}

/// Onto the composer on screen, or into a project.
fn add_to(scene: &mut Scene, project: Option<&str>, files: &[(&str, String)]) {
    // Each run of a state has a folder of its own.
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let folder = std::env::temp_dir().join(format!("file-stories-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let write = |(name, text): &(&str, String)| -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, text).expect("the file is written");
        path
    };
    let paths = files.iter().map(write).collect();
    scene.shell(|shell, _, cx| {
        let files = match project {
            Some(project) => shell.adding_files(project, cx),
            None => shell.files(cx),
        };
        let files = files.expect("Chat keeps files");
        files.update(cx, |files, cx| files.add(paths, cx));
    });
    let _ = std::fs::remove_dir_all(folder);
}

fn some() -> Vec<(&'static str, String)> {
    let stock = "Item,Shelf\n".to_owned() + &"Lantern,12\n".repeat(40);
    vec![
        ("Stock of the second warehouse, counted in March.csv", stock),
        ("server.log", "an ordinary line of a log\n".repeat(5_000)),
        ("notes.md", "# Notes\n\nCount again in April.\n".into()),
    ]
}

/// Many on a project's page, one cut, and one that cannot be kept.
pub(crate) fn kept(scene: &mut Scene, project: &str) {
    let mut files = some();
    files[1].1 = "an ordinary line of a log\n".repeat(12_000);
    files.push(("Terms.pdf", "%PDF-1.7".into()));
    files.extend(["Budget.csv", "Guests.csv", "Rooms.csv"].map(|name| (name, "1,2".to_owned())));
    add_to(scene, Some(project), &files);
    scene.settle();
}

/// Ready, cut, and three that cannot go.
pub(crate) fn attached(scene: &mut Scene) {
    let mut files = some();
    files.push(("Terms.pdf", "%PDF-1.7".into()));
    files.push((
        "A picture with a rather long name of its own.png",
        "x".into(),
    ));
    files.push(("nothing.txt", String::new()));
    add(scene, &files);
}

pub(crate) fn sent(scene: &mut Scene) {
    add(scene, &some());
    scene
        .host()
        .script(ScriptedReply::text("The lantern is on shelf 12."));
    scene.send("Where is the lantern?");
    scene.host().finish();
    scene.settle();
}

/// Open the first file of the first message.
pub(crate) fn open(scene: &mut Scene) {
    scene.shell(|shell, window, cx| {
        let Route::Session(id) = shell.route().clone() else {
            return;
        };
        let thread = shell.thread(&id).cloned().expect("a conversation");
        window.defer(cx, move |_, cx| {
            thread.update(cx, |view, cx| {
                let file = view.thread().turns()[0].files[0].blob.clone();
                view.toggle_file(file, cx);
            })
        });
    });
}

/// Three that wait for a reply to end, and one being written, with a file.
pub(crate) fn waiting(scene: &mut Scene) {
    scene.host().script(ScriptedReply::text("One moment."));
    scene.send("Count the lanterns in both warehouses.");
    add(scene, &some()[2..]);
    let long = "Then compare the count with the one from March, line by line, and \
        say which shelves changed the most since.";
    for words in ["Read this first.", long, "Thank you!"] {
        scene.type_in(words);
        scene.press("enter");
    }
    scene.type_in("And one more thing");
}
