// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The list of chats, and moving among them.

use serde_json::{Value, json};

use super::{Chat, Outcome, SOON, every, first, message_box, until};

impl Chat {
    /// Print what the window reads and shows, for the run's log, where it is
    /// read first. Words are told with the turn they are in.
    pub fn tell(&mut self) -> Outcome<Value> {
        let tree = self.tree()?;
        let mut words = Vec::new();
        for text in tree["texts"].as_array().into_iter().flatten() {
            let path = text["path"].as_str().unwrap_or_default();
            let turn = path.split('/').find(|part| part.starts_with("turn-"));
            let said = text["text"].as_str().unwrap_or_default();
            words.push(match turn {
                Some(turn) => format!("{turn}: {said}"),
                None => said.to_owned(),
            });
        }
        println!("the window read: {}", words.join(" | "));
        let mut named = Vec::new();
        every(&tree["nodes"], &mut |node| {
            if let (Some(name), true) = (node["name"].as_str(), node["state"]["visible"] == true) {
                named.push(format!("{} {name:?}", node["role"].as_str().unwrap_or("?")));
            }
        });
        println!("and showed: {}", named.join(", "));
        Ok(tree)
    }

    /// The names of the chats listed beside the open one.
    pub fn listed(&mut self) -> Outcome<Vec<String>> {
        let tree = self.tree()?;
        let mut ids = Vec::new();
        every(&tree, &mut |node| {
            let id = node["id"].as_str().unwrap_or_default();
            if id.starts_with("chat-row-") && !id.starts_with("chat-row-menu-") {
                ids.push(id.to_owned());
            }
        });
        Ok(ids)
    }

    /// Open the one chat in the list.
    pub fn open_the_only_chat(&mut self) -> Outcome {
        let mut rows = Vec::new();
        until("one chat in the list", SOON, || {
            rows = self.listed()?;
            Ok(rows.len() == 1)
        })
        .map_err(|why| format!("{why}: {rows:?}"))?;
        self.click(json!(rows[0]))?;
        // The bar names the chat that is open; the turns have no element of
        // their own, only the words in them.
        self.shows(json!("chat-title-menu"), SOON)
    }

    /// Whether the open chat says that something went wrong.
    pub fn has_notice(&mut self) -> Outcome<bool> {
        self.has(json!({"role": "Button", "name": "Dismiss"}))
    }

    /// Leave the open chat for an empty one.
    pub fn start_another(&mut self) -> Outcome {
        self.click(json!({"role": "TreeItem", "name": "New chat"}))?;
        until("an empty chat", SOON, || {
            Ok(!self.has(json!("chat-title-menu"))? && self.has(message_box())?)
        })
    }

    /// Ask the first question of a chat, and tell the chat's row in the list.
    /// The row has another id until the engine has made the session.
    pub fn ask_in_a_new_chat(&mut self, words: &str) -> Outcome<String> {
        let before = self.listed()?;
        self.ask(words)?;
        let mut new = None;
        until("the new chat in the list", SOON, || {
            new = self
                .listed()?
                .into_iter()
                .find(|id| id.starts_with("chat-row-ses_") && !before.contains(id));
            Ok(new.is_some())
        })?;
        new.ok_or_else(|| "no new chat".to_owned())
    }

    /// Open the chat whose row is `id`, and wait for its turns.
    pub fn open_chat(&mut self, id: &str) -> Outcome {
        // A row far down the list is scrolled to, as a person would.
        let down = json!({"call": "act", "action": "scroll", "target": "chat_sidebar", "delta": [0, -300]});
        for _ in 0..40 {
            if self.has(json!(id))? {
                break;
            }
            self.call(down.clone())?;
        }
        self.click(json!(id))?;
        until("the chat that was pressed", SOON, || {
            let found = self.call(json!({"call": "find", "target": id}))?;
            let open = first(&found, &|node| node["state"]["selected"] == true).is_some();
            Ok(open && self.has(json!("chat-title-menu"))?)
        })
    }
}
