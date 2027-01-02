// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Open Chat from the tab menu, or from the rail in older windows.

use super::{Chat, Outcome, PRESS_AGAIN, SOON, message_box, until};
use serde_json::{Value, json};
use std::time::Instant;

const PLUS: &str = "new-tab-button";
const ITEM: &str = "new-tab-com.isonomic.chat";
const RAIL: &str = "rail-com.isonomic.chat";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Wait,
    OpenMenu,
    ChooseChat,
    OpenRail,
    Ready,
}

fn next(mut visible: impl FnMut(&str) -> Outcome<bool>) -> Outcome<Step> {
    if visible(ITEM)? {
        Ok(Step::ChooseChat)
    } else if visible(RAIL)? {
        Ok(Step::OpenRail)
    } else if visible(PLUS)? {
        Ok(Step::OpenMenu)
    } else {
        Ok(Step::Wait)
    }
}

/// The shell can show Chat's access request in place of the app. Only a
/// person can answer it. Stop the run while the request is still on screen.
fn opening(target: Value, mut visible: impl FnMut(Value) -> Outcome<bool>) -> Outcome<bool> {
    if visible(json!({"id": "app-asks", "within": ["app-com.isonomic.chat"]}))? {
        return Err("Chat is waiting for a first-use permission decision".into());
    }
    visible(target)
}

impl Chat {
    fn wait_during_launch(&mut self, target: Value) -> Outcome {
        until(&target.to_string(), SOON, || {
            opening(target.clone(), |id| self.has(id))
        })
    }

    pub(super) fn open_chat_app(&mut self) -> Outcome {
        let mut step = Step::Wait;
        until(
            "New tab, Chat in its menu, or Chat on the rail",
            SOON,
            || {
                step = if opening(message_box(), |id| self.has(id))? {
                    Step::Ready
                } else {
                    next(|id| self.has(json!(id)))?
                };
                Ok(step != Step::Wait)
            },
        )?;
        match step {
            Step::OpenMenu | Step::ChooseChat => {
                if step == Step::OpenMenu {
                    self.click(json!(PLUS))?;
                    self.wait_during_launch(json!(ITEM))?;
                }
                // A second selection would create a second tab.
                self.click(json!(ITEM))?;
                self.wait_during_launch(message_box())?;
            }
            Step::OpenRail => {
                let mut last = None::<Instant>;
                until("Chat's message box after pressing the rail", SOON, || {
                    if opening(message_box(), |id| self.has(id))? {
                        return Ok(true);
                    }
                    if last.is_none_or(|at| at.elapsed() > PRESS_AGAIN) {
                        self.click(json!(RAIL))?;
                        last = Some(Instant::now());
                    }
                    Ok(false)
                })?;
            }
            Step::Ready => {}
            Step::Wait => return Err("no Chat launcher appeared".into()),
        }
        self.wait_during_launch(json!("model-picker-trigger"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visible_chat_permission_request_stops_the_run_before_the_next_probe() {
        let mut probes = Vec::new();
        let result = opening(message_box(), |target| {
            probes.push(target);
            Ok(true)
        });
        assert_eq!(
            probes,
            [json!({"id": "app-asks", "within": ["app-com.isonomic.chat"]})]
        );
        assert_eq!(
            result.unwrap_err(),
            "Chat is waiting for a first-use permission decision"
        );
    }

    #[test]
    fn without_a_chat_request_the_target_and_port_errors_still_matter() {
        for found in [true, false] {
            assert_eq!(
                opening(message_box(), |id| Ok(found && id == message_box())),
                Ok(found)
            );
        }
        let error = Err("port unavailable".to_owned());
        assert_eq!(opening(message_box(), |_| error.clone()), error);
    }

    #[test]
    fn the_open_menu_wins_over_the_plus_and_older_windows_still_use_the_rail() {
        for (ids, expected) in [
            (vec!["no-tabs", PLUS], Step::OpenMenu),
            (vec![PLUS, ITEM], Step::ChooseChat),
            (vec![RAIL], Step::OpenRail),
            (vec![], Step::Wait),
        ] {
            assert_eq!(next(|id| Ok(ids.contains(&id))).unwrap(), expected);
        }
        assert!(next(|_| Err("port unavailable".into())).is_err());
    }
}
