// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The artifacts an app keeps, made and changed by the model through the
//! app's own tools: the calls, their answers and one version a turn.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::kept::{Artifacts, Made};
use conversation_host::{ConversationHost as _, MemoryArtifacts, forks_reach};
use conversation_model::{Thread, TurnState};
use conversation_sdk::{SdkChannel, SessionTools};
use futures::FutureExt as _;
use futures::future::{Either, select};
use std::rc::Rc;
use std::time::Duration;

const LIST: &str = "# Packing\n\n- Socks\n- Passport\n";

fn last_made(thread: &Thread) -> Option<Made> {
    thread
        .turns()
        .last()?
        .tools
        .iter()
        .rev()
        .find_map(Made::read)
}

/// kept.model
#[test]
fn the_model_makes_an_artifact_and_changes_it_in_the_next_turn() {
    let rig = Rig::new();
    let host = Rc::new(rig.sdk.clone());
    let (desk, work) = SessionTools::new(
        host.clone(),
        Rc::new(SdkChannel::new(rig.app.agents())),
        Rc::new(|time: Duration| tokio::time::sleep(time).boxed_local()),
    );
    let store = Rc::new(MemoryArtifacts::default());
    let artifacts = Artifacts::new(store.clone(), forks_reach(host));
    desk.add_tools(artifacts.tools());
    let scenario = async {
        let (session, mut thread, mut updates) = rig.open().await;
        desk.open(&session);
        rig.script(|memory| {
            let input = serde_json::json!({
                "title": "Packing list", "kind": "document", "content": LIST,
            });
            let calls = [("make_artifact", &*input.to_string())];
            memory.model.calls(&calls);
            memory.model.text("It's ready.");
        });
        let ask = "Call make_artifact once with title \"Packing list\", kind \"document\" and \
                   content with two lines: \"- Socks\" and \"- Passport\". Then say it is ready.";
        let sent = desk.first(&session, rig.sdk.send(&session, text(ask)));
        within(30, sent).await.expect("send");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let stood = where_it_stands(&thread);
        let first = last_made(&thread).unwrap_or_else(|| panic!("nothing was made: {stood}"));
        assert_eq!(first.version, 1, "{stood}");
        let body = artifacts.body(&first.id, 1).await.expect("its text");
        assert!(body.contains("Passport"), "{body}");

        rig.script(|memory| {
            let input = serde_json::json!({ "id": first.id, "append": "- Charger" });
            memory
                .model
                .calls(&[("change_artifact", &input.to_string())]);
            memory.model.text("Added.");
        });
        let ask = "Call change_artifact with the same id and append \"- Charger\". Then say done.";
        let sent = desk.first(&session, rig.sdk.send(&session, text(ask)));
        within(30, sent).await.expect("send");
        rig.until(&mut thread, &mut updates, |t| over(t, 1)).await;
        let stood = where_it_stands(&thread);
        assert_eq!(thread.turns()[1].state, TurnState::Done, "{stood}");
        let second = last_made(&thread).unwrap_or_else(|| panic!("nothing changed: {stood}"));
        assert_eq!((&second.id, second.version), (&first.id, 2), "{stood}");
        let body = artifacts.body(&first.id, 2).await.expect("its text");
        assert!(
            body.contains("Passport") && body.contains("Charger"),
            "{body}"
        );
        assert_eq!(store.ids(), [first.id], "one artifact, not two");
    };
    rig.run(async {
        match select(work, Box::pin(scenario)).await {
            Either::Right(_) => {}
            Either::Left(_) => panic!("the desk's work ended"),
        }
    });
}
