// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Installing models on a real engine, as the window does when a picked
//! model is not installed yet: a download followed to its end, a cancel
//! that leaves nothing half installed, the refusals for a model nobody has
//! and one with no file, and every chat model of the catalogue installed in
//! turn, asked one question, and (when space is short) removed again.
//!
//! Opt-in on top of `ISONOMIC_ENGINE_SOCKET`: `ISONOMIC_FEATURE_INSTALL`
//! names the models to fetch (`all` for every chat model of the catalogue,
//! or ids separated by commas), and `ISONOMIC_FEATURE_INSTALL_KEEP=1`
//! keeps each one installed afterwards. The downloads are large: `all` is
//! about 330 GB. Without `KEEP`, a model this run installed is removed
//! once it has answered, so the run needs room for the largest one only.

use crate::backend::{Rig, setting};
use crate::steps::*;
use conversation_model::TurnState;
use isonomic_client::Client;
use isonomic_proto::models::{DownloadOutcome, ModelState};
use std::time::Instant;

/// The models to fetch.
const INSTALL: &str = "ISONOMIC_FEATURE_INSTALL";
/// Keep what was installed.
const KEEP: &str = "ISONOMIC_FEATURE_INSTALL_KEEP";
/// The smallest chat model, for the download edge cases.
const SMALL: &str = "ISONOMIC_FEATURE_INSTALL_SMALL";

/// Seconds a whole download may take.
fn download_wait() -> u64 {
    setting("ISONOMIC_FEATURE_DOWNLOAD_WAIT")
        .and_then(|s| s.parse().ok())
        .unwrap_or(3_600)
}

async fn state(rig: &Rig, shell: &Client, id: &str) -> ModelState {
    within(rig.wait(), shell.models().info(id))
        .await
        .expect("info")
        .state
}

/// Download `id` and follow it to its end; the outcome and the seconds.
async fn download(shell: &Client, id: &str) -> (DownloadOutcome, f64) {
    let started = Instant::now();
    let mut stream = within(60, shell.models().download(id))
        .await
        .expect("download starts");
    let outcome = within(download_wait(), async {
        let mut last = 0u64;
        while let Some(progress) = stream.next().await {
            let progress = progress.expect("progress");
            assert!(progress.received_bytes >= last, "progress never goes back");
            last = progress.received_bytes;
            if let Some(outcome) = progress.outcome {
                if outcome == DownloadOutcome::Failed {
                    println!("feature: {id}: download failed: {:?}", progress.error);
                }
                return outcome;
            }
        }
        panic!("the download stream ended without an outcome");
    })
    .await;
    (outcome, started.elapsed().as_secs_f64())
}

/// The smallest chat model of the catalogue, or the one named.
async fn smallest(rig: &Rig, shell: &Client) -> String {
    if let Some(id) = setting(SMALL) {
        return id;
    }
    let entries = within(rig.wait(), shell.models().catalogue())
        .await
        .expect("catalogue");
    entries
        .iter()
        .filter(|e| e.detail.info.capabilities.iter().any(|c| c == "chat"))
        .min_by_key(|e| e.detail.size_bytes.unwrap_or(u64::MAX))
        .map(|e| e.detail.info.id.clone())
        .expect("a chat model in the catalogue")
}

/// models.install-refusals: a model nobody has and a removal of a file
/// that is not there are refused with a code, and leave the list alone.
#[test]
fn installing_a_model_nobody_has_or_removing_one_not_installed_is_refused() {
    let rig = Rig::new();
    let Some(shell) = rig.shell().cloned() else {
        crate::skip!("downloads run on a real engine only");
    };
    rig.run(async {
        let unknown = within(60, shell.models().download("no-such-model")).await;
        assert!(unknown.is_err(), "an unknown model is refused: {unknown:?}");
        let removed = within(60, shell.models().remove("no-such-model")).await;
        assert!(removed.is_err(), "an unknown model cannot be removed");
        let entries = within(rig.wait(), shell.models().catalogue())
            .await
            .expect("catalogue");
        if let Some(absent) = entries
            .iter()
            .find(|e| e.detail.state == ModelState::NotInstalled)
        {
            let id = &absent.detail.info.id;
            let refused = within(60, shell.models().remove(id)).await;
            assert!(refused.is_err(), "{id} has no file to remove");
            assert_eq!(state(&rig, &shell, id).await, ModelState::NotInstalled);
        }
    });
}

/// models.download-cancel, models.watch: a cancelled download leaves the
/// model not installed; the next download finishes it and it can answer.
#[test]
fn a_cancelled_download_leaves_nothing_installed_and_the_next_one_finishes() {
    let rig = Rig::new();
    let Some(shell) = rig.shell().cloned() else {
        crate::skip!("downloads run on a real engine only");
    };
    if setting(INSTALL).is_none() {
        crate::skip!("set {INSTALL} to download models");
    }
    rig.run(async {
        let id = smallest(&rig, &shell).await;
        let was = state(&rig, &shell, &id).await;
        if was != ModelState::NotInstalled {
            println!("feature: {id} is installed already ({was:?}): removing it first");
            within(60, shell.models().remove(&id))
                .await
                .expect("remove");
        }
        let mut stream = within(60, shell.models().download(&id))
            .await
            .expect("download starts");
        let first = within(120, stream.next()).await;
        assert!(matches!(first, Some(Ok(_))), "progress arrives: {first:?}");
        within(60, shell.models().cancel_download(&id))
            .await
            .expect("cancel");
        let outcome = within(120, async {
            while let Some(progress) = stream.next().await {
                if let Some(outcome) = progress.expect("progress").outcome {
                    return outcome;
                }
            }
            panic!("no outcome after a cancel");
        })
        .await;
        // A download that finished before the cancel arrived is not a fault.
        if outcome == DownloadOutcome::Cancelled {
            assert_eq!(state(&rig, &shell, &id).await, ModelState::NotInstalled);
        }
        let (outcome, secs) = download(&shell, &id).await;
        println!("feature: {id}: installed again in {secs:.1} s");
        assert_eq!(outcome, DownloadOutcome::Installed);
        let can = conversation_sdk::availability(state(&rig, &shell, &id).await);
        assert!(can.can_answer(), "{id} can answer once installed");
    });
}

/// models.every-catalogue: every chat model of the catalogue (or those
/// named) installed, asked one question, and removed again unless kept.
#[test]
fn every_chat_model_of_the_catalogue_installs_and_answers() {
    let rig = Rig::new();
    let Some(shell) = rig.shell().cloned() else {
        crate::skip!("downloads run on a real engine only");
    };
    let Some(wanted) = setting(INSTALL) else {
        crate::skip!("set {INSTALL} to download models");
    };
    let keep = setting(KEEP).is_some();
    rig.run(async {
        let entries = within(rig.wait(), shell.models().catalogue())
            .await
            .expect("catalogue");
        let mut chat: Vec<_> = entries
            .iter()
            .filter(|e| e.detail.info.capabilities.iter().any(|c| c == "chat"))
            .filter(|e| wanted == "all" || wanted.split(',').any(|w| w.trim() == e.detail.info.id))
            .collect();
        chat.sort_by_key(|e| e.detail.size_bytes.unwrap_or(u64::MAX));
        assert!(!chat.is_empty(), "no chat model matches {wanted}");
        let mut failed = Vec::new();
        for entry in chat {
            let id = entry.detail.info.id.clone();
            let installed_here = entry.detail.state == ModelState::NotInstalled;
            if installed_here {
                let (outcome, secs) = download(&shell, &id).await;
                println!("feature: {id}: {outcome:?} in {secs:.0} s");
                if outcome != DownloadOutcome::Installed {
                    failed.push(format!("{id}: download {outcome:?}"));
                    continue;
                }
            }
            let started = Instant::now();
            let (session, mut thread, mut updates) = rig.open_on(Some(&id)).await;
            rig.turn(
                &session,
                &mut thread,
                &mut updates,
                "Say hello in one word.",
            )
            .await;
            let turn = &thread.turns()[0];
            let reply = turn.reply();
            println!(
                "feature: {id}: {:?} in {:.1} s: {:?}",
                turn.state,
                started.elapsed().as_secs_f64(),
                reply.chars().take(80).collect::<String>()
            );
            if turn.state != TurnState::Done || reply.trim().is_empty() {
                failed.push(format!("{id}: {:?}", turn.state));
            }
            let _ = within(rig.wait(), rig.app.agents().archive(&cross(&session), true)).await;
            if installed_here
                && !keep
                && let Err(e) = within(120, shell.models().remove(&id)).await
            {
                failed.push(format!("{id}: remove: {e}"));
            }
        }
        assert!(failed.is_empty(), "models that did not answer: {failed:#?}");
    });
}
