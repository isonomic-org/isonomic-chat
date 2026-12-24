// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What several of Chat's test files share.

use isonomic_app::testing::TestHost;
use isonomic_proto::models::ModelInfo;

/// Give the in-memory engine the two models its `chat` preset names. It
/// asks for them by those names when an app's own preset names them, as
/// Chat's do; a real engine takes them as its own choice and does not.
pub fn name_engine_models(host: &TestHost) {
    for id in ["local:default", "local:smallest"] {
        host.engine().models().add(ModelInfo {
            id: id.into(),
            name: id.into(),
            context_length: Some(8_192),
            capabilities: vec!["chat".into()],
            remote: false,
            recommended: false,
        });
    }
}
