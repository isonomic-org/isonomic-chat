// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A catalog suggestion can route a message, but cannot grant a hosted
//! model access to project text. Keep that decision with the original chat.

use super::ChatShell;
use conversation_host::ConversationHost;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
pub(super) struct FileRoute {
    model: String,
    pub hosted: bool,
}

impl FileRoute {
    pub async fn current(&self, host: &dyn ConversationHost) -> bool {
        host.models().await.is_ok_and(|catalog| {
            catalog.get(&self.model).is_some_and(|option| {
                option.remote == self.hosted && option.availability.can_answer()
            })
        })
    }
}

impl ChatShell {
    pub(super) fn project_route(&self) -> Option<FileRoute> {
        let model = self.model_for_new_chat()?;
        let option = self.catalog()?.get(&model)?;
        if !option.availability.can_answer()
            || (option.remote && self.hosted_pick.as_ref() != Some(&model))
        {
            return None;
        }
        Some(FileRoute {
            model,
            hosted: option.remote,
        })
    }
}

/// Host IDs and temporary chat IDs are separate namespaces. A restored
/// session's model ID alone cannot tell us whether it was auto-selected.
#[derive(Clone, Default)]
pub(super) struct ProjectAccess {
    pending: HashMap<String, FileRoute>,
    sessions: Rc<RefCell<HashMap<String, FileRoute>>>,
}

impl ProjectAccess {
    pub fn begin(&mut self, id: &str, route: FileRoute) {
        self.pending.insert(id.to_owned(), route);
    }

    pub fn started(&mut self, id: &str, session: &str, model: Option<&str>) {
        if let Some(route) = self.pending.remove(id)
            && Some(route.model.as_str()) == model
        {
            self.sessions.borrow_mut().insert(session.to_owned(), route);
        }
    }

    pub fn route(&self, id: &str, pending: bool) -> Option<FileRoute> {
        if pending {
            self.pending.get(id).cloned()
        } else {
            self.sessions.borrow().get(id).cloned()
        }
    }
}
