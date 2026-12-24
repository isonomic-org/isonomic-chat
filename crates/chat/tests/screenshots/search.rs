// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search over what was said, and Find in the open chat.

use super::artifacts;
use crate::scene::Scene;
use conversation_host::ScriptedReply;
use std::time::Duration;

/// A few chats, a project and artifacts, then search with a word typed that
/// was said in some, before or after what was said has been read.
fn search(scene: &mut Scene, read: bool) {
    artifacts(scene);
    scene.shell(|shell, _, cx| shell.make_project("Acme launch", "The spring event", cx));
    for (title, reply) in [
        (
            "Venue for the spring event",
            "Two halls are free that week.\n\n- Book the larger one before the launch is announced\n- Keep the smaller one for the rehearsal",
        ),
        ("Launch budget", "The total comes to 1,585."),
    ] {
        scene.shell(|shell, window, cx| shell.new_chat(window, cx));
        scene
            .host()
            .script(ScriptedReply::text(reply).with_title(title));
        scene.send("What is still to do?");
        scene.host().finish();
        scene.settle();
    }
    if read {
        for _ in 0..12 {
            scene.pass(Duration::from_secs(2));
        }
    }
    scene.shell(|shell, window, cx| shell.open_search(window, cx));
    scene.frame();
    scene.type_in("launch");
    if read {
        scene.pass(Duration::from_secs(1));
    }
}

/// What was said is found with its line, beside titles, a project,
/// artifacts and a new chat about it.
pub(crate) fn words(scene: &mut Scene) {
    search(scene, true);
}

/// Typed while what was said is still read.
pub(crate) fn reading(scene: &mut Scene) {
    search(scene, false);
}

/// Find in the open chat, at the second of the turns that have the word.
pub(crate) fn find(scene: &mut Scene) {
    for (at, reply) in [
        "Start with the hall: it decides the date.",
        "Then the guest list, the invitations and the programme.",
        "The hall needs a deposit two weeks before.",
    ]
    .into_iter()
    .enumerate()
    {
        let reply = ScriptedReply::text(reply);
        match at {
            0 => {
                scene.host().script(reply.with_title("Plan the launch"));
                scene.send("How do I plan the launch?");
            }
            _ => {
                scene.host().script(reply);
                scene.reply("And then?");
            }
        }
        scene.host().finish();
        scene.settle();
    }
    scene.press(match cfg!(target_os = "macos") {
        true => "cmd-f",
        false => "ctrl-f",
    });
    scene.frame();
    scene.type_in("hall");
    scene.press("enter");
}

/// Find, with a word that was not said.
pub(crate) fn find_none(scene: &mut Scene) {
    find(scene);
    scene.type_in("way");
}
