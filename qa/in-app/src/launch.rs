// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Open Chat from the tab menu, or from the rail in older windows.

use super::{Chat, Outcome, PRESS_AGAIN, SOON, message_box, until};
use serde_json::json;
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

impl Chat {
    pub(super) fn open_chat_app(&mut self) -> Outcome {
        let mut step = Step::Wait;
        until(
            "New tab, Chat in its menu, or Chat on the rail",
            SOON,
            || {
                step = if self.has(message_box())? {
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
                    self.shows(json!(ITEM), SOON)?;
                }
                // A second selection would create a second tab.
                self.click(json!(ITEM))?;
                self.shows(message_box(), SOON)?;
            }
            Step::OpenRail => {
                let mut last = None::<Instant>;
                until("Chat's message box after pressing the rail", SOON, || {
                    if self.has(message_box())? {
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
        self.shows(json!("model-picker-trigger"), SOON)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
