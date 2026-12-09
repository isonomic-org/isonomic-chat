// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A folder linked for Chat: the engine accepts the grant under Chat's own
//! manifest, which names the files kit, and refuses it under one that names
//! no kit.

use isonomic_app::App as _;
use isonomic_chat::{APP_ID, Chat};
use isonomic_client::ClientError;
use isonomic_proto::manifest::AgentsAccess;
use isonomic_proto::permissions::{FolderAccess, GrantPermission, Grantable, LinkFolder};
use isonomic_proto::{ErrorCode, Manifest};
use isonomic_testkit::TestEngine;

fn link(engine: &TestEngine, name: &str) -> GrantPermission {
    let path = engine.permissions().scratch_root().join(name);
    GrantPermission {
        app: APP_ID.into(),
        grant: Grantable::Folder(LinkFolder {
            path: path.to_string_lossy().into_owned(),
            access: FolderAccess::ReadWrite,
        }),
        session: None,
        expires_at: None,
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime")
}

#[test]
fn a_folder_linked_for_chat_is_granted() {
    runtime().block_on(async {
        let engine = TestEngine::new();
        engine.grant(&Chat::manifest());
        let held = engine
            .client()
            .permissions()
            .grant(link(&engine, "Notes"))
            .await
            .expect("the folder grant is accepted");
        assert_eq!(held.folders.len(), 1);
        assert!(
            held.folders[0].path.ends_with("Notes"),
            "{:?}",
            held.folders
        );
    });
}

#[test]
fn without_the_files_kit_the_same_grant_is_refused() {
    runtime().block_on(async {
        let engine = TestEngine::new();
        let mut manifest: Manifest = Chat::manifest();
        manifest.capabilities.agents = Some(AgentsAccess::default());
        engine.grant(&manifest);
        let refused = engine
            .client()
            .permissions()
            .grant(link(&engine, "Notes"))
            .await;
        match refused {
            Err(ClientError::Engine(wire)) => assert_eq!(wire.code, ErrorCode::CapabilityDenied),
            other => panic!("expected capability_denied, got {other:?}"),
        }
    });
}
